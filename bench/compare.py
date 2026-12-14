"""One extra run per worker: separate MP4, encoded packets and decoded samples."""
import json
import os
from pathlib import Path
import subprocess as sp
import sys
import tempfile

from run import check_output, digest, fixtures


def hashes(path, copy):
    codec = ["-c", "copy"] if copy else ["-c:v", "rawvideo", "-c:a", "pcm_f32le"]
    return sp.check_output(["ffmpeg", "-v", "error", "-i", path, "-map", "0", *codec,
                            "-f", "streamhash", "-hash", "sha256", "-"],
                           text=True, timeout=30).splitlines()


def main():
    if len(sys.argv) != 4 or not __debug__:
        raise SystemExit("python3 bench/compare.py C1 C2 C3")
    workers = [Path(p).resolve(strict=True) for p in sys.argv[1:]]
    results = []
    with tempfile.TemporaryDirectory() as work:
        os.chdir(work)
        os.environ.update(HOME=work, XDG_CONFIG_HOME=work,
                          TRANSMUTATOR_CONFIG=str(Path(work) / "config.yaml"))
        Path("config.yaml").write_text("{}\n")
        fixtures()
        for i, worker in enumerate(workers, 1):
            env = os.environ.copy()
            if i == 3:
                env["PATH"] = str(Path(work) / "absent")
            sp.run([worker], check=True, stdout=sp.DEVNULL, env=env, timeout=60)
            path = Path("partial.mp4")
            check_output(path)
            results.append(dict(mp4=digest(path), packets=hashes(path, True), decoded=hashes(path, False)))
            path.unlink()
    print(json.dumps(results, indent=2))


if __name__ == "__main__":
    main()
