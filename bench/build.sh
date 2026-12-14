#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p build dist/worker
cc -O2 -Wall -Wextra -Werror $(pkg-config --cflags libavcodec libavformat libavutil) -c bench/bridge.c -o build/bridge.o
rustc --edition 2024 -O -C strip=symbols bench/worker.rs -C link-arg=build/bridge.o \
    -C "link-args=$(pkg-config --libs libavformat libavcodec libavutil)" -o dist/worker/worker
