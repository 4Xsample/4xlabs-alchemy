#!/usr/bin/env bash
# Run from the repository with the dev dependencies available.
set -euo pipefail
cd "$(dirname "$0")/.."
py=$(realpath -s "${PYTHON_BIN:-venv/bin/python}")
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
unset PYTHONPATH PYTHONHOME VIRTUAL_ENV
for ref in a8eea32 "${1:-HEAD}"; do
    tree="$tmp/$(git rev-parse "$ref")"
    mkdir -p "$tree/home"
    git archive "$ref" | tar -x -C "$tree"
    (
        cd "$tree"
        export HOME="$tree/home" TRANSMUTATOR_CONFIG="$tree/home/config.yaml" XDG_CONFIG_HOME="$tree/home/.config"
        printf '{}\n' > "$TRANSMUTATOR_CONFIG"
        "$py" -m pytest -q -rs --disable-warnings
        "$py" - > report.snapshot <<'PY'
from datetime import datetime
import json
from pathlib import Path
from src import report
from src.file_detector import MediaFile, MediaType
from src.converter import ConversionResult
if hasattr(report, 'build_report_tui'):
    render = report.build_report_tui
else:
    from src.report_tui import build_report_tui as render
rows = [(MediaFile(Path(f'Synthetic [{ok}].mkv'), MediaType.VIDEO, 'radarr', 100),
         ConversionResult(ok, original_size=100, output_size=60, error=None if ok else 'Error [2]'))
        for ok in (True, False)]
data = report.ReportData(rows)
data.timestamp = datetime(2026, 1, 1)
print(json.dumps(data.to_dict(), sort_keys=True))
print(report.generate_report_markdown(data))
for width in (40, 80, 120):
    print(render(data, width))
PY
    )
done
cmp "$tmp/$(git rev-parse a8eea32)/report.snapshot" "$tree/report.snapshot"
printf 'Report parity OK\n'
