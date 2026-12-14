"""Compare untagged SDR defaults using isolated, synthetic video only."""
from pathlib import Path
import subprocess as sp
import sys
import tempfile
from compare_sdr import probe
import smoke

KEYS = ('color_primaries', 'color_transfer', 'color_space', 'color_range')


def tags(path):
    video = probe(path)['streams'][0]
    return tuple(video.get(k) for k in KEYS)


class Case:
    name = '4Xmovie'

    def __init__(self, size, rate):
        self.size, self.rate = size, rate

    def generate(self, src):
        sp.run(['ffmpeg','-y','-v','error','-f','lavfi','-i',
                f'smptebars=size={self.size}:rate={self.rate}:duration=1,setparams=colorspace=unknown',
                '-f','lavfi','-i','sine=d=1','-f','lavfi','-i','sine=f=880:d=1',
                '-map','0:v','-map','1:a','-map','2:a','-metadata:s:a:0','language=spa',
                '-metadata:s:a:1','language=cat','-c:a','ac3','-c:v','ffv1',src],check=True,timeout=60)
        assert tags(src)[:3] == (None,None,None), tags(src)

    def compare(self, src, out, presets):
        with tempfile.TemporaryDirectory() as home:
            env = dict(PATH='/usr/bin:/bin', HOME=home, XDG_CONFIG_HOME=home, XDG_DATA_HOME=home, XDG_STATE_HOME=home)
            ref = Path(home)/'ref.mp4'
            sp.run(['HandBrakeCLI','--preset-import-file',presets,'-Z',self.name,'-i',src,'-o',ref,'-a','none'],env=env,check=True,capture_output=True,timeout=60)
            a,b=tags(ref),tags(out)
            assert a==b and all(a), (self.size,self.rate,a,b)
            print('SDR OK',self.size,self.rate,*a,flush=True)


if __name__=='__main__':
    for size in ('640x360','720x480','720x576','960x540','1024x576','1280x720','1920x1080','3840x2160'):
        for rate in ('25','30000/1001','24000/1001'):
            smoke.main(*sys.argv[1:],video_case=Case(size,rate))
