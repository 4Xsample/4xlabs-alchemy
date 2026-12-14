from types import SimpleNamespace
import sys

import pytest

from src import sources
from src.config import Config
from src.converter import ConversionResult, MediaConverter, ProcessHandle
from src.disc_jobs import convert_job, workspace
from src.pipeline import ExtractPhase
from src.runtime_pipeline import PipelineRunner, build_execution_plan


@pytest.fixture
def disc(tmp_path, monkeypatch):
    for key in ('TMP_STAGING', 'OUTPUT_BASE', 'TORRENT_BASE', 'PLEX_DESTINATION'):
        monkeypatch.setattr(Config, key, tmp_path / key)
    for key in ('QBITTORRENT_ENABLED', 'RADARR_ENABLED', 'SONARR_ENABLED'):
        monkeypatch.setattr(Config, key, False)
    folder = Config.get_torrent_path('radarr')
    folder.mkdir(parents=True)
    iso = folder / 'Film.2001.ISO'
    iso.write_bytes(b'original')
    def scanner(source):
        return [dict(playlist=n, duration=3600, clips=3, chapters=5, group='a', hdr=True,
                     resolution='3840x2160', tracks=[dict(index=1, language='spa')]) for n in (800, 801)]
    monkeypatch.setattr(sources, 'scan', scanner)
    return iso


SEL = {'radarr': {'importar': True, 'convertir': True, 'enviar': False}}


def jobs():
    rows = build_execution_plan(SEL)['video_items']
    assert len(rows) == 2
    editions = {row['id']: str(row['disc']['playlist']) for row in rows}
    audio = {row['id']: row['selected_tracks'] for row in rows}
    return sources.selected_jobs(editions, audio, set(), SEL)


def test_catalogue_and_identity(disc):
    first, second = jobs().values()
    assert first.tracks == (1,)
    assert sources.resolve(first.key) == (disc, 800)
    assert first.media().path != second.media().path
    with pytest.raises(KeyError):
        sources.resolve(str(disc))
    for label in ('../other', 'bad}', 'a' * 81):
        with pytest.raises(ValueError):
            sources.selected_jobs({first.key: label}, {first.key: [1]}, set(), SEL)
    with pytest.raises(ValueError):
        sources.selected_jobs({first.key: 'X', second.key: 'X'},
                              {first.key: [1], second.key: [1]}, set(), SEL)
    disc.write_bytes(b'replaced')
    with pytest.raises(KeyError):
        sources.resolve(first.key)
    assert first.key not in {j.key for j in jobs().values()}


def test_bdmv_and_mixed_import(disc):
    bdmv = disc.parent / 'Another' / 'BDMV'
    bdmv.mkdir(parents=True)
    stream = bdmv / 'clip.m2ts'
    stream.write_bytes(b'one')
    before = sources.identity(bdmv.parent)
    stream.write_bytes(b'changed')
    assert sources.identity(bdmv.parent) != before
    assert set(sources.discover(disc.parent)) == {disc, bdmv.parent}
    (disc.parent / 'movie.mkv').write_bytes(b'movie')
    assert ExtractPhase.extract_category('radarr').success
    dest = Config.get_tmp_path('radarr')
    assert (dest / 'movie.mkv').read_bytes() == b'movie'
    assert not (dest / disc.name).exists()
    assert not (dest / 'Another' / 'BDMV').exists()


def test_recovery(tmp_path):
    orphan = tmp_path / 'job-old'
    orphan.mkdir()
    (orphan / '.owned').touch()
    other = tmp_path / 'job-unrelated'
    other.mkdir()
    with workspace(tmp_path) as path:
        assert path.exists() and not orphan.exists() and other.exists()
        with pytest.raises(BlockingIOError), workspace(tmp_path):
            pass
    assert not path.exists()


def test_cancel_and_space(disc, monkeypatch):
    first = next(iter(jobs().values()))
    def remux(path, playlist, output, handle, progress):
        output.write_bytes(b'partial')
    monkeypatch.setitem(sys.modules, 'src.discs', SimpleNamespace(extract_disc=remux))
    def run():
        return convert_job(first, ProcessHandle(), lambda *_: None, lambda: True)
    assert not run().success
    assert not list(Config.TMP_STAGING.rglob('*.mkv'))
    monkeypatch.setattr('src.disc_jobs.shutil.disk_usage', lambda _: SimpleNamespace(free=0))
    with pytest.raises(OSError, match='space'):
        run()
    assert disc.read_bytes() == b'original'


def test_pipeline_editions(disc, monkeypatch):
    selected = jobs()
    calls = []
    def remux(path, playlist, output, handle, progress):
        assert path == disc and path.exists()
        calls.append(playlist)
        output.write_bytes(b'remux')
        progress(100)
    def convert(media, output_path, **kwargs):
        assert media.path.read_bytes() == b'remux'
        assert kwargs['audio_tracks'] == [1]
        output_path.write_bytes(b'converted')
        return ConversionResult(True, output_path)
    monkeypatch.setitem(sys.modules, 'src.discs', SimpleNamespace(extract_disc=remux))
    monkeypatch.setattr(MediaConverter, 'convert', convert)
    runner = PipelineRunner()
    monkeypatch.setattr(runner, '_persist_report', lambda state: None)
    runner._run_pipeline(SEL)
    assert calls == []
    assert runner.start(SEL, {j.key: [1] for j in selected.values()},
                        disc_editions={j.key: j.edition for j in selected.values()})
    assert runner._thread is not None
    runner._thread.join(5)
    assert runner.snapshot()['pipeline'] == 'completed', runner.snapshot()
    assert calls == [800, 801]
    assert len(list(Config.OUTPUT_BASE.rglob('*.mp4'))) == 2
    assert not list(Config.TMP_STAGING.rglob('*.mkv'))
    assert disc.read_bytes() == b'original'
    with pytest.raises(FileExistsError):
        convert_job(next(iter(selected.values())), ProcessHandle(), lambda *_: None, lambda: False)
