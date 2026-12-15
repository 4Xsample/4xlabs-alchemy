"""Linux contracts kept outside media processing. Fail closed if unsupported."""
from contextlib import contextmanager
import os
from pathlib import Path


@contextmanager
def exclusive_workspace(root: Path):
    """Keep the lock descriptor open until cleanup has finished."""
    import fcntl

    root.mkdir(mode=0o700, parents=True, exist_ok=True)
    if root.is_symlink() or root.stat().st_uid != os.getuid():
        raise ValueError('Unsafe staging directory')
    with (root / 'lock').open('a') as lock:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        yield

def session_options():
    """Every controlled subprocess must lead its own process group."""
    return {"start_new_session": True}


def control_group(pid: int, action: str) -> None:
    import signal

    signals = {"kill": signal.SIGKILL, "pause": signal.SIGSTOP, "resume": signal.SIGCONT}
    if pid <= 0 or os.getpgid(pid) != pid or pid == os.getpgrp():
        raise ProcessLookupError("Process is not an isolated group leader")
    os.killpg(pid, signals[action])

def publish_new(source: Path, destination: Path) -> None:
    """Publish atomically on one filesystem; never fall back to replacing a file."""
    os.link(source, destination)

def reader_command(path, *args):
    """Frozen builds re-enter the application, not a Python command line."""
    import sys

    if getattr(sys, "frozen", False):
        command = [sys.executable, "--bd-reader"]
    else:
        command = [sys.executable, "-I", str(Path(__file__).with_name("bd_reader.py"))]
    return [*command, os.fspath(path), *map(str, args)]
