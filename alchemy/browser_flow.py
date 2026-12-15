"""Exercise the packaged React client with W3C WebDriver, no personal profile."""
import json
import os
import shutil
import socket
import subprocess as sp
import time
from urllib.request import Request, urlopen
from urllib.error import HTTPError, URLError


def exercise(base, root, env, call, mixed=False, disc=False):
    assert base.startswith('http://127.0.0.1:')
    with socket.socket() as sock:
        sock.bind(('127.0.0.1', 0))
        port = sock.getsockname()[1]
    driver = sp.Popen(['chromedriver', f'--port={port}'], env=env, stdout=sp.DEVNULL)
    host = f'http://127.0.0.1:{port}'
    session = ''

    def wd(path, data=None, method=None):
        req = Request(host+session+path, method=method, headers={'Content-Type':'application/json'},
                      data=json.dumps(data).encode() if data is not None else None)
        try:
            with urlopen(req, timeout=30) as resp:
                return json.load(resp)['value']
        except HTTPError as exc:
            raise RuntimeError(exc.read()[:500]) from exc

    def js(expression):
        return wd('/execute/sync', {'script':'return '+expression, 'args':[]})

    def wait(expression, seconds=12):
        end = time.monotonic()+seconds
        while time.monotonic() < end:
            value = js(expression)
            if value:
                return value
            time.sleep(.08)
        raise AssertionError((expression, js('location.pathname'), js('document.body.innerText.slice(-1200)'), wd('/se/log', {'type':'browser'})[-3:]))

    def click(text=None, selector='button'):
        match = 'true' if text is None else 'el.innerText.toLowerCase().includes('+json.dumps(text.lower())+')'
        ref = wait(f'[...document.querySelectorAll({json.dumps(selector)})].find(el=>!el.disabled && el.offsetWidth && {match}) || null')
        wd('/element/'+next(iter(ref.values()))+'/click', {})

    try:
        for _ in range(80):
            try:
                if wd('/status')['ready']:
                    break
            except URLError:
                time.sleep(.05)
        opts = {'binary':shutil.which('chromium', path=env['PATH']), 'args':[
            '--headless','--disable-gpu','--mute-audio','--window-size=1440,1000','--disable-background-networking',
            '--no-first-run','--disable-sync','--no-proxy-server','--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE 127.0.0.1',
            '--user-data-dir='+str(root/'webdriver')]}
        session = '/session/'+wd('/session',{'capabilities':{'alwaysMatch':{'goog:chromeOptions':opts}}})['sessionId']
        wd('/url', {'url':base+'/settings'})
        wait('document.querySelector("#radarr-key:enabled")')
        if os.environ.get('ALCHEMY_SERIES') == '1':
            wd('/url', {'url':base})
            wait('document.querySelectorAll("button[role=switch]:enabled").length===9')
            click('SERIES')
            wait('document.querySelectorAll("[role=switch][aria-checked=true]").length===3')
            click('Next')
            wait('document.querySelectorAll("[data-episode]").length===8')
            def row(name):
                return f'[data-episode="Prova.{name}.mkv"] '
            first, second, omitted = map(row, ('S01E01','S01E02','S01E04'))
            def saved():
                return js("""Object.fromEntries(Object.keys(localStorage).filter(k=>k.startsWith('tm:plan:'))
                    .map(k=>[k.split('/').pop(),JSON.parse(localStorage[k]).tracks]))""")
            def colour(selector):
                return js(f'getComputedStyle(document.querySelector({json.dumps(selector)})).color')
            amber, red, green = 'rgb(255, 191, 54)', 'rgb(255, 98, 98)', 'rgb(0, 255, 0)'
            assert colour(first) == amber and colour(first+'button[title]') == amber
            assert colour(first+'.review-action') == red
            click('Revisar', first+'button')
            assert colour(first) == amber
            click('Mantenir la selecció actual',first+'button')
            wait('document.querySelectorAll("[data-review=pending]").length===7')
            assert colour(first)==green
            wd('/refresh',{})
            wait('document.querySelectorAll("[data-episode]").length===8')
            assert colour(first)==green
            click(selector='[data-testid=review-filter]')
            wait('document.querySelectorAll("[data-episode]").length===7')
            click(selector='[data-testid=review-filter]')
            print('OK Chromium: amber row and controls, red decision, acknowledgement, persistence and filter')
            for r in (omitted, second, first):
                click(selector=r+'button[title^="Veure i editar"]')
            click('Ometre', omitted+'button')
            click(selector=second+'[aria-label="Afegir pista 3"]')
            click(selector=first+'[aria-label="Afegir pista 2"]')
            assert colour(first)==amber
            click('Afegir pista 2 · 2',first+'button')
            wait('document.body.innerText.toLowerCase().includes("per revisar: 2")')
            expected={'Prova.S01E01.mkv':[1,2], 'Prova.S01E02.mkv':[1,3,2],
                      'Prova.1x03.mkv':[1,2], 'Prova.S01E04.mkv':[1]}
            assert saved()==expected,saved()
            for n in ('S01E05','S01E06'):
                assert 'Revisar' in js(f'document.querySelector({json.dumps(row(n))}).textContent')
            click('Desfer', first+'button')
            wait('!document.body.innerText.includes("Desfer")')
            assert saved()=={k:v for k,v in dict(expected, **{'Prova.S01E02.mkv':[1,3]}).items() if '1x03' not in k},saved()
            click(selector=first+'button[title="Baixar"]:enabled')
            click('Replicar selecció',first+'button')
            wait('document.body.innerText.toLowerCase().includes("aplicat: 2")')
            assert saved()=={k:([2,1] if 'E04' not in k else [1]) for k in expected},saved()
            click(selector=second+'[aria-label="Treure pista 1"]')
            click(selector=first+'[aria-label="Treure pista 2"]')
            click('Treure pista 2 · 1', first+'button')
            wait('document.body.innerText.toLowerCase().includes("per revisar: 3")')
            assert saved()=={'Prova.S01E02.mkv':[2], 'Prova.S01E04.mkv':[1]},saved()
            click('Desfer', first+'button')
            click('Replicar selecció',first+'button')
            wait('Object.keys(localStorage).filter(k=>k.startsWith("tm:plan:")).length===1')
            click(selector=first+'[aria-label="Afegir pista 2"]')
            click('Afegir pista 2 · 2', first+'button')
            click(selector=first+'[aria-label="Treure pista 2"]')
            click('Treure pista 2 · 2', first+'button')
            wait('Object.keys(localStorage).filter(k=>k.startsWith("tm:plan:")).length===1')
            assert saved()=={'Prova.S01E04.mkv':[1]},saved()
            print('OK Chromium: 8 episodes, add/remove, undo, replicate order, excluded, comments, description, other season/show')
            return
        if os.environ.get('ALCHEMY_PACK') == '1':
            wait('document.querySelector("select#processed-category:enabled")')
            assert js('document.querySelectorAll("select[id^=source-category-]:enabled").length') == 3
            for key, value in [('source-category-lidarr','radarr'), ('processed-category','processat')]:
                js(f"""(() => {{const el=document.getElementById('{key}'); el.value='{value}'; el.dispatchEvent(new Event('change',{{bubbles:true}}));}})()""")
            click('Save Configuration')
            wait('document.body.innerText.toLowerCase().includes("configuració desada")')
            wd('/refresh',{})
            wait('document.querySelector("select#processed-category:enabled")?.value === "processat"')
            assert js('document.getElementById("source-category-lidarr").value') == 'radarr'
            print('OK Chromium: four qBittorrent selectors, live discovery, save and reload')
            return
        if 'ALCHEMY_BOOT_SOCKET' in env:
            wait('document.querySelector("#autostart:enabled")')
            assert not js('document.querySelector("#autostart").checked')
            for expected in [True,False,True]:
                click(selector='#autostart')
                wait('document.querySelector("#autostart:enabled")')
                assert call('/api/autostart')==dict(available=True,enabled=expected,linger=True)
                assert (root/'enabled').exists()==expected
            wd('/refresh',{})
            wait('document.querySelector("#autostart:enabled:checked")')
            print('OK Chromium: autostart on/off/on, persisted, independent of queue')
        assert js('document.querySelector("header h1").textContent') == '4Xlabs'
        assert js('document.querySelector("header").textContent.includes("Media Processing Suite")')
        assert js('document.querySelector("footer").textContent.includes("Powered by Transmutator")')
        assert js('document.querySelectorAll("input[type=password]").length') == 4
        for index, name in enumerate(('Radarr','Sonarr','qBittorrent'),1):
            click('Test '+name)
            wait(f'document.body.innerText.match(/ERROR:/g)?.length === {index}')
        print('OK Chromium: integration fields and three visible failures')
        if mixed:
            wait('document.querySelector("#log-level").value==="DEBUG"')
            js("""(() => {const e=document.querySelector('#log-level'); e.value='TRACE'; e.dispatchEvent(new Event('change',{bubbles:true}));})()""")
            click(selector='#serial')
            for key, n in [('video',2),('audio',3)]:
                js(f"""(() => {{const el=document.querySelector('#limit-{key}'); el.value='{n}'; el.dispatchEvent(new Event('change',{{bubbles:true}}));}})()""")
            click('Save Configuration')
            wait('document.body.innerText.toLowerCase().includes("configuració desada")')
            assert call('/api/config')['concurrency']=={'video':2,'audio':3,'serial':False}
            assert call('/api/config')['diagnostics']['level']=='TRACE'
            print('OK Chromium: persisted independent limits and TRACE')
        direct = os.environ.get('ALCHEMY_DIRECT') == '1'
        if direct:
            wait('document.querySelector("#local-staging:checked") && document.querySelector("#temp")')
            click(selector='#local-staging')
            wait('!document.querySelector("#temp")')
            click('Save Configuration')
            wait('document.body.innerText.toLowerCase().includes("configuració desada")')
            assert call('/api/config')['local_staging'] is False
            wd('/refresh', {})
            wait('document.querySelector("#local-staging:enabled:not(:checked)") && !document.querySelector("#temp")')
        # Browser-only fixture; the real queue stays idle until Initialize.
        wd('/url', {'url':base+'/process/movies/convert'})
        js("""(() => {
          const original = window.fetch;
          window.fetch = async (...args) => {
            const response = await original(...args);
            if (args[0] !== '/api/status') return response;
            const status = await response.json();
            status.pipeline = 'running';
            status.files = [{id:'test',name:'ABCDEFGHIJKLMNOPQRSTUVWXYZ1',category:'radarr',status:'running',progress:50}];
            return Response.json(status);
          };
        })()""")
        wait('document.querySelectorAll("[data-part=done]").length===2')
        for count in (10, 6, 27):
            js(f"""Array.from(document.querySelectorAll('[data-part=done]'), node => {{
                const box=node.parentElement, ruler=box.firstElementChild;
                ruler.textContent=box.title.slice(0,{count})+({count}<27?'…':'');
                box.style.width=(ruler.getBoundingClientRect().width+0.25)+'px';
            }})""")
            wait(f"[...document.querySelectorAll('[data-part=done]')].every(el=>el.textContent.length==={count//2} && el.nextElementSibling.textContent.length==={count-count//2})")
        print('OK Chromium: 50% on both columns at 10, 6 and 27 visible characters')
        wd('/url', {'url':base})
        wait('document.querySelectorAll("button[role=switch]:enabled").length===' + ('3' if direct else '9'))
        click('PELICULES')
        wait('document.querySelectorAll("[role=switch][aria-checked=true]").length===' + ('1' if direct else '3'))
        if mixed:
            click('SERIES')
            click('MUSICA')
            wait('document.querySelectorAll("[role=switch][aria-checked=true]").length===' + ('3' if direct else '9'))
        click('Next')
        source = 'sample.iso' if disc else 'sample.mkv'
        wait(f'location.pathname==="/plan" && document.body.innerText.toLowerCase().includes("{source}")')
        if disc:
            checkbox = 'section label input[type=checkbox]'
            label = 'input[aria-label="Edició 0"]'
            wait('document.body.innerText.toLowerCase().includes("sense selecció")')
            no_work = '[...document.querySelectorAll("button")].some(b=>b.disabled && b.innerText.toLowerCase().includes("initialize operation"))'
            wait(no_work)
            click('BLU-RAY')
            click('Mostra títols')
            wait('document.body.innerText.includes("00000")')
            assert not js(f'document.querySelector({json.dumps(checkbox)}).checked')
            click(selector=checkbox)
            click('Omet disc')
            wait(no_work)
            wait(f'!document.querySelector({json.dumps(label)})')
            click(selector=checkbox)
            ref = wait(f'document.querySelector({json.dumps(label)})')
            wd('/element/'+next(iter(ref.values()))+'/value', {'text':'Prova'})
            wait('Object.keys(localStorage).some(k=>k.startsWith("tm:plan:") && JSON.parse(localStorage[k]).label==="Prova")')
            wd('/refresh', {})
            wait('document.body.innerText.toLowerCase().includes("1 en cua")')
            click('BLU-RAY')
            wait(f'document.querySelector({json.dumps(label)})?.value==="Prova"')
            assert call('/api/status')['pipeline']=='idle'
            # Same path, different inode: no old choice may survive this refresh.
            iso = root / 'torrent_base/radarr/sample.iso'
            copy = iso.with_suffix('.copy')
            shutil.copyfile(iso, copy)
            copy.replace(iso)
            wd('/refresh', {})
            wait('document.body.innerText.toLowerCase().includes("sense selecció")')
            wait(no_work)
            click('BLU-RAY')
            click('Mostra títols')
            click(selector=checkbox)
            ref = wait(f'document.querySelector({json.dumps(label)})')
            assert js(f'document.querySelector({json.dumps(label)}).value') == ''
            wd('/element/'+next(iter(ref.values()))+'/value', {'text':'Prova'})
        if mixed:
            wait('document.body.innerText.toLowerCase().includes("s01e01.mkv") && document.body.innerText.toLowerCase().includes("2 pistes (1 lossless)")')
        click(selector=f'button[title^="Veure i editar"]:has(+ div span[title="{source}"])')
        for n in (2,1):
            click(selector=f'button[aria-label^="Escolta pista {n} "]')
            wait(f'document.querySelectorAll("button[aria-pressed=true]").length===2 && [...document.querySelectorAll("audio")].some(a=>a.src.includes("track={n}") && !a.paused && a.currentTime>0)')
        if not disc:
            ref = wait('document.querySelectorAll("input[aria-label^=\\"Nom MP4 pista\\"]")[1]')
            wd('/element/'+next(iter(ref.values()))+'/value', {'text':'VO + comentaris'})
        click('Initialize Operation')
        click('Pause')
        wait('document.body.innerText.toLowerCase().includes("resume")')
        assert call('/api/status')['pipeline']=='paused'
        click('Resume')
        wait('document.body.innerText.toLowerCase().includes("pipeline completed")',240 if disc else 60)
        bars = 'document.querySelectorAll("[data-testid=phase-counts] [role=progressbar]")'
        wait(f'{bars}.length===' + ('1' if direct else '3'))
        rows = js(f"""Array.from({bars}, bar => [bar.ariaLabel, bar.ariaValueNow,
            bar.getBoundingClientRect().top, getComputedStyle(bar).backgroundColor,
            getComputedStyle(bar.firstElementChild).backgroundColor === getComputedStyle(bar).borderTopColor])""")
        assert [r[0] for r in rows] == (['Convertir'] if direct else ['Importar','Convertir','Enviar']), rows
        assert all(r[1]=='100' and r[3]=='rgb(0, 0, 0)' and r[4] for r in rows), rows
        assert all(a[2]<b[2] for a,b in zip(rows,rows[1:])), rows
        print('OK Chromium: vertical phase bars, theme colours, counters', rows)
        if direct:
            status=call('/api/status')
            assert status['extract_total']==status['load_total']==0
            assert not any((root/'tmp_staging').iterdir())
            print('OK direct: persisted toggle, conversion only, no staging writes')
        click('Generate Receipt')
        reported = 'sample - pl00000 - prova.mp4' if disc else source
        wait(f'location.pathname==="/report" && document.body.innerText.toLowerCase().includes("{reported}")')
        count = 4 if mixed else 1
        click(f'{count} OK / 0 ERR')
        wait('document.querySelector("a[download][href^=\\"/api/diagnostics/\\"]")')
        assert call('/api/report/latest')['summary']['successes']==count
        assert len(call('/api/report/history')['reports'])==1
        print('OK Chromium: selection, plan, two audio tracks, pause, resume, delivery, report, history')
    finally:
        try:
            if session:
                wd('',method='DELETE')
        finally:
            driver.terminate()
            driver.wait(timeout=10)
