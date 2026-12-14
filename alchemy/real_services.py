"""Disposable integration fixture, only inside check-services.sh."""
import hashlib
import json
from pathlib import Path
import re
import secrets
import socket
import subprocess as sp
import time
from urllib.parse import urlencode
from urllib.request import build_opener, HTTPCookieProcessor, Request


def wait_for(probe):
    for _ in range(300):
        try:
            if result := probe():
                return result
        except OSError:
            pass
        time.sleep(.1)
    raise TimeoutError('service not ready')


def setup(root, src, stack):
    if Path.cwd() != Path('/lab') or {name for _, name in socket.if_nameindex()} != {'lo'}:
        raise RuntimeError('requires an isolated container')
    config = root / 'config/4xlabs-alchemy'
    credentials = config / 'credentials'
    credentials.mkdir(mode=0o700, parents=True)
    endpoints = {}
    http = build_opener(HTTPCookieProcessor())

    def launch(args, log):
        stream = stack.enter_context(log.open('wb'))
        child = sp.Popen(args, stdin=sp.DEVNULL, stdout=stream, stderr=sp.STDOUT)
        stack.callback(child.wait, timeout=15)
        stack.callback(child.terminate)

    def register(name, port, password):
        endpoints[name] = f'http://127.0.0.1:{port}'
        file = credentials / name
        file.touch(mode=0o600)
        file.write_text(password)

    for app, port in [('Sonarr', 18989), ('Radarr', 17878)]:
        key = secrets.token_hex(16)
        folder = root / app
        folder.mkdir()
        (folder / 'config.xml').write_text(
            f'<Config><BindAddress>127.0.0.1</BindAddress><Port>{port}</Port>'
            f'<ApiKey>{key}</ApiKey><LaunchBrowser>False</LaunchBrowser></Config>')
        register(app.lower(), port, key)
        launch([f'/lab/{app}/{app}', '-nobrowser', f'-data={folder}'], folder / 'run.log')
        req = Request(endpoints[app.lower()] + '/api/v3/system/status', headers={'X-Api-Key': key})
        status = wait_for(lambda: json.load(http.open(req, timeout=2)))
        assert status['appName'] == app
        print(app, status['version'], flush=True)

    # Private single-file v1 torrent, no tracker, no peers, only local synthetic data.
    data = src.read_bytes()
    pieces = b''.join(hashlib.sha1(data[i:i+262144]).digest() for i in range(0, len(data), 262144))
    info = (b'd6:lengthi%de4:name10:sample.mkv12:piece lengthi262144e6:pieces%d:' %
            (len(data), len(pieces)) + pieces + b'7:privatei1ee')
    identity = hashlib.sha1(info).hexdigest()
    torrent = root / 'sample.torrent'
    torrent.write_bytes(b'd4:info' + info + b'e')
    log = root / 'qbt.log'
    launch(['qbittorrent-nox', f'--profile={root}', '--webui-port=18080', '--category=radarr',
            '--skip-dialog=true', f'--save-path={src.parent}', str(torrent)], log)
    password = wait_for(lambda: re.search(r'provided for this session: (\S+)', log.read_text())).group(1)
    register('qbittorrent', 18080, password)
    base = endpoints['qbittorrent']

    def api(path, **form):
        payload = urlencode(form).encode() if form else None
        req = Request(base + '/api/v2/' + path, data=payload, headers={'Referer': base + '/'})
        with http.open(req, timeout=4) as response:
            return response.read()

    response = api('auth/login', username='admin', password=password).strip()
    assert response in (b'', b'Ok.')
    api('torrents/createCategory', category='processat', savePath='')

    def category():
        rows = json.loads(api('torrents/info'))
        if not rows or rows[0]['progress'] != 1:
            return None
        row, = rows
        assert row['hash'] == identity and row['content_path'] == str(src)
        return row['category']

    assert wait_for(category) == 'radarr'
    (config / 'endpoints.json').write_text(json.dumps(endpoints))
    cfg = {key: {'url': url, 'enabled': True} for key, url in endpoints.items()}
    cfg['qbittorrent'].update(username='admin', modify_torrent_category=True)
    return cfg, category
