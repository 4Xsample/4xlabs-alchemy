"""Frozen worker. The UI and disc reader are loaded only on demand."""
import os
from pathlib import Path
import subprocess
import sys


def main():
    if sys.argv[1:] == ["--ready"]:
        return 0
    if sys.argv[1:2] == ["--bd-reader"]:
        from src.bd_reader import main as read_disc
        read_disc(*sys.argv[2:])
        return 0
    if sys.argv[1:2] == ["--inspect"]:
        from src.discs import _reader
        print(_reader(sys.argv[2]))
        return 0
    if sys.argv[1:] == ["--web"]:
        import uvicorn
        from src.web_server import app
        uvicorn.run(app, host="127.0.0.1", port=int(os.environ.get("TRANSMUTATOR_PORT", "0")),
                    loop="asyncio", http="h11", ws="none", lifespan="on")
        return 0
    if len(sys.argv) != 1:
        raise SystemExit("Unexpected worker arguments")
    args = Path(__file__).with_name("ffmpeg.args").read_text().split()
    env = os.environ.copy()
    if "LD_LIBRARY_PATH_ORIG" in env:
        env["LD_LIBRARY_PATH"] = env["LD_LIBRARY_PATH_ORIG"]
    else:
        env.pop("LD_LIBRARY_PATH", None)
    return subprocess.call(["ffmpeg", *args], env=env)


if __name__ == "__main__":
    sys.exit(main())
