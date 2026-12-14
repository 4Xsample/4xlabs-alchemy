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
