#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
test -s Pipboy-Transfer/dist/public/index.html
venv/bin/python -m PyInstaller --clean --noconfirm --onedir --name worker \
    --paths . --specpath build --add-data "$PWD/bench/ffmpeg.args:." \
    --add-data "$PWD/Pipboy-Transfer/dist/public:Pipboy-Transfer/dist/public" \
    --collect-submodules uvicorn --hidden-import src.bd_reader bench/worker.py
