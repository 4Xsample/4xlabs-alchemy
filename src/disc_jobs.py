"""One private workspace per edition. Never convert or unlink a source directly."""
from contextlib import contextmanager
import fcntl
import os
from pathlib import Path
import shutil
import tempfile

from .config import Config
from .converter import ConversionResult, MediaConverter
from .file_detector import MediaFile, MediaType
from .sources import Job


@contextmanager
def workspace(root: Path):
    root.mkdir(mode=0o700, parents=True, exist_ok=True)
    if root.is_symlink() or root.stat().st_uid != os.getuid():
        raise ValueError('Unsafe staging directory')
    with (root / 'lock').open('a') as lock:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        for orphan in root.glob('job-*'):
            if not orphan.is_symlink() and (orphan / '.owned').is_file():
                shutil.rmtree(orphan)
        with tempfile.TemporaryDirectory(dir=root, prefix='job-') as name:
            path = Path(name)
            (path / '.owned').touch()
            yield path


def convert_job(job: Job, handle, progress, stopped):
    from .discs import extract_disc
    source = job.title.source
    source.check()
    media = job.media()
    dest = MediaConverter._default_output_path(media)
    if dest.exists() or dest.is_symlink():
        raise FileExistsError(f'Output already exists: {dest.name}')
    tmp_root = Config.TMP_STAGING / '.discs'
    output_root = Config.OUTPUT_BASE / '.disc-outputs'
    with workspace(tmp_root) as tmp, workspace(output_root) as out:
        # Reserve a conservative upper bound for the remux, plus output headroom.
        reserve = max(1024**3, source.size // 5)
        same = tmp.stat().st_dev == out.stat().st_dev
        required = source.size + (reserve if same else 0)
        if shutil.disk_usage(tmp).free < required or shutil.disk_usage(out).free < reserve:
            raise OSError('Insufficient space for disc remux and conversion')
        remux = tmp / 'source.mkv'
        progress(0, 'REMUX')
        extract_disc(source.path, job.title.playlist, remux, handle,
                     lambda pct: progress(pct * .2, 'REMUX'))
        if stopped():
            return ConversionResult(False, error='Cancelled')
        source.check()
        result = MediaConverter.convert(
            MediaFile(remux, MediaType.VIDEO, source.category),
            output_path=out / 'result.mp4', process_handle=handle,
            progress_callback=lambda pct, eta: progress(20 + .8 * pct, eta),
            audio_tracks=list(job.tracks),
        )
        if result.success and not stopped():
            dest.parent.mkdir(parents=True, exist_ok=True)
            if not dest.parent.resolve().is_relative_to(Config.get_output_path(source.category).resolve()):
                raise ValueError('Invalid output directory')
            # Atomic publication without replacing a concurrent output.
            os.link(out / 'result.mp4', dest)
            result.output_path = dest
        elif result.success:
            return ConversionResult(False, error='Cancelled')
        return result
