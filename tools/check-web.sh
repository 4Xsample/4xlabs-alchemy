#!/usr/bin/env bash
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
archive=$(realpath "$1")
(cd "$(dirname "$archive")" && sha256sum -c "$(basename "$archive").sha256")
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
export HOME="$tmp/home" XDG_CONFIG_HOME="$tmp/config" TRANSMUTATOR_CONFIG="$tmp/config.yaml"
unset PYTHONPATH PYTHONHOME VIRTUAL_ENV
mkdir "$HOME" "$tmp/bin"
printf '{}\n' > "$TRANSMUTATOR_CONFIG"
tar -xzf "$archive" -C "$tmp"
cd "$tmp/transmutator"
for tool in bash dirname python3; do ln -s "$(command -v "$tool")" "$tmp/bin/$tool"; done
PATH="$tmp/bin" ./setup_venv.sh --web
venv/bin/python -m pip check
PATH="$PWD/venv/bin" venv/bin/python -I "$here/check-web.py"
