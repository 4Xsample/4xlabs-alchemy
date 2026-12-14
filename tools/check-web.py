"""Run inside an isolated copy of the prebuilt archive with the web venv."""
import importlib.util
import json
from pathlib import Path
import re
import shutil
import socket
import sys
import threading
import time
from urllib.request import urlopen

import uvicorn

sys.path.insert(0, str(Path.cwd()))
from src import web_server

assert not any(shutil.which(x) for x in ("node", "npm"))
assert not any(importlib.util.find_spec(x) for x in ("textual", "rich"))
with socket.socket() as sock:
    sock.bind(("127.0.0.1", 0))
    base = f"http://127.0.0.1:{sock.getsockname()[1]}"
    server = uvicorn.Server(uvicorn.Config(web_server.app, log_level="error"))
    thread = threading.Thread(target=server.run, kwargs={"sockets": [sock]}, daemon=True)
    thread.start()
    try:
        for _ in range(150):
            if server.started:
                break
            time.sleep(.02)
        assert server.started
        with urlopen(base + "/", timeout=5) as response:
            assets = re.findall(r'"(/assets/[^" ]+\.(?:js|css))"', response.read().decode())
        assert {Path(x).suffix for x in assets} == {".js", ".css"}
        for asset in assets:
            with urlopen(base + asset, timeout=5) as response:
                assert response.read() == Path("Pipboy-Transfer/dist/public" + asset).read_bytes()
        web_server._RUNNER._persist_report("completed")
        with urlopen(base + "/api/report/latest", timeout=5) as response:
            assert json.load(response)["summary"]["total_results"] == 0
        print("OK: HTML, JS, CSS, report JSON")
    finally:
        server.should_exit = True
        thread.join(5)
