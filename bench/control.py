"""D7: exercise the external FFmpeg group on discardable files only."""
import os
from pathlib import Path
import signal
import subprocess as sp
import tempfile
import time


def main():
    with tempfile.TemporaryDirectory() as work:
        os.chdir(work)
        os.environ["HOME"] = work
        args = ["ffmpeg", "-nostdin", "-v", "error", "-n", "-stats_period", "0.1",
                "-progress", "pipe:1", "-re", "-f", "lavfi", "-i", "testsrc2=s=320x180:r=25",
                "-t", "3", "-c:v", "libx264", "-preset", "ultrafast", "-f", "mp4"]
        part = Path("output.part")
        with open("progress", "wb") as log:
            p = sp.Popen([*args, part], stdout=log, start_new_session=True)
            try:
                def position():
                    return max([0] + [int(line[12:]) for line in Path("progress").read_text().splitlines()
                                      if line.startswith("out_time_us=") and line[12:].isdigit()])
                def advance(before):
                    deadline = time.monotonic() + 6
                    while time.monotonic() < deadline and p.poll() is None:
                        if position() > before:
                            return position()
                        time.sleep(.025)
                    raise RuntimeError("no progress")
                advance(0)
                os.killpg(p.pid, signal.SIGSTOP)
                time.sleep(.1)
                at = position()
                time.sleep(.25)
                assert position() == at
                os.killpg(p.pid, signal.SIGCONT)
                after = advance(at)
                assert 0 < (3_000_000 - after) < (3_000_000 - at)
                os.killpg(p.pid, signal.SIGKILL)
                assert p.wait(timeout=5) == -signal.SIGKILL
                assert part.exists()
                part.unlink()
            finally:
                if p.poll() is None:
                    p.kill()
                    p.wait()
        # /dev/full is a kernel sink returning ENOSPC, not a disk to fill.
        full = sp.run(["ffmpeg", "-v", "error", "-f", "lavfi", "-i", "sine=d=1",
                       "-f", "s16le", "-y", "/dev/full"], capture_output=True,
                      env=dict(os.environ, LC_ALL="C"), timeout=10)
        assert full.returncode and b"No space left" in full.stderr, full.stderr
        assert not Path("final.mp4").exists()
        completed = sp.run([*args, part], capture_output=True, check=True, timeout=15)
        assert b"progress=end" in completed.stdout
        sp.run(["ffmpeg", "-xerror", "-v", "error", "-i", part, "-f", "null", "-"],
               check=True, timeout=10)
        os.link(part, "final.mp4")
        part.unlink()
        print("OK: progress, stop/continue, cancel, ENOSPC, retry, decode, publish")


if __name__ == "__main__":
    main()
