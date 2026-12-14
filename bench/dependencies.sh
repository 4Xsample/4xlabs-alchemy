#!/usr/bin/env bash
# D1. Compare equivalent CLI-only builds with the same system FFmpeg.
set -euo pipefail
cd "$(dirname "$0")/.."
freezer=$(command -v pyinstaller)
t=$(mktemp -d)
trap 'rm -rf "$t"' EXIT
git archive 3e97d3e bench/worker.py bench/ffmpeg.args bench/run.py | tar x -C "$t"
git archive edaac12 bench/worker.rs | tar x -C "$t"
cd "$t"
export HOME="$t" XDG_CONFIG_HOME="$t/config"
unset PYTHONPATH PYTHONHOME
"$freezer" --log-level ERROR --onedir --exclude-module src --add-data "$t/bench/ffmpeg.args:." bench/worker.py
mkdir rust
rustc --edition 2024 -O -C strip=symbols bench/worker.rs -o rust/worker
for dir in dist/worker rust; do
    python3 -c 'from pathlib import Path;import sys; print(sys.argv[1],sum(x.stat().st_size for x in Path(sys.argv[1]).rglob("*") if x.is_file() and not x.is_symlink()))' "$dir"
    python3 bench/run.py "$dir/worker"
done
ffmpeg -version | sed -n '1p'
ffprobe -version | sed -n '1p'
ffmpeg -hide_banner -encoders | grep -E ' (libx264|aac|libmp3lame) '
ffmpeg -hide_banner -filters | grep -E ' (tonemap|zscale|alimiter|cropdetect|bwdif) '
for tool in ffmpeg ffprobe; do "$tool" -hide_banner -protocols | grep -w bluray; done
