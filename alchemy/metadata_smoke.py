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
            inspect("document.querySelector('input[type=number]').value=0; [...document.querySelectorAll('button')].find(b=>b.textContent==='Escolta 10 s').click()")
            until("document.querySelector('audio')?.readyState>=2")
            print('Chromium: auditoria, conflicte, decisió, exportació i reproducció OK')
        finally:
            if path:
                with urlopen(Request(f'http://127.0.0.1:{port}'+path,method='DELETE'),timeout=5): pass
            driver.terminate()


def main():
    binary, client = [Path(p).resolve() for p in sys.argv[1:]]
    with tempfile.TemporaryDirectory() as work:
        w=Path(work)
        library=w/'Library'; library.mkdir(); (w/'.alchemy-test').touch()
        original=library/'Mostra.mkv'
        run('ffmpeg','-v','error','-f','lavfi','-i','color=s=128x72:r=10','-f','lavfi','-i','sine=f=430','-t','2','-c:v','libx264','-c:a','aac','-metadata:s:a:0','language=eng','-metadata:s:a:0','title=Castellano DD+',str(original))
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
        assert hashlib.sha256(original.read_bytes()).digest()==previous
        (library/'Alias.mkv').symlink_to(original)
        env={'PATH':'/usr/bin:/bin','HOME':str(w/'home'),'XDG_STATE_HOME':str(w/'state')}
        with sp.Popen([binary,'web',w,client,'0'],env=env,stdout=sp.PIPE,stderr=sp.STDOUT,text=True) as server:
            try:
                assert server.stdout is not None
                line=server.stdout.readline().strip()
                import re
                match=re.search(r'http://127\.0\.0\.1:\d+',line)
                assert match, line
                host=match[0]
                def get(route, **kw):
                    with urlopen(host+route+'?'+urlencode(kw),timeout=10) as response:
                        return response.read()
                assert b'<html' in get('/metadata').lower()
                assert json.loads(get('/api/metadata/files',root=library))['files']==['Mostra.mkv']
                assert json.loads(get('/api/metadata/inspect',root=library,file=original.name))['audio']==row['audio']
                assert get('/api/metadata/audition',root=library,file=original.name,track=1,start=0).startswith(b'RIFF')
                for invalid in ('Alias.mkv','../Original.mp4','/etc/passwd'):
                    try: get('/api/metadata/inspect',root=library,file=invalid)
                    except HTTPError as e: assert e.code==409
                    else: raise AssertionError(f'Accepted invalid path: {invalid}')
                browser(host,library,env)
                print('CLI audit, MKV/MP4/M4V candidates, no-overwrite, original unchanged, web route, inventory, inspection, WAV and path guards: OK')
            finally:
                server.terminate()


if __name__=='__main__':
    main()
