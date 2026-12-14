"""Short, bounded audio samples and optional subtitle timing hints."""
import io
import json
import subprocess
import threading
import wave

from fastapi import APIRouter, HTTPException, Query, Response

_slots = threading.BoundedSemaphore(2)


def _run(command):
    if not _slots.acquire(blocking=False):
        raise HTTPException(429, 'Inspector busy')
    try:
        return subprocess.run(command, check=True, stdout=subprocess.PIPE,
                              stderr=subprocess.DEVNULL, timeout=25).stdout
    finally:
        _slots.release()


def router_factory(resolve):
    router = APIRouter()

    def source(key):
        try:
            return resolve(key)
        except KeyError:
            raise HTTPException(404, 'Refresh pre-flight') from None

    @router.get('/api/audition')
    def audition(key: str, track: int = Query(ge=1, le=255),
                 start: float = Query(0, ge=0, le=86400)):
        path, playlist = source(key)
        try:
            if playlist is None:
                args, selector = ['-ss', str(start), '-i', str(path)], f'0:a:{track-1}'
            else:
                from .discs import preview_input
                args, selector = preview_input(path, playlist, track, start)
            pcm = _run(['ffmpeg', '-nostdin', '-v', 'error', '-protocol_whitelist', 'file,bluray',
                        *args, '-map', selector, '-t', '10', '-ac', '2', '-ar', '48000',
                        '-f', 's16le', 'pipe:1'])
            if not pcm:
                raise ValueError('Empty sample')
        except (ValueError, OSError, subprocess.SubprocessError):
            raise HTTPException(422, 'Unavailable audio fragment') from None
        data = io.BytesIO()
        with wave.open(data, 'wb') as sound:
            sound.setparams((2, 2, 48000, 0, 'NONE', ''))
            sound.writeframes(pcm)
        return Response(data.getvalue(), media_type='audio/wav', headers={'Cache-Control': 'no-store'})

    @router.get('/api/dialogue')
    def dialogue(key: str, start: float = Query(0, ge=0, le=86400)):
        path, playlist = source(key)
        try:
            if playlist is None:
                args = ['-read_intervals', f'{start}%+180', '-i', str(path)]
                offset = 0
            else:
                from .discs import preview_input
                args, _ = preview_input(path, playlist, 1, start)
                offset = start - float(args[-1])
                args = ['-read_intervals', '%+30', *args[:-2]]
            result = json.loads(_run(['ffprobe', '-v', 'error', '-protocol_whitelist', 'file,bluray',
                                      '-select_streams', 's:0', '-show_entries',
                                      'packet=pts_time:format=start_time', '-of', 'json', *args]))
            origin = float(result.get('format', {}).get('start_time', 0))
            times = sorted({round(float(p['pts_time']) - origin + offset, 2)
                            for p in result.get('packets', []) if 'pts_time' in p})
            return {'times': [t for t in times if start <= t <= start+180][:100]}
        except (ValueError, OSError, subprocess.SubprocessError):
            return {'times': []}

    return router
