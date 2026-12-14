"""Compare decoded frames with an isolated Git archive of the HDR implementation."""
from pathlib import Path
import hashlib
import os
import subprocess as sp
import sys
import tempfile
import smoke
from compare_sdr import probe


class Case:
    def __init__(self, transfer, name):
        self.transfer, self.name = transfer, name

    def generate(self, src):
        tr = self.transfer
        src.unlink()  # smoke.py created this disposable file
        sp.run(['ffmpeg','-v','error','-f','lavfi','-i','testsrc2=s=3840x2160:r=24:d=1',
                '-f','lavfi','-i','sine=d=1','-f','lavfi','-i','sine=f=880:d=1',
                '-map','0:v','-map','1:a','-map','2:a','-metadata:s:a:0','language=spa',
                '-metadata:s:a:1','language=cat','-c:a','ac3','-c:v','ffv1','-vf',
                'format=yuv420p10le,setparams=range=tv:color_primaries=bt2020:colorspace=bt2020nc:color_trc='+tr,src],check=True,timeout=90)
        assert probe(src)['streams'][0]['color_transfer']==tr

    def compare(self, src, out, presets):
        from src import hdr
        ref = src.parent/'reference.mp4'
        info=hdr.probe_media_file(src)
        video=hdr.get_preset_video_params(self.name,Path(presets))
        audio=hdr.get_preset_audio_params(self.name,Path(presets))
        cmd=hdr.build_hdr_ffmpeg_cmd(ffmpeg_bin='ffmpeg',input_file=src,output_file=ref,
             probe=info,audio_stream_indices=[2,1],video=video,audio=audio,crop=hdr.detect_crop(src,info),tonemap='hable')
        sp.run(cmd,check=True,stdout=sp.DEVNULL,timeout=120)
        def frames(path):
            v=probe(path)['streams'][0]
            assert (v['width'],v['height'])==(video['max_w'],video['max_h'])
            assert (v['color_space'],v['color_transfer'],v['color_primaries'],v['color_range'])==('bt709','bt709','bt709','tv')
            assert v['avg_frame_rate']=='24/1' and v['pix_fmt']=='yuv420p'
            hashes=sp.check_output(['ffmpeg','-v','error','-xerror','-i',path,'-map','0:v:0','-f','framehash','-'],timeout=60)
            rows=[line for line in hashes.splitlines() if not line.startswith(b'#')]
            assert len(rows)==24
            return rows
        a,b=frames(ref),frames(out)
        print(self.name,self.transfer,'matching frames',sum(x==y for x,y in zip(a,b)),len(a),hashlib.sha256(b''.join(b)).hexdigest())
        assert a==b


if __name__=='__main__':
    with tempfile.TemporaryDirectory() as home:
        os.environ.update(HOME=home,XDG_CONFIG_HOME=home,XDG_STATE_HOME=home,XDG_DATA_HOME=home,TRANSMUTATOR_CONFIG=home+'/config.yaml')
        Path(home,'config.yaml').write_text('{}\n')
        archive=sp.check_output(['git','archive','a8eea32','src'])
        sp.run(['tar','-x','-C',home],input=archive,check=True)
        sys.path.insert(0,home)
        for name in ['4Xmovie','4Xseries']:
            for transfer in ['smpte2084','arib-std-b67']:
                smoke.main(*sys.argv[1:],video_case=Case(transfer,name))
