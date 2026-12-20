"""Exercise the metadata CLI and the served review API with synthetic media."""
import hashlib
import json
from pathlib import Path
import os
import subprocess as sp
import sys
import tempfile
from urllib.parse import urlencode
from urllib.request import Request, urlopen
from urllib.error import HTTPError, URLError
import socket
import time


def run(*args, **kw):
    return sp.run(args, check=True, capture_output=True, **kw).stdout


def browser(base, root, env):
    with socket.socket() as sock:
        sock.bind(('127.0.0.1',0))
        port=sock.getsockname()[1]
    path=''
    with sp.Popen(['chromedriver',f'--port={port}'],env=env,stdout=sp.DEVNULL) as driver:
        def wd(route, data=None):
            body=json.dumps(data).encode() if data is not None else None
            req=Request(f'http://127.0.0.1:{port}'+path+route,data=body,headers={'Content-Type':'application/json'})
            with urlopen(req,timeout=15) as result:
                return json.load(result)['value']
        def inspect(code):
            return wd('/execute/sync',{'script':code,'args':[str(root)]})
        def until(js):
            for _ in range(90):
                if inspect('return '+js): return
                time.sleep(.1)
            raise AssertionError(inspect('return document.body.innerText'))
        try:
            for _ in range(40):
                try:
                    if wd('/status')['ready']: break
                except URLError: time.sleep(.1)
            options={'browserName':'chrome','goog:chromeOptions':{'binary':'/usr/bin/chromium','args':['--headless','--disable-background-networking','--no-proxy-server','--autoplay-policy=no-user-gesture-required']}}
            session=wd('/session',{'capabilities':{'alwaysMatch':options}})
            path='/session/'+session['sessionId']
            wd('/url',{'url':base+'/metadata'})
            until("document.querySelector('#metadata-root')")
            inspect("const el=document.querySelector('#metadata-root'); Object.getOwnPropertyDescriptor(HTMLInputElement.prototype,'value').set.call(el,arguments[0]); el.dispatchEvent(new Event('input',{bubbles:true}));")
            until("[...document.querySelectorAll('button')].some(b=>b.textContent==='Audita'&&!b.disabled)")
            inspect("[...document.querySelectorAll('button')].find(b=>b.textContent==='Audita').click()")
            until("document.body.innerText.includes('El codi i l’etiqueta discrepen')")
            inspect("const el=[...document.querySelectorAll('article select')][0];el.value='castellano';el.dispatchEvent(new Event('change',{bubbles:true}));")
            inspect("[...document.querySelectorAll('button')].find(b=>b.textContent==='Exporta decisions').click()")
            until("JSON.parse(document.querySelector('textarea').value).decisions[0].decision==='castellano'")
            inspect("[...document.querySelectorAll('button')].find(b=>b.textContent==='+30 s').click()")
            inspect("[...document.querySelectorAll('button')].find(b=>b.textContent==='−30 s').click()")
            inspect("[...document.querySelectorAll('button')].find(b=>b.textContent==='Següent subtítol').click()")
            until("document.querySelector('input[aria-label=\"Inici en segons\"]').value==='3'")
            inspect("document.querySelector('button[aria-label^=\"Escolta pista 1\"]').click()")
            until("document.querySelector('audio')?.readyState>=2")
            inspect("[...document.querySelectorAll('button')].find(b=>b.textContent==='Accepta el títol').click()")
            inspect("window.confirm=()=>true; [...document.querySelectorAll('button')].find(b=>b.textContent.startsWith('Aplica aprovats')).click()")
            until("document.body.innerText.includes('Verificat · Temporal netejat')")
            print('Chromium: auditoria, conflicte, decisió, exportació, reproducció i aplicació OK')
        finally:
            if path:
                with urlopen(Request(f'http://127.0.0.1:{port}'+path,method='DELETE'),timeout=5): pass
            driver.terminate()


