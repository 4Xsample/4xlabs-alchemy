"""Isolated libbluray 1.5 ABI reader. Only reads navigation metadata, never BD-J."""
import ctypes as c
import json
import os
import sys

U8, U16, U32, U64 = c.c_uint8, c.c_uint16, c.c_uint32, c.c_uint64
P = c.POINTER


class Stream(c.Structure):
    _fields_ = [('coding', U8), ('format', U8), ('rate', U8), ('char', U8),
                ('lang', c.c_char * 4), ('pid', U16), ('aspect', U8), ('sub', U8),
                ('hdr', U8), ('color', U8), ('cr', U8), ('plus', U8)]


class Clip(c.Structure):
    _fields_ = [('packets', U32), ('still', U8), ('time', U16), ('counts', U8 * 7),
                ('streams', P(Stream) * 7), ('start', U64), ('begin', U64), ('end', U64),
                ('name', c.c_char * 6)]


class Chapter(c.Structure):
    _fields_ = [('index', U32), ('start', U64), ('duration', U64), ('offset', U64),
                ('clip', U32), ('name', c.c_void_p)]


class Info(c.Structure):
    _fields_ = [('idx', U32), ('playlist', U32), ('duration', U64), ('count', U32),
                ('angles', U8), ('chapters', U32), ('marks', U32), ('clips', P(Clip)),
                ('chapter', P(Chapter))]


def bind(lib, name, result, *args):
    func = getattr(lib, 'bd_' + name)
    func.argtypes = args
    func.restype = result
    return func


def audio(clip):
    codecs = {128: 'LPCM', 129: 'AC3', 130: 'DTS', 131: 'TrueHD', 132: 'EAC3',
              133: 'DTS-HD', 134: 'DTS-HD MA'}
    return [dict(index=i+1, language=s.lang.decode('ascii', 'replace') or 'und',
                 pid=s.pid, coding=s.coding, layout=s.format, rate=s.rate, subpath=s.sub,
                 codec=codecs.get(s.coding, ''), channels={1: 1, 3: 2}.get(s.format, 0),
                 title=f'PID {s.pid:#x}') for i, s in enumerate(clip.streams[1][:clip.counts[1]])] if clip.counts[1] else []


def describe(t):
    clips = t.clips[:t.count]
    first = clips[0]
    video = first.streams[0][0]
    tracks = audio(first)
    dims = {1:'720x480', 2:'720x576', 3:'720x480', 4:'1920x1080', 5:'1280x720',
            6:'1920x1080', 7:'720x576', 8:'3840x2160'}
    chapters = [[x.start, x.start+x.duration] for x in t.chapter[:t.chapters]] if t.chapters else []
    # Compare exact playlist times (90 kHz), not rounded runtime or clip count.
    timeline = [(x.name.decode('ascii'), x.start, x.begin, x.end, x.packets,
                 x.still, x.time) for x in clips]
    mergeable = t.angles == 1 and all(
        x.counts[0] == 1 and x.streams[0][0].sub == 255 and x.name and not x.still
        for x in clips)
    return dict(playlist=t.playlist, duration=t.duration/90000, chapters=t.chapters,
                timeline=timeline, mergeable=mergeable,
                chapter_ticks=chapters, clips=t.count, group=f'{t.duration}:{t.chapters}',
                tracks=tracks, resolution=dims.get(video.format, '?'), hdr=bool(video.hdr),
                video_pid=video.pid, size=sum(x.packets*192 for x in clips),
                stable=all(audio(x)==tracks and x.counts[0] and x.streams[0][0].pid==video.pid for x in clips))


def load_bluray():
    """Use the dynamic loader's search path, but never guess a different ABI."""
    try:
        return c.CDLL("libbluray.so.4")
    except OSError as exc:
        raise RuntimeError("Blu-ray support requires libbluray ABI 4") from exc


def main(path, *args):
    lib = load_bluray()
    ptr = c.c_void_p
    bd = bind(lib, 'open', ptr, c.c_char_p, c.c_char_p)(os.fsencode(path), None)
    if not bd:
        raise ValueError('Unreadable Blu-ray')
    try:
        count = bind(lib, 'get_titles', U32, ptr, U8, U32)(bd, 0, 0)
        if not count:
            raise ValueError('No playlists')
        if args:
            if not bind(lib, 'select_playlist', c.c_int, ptr, U32)(bd, int(args[0])):
                raise ValueError('Unknown playlist')
            pos = bind(lib, 'seek_time', c.c_int64, ptr, U64)(bd, int(float(args[1])*90000))
            print(json.dumps([pos, bind(lib, 'tell_time', U64, ptr)(bd)/90000]))
            return
        get = bind(lib, 'get_title_info', P(Info), ptr, U32, U32)
        free = bind(lib, 'free_title_info', None, P(Info))
        rows = []
        for idx in range(count):
            t = get(bd, idx, 0)
            if not t:
                continue
            try:
                if t.contents.count and t.contents.clips[0].counts[0]:
                    rows.append(describe(t.contents))
            finally:
                free(t)
        print(json.dumps(rows))
    finally:
        bind(lib, 'close', None, ptr)(bd)


if __name__ == '__main__':
    main(*sys.argv[1:])
