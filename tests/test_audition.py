import io
import subprocess
import wave

import pytest
from fastapi import FastAPI
from fastapi.testclient import TestClient

from src.audition import router_factory


@pytest.fixture
def client(tmp_path):
    path = tmp_path / 'demo.mkv'
    subtitle = tmp_path / 'timings.srt'
    subtitle.write_text('1\n00:00:01,000 --> 00:00:02,000\nTest\n')
    subprocess.run(['ffmpeg', '-v', 'error', '-f', 'lavfi', '-i', 'sine=f=440:d=3',
                    '-f', 'lavfi', '-i', 'sine=f=880:d=3', '-i', subtitle,
                    '-map', '0', '-map', '1', '-map', '2', '-c:a', 'pcm_s16le', path], check=True)
    app = FastAPI()
    app.include_router(router_factory({'demo': (path, None)}.__getitem__))
    return TestClient(app)


def test_audition_tracks_and_hints(client):
    waves = []
    for i in [1, 2]:
        response = client.get(f'/api/audition?key=demo&track={i}&start=1')
        assert response.status_code == 200 and response.headers['cache-control'] == 'no-store'
        with wave.open(io.BytesIO(response.content)) as wav:
            assert wav.getframerate() == 48000 and wav.getnchannels() == 2
            assert abs(wav.getnframes() - 96000) < 100
            waves.append(wav.readframes(500))
    assert waves[0] != waves[1]
    assert client.get('/api/dialogue?key=demo').json()['times'] == [1.0]


def test_reject_paths_and_bad_ranges(client):
    assert client.get('/api/audition?key=../other&track=1').status_code == 404
    for query in ('track=0', 'track=3', 'track=1&start=-1', 'track=1&start=999999'):
        assert client.get('/api/audition?key=demo&'+query).status_code == 422
