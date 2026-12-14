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


def _variant(number, pids):
    tracks = [dict(index=i, pid=pid, language=lang, subpath=255, coding=129)
              for i, (pid, lang) in enumerate(pids, 1)]
    return dict(playlist=number, tracks=tracks, stable=True, mergeable=True,
                timeline=[['00001', 0, 100, 200], ['00002', 100, 500, 600]],
                chapter_ticks=[[0, 100], [100, 200]], resolution='1920x1080',
                hdr=False, video_pid=4113, duration=200/90000)


def test_union_by_pid_preserves_original_indices_and_distinct_commentary():
    base = _variant(800, [(4352, 'eng'), (4355, 'spa'), (4356, 'eng')])
    regional = _variant(802, [(4356, 'eng'), (4353, 'jpn')])
    row, = discs._unify([regional, base, dict(base, playlist=850)])
    assert row['playlists'] == [800, 802, 850]
    assert [(t['index'], t['pid']) for t in row['tracks']] == [
        (1, 4352), (2, 4355), (3, 4356), (4, 4353)]
    assert len(base['tracks']) == 3


@pytest.mark.parametrize('change', ['clip', 'order', 'cut', 'chapter', 'angle', 'pid',
                                    'subpath', 'language', 'codec', 'unstable'])
def test_equal_runtime_is_not_evidence(change):
    a = _variant(1, [(4352, 'eng')])
    b = _variant(2, [(4352, 'eng'), (4353, 'spa')])
    if change == 'clip':
        b['timeline'][0][0] = '00003'
    elif change == 'order':
        b['timeline'].reverse()
    elif change == 'cut':
        b['timeline'][0][2] += 1
    elif change == 'chapter':
        b['chapter_ticks'][1][0] += 1
    elif change == 'angle':
        b['mergeable'] = False
    elif change == 'pid':
        b['video_pid'] += 1
    elif change == 'subpath':
        b['tracks'][1]['subpath'] = 1
    elif change == 'language':
        b['tracks'][0]['language'] = 'fra'
    elif change == 'codec':
        b['tracks'][0]['coding'] = 134
    elif change == 'unstable':
        b['stable'] = False
    assert discs._unify([b, a]) == [a, b]
