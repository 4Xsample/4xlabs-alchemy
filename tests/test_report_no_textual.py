"""The web report path must not pull in Textual or the TUI widgets.

The checks run in a subprocess with ``textual`` blocked on ``sys.meta_path``.
If ``src.report`` or the web app imports TUI code, the import either fails or
the module appears in ``sys.modules``.
"""

import os
import subprocess
import sys
from pathlib import Path


REPO_ROOT = Path(__file__).resolve().parents[1]

_BLOCK_TEXTUAL = """
import os
import sys


class _BlockTextual:
    def find_spec(self, fullname, path=None, target=None):
        if fullname == "textual" or fullname.startswith("textual."):
            raise ImportError(f"blocked import: {fullname}")
        return None


sys.meta_path.insert(0, _BlockTextual())
sys.path.insert(0, os.environ["REPO_ROOT"])
"""


def _run_blocked(code: str, tmp_path: Path) -> subprocess.CompletedProcess:
    env = os.environ.copy()
    env["REPO_ROOT"] = str(REPO_ROOT)
    env["OUT_DIR"] = str(tmp_path)
    env["TRANSMUTATOR_CONFIG"] = str(tmp_path / "config.yaml")
    (tmp_path / "config.yaml").write_text("{}\n", encoding="utf-8")
    return subprocess.run(
        [sys.executable, "-I", "-c", _BLOCK_TEXTUAL + code],
        capture_output=True,
        text=True,
        env=env,
        cwd=REPO_ROOT,
        timeout=120,
    )


def test_report_generates_markdown_and_json_without_textual(tmp_path):
    code = """
import json
import os
import sys

import src.report as report

assert "textual" not in sys.modules
assert "src.widgets" not in sys.modules
assert "src.report_tui" not in sys.modules
assert not hasattr(report, "build_report_tui")

from pathlib import Path

from src.converter import ConversionResult
from src.file_detector import MediaFile, MediaType

results = [
    (
        MediaFile(
            path=Path("/tmp/Synthetic.mkv"),
            media_type=MediaType.VIDEO,
            category="radarr",
            original_size=0,
        ),
        ConversionResult(
            success=True,
            output_path=Path("/tmp/Synthetic.mp4"),
            error=None,
            duration_seconds=12.5,
            original_size=1_000_000,
            output_size=600_000,
        ),
    )
]
data = report.ReportData(results=results, extract_done=1, extract_total=1)
markdown = report.generate_report_markdown(data)
assert "# Transmutator V2" in markdown
assert "Synthetic.mkv" in markdown

json_path = report.save_report_json(data, directory=Path(os.environ["OUT_DIR"]))
payload = json.loads(json_path.read_text(encoding="utf-8"))
assert payload["summary"]["successes"] == 1
assert payload["summary"]["total_results"] == 1
from src import web_server as web

runner = web._RUNNER
runner._reports_dir = lambda: Path(os.environ["OUT_DIR"]) / "web"
runner._results = results
runner._persist_report("completed")
assert web.api_report_latest()["summary"]["successes"] == 1
assert len(web.api_report_history()["reports"]) == 1
assert "Synthetic.mkv" in next(runner._reports_dir().glob("*.md")).read_text()
assert not {"textual", "rich", "src.widgets", "src.report_tui"}.intersection(sys.modules)
print("OK")
"""
    proc = _run_blocked(code, tmp_path)
    assert proc.returncode == 0, proc.stderr
    assert "OK" in proc.stdout


def test_web_app_imports_without_textual(tmp_path):
    code = """
import os
import sys

import src.web_server

assert "textual" not in sys.modules
assert "src.widgets" not in sys.modules
assert "src.report_tui" not in sys.modules
assert "src.report" in sys.modules
assert hasattr(src.web_server.app, "routes")
print("OK")
"""
    proc = _run_blocked(code, tmp_path)
    assert proc.returncode == 0, proc.stderr
    assert "OK" in proc.stdout
