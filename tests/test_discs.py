import pytest
from src import discs


def test_seek_by_playlist_and_pid(monkeypatch, tmp_path):
    row = dict(playlist=800, stable=True, duration=3600, tracks=[{'pid': 4352}, {'pid': 4362}])
    monkeypatch.setattr(discs, 'scan_disc', lambda path: [row])
    monkeypatch.setattr(discs, '_reader', lambda *args: (8192, 3000.5))
    args, selector = discs.preview_input(tmp_path, 800, 2, 3002)
    assert selector == '0:i:4362'
    assert args[:4] == ['-skip_initial_bytes', '8192', '-playlist', '800']
    assert args[-2:] == ['-ss', '1.5']
    for playlist, track, start in [(801, 1, 0), (800, 0, 0), (800, 1, 3601)]:
        with pytest.raises(ValueError):
            discs.preview_input(tmp_path, playlist, track, start)
    row['stable'] = False
    with pytest.raises(ValueError, match='PID'):
        discs.preview_input(tmp_path, 800, 1, 3002)


def test_invalid_disc_is_not_a_movie(tmp_path):
    iso = tmp_path / 'bad.iso'
    iso.write_bytes(b'not a disc')
    with pytest.raises(ValueError):
        discs.scan_disc(iso)
