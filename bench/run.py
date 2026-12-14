"""Linux microbenchmark, not a production converter. Only synthetic files."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import resource
import signal
import subprocess as sp
import tempfile
import time


def fixtures():
    for name, source, fmt in [
        ("video.yuv", "testsrc2=size=640x360:rate=25", "rawvideo"),
        ("cat.f32", "sine=frequency=440:sample_rate=48000", "f32le"),
        ("spa.f32", "sine=frequency=880:sample_rate=48000", "f32le"),
    ]:
        opts = ["-pix_fmt", "yuv420p"] if fmt == "rawvideo" else ["-ac", "2"]
        sp.run(["ffmpeg", "-v", "error", "-n", "-f", "lavfi", "-i", source,
                "-t", "8", *opts, "-f", fmt, name], check=True, timeout=60)


def digest(name):
    with open(name, "rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def check_output(path):
    streams = json.loads(sp.check_output(["ffprobe", "-v", "error", "-show_streams",
                                         "-of", "json", path], timeout=15))["streams"]
    assert [s["codec_name"] for s in streams] == ["h264", "aac", "aac"]
    assert [s["tags"]["language"] for s in streams[1:]] == ["cat", "spa"]
    assert all(abs(float(s["duration"]) - 8) < .05 for s in streams)
    assert int(streams[0]["nb_frames"]) == 200
    for i, freq in enumerate((440, 880)):
        pcm = sp.check_output(["ffmpeg", "-v", "error", "-i", path, "-map", f"0:a:{i}",
                               "-ac", "1", "-t", "1", "-f", "s16le", "-"], timeout=15)
        samples = memoryview(pcm).cast("h")
        crossings = sum(a < 0 <= b for a, b in zip(samples, samples[1:]))
        assert abs(crossings - freq) < 15, crossings


def rss(group):
    # Sum RSS of group members. Shared pages count once per process.
    total = 0
    for p in Path("/proc").glob("[0-9]*/stat"):
        try:
            fields = p.read_text().rsplit(")", 1)[1].split()
            if int(fields[2]) == group:
                total += int(fields[21]) * os.sysconf("SC_PAGE_SIZE")
        except (OSError, IndexError, ValueError):
            continue
    return total


def limit_output():
    resource.setrlimit(resource.RLIMIT_FSIZE, (65536, 65536))


def attempt(binary, mode):
    partial = Path("partial.mp4")
    final = Path("result.mp4")
    assert not final.exists() and not partial.exists()
    start = time.monotonic()
    peak = 0
    controlled = False
    with open("progress", "wb") as log, open("errors", "wb") as errors:
        p = sp.Popen([binary], start_new_session=True, stdout=log, stderr=errors,
                     preexec_fn=limit_output if mode == "limited" else None)
        try:
            while p.poll() is None:
                peak = max(peak, rss(p.pid))
                if time.monotonic() - start > 90:
                    raise TimeoutError(mode)
                if mode == "control" and not controlled and partial.exists() and partial.stat().st_size:
                    os.killpg(p.pid, signal.SIGSTOP)
                    time.sleep(.1)
                    assert Path(f"/proc/{p.pid}/stat").read_text().rsplit(")", 1)[1].split()[0] == "T"
                    size = partial.stat().st_size
                    time.sleep(.1)
                    assert partial.stat().st_size == size
                    os.killpg(p.pid, signal.SIGCONT)
                    deadline = time.monotonic() + 10
                    while partial.stat().st_size == size and time.monotonic() < deadline:
                        if p.poll() is not None:
                            break
                        time.sleep(.01)
                    assert partial.stat().st_size > size
                    os.killpg(p.pid, signal.SIGKILL)
                    controlled = True
                time.sleep(.015)
        finally:
            if p.poll() is None:
                os.killpg(p.pid, signal.SIGKILL)
            p.wait()
    elapsed = time.monotonic() - start
    if mode != "measure":
        assert p.returncode != 0 and not final.exists() and partial.exists(), mode
        assert controlled if mode == "control" else partial.stat().st_size <= 65536
        partial.unlink()
        return
    if p.returncode:
        raise RuntimeError(Path("errors").read_text()[-800:])
    assert "progress=end" in Path("progress").read_text()
    check_output(partial)
    os.link(partial, final)
    partial.unlink()
    values = dict(seconds=round(elapsed, 4), rss_bytes=peak, output_bytes=final.stat().st_size,
                  sha256=digest(final))
    final.unlink()
    return values


def main():
    if not __debug__:
        raise RuntimeError("Benchmarks require assertions")
    parser = argparse.ArgumentParser()
    parser.add_argument("binary", type=Path)
    parser.add_argument("--runs", type=int, default=3)
    args = parser.parse_args()
    binary = args.binary.resolve(strict=True)
    assert args.runs > 0
    with tempfile.TemporaryDirectory() as work:
        os.chdir(work)
        os.environ.update(HOME=work, TRANSMUTATOR_CONFIG=str(Path(work) / "config.yaml"),
                          XDG_CONFIG_HOME=work)
        Path("config.yaml").write_text("{}\n")
        fixtures()
        inputs = {x: digest(x) for x in ("video.yuv", "cat.f32", "spa.f32")}
        starts = []
        for _ in range(args.runs):
            start = time.monotonic()
            sp.run([binary, "--ready"], check=True, timeout=20, stdout=sp.DEVNULL)
            starts.append(round((time.monotonic() - start) * 1000, 3))
        attempt(binary, "control")
        attempt(binary, "limited")
        runs = [attempt(binary, "measure") for _ in range(args.runs)]
        assert all(digest(x) == h for x, h in inputs.items())
        print(json.dumps(dict(inputs=inputs, ready_ms=starts, runs=runs,
                              controls="stop/continue/kill/limit/restart: OK"), indent=2))


if __name__ == "__main__":
    main()
