"""Compare the actual candidate in smoke.py with HandBrake on the same input."""
import json
from pathlib import Path
import re
import subprocess as sp
import tempfile


def probe(path):
    return json.loads(sp.check_output(['ffprobe','-v','error','-show_streams','-show_format','-of','json',path], timeout=15))


def compare(src, out, presets, name, env):
    with tempfile.TemporaryDirectory() as tmp:
        hb = Path(tmp)/'reference.mp4'
        sp.run(['HandBrakeCLI','--preset-import-file',presets,'-Z',name,'-i',src,'-o',hb,
                '--audio','2,1','--aencoder','av_aac,av_aac','--ab','160,160','--mixdown','stereo,stereo',
                '--drc','1.9,1.9','--gain','3.8,3.8'], check=True, stdout=sp.DEVNULL,stderr=sp.PIPE,timeout=120,env=env)
        for path in (hb,out):
            info = probe(path)
            v,cat,spa = info['streams']
            assert [cat['tags']['language'],spa['tags']['language']] == ['cat','spa']
            assert v['codec_name']=='h264' and v['avg_frame_rate']=='30/1'
            print(name,path.name,info['format']['size'],{k:v.get(k) for k in ('profile','level','width','height','nb_frames','color_space','color_transfer','color_primaries','sample_aspect_ratio')})
        data = sp.run(['ffmpeg','-nostdin','-i',hb,'-i',out,'-filter_complex','[0:v][1:v]ssim=shortest=1','-an','-f','null','-'],capture_output=True,check=True,timeout=60)
        print('SSIM',re.findall(rb'All:([0-9.]+)',data.stderr)[-1].decode())
