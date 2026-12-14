"""Author disposable unencrypted Blu-rays. Requires tsMuxer only at test time."""
from pathlib import Path
import subprocess as sp
import sys
import json


def make(folder, mux):
    folder = Path(folder).absolute()
    folder.mkdir(mode=0o700)
    def ff(*args):
        sp.run(['ffmpeg', '-v', 'error', '-nostdin', '-f', 'lavfi', '-i', *args], cwd=folder, check=True, timeout=60)
    ff('color=blue:s=1280x720:r=24:d=181', '-c:v', 'libx264', '-preset', 'ultrafast',
       '-maxrate', '12M', '-bufsize', '12M', '-x264-params', 'bluray-compat=1:aud=1:keyint=24', 'v.h264')
    for lang, freq in [('spa', 440), ('cat', 880)]:
        ff(f'sine=f={freq}:r=48000:d=181', '-ac', '2', '-c:a', 'ac3', lang+'.ac3')
    (folder/'test.meta').write_text('MUXOPT --blu-ray --vbr\nV_MPEG4/ISO/AVC, "v.h264", fps=24\nA_AC3, "spa.ac3", lang=spa\nA_AC3, "cat.ac3", lang=cat\n')
    for target in ['disc', 'disc.iso']:
        sp.run([mux, 'test.meta', target], cwd=folder, stdout=sp.DEVNULL, check=True, timeout=60)
        path = folder / target
        row, = json.loads(sp.check_output([sys.executable, '-I', Path(__file__).resolve().parents[1]/'src/bd_reader.py', path], timeout=15))
        assert row['stable'] and row['mergeable'] and abs(row['duration']-181)<.2, row
        assert [x['language'] for x in row['tracks']] == ['spa','cat'], row
        stream = ['-playlist', str(row['playlist']), '-i', 'bluray:'+str(path)]
        remux = folder/(target+'.mkv')
        maps = [arg for pid in [row['video_pid'], *(x['pid'] for x in row['tracks'])] for arg in ['-map', f'0:i:{pid}']]
        sp.run(['ffmpeg','-v','error',*stream,*maps,'-c','copy',remux],check=True,timeout=30)
        sp.run(['ffmpeg','-v','error','-xerror','-i',remux,'-map','0','-f','null','-'],check=True,timeout=30)
        print(target, row['playlist'],row['duration'],maps)


if __name__ == '__main__':
    make(*sys.argv[1:])
