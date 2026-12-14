"""Read-only pre-flight catalogue. Never interpret a client id as a path."""
from __future__ import annotations

from dataclasses import dataclass
from functools import lru_cache
from hashlib import sha256
from pathlib import Path
import re
import threading

from .arr_client import normalize_language_code
from .audio_tracks import AudioTrackInfo, MediaProbeResult
from .config import Config
from .file_detector import MediaFile, MediaType


def discover(root: Path):
    if not root.is_dir():
        return
    for folder, dirs, names in root.walk():
        if 'BDMV' in dirs:
            dirs.remove('BDMV')
            yield folder
        for name in names:
            if name.lower().endswith('.iso'):
                path = folder / name
                if not path.is_symlink() and path.is_file():
                    yield path


def identity(path: Path) -> tuple[str, int]:
    digest = sha256(bytes(path))
    size = 0
    files = sorted((path / 'BDMV').rglob('*')) if path.is_dir() else [path]
    for item in files:
        if item.is_symlink():
            raise ValueError('Symlink inside disc')
        st = item.stat()
        digest.update(repr((str(item), st.st_dev, st.st_ino, st.st_size, st.st_mtime_ns, st.st_ctime_ns)).encode())
        if item.is_file():
            size += st.st_size
    return digest.hexdigest(), size


@dataclass(frozen=True)
class Source:
    path: Path
    root: Path
    category: str
    fingerprint: str
    size: int

    @classmethod
    def read(cls, path, root, category):
        if not path.resolve(strict=True).is_relative_to(root.resolve(strict=True)):
            raise ValueError('Source outside category')
        return cls(path, root, category, *identity(path))

    def check(self):
        if self.root not in (Config.get_tmp_path(self.category), Config.get_torrent_path(self.category)) \
                or self != Source.read(self.path, self.root, self.category):
            raise ValueError('Source changed; refresh pre-flight')


@dataclass(frozen=True)
class Title:
    source: Source
    playlist: int | None = None
    tracks: int = 0
    label: str = ''


_catalogue: dict[str, Title] = {}
_lock = threading.Lock()


def publish(titles):
    with _lock:
        _catalogue.clear()
        _catalogue.update(titles)


def lookup(key):
    with _lock:
        return _catalogue[key]


def resolve(key):
    title = lookup(key)
    try:
        title.source.check()
    except (OSError, ValueError) as exc:
        raise KeyError(key) from exc
    return title.source.path, title.playlist


@lru_cache(maxsize=12)
def scan(source):
    from .discs import scan_disc
    return scan_disc(source.path)


def as_probe(info):
    dims = re.search(r'(\d+)x(\d+)', str(info['resolution']))
    width, height = map(int, dims.groups()) if dims else (None, None)
    tracks = []
    for row in info['tracks']:
        idx = row['index']
        lang = row.get('language') or 'und'
        tracks.append(AudioTrackInfo(idx, idx, normalize_language_code(lang), lang,
                                     row.get('title') or '', row.get('codec') or '',
                                     channels=row.get('channels') or 0))
    return MediaProbeResult(width=width, height=height, audio_tracks=tracks)


@dataclass(frozen=True)
class Job:
    key: str
    title: Title
    edition: str
    tracks: tuple[int, ...]

    def media(self):
        source = self.title.source
        label = self.title.label or source.path.stem
        base = re.sub(r'[\x00-\x1f/\\]', '_', label).strip(' .') or 'Disc'
        tag = self.edition or f'Playlist {self.title.playlist:05d}'
        filename = f'{base} {{edition-{tag}}}.mp4'
        parent = source.path.relative_to(source.root).parent
        return MediaFile(Config.get_tmp_path(source.category) / parent / filename,
                         MediaType.VIDEO, source.category, source.size)


def selected_jobs(editions, audio, excluded, selection):
    jobs = {}
    checked = set()
    for key, label in (editions or {}).items():
        title = lookup(key)
        src = title.source
        if title.playlist is None or key in excluded or not selection.get(src.category, {}).get('convertir'):
            raise ValueError('Invalid disc selection')
        if src.root == Config.get_torrent_path(src.category) and not selection[src.category].get('importar'):
            raise ValueError('Import disabled')
        if src not in checked:
            src.check()
            checked.add(src)
        label = label.strip()
        if len(label) > 80 or re.search(r'[\x00-\x1f/\\{}]', label):
            raise ValueError('Invalid edition label')
        indices = tuple(audio.get(key, ()))
        if not indices or len(set(indices)) != len(indices) or not all(1 <= i <= title.tracks for i in indices):
            raise ValueError('Review disc audio selection')
        job = Job(key, title, label, indices)
        path = job.media().path
        if path in jobs or len(path.name.encode()) > 255 or path.exists():
            raise ValueError('Conflicting or too long edition name')
        jobs[path] = job
    return jobs
