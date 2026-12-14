"""Disposable integration fixture, only inside check-services.sh."""
import hashlib
import json
from pathlib import Path
import re
import secrets
import socket
import sqlite3
from contextlib import closing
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


def seed_catalog(app, folder):
    # Only the just-created, stopped, disposable DB. No remote metadata services.
    db = folder / (app.lower() + '.db')
    with closing(sqlite3.connect(db.as_uri() + '?mode=rw', uri=True)) as conn, conn:
        table = 'Movies' if app == 'Radarr' else 'Series'
        if conn.execute(f'SELECT COUNT(*) FROM {table}').fetchone() != (0,):
            raise RuntimeError('catalog not empty')
        if app == 'Radarr':
            conn.execute("""INSERT INTO MovieMetadata
                (TmdbId,Images,Genres,Title,SortTitle,CleanTitle,OriginalTitle,CleanOriginalTitle,
                 OriginalLanguage,Status,Runtime,Year,Ratings,Recommendations,Keywords)
                VALUES (900001,'[]','[]','Alchemyfilm','alchemyfilm','alchemyfilm','Alchemyfilm',
                        'alchemyfilm',3,0,90,2020,'{}','[]','[]')""")
            conn.execute("""INSERT INTO Movies
                (Path,Monitored,QualityProfileId,Tags,MovieFileId,MinimumAvailability,MovieMetadataId)
                VALUES (?,0,1,'[]',0,0,last_insert_rowid())""", (str(folder / 'film'),))
        else:
            conn.execute("""INSERT INTO Series
                (TvdbId,TvRageId,Title,TitleSlug,CleanTitle,Status,Images,Path,Monitored,SeasonFolder,
                 Runtime,SeriesType,UseSceneNumbering,Year,Seasons,Actors,Ratings,Genres,SortTitle,
                 QualityProfileId,Tags,TvMazeId,OriginalLanguage)
                VALUES (900002,0,'Prova','prova','prova',0,'[]',?,0,1,25,0,0,2020,'[]','[]','{}',
                        '[]','prova',1,'[]',0,8)""", (str(folder / 'series'),))
            conn.execute("""INSERT INTO Episodes
                (SeriesId,SeasonNumber,EpisodeNumber,Title,EpisodeFileId,Monitored,Images,
                 UnverifiedSceneNumbering,Runtime) VALUES (last_insert_rowid(),1,1,'Pilot',0,0,'[]',0,25)""")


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
        cmd = [f'/lab/{app}/{app}', '-nobrowser', f'-data={folder}']
        req = Request(endpoints[app.lower()] + '/api/v3/system/status', headers={'X-Api-Key': key})
        child = sp.Popen(cmd, stdout=sp.DEVNULL, stderr=sp.DEVNULL)
        try:
            wait_for(lambda: json.load(http.open(req, timeout=2)))
        finally:
            child.terminate()
            child.wait(timeout=15)
        seed_catalog(app, folder)
        launch(cmd, folder / 'run.log')
        status = wait_for(lambda: json.load(http.open(req, timeout=2)))
        collection, expected = ('movie', 'Spanish') if app == 'Radarr' else ('series', 'Japanese')
        query = Request(endpoints[app.lower()] + '/api/v3/' + collection, headers={'X-Api-Key': key})
        entry, = json.load(http.open(query, timeout=5))
        assert entry['originalLanguage']['name'] == expected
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


def check_episode(episode, root, call, wait):
    # Add an English dub and a mono original; neither has a VO title or disposition.
    extra = episode.with_suffix('.new.mkv')
    sp.run(['ffmpeg', '-v', 'error', '-i', episode, '-f', 'lavfi', '-i', 'sine=f=1100:d=6',
            '-f', 'lavfi', '-i', 'sine=f=1320:d=6', '-map', '0', '-map', '1:a', '-map', '2:a',
            '-c', 'copy', '-c:a:2', 'ac3', '-c:a:3', 'ac3', '-metadata:s:a:2', 'language=eng',
            '-metadata:s:a:3', 'language=jpn', extra], check=True, timeout=30)
    extra.replace(episode)
    digest = hashlib.sha256(episode.read_bytes()).digest()
    selection = {'tv-sonarr': {'importar': True, 'convertir': True, 'enviar': False}}
    plan = call('/api/plan', {'pipeline_selection': selection})
    row, = plan['video_items']
    assert row['selected_tracks'] == [2, 1, 4] and row['mono_vo'] == [4]
    call('/api/pipeline/start', {'plan_id': plan['plan_id'], 'pipeline_selection': plan['selection']})
    wait()
    result, = call('/api/report/latest')['results']
    output = Path(result['output_path']).resolve()
    assert output.is_relative_to(root / 'tmp_staging/tv-sonarr/.processed')
    audio = json.loads(sp.check_output(['ffprobe', '-v', 'error', '-select_streams', 'a',
                                       '-show_streams', '-of', 'json', output], timeout=15))['streams']
    assert [(s['tags']['language'], s['codec_name'], s['channels']) for s in audio] == [
        ('cat', 'aac', 2), ('spa', 'aac', 2), ('jpn', 'aac', 1)]
    assert not call('/api/status')['qbittorrent']['actions']
    assert hashlib.sha256(episode.read_bytes()).digest() == digest
    print('OK Sonarr: cat stereo, spa stereo, jpn mono, no eng dub, source unchanged')
