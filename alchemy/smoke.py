"""Exercise the Linux worker through HTTP, without the operator's configuration."""
from pathlib import Path
import hashlib
from contextlib import ExitStack
import json
import os
import subprocess as sp
import sys
import tempfile
import time
from urllib.request import Request, urlopen
from urllib.error import HTTPError


def main(binary, client, presets, video_case=None):
    with tempfile.TemporaryDirectory() as temp, ExitStack() as stack:
        d = Path(temp)
        env = dict(PATH="/usr/bin:/bin", HOME=temp, XDG_STATE_HOME=str(d / "state"),
                   XDG_CONFIG_HOME=str(d / "config"), XDG_DATA_HOME=str(d / "data"))
        paths = {k: str(d / k) for k in ("torrent_base", "tmp_staging", "plex_destination")}
        for p in paths.values():
            Path(p).mkdir()
        (d / ".alchemy-test").touch()
        src = d / "torrent_base/radarr/sample.mkv"
        src.parent.mkdir()
        sp.run(["ffmpeg", "-v", "error", "-f", "lavfi", "-i", "testsrc2=s=640x360:r=25:d=6",
                "-f", "lavfi", "-i", "sine=d=6", "-f", "lavfi", "-i", "sine=f=880:d=6",
                "-map", "0:v", "-map", "1:a", "-map", "2:a", "-metadata:s:a:0", "language=spa",
                "-metadata:s:a:1", "language=cat", "-c:v", "ffv1", "-c:a", "ac3", src], check=True, timeout=30)
        if video_case:
            video_case.generate(src)
        disc = os.environ.get('ALCHEMY_DISC')
        if disc:
            import shutil
            src.unlink()
            src = src.with_suffix('.iso')
            shutil.copyfile(disc, src)
        replace = os.environ.get('ALCHEMY_REPLACE')
        if replace:
            assert replace in ('mp4','mkv') and not disc
            (d / '.exclusive-synthetic').touch()
            src.parent.chmod(0o700)
            if replace == 'mp4':
                mp4=src.with_suffix('.mp4')
                sp.run(['ffmpeg','-v','error','-i',src,'-map','0','-c:v','libx264','-c:a','aac',mp4],check=True)
                src.unlink()
                src=mp4
            target = d / 'tmp_staging/radarr' / src.name
            target.parent.mkdir(mode=0o700)
            src.rename(target)
            src=target
        original_size = src.stat().st_size
        digest = hashlib.sha256(src.read_bytes()).digest()
        sp.run([binary, "import-presets", presets], env=env, check=True, timeout=10)
        if os.environ.get('ALCHEMY_BOOT_TEST') == '1':
            # Never operate the actual user's service from the test suite.
            tools=d/'tools'
            tools.mkdir()
            for name, script in {
                'loginctl':'printf "yes\\n"',
                'systemctl': """[ "$1" = --user ] && [ "$3" = 4xlabs-alchemy.service ] || exit 1
case "$2" in
 enable) touch "$HOME/enabled";;
 disable) rm -f "$HOME/enabled";;
 is-enabled) if test -e "$HOME/enabled"; then echo enabled; else echo disabled; fi;;
 *) exit 1;;
esac"""}.items():
                exe=tools/name
                exe.write_text('#!/bin/sh\n'+script+'\n')
                exe.chmod(0o700)
            env['ALCHEMY_BOOT_SOCKET']=str(d/'boot.sock')
            helper=sp.Popen(['bash',Path(__file__).with_name('pilot.sh'),'control',d/'boot.sock'],
                            env=dict(env,PATH=str(tools)+':'+env['PATH']))
            stack.callback(helper.wait,5)
            stack.callback(helper.terminate)
            for _ in range(100):
                if (d/'boot.sock').is_socket(): break
                time.sleep(.02)
            assert (d/'boot.sock').is_socket()
        scope = d
        if os.environ.get('ALCHEMY_HOST_PATHS') == '1':
            env['ALCHEMY_HOST_PATHS'] = '1'
            scope = d / 'workspace'
            scope.mkdir()
            (scope / '.alchemy-test').touch()
        service = sp.Popen([binary, "web", scope, client, "0"], env=env, stdout=sp.PIPE, text=True)
        try:
            base = service.stdout.readline().strip()
            assert base.startswith("http://127.0.0.1:")

            def call(path, body=None, method=None, origin=base):
                payload = None if body is None else json.dumps(body).encode()
                req = Request(base + path, data=payload, method=method,
                              headers={"Content-Type": "application/json", "Origin": origin})
                with urlopen(req, timeout=30) as resp:
                    return json.load(resp) if resp.headers.get_content_type()=="application/json" else resp.read()
            assert b"<html" in call("/").lower()
            if os.environ.get('ALCHEMY_BROWSER') == '1':
                dom = sp.run(['chromium','--headless','--disable-gpu','--disable-background-networking','--no-first-run','--disable-sync','--no-proxy-server','--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE 127.0.0.1','--user-data-dir='+str(d/'browser'),'--virtual-time-budget=3000','--dump-dom',base], env=env, stdout=sp.PIPE, stderr=sp.PIPE,timeout=45,check=True).stdout
                assert b'<div id="root"><' in dom and b'<button' in dom, dom[-500:]
                print('Chromium OK:', len(dom), 'bytes DOM')
            try:
                call("/api/config", {}, "PUT", "https://example.com")
                raise AssertionError("cross-origin write")
            except HTTPError as exc:
                assert exc.code == 403
            server = None
            providers = {}
            real = os.environ.get('ALCHEMY_REAL_LAB') == '1'
            if real:
                import real_services
                providers, category = real_services.setup(d, src, stack)
            if os.environ.get('ALCHEMY_MOCK') == '1':
                if os.environ.get('ALCHEMY_PACK') == '1':
                    for folder in ('torrent_base/radarr/pack','tmp_staging/radarr/pack','tmp_staging/radarr/.processed/pack'):
                        (d/folder).mkdir(parents=True)
                    for name in ('a.mkv','b.mkv'):
                        for folder in ('torrent_base','tmp_staging'):
                            (d/folder/'radarr/pack'/name).write_bytes(src.read_bytes())
                import mock_services
                server, events, providers = mock_services.start(d, src)
            reference = os.environ.get('ALCHEMY_COMPARE')
            if reference:
                assert reference in ('4Xmovie', '4Xseries') and not disc
                providers['video'] = {'preset_movies': reference}
            if video_case:
                providers['video']={'preset_movies':video_case.name}
            assert call('/api/config')['local_staging'] is False
            call("/api/config", {"paths": paths, "local_staging": True, **providers}, "PUT")
            assert call('/api/config')['diagnostics']=={'level':'DEBUG','days':14}
            for invalid in [{'level':'ALL'},{'days':0},{'days':91}]:
                try:
                    call('/api/config',{'diagnostics':invalid},'PUT')
                    raise AssertionError('invalid logging settings accepted')
                except HTTPError as exc:
                    assert exc.code==409
            if server:
                call('/api/config',{'diagnostics':{'level':'TRACE','days':3}},'PUT')
                conf=d/'config/4xlabs-alchemy'
                for name in ('radarr','sonarr','qbittorrent'):
                    endpoint=providers[name]['url']
                    route='/api/qbittorrent/test' if name=='qbittorrent' else '/api/arr/test'
                    payload={'url':endpoint, 'password' if name=='qbittorrent' else 'api_key':'fixture'}
                    assert call(route,dict(payload,service=name))['success']
                    private=conf/'web-credentials'/name
                    if name=='qbittorrent':
                        assert call(route,{'url':endpoint,'api_key':'fixture','api_key_header':'Authorization'})['success']
                    assert not private.exists()
                    call('/api/config',{name:payload},'PUT')
                    assert private.stat().st_mode & 0o777 == 0o600
                    assert 'fixture' not in (conf/'config.json').read_text()
                    call('/api/config',{name:{'api_key':'','password':''}},'PUT')
                    assert call('/api/config')[name]['credential_configured']
                    failure=call(route,{'service':name,'url':endpoint+'/other'})
                    assert not failure['success'] and 'URL' in failure['error']
                print('OK: drafts, private storage, empty fields, endpoint pinning')
            if server or real:
                for name in ('sonarr', 'radarr'):
                    assert call('/api/arr/test', {'service': name})['success']
                assert call('/api/qbittorrent/test', {})['success']
                assert 'fixture' not in json.dumps(call('/api/config'))
            assert call("/api/config")["paths"] == paths
            from urllib.parse import urlencode
            def folders(kind, path):
                return call('/api/folders?' + urlencode(dict(kind=kind, path=str(path))))
            if scope != d:
                for kind, path in paths.items():
                    assert '/' in folders(kind, '')['folders']
                    assert folders(kind, path + '/')['path'] == path
                alias = d / 'destí amb espais'
                alias.symlink_to(paths['plex_destination'], target_is_directory=True)
                call('/api/config', {'paths': {'plex_destination': str(alias) + '/'}}, 'PUT')
                assert call('/api/config')['paths'] == paths
                print('OK host paths: browse, save, resolve alias outside workspace')
            else:
                assert paths['torrent_base'] in folders('torrent_base', '')['folders']
            assert str(d / 'torrent_base/radarr') in folders('torrent_base', paths['torrent_base'])['folders']
            try:
                call('/api/config', {'paths': {'torrent_base': str(d / 'missing')}}, 'PUT')
                raise AssertionError('missing source accepted')
            except HTTPError as exc:
                assert 'torrent_base' in json.load(exc)['detail']
            assert call('/api/config')['paths'] == paths
            if os.environ.get('ALCHEMY_PACK') == '1':
                def resend():
                    sel={'radarr':dict(importar=False, convertir=False, enviar=True)}
                    plan=call('/api/plan', {'pipeline_selection':sel})
                    call('/api/pipeline/start', {'plan_id':plan['plan_id']})
                    for _ in range(600):
                        status=call('/api/status')
                        if status['pipeline']!='running': break
                        time.sleep(.05)
                    assert status['pipeline']=='completed' and not status['results']['fail'],status
                    return status['qbittorrent']
                folder=d/'tmp_staging/radarr/.processed/pack'
                (folder/'a.mp4').write_bytes(b'encoded A')
                call('/api/config',{'qbittorrent':{'processed_category':'Processat'}},'PUT')
                assert 'Categoria inexistent' in resend()['actions'][0]['error'] and not events
                from browser_flow import exercise
                exercise(base,d,env,call)
                first=resend()
                assert first['pending']==1 and not events and not (folder/'a.mp4').exists(),first
                (folder/'b.mp4').write_bytes(b'encoded B')
                final=resend()
                assert final['successes']==1 and events==['confirmed'],final
                assert not list(folder.glob('*.mp4')) and events==['confirmed']
                server.shutdown()
                server.server_close()
                print('OK pack: case mismatch, legacy send-only, mapped root, 1/2 pending, 2/2 confirmed')
                return
            if os.environ.get('ALCHEMY_RETENTION') == '1':
                staging=Path(paths['tmp_staging'])
                item=staging/'existing-sparse.bin'
                with item.open('wb') as f: f.truncate(1<<30)
                call('/api/config', {'staging_limit_gib':1}, 'PUT')
                assert call('/api/config')['staging_limit_gib']==1
                sel={'radarr':dict(importar=True, convertir=True, enviar=True)}
                def launch():
                    plan=call('/api/plan', {'pipeline_selection':sel})
                    call('/api/pipeline/start', {'plan_id':plan['plan_id']})
                    for _ in range(600):
                        status=call('/api/status')
                        if status['pipeline'] not in ('running','paused','stopping'): return status
                        time.sleep(.05)
                    raise AssertionError('Pipeline timeout')
                blocked=launch()
                assert blocked['pipeline']=='error' and 'Pressupost temporal' in blocked['last_error'],blocked
                assert item.stat().st_size==1<<30 and not list(staging.rglob('*.mkv'))
                item.unlink()
                done=launch()
                assert done['pipeline']=='completed' and done['load_done']==1 and not done['last_error'],done
                assert not list(staging.rglob('*.mkv')) and not list(staging.rglob('*.mp4')),list(staging.rglob('*'))
                assert list((d/'plex_destination').rglob('*.mp4')) and hashlib.sha256(src.read_bytes()).digest()==digest
                if server:
                    server.shutdown()
                    server.server_close()
                print('OK retention: hard size admission, delivery verified, temporaries removed, original untouched')
                return
            if os.environ.get('ALCHEMY_DIRECT_API') == '1':
                assert server
                Path(paths['tmp_staging']).rmdir()
                call('/api/config', {'local_staging': False}, 'PUT')
                sel = {'radarr':dict(importar=True, convertir=True, enviar=True)}
                plan = call('/api/plan', {'pipeline_selection':sel})
                assert plan['selection']['radarr']==dict(importar=False, convertir=True, enviar=False)
                call('/api/pipeline/start', {'plan_id':plan['plan_id']})
                for _ in range(600):
                    status=call('/api/status')
                    if status['pipeline']!='running': break
                    time.sleep(.05)
                assert status['pipeline']=='completed' and status['transform_done']==1, status
                assert events==['parse','confirmed'] and not Path(paths['tmp_staging']).exists()
                assert hashlib.sha256(src.read_bytes()).digest()==digest
                server.shutdown()
                server.server_close()
                print('OK direct API: no staging directory, source intact, torrent confirmed after publication')
                return
            if os.environ.get('ALCHEMY_OUTAGE') == '1':
                assert server
                # The destination disappears, while three verified inputs become local.
                import shutil
                for name in ('b', 'c'):
                    (src.parent / name).mkdir()
                    shutil.copyfile(src, src.parent / name / src.name)
                failed = d / 'plex_destination'
                failed.rmdir()
                selection = {'radarr': dict(importar=True, convertir=True, enviar=True)}
                def launch_batch():
                    plan = call('/api/plan', {'pipeline_selection': selection})
                    call('/api/pipeline/start', {'plan_id': plan['plan_id']})
                def until(predicate):
                    for _ in range(1200):
                        status = call('/api/status')
                        if predicate(status): return status
                        time.sleep(.05)
                    raise AssertionError(status)
                launch_batch()
                state = until(lambda s: s['extract_done'] == 3)
                assert state['transform_done'] < 3 and not state['load_done']
                offline = d / 'offline'
                src.parent.rename(offline)
                done = until(lambda s: s['pipeline'] == 'error')
                assert done['transform_done'] == 3 and done['results']['fail'] == 3 and 'confirmed' not in events
                cached = {p: p.stat().st_mtime_ns for p in (d/'tmp_staging/radarr/.processed').rglob('*.mp4')}
                assert len(cached) == 3
                offline.rename(src.parent)
                failed.mkdir()
                selection['radarr'].update(importar=False, convertir=False)
                launch_batch()
                done = until(lambda s: s['pipeline'] == 'completed')
                assert done['load_done'] == 3 and done['transform_done'] == 0
                assert all(not p.exists() for p in cached) and not list((d/'tmp_staging').rglob('*.mkv'))
                assert events.count('confirmed') == 1, events
                server.shutdown()
                server.server_close()
                print('OK outage: 3 staged ahead, 3 encoded offline, 3 retried, 1 exact torrent confirmed')
                return
            if os.environ.get('ALCHEMY_PARALLEL') == '1':
                import shutil
                for invalid in [0,17,-1,1.5]:
                    try:
                        call('/api/config', {'concurrency':{'video':invalid}}, 'PUT')
                        raise AssertionError('limit accepted')
                    except HTTPError as exc:
                        assert exc.code==409
                for n in range(2):
                    shutil.copyfile(src,src.with_name(f'film{n}.mkv'))
                album=d/'torrent_base/lidarr'
                album.mkdir()
                sp.run(['ffmpeg','-v','error','-f','lavfi','-i','sine=d=90',album/'0.flac'],check=True)
                for n in range(1,4): shutil.copyfile(album/'0.flac',album/f'{n}.flac')
                limits={'video':2,'audio':3,'serial':False}
                call('/api/config',{'concurrency':limits},'PUT')
                assert call('/api/config')['concurrency']==limits
                selection={k:dict(importar=True,convertir=True,enviar=True) for k in ('radarr','lidarr')}
                def launch():
                    plan=call('/api/plan',{'pipeline_selection':selection})
                    call('/api/pipeline/start',{'plan_id':plan['plan_id']})
                launch()
                peak=[0,0]
                paused=False
                for _ in range(4000):
                    status=call('/api/status')
                    active=[f for f in status['files'] if f['status']=='running' and f.get('phase')=='transform']
                    counts=[sum(f['media_type']==kind for f in active) for kind in ('video','audio')]
                    assert counts[0]<=2 and counts[1]<=3
                    peak=[max(a,b) for a,b in zip(counts,peak)]
                    if not paused and counts==[2,3] and all(f.get('phase')=='transform' for f in active):
                        call('/api/pipeline/pause',{})
                        time.sleep(.25)
                        frozen=call('/api/status')['files']
                        time.sleep(.25)
                        stable=call('/api/status')['files']==frozen
                        call('/api/pipeline/resume',{})
                        assert stable
                        paused=True
                    if status['pipeline']!='running': break
                    time.sleep(.02)
                assert paused and peak==[2,3] and status['results']=={'ok':7,'fail':0},status
                assert len(call('/api/report/latest')['results'])==7
                print('OK: 2 videos + 3 audio, stable pause, resume, 7 delivered')
                return
            if os.environ.get('ALCHEMY_SERIES') == '1':
                from browser_flow import exercise
                folder = d / 'torrent_base/tv-sonarr'
                folder.mkdir(exist_ok=True)
                for name in ['Prova.S01E01','Prova.S01E02','Prova.1x03','Prova.S01E04',
                             'Prova.S01E05','Prova.S01E06','Prova.S02E01','Altra.S01E01']:
                    dest = folder / name / (name + '.mkv')
                    dest.parent.mkdir()
                    role = {'Prova.S01E05':'comment','Prova.S01E06':'visual_impaired'}.get(name,'0')
                    sp.run(['ffmpeg','-v','error','-i',src,'-map','0','-map','0:a:0','-c','copy',
                            '-metadata:s:a:1','language=eng','-metadata:s:a:2','language=fra',
                            '-disposition:a:1',role,dest],check=True,timeout=20)
                exercise(base,d,env,call)
                return
            if os.environ.get('ALCHEMY_CLICKS') == '1':
                assert not any((replace, server, reference, video_case, real))
                from browser_flow import exercise
                mixed_batch = os.environ.get('ALCHEMY_MIXED') == '1'
                if mixed_batch:
                    import mixed
                    originals = mixed.generate(d)
                assert not (mixed_batch and disc)
                exercise(base, d, env, call, mixed_batch, bool(disc))
                if mixed_batch:
                    mixed.check(d, originals, call('/api/report/latest'), os.environ.get('ALCHEMY_DIRECT') == '1')
                filename = 'sample - PL00000 - Prova.mp4' if disc else 'sample.mp4'
                delivered = d / 'plex_destination/radarr' / filename
                assert delivered.is_file()
                if not disc:
                    audio = json.loads(sp.check_output(['ffprobe','-v','error','-select_streams','a',
                        '-show_entries','stream_tags','-of','json',delivered]))['streams']
                    assert all(audio[1]['tags'][key] == 'VO + comentaris' for key in ('handler_name','name')), audio
                    print('OK Chromium → MP4: VO + comentaris')
                if disc:
                    info = json.loads(sp.check_output(['ffprobe','-v','error','-show_streams','-show_format',
                                                      '-of','json',delivered], timeout=15))
                    assert 180 < float(info['format']['duration']) < 182
                    assert [a['tags']['language'] for a in info['streams'] if a['codec_type']=='audio']==['cat','spa']
                    print('OK Blu-ray: omitted, selected, named, restored idle, converted, cat/spa')
                assert hashlib.sha256(src.read_bytes()).digest() == digest
                return
            sel = {"radarr": {"importar": True, "convertir": True, "enviar": True}}
            if os.environ.get('ALCHEMY_LOG_FAILURE') == '1':
                longer = d / 'long.mkv'
                sp.run(['ffmpeg', '-v', 'error', '-i', src, '-f', 'lavfi', '-i', 'sine=d=12',
                        '-map', '0', '-map', '1:a', '-c', 'copy', '-c:a:2', 'aac', longer], check=True)
                longer.replace(src)
                original = src.read_bytes()
                plan = call('/api/plan', {'pipeline_selection': sel})
                item, = plan['video_items']
                call('/api/pipeline/start', {'plan_id': plan['plan_id'], 'audio_plan': {item['id']: [1, 2]}})
                for _ in range(600):
                    if call('/api/status')['pipeline'] in ('error', 'completed'):
                        break
                    time.sleep(.1)
                report = call('/api/report/latest')
                log = call('/api/diagnostics/' + report['report_id'])
                events = [json.loads(line) for line in log.splitlines()]
                duration, = [e['data'] for e in events if e['event'] == 'verify.duration']
                assert not duration['ok'] and abs(duration['delta_s']) > duration['tolerance_s'], duration
                assert any(e['event'] == 'job.result' and e['level'] == 'ERROR' for e in events)
                assert src.read_bytes() == original and not list((d / 'plex_destination').rglob('*.mp4'))
                print('OK rejected, original intact, no delivery:', duration)
                return
            if real:
                episode = d / 'torrent_base/tv-sonarr/Prova/Prova.S01E01.mkv'
                episode.parent.mkdir(parents=True)
                episode.write_bytes(src.read_bytes())
                series = call('/api/plan', {'pipeline_selection': {'tv-sonarr': sel['radarr']}})
                assert series['services']['sonarr']['online'], series['services']
                show, = series['video_items']
                assert show['vo_lang'] == 'jpn', show['vo_lang']
                assert show['selected_tracks'] == [2, 1] and 'VO no disponible' in show['warnings']
                film = src.with_name('Alchemyfilm.2020.1080p.mkv')
                film.write_bytes(src.read_bytes())
                catalog = call('/api/plan', {'pipeline_selection': sel})
                matches = {v['name']: v['vo_lang'] for v in catalog['video_items']}
                assert matches == {film.name: 'spa', src.name: None}, matches
                items = {v['name']: v for v in catalog['video_items']}
                assert items[film.name]['mono_vo'] == [1] and items[film.name]['selected_tracks'] == [2, 1]
                assert 'VO sense confirmar' in items[src.name]['warnings'] and not items[src.name]['mono_vo']
                film.unlink()
                print('OK catalog: Japanese series, Spanish movie, unknown film without inferred VO')
            if replace:
                sel['radarr'].update(importar=False, enviar=False)
            if replace:
                journal = src.parent / '.alchemy-replacement.json'
                for phase in ('prepared','published','done','broken'):
                    journal.write_text(json.dumps({'phase':phase}) if phase!='broken' else '{')
                    before = journal.read_bytes()
                    blocked = call('/api/plan', {'pipeline_selection':sel})
                    assert not blocked['video_items'] and len(blocked['disc_errors'])==1, blocked
                    assert 'pendent de revisió' in blocked['disc_errors'][0]
                    assert before == journal.read_bytes() and hashlib.sha256(src.read_bytes()).digest()==digest
                    journal.unlink()  # only the disposable fixture created above
                print('OK: pending journals block the directory without changing the source')
            plan = call("/api/plan", {"pipeline_selection": sel})
            if real:
                assert plan['services']['radarr']['online'] and category() == 'radarr', plan['services']
            item, = plan["video_items"]
            order = getattr(video_case, 'order', [2, 1])
            if not getattr(video_case, 'sample', None):
                assert item["selected_tracks"] == order
            if server:
                assert item['vo_lang'] == 'spa' and events == ['parse']
            assert call("/api/audition?key=" + item["id"] + "&track=1&start=0")[:4] == b"RIFF"
            body = {"plan_id": plan["plan_id"], "pipeline_selection": plan["selection"], "audio_plan": {item["id"]: order}}
            if disc:
                assert item['disc']['playlists'] == [0]
                for invalid in [{}, {item['id']: '../bad'}]:
                    try:
                        call('/api/pipeline/start', dict(body, disc_editions=invalid))
                        raise AssertionError('unsafe edition')
                    except HTTPError as exc:
                        assert 400 <= exc.code < 500
                body['disc_editions'] = {item['id']: 'Prova'}
            if replace:
                assert item['replacement_target']==str(src.with_suffix('.mp4'))
                body['overwrite_ids']=[item['id']]
            call('/api/pipeline/start', body)
            call("/api/pipeline/pause", {})
            assert call("/api/status")["pipeline"] == "paused"
            call("/api/pipeline/resume", {})
            def wait():
                for _ in range(2400 if disc else 500):
                    state = call("/api/status")
                    if state["pipeline"] not in ("paused", "running", "stopping"):
                        assert state["pipeline"] == "completed", state
                        return
                    time.sleep(.1)
                raise TimeoutError
            wait()
            if real:
                action = call('/api/status')['qbittorrent']
                assert action['successes'] == 1 and not action['failures'], action
                assert category() == 'processat'
            report = call('/api/report/latest')
            assert report['summary']['successes'] == 1
            row, = report['results']
            if not replace and not disc:
                assert report['diagnostic_available']
                log=call('/api/diagnostics/'+report['report_id'])
                entries=[json.loads(line) for line in log.splitlines()]
                assert all(e['batch']==report['diagnostic_id'] for e in entries)
                events_logged={e['event'] for e in entries if e['file']==row['file_id']}
                assert {'audio.plan','verify.input','verify.output','verify.duration','verify.check','job.result','transfer.integrity','phase.end'}<=events_logged,events_logged
                assert ('command' in events_logged)==bool(server)
                if server:
                    assert b'fixture' not in log and 'integration.response' in events_logged
                print('OK JSONL',len(entries),'events, download, levels, integrity and credentials')
            assert row['original_size'] == report['summary']['total_original_size'] == original_size
            output_size = Path(row['output_path']).stat().st_size
            assert row['output_size'] == report['summary']['total_output_size'] == output_size
            assert report['summary']['space_saved'] == max(0, original_size-output_size)
            out = d / 'plex_destination/radarr' / ('sample - PL00000 - Prova.mp4' if disc else 'sample.mp4')
            if not replace:
                assert out.is_file() and hashlib.sha256(src.read_bytes()).digest() == digest
            if replace:
                final=src.with_suffix('.mp4')
                assert final.is_file() and hashlib.sha256(final.read_bytes()).digest()!=digest
                assert (src==final or not src.exists()) and not list(final.parent.glob('.alchemy*'))
                print('OK replacement', replace, '→ mp4')
                return
            if video_case:
                video_case.compare(src,out,presets)
            if reference:
                from compare_sdr import compare
                compare(src, out, presets, reference, env, mono_vo=bool(server))
            assert out.name in folders('report',out.parent)['files']
            processed = d / 'tmp_staging/radarr/.processed' / out.name
            assert not processed.exists() and not (d / 'output_base').exists()
            if real:
                assert category() == 'processat'
                print('OK real ARR and qBittorrent: delivery confirmed, staging removed')
                real_services.check_episode(episode, d, call, wait)
            assert len(call("/api/report/history")["reports"]) == (2 if real else 1)
            if server:
                assert events == ['parse', 'confirmed'], events
                server.shutdown()
                server.server_close()
                print('OK: second provider, VO, credentials, post-delivery category exactly once')
            print("OK: loopback, config, origin, plan, WAV, pause/resume, conversion, delivery, cleanup, history")
        finally:
            service.terminate()
            service.wait(timeout=5)


if __name__ == "__main__":
    main(*sys.argv[1:])
