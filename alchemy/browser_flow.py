"""Exercise the packaged React client with W3C WebDriver, no personal profile."""
import json
import shutil
import socket
import subprocess as sp
import time
from urllib.request import Request, urlopen
from urllib.error import HTTPError, URLError


def exercise(base, root, env, call, mixed=False):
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
        wd('/url', {'url':base})
        wait('document.querySelectorAll("button[role=switch]:enabled").length===9')
        click('PELICULES')
        wait('document.querySelectorAll("[role=switch][aria-checked=true]").length===3')
        if mixed:
            click('SERIES')
            click('MUSICA')
            wait('document.querySelectorAll("[role=switch][aria-checked=true]").length===9')
        click('Next')
        wait('location.pathname==="/plan" && document.body.innerText.toLowerCase().includes("sample.mkv")')
        if mixed:
            wait('document.body.innerText.toLowerCase().includes("s01e01.mkv") && document.body.innerText.toLowerCase().includes("2 pistes (1 lossless)")')
        click(selector='button[title^="Veure i editar"]:has(+ div span[title="sample.mkv"])')
        for n in (2,1):
            click(selector=f'button[aria-label^="Escolta pista {n} "]')
            wait(f'document.querySelectorAll("button[aria-pressed=true]").length===2 && [...document.querySelectorAll("audio")].some(a=>a.src.includes("track={n}") && !a.paused && a.currentTime>0)')
        click('Initialize Operation')
        click('Pause')
        wait('document.body.innerText.toLowerCase().includes("resume")')
        assert call('/api/status')['pipeline']=='paused'
        click('Resume')
        wait('document.body.innerText.toLowerCase().includes("pipeline completed")',60)
        click('Generate Receipt')
        wait('location.pathname==="/report" && document.body.innerText.toLowerCase().includes("sample.mkv")')
        count = 4 if mixed else 1
        click(f'{count} OK / 0 ERR')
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