def main():
    binary, client = [Path(p).resolve() for p in sys.argv[1:]]
    with tempfile.TemporaryDirectory() as work:
        w=Path(work)
        lan=os.environ.get('ALCHEMY_TEST_METADATA_LAN')=='1'
        library=w/('Lliurament' if lan else 'Library'); library.mkdir(); (w/'.alchemy-test').touch()
        original=library/'Mostra.mkv'
        run('ffmpeg','-v','error','-f','lavfi','-i','color=s=128x72:r=10','-f','lavfi','-i','sine=f=430','-t','6','-c:v','libx264','-c:a','aac','-metadata:s:a:0','language=eng','-metadata:s:a:0','title=Castellano DD+',str(original))
        (library/"movie.nfo").write_text("<movie><title>Mostra local</title><year>2025</year></movie>\nhttps://www.themoviedb.org/movie/123")
        original.with_suffix(".ca.srt").write_text("1\n00:00:03,000 --> 00:00:05,000\nProva\n")
        previous=hashlib.sha256(original.read_bytes()).digest()
        row=json.loads(run(binary,'metadata','audit',library,'--assume-castellano'))
        assert row['audio'][0]['status']=='language_conflict' and row['video'][0]['height']==72
        for suffix in ('mkv','mp4','m4v'):
            if suffix=='mkv': source=original
            else:
                source=w/f'Original.{suffix}'
                run('ffmpeg','-v','error','-i',str(original),'-c','copy','-f','mp4',str(source))
            target=w/f'Revisada.{suffix}'
            assert json.loads(run(binary,'metadata','prepare',source,target,'1','spa','Castellano'))['verified']
            track=json.loads(run(binary,'metadata','audit',target))['audio'][0]
            assert (track['code'],track['label'])==('spa','Castellano')
            assert sp.run([binary,'metadata','prepare',source,target,'1','spa','Castellano'],capture_output=True).returncode!=0
        chapters=w/'chapters.txt'
        chapters.write_text(';FFMETADATA1\n[CHAPTER]\nTIMEBASE=1/1000\nSTART=0\nEND=2000\ntitle=Capítol de prova\n')
        chapter_input=w/'Capitols.mp4'
        run('ffmpeg','-v','error','-i',str(original),'-i',str(chapters),'-c','copy','-map','0','-map_chapters','1',str(chapter_input))
        chapter_output=w/'Capitols-revisat.mp4'
        assert json.loads(run(binary,'metadata','prepare',chapter_input,chapter_output,'1','spa','Castellano'))['verified']
        for path in (chapter_input,chapter_output):
            info=json.loads(run('ffprobe','-v','error','-show_streams','-show_chapters','-of','json',path))
            assert len(info['streams'])==3 and info['streams'][2]['codec_type']=='data' and len(info['chapters'])==1
        assert hashlib.sha256(original.read_bytes()).digest()==previous
        (library/'Alias.mkv').symlink_to(original)
        env={'PATH':'/usr/bin:/bin','HOME':str(w/'home'),'XDG_STATE_HOME':str(w/'state')}
        if lan: env.update(ALCHEMY_SUPERVISED_LAN='1')
        with sp.Popen([binary,'web',w,client,'0'],env=env,stdout=sp.PIPE,stderr=sp.STDOUT,text=True) as server:
            try:
                assert server.stdout is not None
                line=server.stdout.readline().strip()
                import re
                match=re.search(r'http://(?:127\.0\.0\.1|0\.0\.0\.0):\d+',line)
                assert match, line
                host=match[0].replace('0.0.0.0','localhost') if lan else match[0]
                def get(route, **kw):
                    with urlopen(host+route+'?'+urlencode(kw),timeout=10) as response:
                        return response.read()
                assert json.loads(get('/api/metadata/capabilities'))=={'apply':True}
                if lan:
                    authority=host.split('://')[1]
                    port=authority.rsplit(':',1)[1]
                    req=Request(host+'/api/metadata/capabilities',headers={'Host':f'device.example:{port}'})
                    with urlopen(req, timeout=5) as response:
                        assert json.load(response)=={'apply':True}
                assert b'<html' in get('/metadata').lower()
                assert json.loads(get('/api/metadata/files',root=library))['files']==['Mostra.mkv']
                assert json.loads(get('/api/metadata/inspect',root=library,file=original.name))['audio']==row['audio']
                assert get('/api/metadata/audition',root=library,file=original.name,track=1,start=0).startswith(b'RIFF')
                for invalid in ('Alias.mkv','../Original.mp4','/etc/passwd'):
                    try: get('/api/metadata/inspect',root=library,file=invalid)
                    except HTTPError as e: assert e.code==409
                    else: raise AssertionError(f'Accepted invalid path: {invalid}')
                payload={'confirm':True,'root':str(library),'file':original.name,'stamp':row['stamp'],
                         'decisions':[{'stream_index':1,'observed_code':'eng','decision':'castellano'}]}
                def apply(body):
                    headers={'Content-Type':'application/json','Origin':host}
                    with urlopen(Request(host+'/api/metadata/apply',json.dumps(body).encode(),headers),timeout=10) as response:
                        return json.load(response)
                if lan:
                    authority=f'device.example:{port}'
                    headers={'Content-Type':'application/json','Host':authority,'Origin':f'http://{authority}'}
                    try:
                        with urlopen(Request(host+'/api/metadata/apply',json.dumps({**payload,'confirm':False}).encode(),headers),timeout=10): pass
                    except HTTPError as e:
                        assert e.code==409 and 'confirmació' in json.load(e)['detail']
                    else: raise AssertionError('Expected explicit confirmation')
                for invalid in ({**payload,'confirm':False},{**payload,'stamp':'stale'}):
                    try: apply(invalid)
                    except HTTPError as e: assert e.code==409
                    else: raise AssertionError('Apply accepted an unconfirmed or stale plan')
                for headers in ({'Content-Type':'application/json'}, {'Content-Type':'application/json','Origin':'https://example.invalid'}):
                    try:
                        with urlopen(Request(host+'/api/metadata/apply',json.dumps(payload).encode(),headers),timeout=10): pass
                    except HTTPError as e: assert e.code==403
                    else: raise AssertionError('Apply accepted a request without the proper origin')
                assert hashlib.sha256(original.read_bytes()).digest()==previous
                browser(host,library,env)
                backups=list(library.glob('.alchemy-metadata-*/Mostra.mkv'))
                assert not backups
                after=json.loads(get('/api/metadata/inspect',root=library,file=original.name))
                assert (after['audio'][0]['code'],after['audio'][0]['label'],after['title'])==('spa','Castellano','Mostra local (2025)')
                assert apply({**payload,'stamp':after['stamp'],'decisions':[{**payload['decisions'][0],'observed_code':'spa'}]})['status']=='unchanged'
                assert not list(library.glob('.alchemy-metadata-*'))
                plan=w/'plan.json'
                plan.write_text(json.dumps({'schema':1,'root':str(library),'decisions':[{'file':original.name,'stamp':after['stamp'],'stream_index':1,'observed_code':'spa','decision':'latino'}]}))
                assert sp.run([binary,'metadata','apply',plan],env=env,capture_output=True).returncode!=0
                assert json.loads(run(binary,'metadata','apply',plan,'--confirm',env=env))['status']=='verified'
                assert json.loads(get('/api/metadata/inspect',root=library,file=original.name))['audio'][0]['label']=='Latino'
                print('Confirmed/stale write guards, scratch cleanup, no-op second pass and CLI plan: OK')
                print('CLI audit, MKV/MP4/M4V candidates, no-overwrite, original unchanged, web route, inventory, inspection, WAV and path guards: OK')
            finally:
                server.terminate()


if __name__=='__main__':
    main()
