"""Localhost-only simulated provider and torrent service for smoke.py."""
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
from pathlib import Path
import threading
from urllib.parse import urlparse, parse_qs


def start(root, src):
    events = []
    category = ['radarr']
    class Handler(BaseHTTPRequestHandler):
        def log_message(self, format, *args):
            pass

        def reply(self, body, session=False):
            self.send_response(200)
            if session:
                self.send_header('Set-Cookie', 'SID=fixture; HttpOnly')
            self.end_headers()
            self.wfile.write(body if isinstance(body, bytes) else json.dumps(body).encode())

        def do_GET(self):
            url = urlparse(self.path)
            if url.path.startswith('/api/v3/'):
                assert self.headers['X-Api-Key'] == 'fixture'
                if url.path.endswith('/queue'):
                    return self.reply({'records': [], 'totalRecords': 0})
                if url.path.endswith('/parse'):
                    assert parse_qs(url.query)['title'] == [src.name]
                    events.append('parse')
                    return self.reply({'feature': {'originalLanguage': {'name': 'Spanish'}}})
                return self.reply({'appName': 'Fixture', 'version': '3'})
            if self.headers.get('Authorization') == 'Bearer fixture' and url.path.endswith('/categories'):
                return self.reply({'radarr': {}})
            assert self.headers['Cookie'] == 'SID=fixture'
            if url.path.endswith('/categories'):
                return self.reply({'radarr': {}})
            assert url.path.endswith('/torrents/info')
            assert parse_qs(url.query)['category'] == category
            return self.reply([{'hash': 'a' * 40, 'progress': 1.0, 'content_path': str(src), 'category': category[0]}])

        def do_POST(self):
            fields = parse_qs(self.rfile.read(int(self.headers['content-length'])).decode())
            if self.path.endswith('/login'):
                assert fields['password'] == ['fixture']
                return self.reply(b'Ok.', True)
            assert self.path.endswith('/setCategory') and self.headers['Cookie'] == 'SID=fixture'
            assert fields == {'category': ['processat'], 'hashes': ['a' * 40]}
            assert (root / 'plex_destination/radarr/sample.mp4').is_file()
            category[0] = 'processat'
            events.append('confirmed')
            self.reply(b'')

    server = ThreadingHTTPServer(('127.0.0.1', 0), Handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    endpoint = 'http://127.0.0.1:' + str(server.server_port)
    conf = root / 'config/4xlabs-alchemy'
    secret = conf / 'credentials'
    secret.mkdir(parents=True, mode=0o700)
    ids = ['radarr', 'sonarr', 'qbittorrent']
    for key in ids:
        f = secret / key
        f.write_text('fixture')
        f.chmod(0o600)
    (conf / 'endpoints.json').write_text(json.dumps(dict.fromkeys(ids, endpoint)))
    spec = json.loads(Path(__file__).with_name('providers.json').read_text())
    spec['definitions']['second'] = dict(spec['definitions']['movies-v3'], item='feature')
    spec['bindings']['radarr']['provider'] = 'second'
    (conf / 'providers.json').write_text(json.dumps(spec))
    cfg = {key: {'url': endpoint, 'enabled': True} for key in ids}
    cfg['qbittorrent'].update(username='mock', modify_torrent_category=True)
    return server, events, cfg
