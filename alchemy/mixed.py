"""Synthetic mixed batch and decoded A/V markers for the local web test."""
from pathlib import Path
import hashlib
import subprocess as sp
from compare_sdr import probe


def digest(p):
    return hashlib.sha256(p.read_bytes()).digest()


def generate(root):
    src = root/'torrent_base'
    album = src/'lidarr/Àlbum'
    series = src/'tv-sonarr/Prova/Temporada 1'
    for folder in (album, series):
        folder.mkdir(parents=True)
    for name in ('Pista 1.flac','Pista 2.mp3'):
        sp.run(['ffmpeg','-v','error','-f','lavfi','-i','sine=r=48000:d=3',album/name],check=True,timeout=30)
    # Full-frame flashes and pulses in the centre channel at the same timestamps.
    sp.run(['ffmpeg','-v','error','-f','lavfi','-i',
            "color=gray:s=640x360:r=30:d=6,drawbox=color=white:t=fill:enable='between(t,1,1.1)+between(t,5,5.1)'",
            '-f','lavfi','-i',"aevalsrc=0|0|0.25*sin(2*PI*880*t)*(between(t\\,1\\,1.1)+between(t\\,5\\,5.1))|0|0|0:c=5.1:s=48000:d=6",
            '-metadata:s:a:0','language=cat','-c:a','ac3','-c:v','ffv1',series/'S01E01.mkv'],check=True,timeout=30)
    assert probe(series/'S01E01.mkv')['streams'][1]['channels']==6
    return {p:digest(p) for p in src.rglob('*') if p.is_file()}


def check(root, originals, report, direct=False):
    assert all(digest(p)==sha for p,sha in originals.items())
    dest=root/'plex_destination'
    assert report['media_types']=={'video':2,'audio':2}
    assert report['extract_done']==report['load_done']==(0 if direct else 4)
    assert report['transform_done']==report['transform_total']==report['summary']['total_results']==4
    assert {k:v['successes'] for k,v in report['by_category'].items()}=={'radarr':1,'tv-sonarr':1,'lidarr':2}
    assert len([p for p in dest.rglob('*') if p.is_file()])==4
    for p in originals:
        out=dest/p.relative_to(root/'torrent_base')
        if p.suffix=='.mp3':
            assert digest(out)==originals[p]
        if p.suffix=='.flac':
            audio=probe(out.with_suffix('.mp3'))['streams'][0]
            assert audio['codec_name']=='mp3' and int(audio['bit_rate'])==320000
    movie=probe(dest/'radarr/sample.mp4')['streams'][0]
    assert movie['profile']=='High' and movie['level']==41
    episode=dest/'tv-sonarr/Prova/Temporada 1/S01E01.mp4'
    v,a=probe(episode)['streams']
    assert v['profile']=='Main' and v['level']==31
    assert a['channels']==2 and a['codec_name']=='aac' and a['tags']['language']=='cat'
    def decode(*args):
        return sp.check_output(['ffmpeg','-v','error','-xerror','-i',episode,*args,'pipe:1'],timeout=30)
    y=decode('-an','-vf','scale=1:1,format=gray','-f','rawvideo')
    pcm=decode('-vn','-ar','48000','-ac','1','-f','u8')
    def edges(values, threshold):
        return [i for i in range(1,len(values)) if values[i-1]<=threshold<values[i]]
    flashes=edges(y,200)
    peaks=edges([max(abs(x-128) for x in pcm[i:i+480]) for i in range(0,len(pcm),480)],4)
    assert len(flashes)==len(peaks)==2,(flashes,peaks)
    delta=[round(1000*(audio/100-frame/30),2) for frame,audio in zip(flashes,peaks)]
    assert all(abs(offset)<=1000/30 for offset in delta),delta
    print('OK mixed batch: files, profiles, FLAC, MP3, AC3 5.1 → AAC stereo; A/V offsets ms',delta)
