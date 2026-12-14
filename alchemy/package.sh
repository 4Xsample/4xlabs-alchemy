#!/usr/bin/env bash
# Build a private, uninstalled Arch x86-64 candidate, entirely from Git.
set -euo pipefail
cd "$(dirname "$0")/.."
rev=$(git rev-parse --verify "${1:-HEAD}^{tree}")
out=$(realpath -m "${2:-dist}")
mkdir -p "$out"
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
git archive "$rev" alchemy Pipboy-Transfer LICENSE | tar -xf - -C "$work"
cd "$work"
export CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}" RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.rustup}"
export HOME="$work/home" XDG_CONFIG_HOME="$work/config" XDG_DATA_HOME="$work/data" XDG_STATE_HOME="$work/state"
mkdir -p "$HOME"
(cd Pipboy-Transfer && npm ci --no-audit --no-fund && npm run check && npm run build)
(cd alchemy && cargo test --locked && cargo build --locked --release)
target=${CARGO_TARGET_DIR:-$work/alchemy/target}
mkdir -p pkg
cc -O2 -Wall -Wextra alchemy/reader.c -lbluray -o pkg/alchemy-bd
cp "$target/release/4xlabs-alchemy" pkg/
cp -r Pipboy-Transfer/dist/public pkg/
cp LICENSE alchemy/README.md pkg/
python3 alchemy/notices.py Pipboy-Transfer pkg/THIRD-PARTY.txt
rm pkg/public/client-licenses.json
printf '%s\n' "$rev" > pkg/SOURCE_TREE
cp alchemy/PKGBUILD pkg/
cd pkg
PKGDEST="$out" makepkg --nodeps --noconfirm --cleanbuild --nosign
