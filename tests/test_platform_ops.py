import pytest

from src import platform_ops as ops


def test_workspace_released_on_error(tmp_path):
    with pytest.raises(RuntimeError):
        with ops.exclusive_workspace(tmp_path):
            with pytest.raises(BlockingIOError):
                with ops.exclusive_workspace(tmp_path):
                    pytest.fail("second owner")
            raise RuntimeError
    with ops.exclusive_workspace(tmp_path):
        assert (tmp_path / "lock").exists()

def test_never_signal_own_group(monkeypatch):
    monkeypatch.setattr(ops.os, "killpg", lambda *_: pytest.fail("own group"))
    with pytest.raises(ProcessLookupError):
        ops.control_group(ops.os.getpgrp(), "pause")

def test_publish_conflict_preserves_first_writer(tmp_path):
    first, second, final = (tmp_path / name for name in ("a", "b", "final"))
    first.write_bytes(b"first")
    second.write_bytes(b"second")
    ops.publish_new(first, final)
    first.unlink()
    with pytest.raises(FileExistsError):
        ops.publish_new(second, final)
    assert final.read_bytes() == b"first"
    assert second.read_bytes() == b"second"

def test_missing_bluray_is_local_to_reader(monkeypatch):
    from src import bd_reader

    def missing(name):
        assert name == "libbluray.so.4"
        raise OSError

    monkeypatch.setattr(bd_reader.c, "CDLL", missing)
    with pytest.raises(RuntimeError, match="ABI 4"):
        bd_reader.load_bluray()

def test_reader_entrypoints(monkeypatch, tmp_path):
    import subprocess
    import sys

    disc = tmp_path / "empty disc"
    disc.mkdir()
    command = ops.reader_command(disc, 800, 2.5)
    assert command[1] == "-I" and command[-3:] == [str(disc), "800", "2.5"]
    proc = subprocess.run(command, capture_output=True, timeout=10)
    assert proc.returncode != 0
    assert b"Unreadable Blu-ray" in proc.stderr or b"ABI 4" in proc.stderr
    monkeypatch.setattr(sys, "frozen", True, raising=False)
    assert ops.reader_command(disc) == [sys.executable, "--bd-reader", str(disc)]
