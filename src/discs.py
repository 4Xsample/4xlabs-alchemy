"""Read playlists through libbluray; remux only explicitly declared PIDs."""
import json
from pathlib import Path
import subprocess
from . import platform_ops
import sys
import tempfile


def _reader(path, *args):
    p = subprocess.run([sys.executable, '-I', Path(__file__).with_name('bd_reader.py'), path,
                        *map(str, args)], capture_output=True, timeout=45)
    if p.returncode:
        raise ValueError('Unable to read disc (requires libbluray.so.4 and unencrypted Blu-ray)')
    return json.loads(p.stdout)


def _unify(rows):
    """Union only main-path PIDs from the same physical edit of one disc."""
    groups = {}
    for row in sorted(rows, key=lambda x: x['playlist']):
        tracks = row['tracks']
        pids = {t['pid'] for t in tracks}
        eligible = (row['stable'] and row['mergeable'] and row['timeline'] and tracks
                    and len(pids) == len(tracks) and all(t['subpath'] == 255 for t in tracks))
        if eligible:
            key = (tuple(map(tuple, row['timeline'])), tuple(map(tuple, row['chapter_ticks'])),
                   row['video_pid'], row['resolution'], row['hdr'], row['duration'])
        else:
            key = (row['playlist'],)
        groups.setdefault(key, []).append(row)

    merged = []
    for variants in groups.values():
        base = variants[0]
        union = {}
        conflict = False
        for row in variants:
            for track in row['tracks']:
                pid = track['pid']
                signature = {k: v for k, v in track.items() if k != 'index'}
                if union.setdefault(pid, signature) != signature:
                    conflict = True
        if conflict or len(union) > 255 or len(variants) == 1:
            merged.extend(variants)
            continue
        # Preserve the first playlist's indices; append new PIDs deterministically.
        tracks = [dict(t, index=i) for i, t in enumerate(union.values(), 1)]
        merged.append(dict(base, tracks=tracks, playlists=[v['playlist'] for v in variants]))
    return merged


def scan_disc(path):
    return _unify(_reader(path))


def _title(path, playlist):
    for t in scan_disc(path):
        if t['playlist'] == playlist:
            if not t['stable']:
                raise ValueError('Changing PID layout across clips; remux refused')
            return t
    raise ValueError('Unknown playlist')


def _input(path, playlist):
    return ['-playlist', str(playlist), '-i', f'bluray:{path}']


def preview_input(path, playlist, track, start):
    title = _title(path, playlist)
    if not 1 <= track <= len(title['tracks']) or not 0 <= start < title['duration']:
        raise ValueError('Invalid audio or position')
    pos, actual = _reader(path, playlist, max(0, start - 1))
    if pos < 0 or abs(start-actual) > 10:
        raise ValueError('Cannot seek to requested fragment')
    return ['-skip_initial_bytes', str(pos), *_input(path, playlist),
            '-ss', str(max(0, start-actual))], f"0:i:{title['tracks'][track-1]['pid']}"


def _probe(args):
    p = subprocess.run(['ffprobe', '-v', 'error', '-show_streams', '-show_chapters',
                        '-show_format', '-of', 'json', *args], capture_output=True, check=True, timeout=60)
    return json.loads(p.stdout)


def extract_disc(path, playlist, output, handle, progress):
    title = _title(path, playlist)
    args = _input(path, playlist)
    source = _probe(args)
    by_pid: dict[int, dict] = {}
    for stream in source['streams']:
        by_pid.setdefault(int(stream['id'], 0), stream)
    video = by_pid[title['video_pid']]
    audio = [by_pid[t['pid']] for t in title['tracks']]
    cmd = ['ffmpeg', '-v', 'error', '-nostdin', '-n', '-progress', 'pipe:1',
           '-dts_delta_threshold', '0.5', *args]
    if output.exists():
        raise FileExistsError(output)
    with tempfile.TemporaryDirectory(dir=output.parent) as tmp:
        meta = Path(tmp) / 'chapters.txt'
        meta.write_text(';FFMETADATA1\n' + ''.join(
            f'[CHAPTER]\nTIMEBASE=1/90000\nSTART={a}\nEND={b}\n' for a,b in title['chapter_ticks']))
        cmd += ['-f', 'ffmetadata', '-i', str(meta), '-map_chapters', '1', '-map', f"0:{video['index']}"]
        for i, (track, stream) in enumerate(zip(title['tracks'], audio)):
            cmd += ['-map', f"0:{stream['index']}", f'-metadata:s:a:{i}', 'language='+track['language']]
        dest = Path(tmp) / 'remux.mkv'
        cmd += ['-c', 'copy', str(dest)]
        with tempfile.TemporaryFile(dir=tmp) as err, subprocess.Popen(
                cmd, stdout=subprocess.PIPE, stderr=err, **platform_ops.session_options(), text=True) as proc:
            handle.process = proc
            try:
                assert proc.stdout is not None
                for line in proc.stdout:
                    if line.startswith('out_time_us=') and line[12:].strip().isdigit():
                        progress(min(99, int(line[12:])/10000/title['duration']))
                if proc.wait():
                    raise RuntimeError('Remux failed or cancelled')
            finally:
                if proc.poll() is None:
                    proc.kill()
                    proc.wait()
                handle.process = None
        result = _probe([dest])
        duration = float(result['format']['duration'])
        if abs(duration-title['duration']) > 1:
            raise ValueError(f"Duration mismatch: {duration} vs {title['duration']}")
        streams = result['streams']
        if len(result['chapters']) != title['chapters'] or len(streams) != 1+len(audio):
            raise ValueError('Chapters or tracks missing')
        for field in ('codec_name', 'color_transfer', 'color_primaries', 'width', 'height'):
            if streams[0].get(field) != video.get(field):
                raise ValueError('Video metadata mismatch: '+field)
        for src, dst, track in zip(audio, streams[1:], title['tracks']):
            if src['codec_name'] != dst['codec_name'] or dst.get('tags', {}).get('language','und') != track['language']:
                raise ValueError('Audio metadata mismatch')
        dest.rename(output)
        progress(100)
