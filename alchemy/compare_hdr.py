"""Compare decoded frames with an isolated Git archive of the HDR implementation."""
from pathlib import Path
import argparse
import shutil
import hashlib
import os
import subprocess as sp
import sys
import tempfile
import smoke
from compare_sdr import probe


class Case:
    def __init__(self, transfer, name, sample=None):
        self.sample = sample
        self.order = [2, 1]
        self.transfer, self.name = transfer, name

    def generate(self, src):
        if self.sample:
            shutil.copyfile(self.sample, src)
            info = probe(src)
            v, first, second = info['streams']
            assert v['codec_type']=='video' and v['color_transfer'] in ('smpte2084','arib-std-b67')
            assert first['codec_type']==second['codec_type']=='audio'
            self.transfer = v['color_transfer']
            self.order = [2,1] if second['tags']['language']=='cat' else [1,2]
            return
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
             probe=info,audio_stream_indices=self.order,video=video,audio=audio,crop=hdr.detect_crop(src,info),tonemap='hable')
        sp.run(cmd,check=True,stdout=sp.DEVNULL,timeout=120)
        def frames(path):
            v=probe(path)['streams'][0]
            if self.sample:
                print(path.name,v['width'],v['height'],v['avg_frame_rate'],v['nb_frames'])
                assert v['width']<=video['max_w'] and v['height']<=video['max_h']
                assert v['codec_name']=='h264'
                tracks = probe(path)['streams'][1:]
                assert all(t['codec_name']=='aac' and t['channels']==2 for t in tracks)
                assert [t['tags']['language'] for t in tracks]==[probe(src)['streams'][n]['tags']['language'] for n in self.order]
            else:
                assert (v['width'],v['height'])==(video['max_w'],video['max_h'])
            assert (v['color_space'],v['color_transfer'],v['color_primaries'],v['color_range'])==('bt709','bt709','bt709','tv')
            assert v['avg_frame_rate']==probe(src)['streams'][0]['avg_frame_rate'] and v['pix_fmt']=='yuv420p'
            hashes=sp.check_output(['ffmpeg','-v','error','-xerror','-i',path,'-map','0:v:0','-f','framehash','-'],timeout=60)
            rows=[line for line in hashes.splitlines() if not line.startswith(b'#')]
            assert len(rows)>0 and (self.sample or len(rows)==24)
            return rows
        a,b=frames(ref),frames(out)
        print(self.name,self.transfer,'matching frames',sum(x==y for x,y in zip(a,b)),len(a),hashlib.sha256(b''.join(b)).hexdigest())
        assert a==b


if __name__=='__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('paths', nargs=3)
    parser.add_argument('--sample', action='append', type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as home:
        os.environ.update(HOME=home,XDG_CONFIG_HOME=home,XDG_STATE_HOME=home,XDG_DATA_HOME=home,TRANSMUTATOR_CONFIG=home+'/config.yaml')
        Path(home,'config.yaml').write_text('{}\n')
        archive=sp.check_output(['git','archive','a8eea32','src'])
        sp.run(['tar','-x','-C',home],input=archive,check=True)
        sys.path.insert(0,home)
        for sample in args.sample or []:
            smoke.main(*args.paths, video_case=Case(None, '4Xmovie', sample))
        for name in ([] if args.sample else ['4Xmovie','4Xseries']):
            for transfer in ['smpte2084','arib-std-b67']:
                smoke.main(*args.paths,video_case=Case(transfer,name))
