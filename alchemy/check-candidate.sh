#!/usr/bin/env bash
# Disposable roots only. Arguments: old extracted package, presets, synthetic ISO.
set -euo pipefail
cd "$(dirname "$0")/.."
old=$(realpath "$1")
presets=$(realpath "$2")
iso=$(realpath "$3")
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
rev=$(git rev-parse "${4:-HEAD}^{tree}")
export ALCHEMY_TEST_PRESETS="$presets"
bash alchemy/package.sh "$rev" "$work/packages"
mkdir "$work/new"
bsdtar -xf "$work"/packages/*.pkg.tar.zst -C "$work/new"
root=$work/new/usr
test "$(<"$root/share/4xlabs-alchemy/SOURCE_TREE")" = "$rev"
bash alchemy/check-release.sh "$old" "$work/new" config.example.yaml
unset ALCHEMY_DISC ALCHEMY_MOCK ALCHEMY_COMPARE ALCHEMY_REPLACE ALCHEMY_CLICKS ALCHEMY_BROWSER
run=(python3 alchemy/smoke.py "$root/bin/4xlabs-alchemy" "$root/share/4xlabs-alchemy/public" "$presets")
ALCHEMY_CLICKS=1 ALCHEMY_MIXED=0 "${run[@]}"
ALCHEMY_CLICKS=1 ALCHEMY_MIXED=1 "${run[@]}"
ALCHEMY_BROWSER=1 ALCHEMY_COMPARE=4Xmovie "${run[@]}"
ALCHEMY_MOCK=1 ALCHEMY_COMPARE=4Xseries "${run[@]}"
ALCHEMY_DISC="$iso" "${run[@]}"
ALCHEMY_CLICKS=1 ALCHEMY_MIXED=0 ALCHEMY_DISC="$iso" "${run[@]}"
ALCHEMY_REPLACE=mkv "${run[@]}"
ALCHEMY_REPLACE=mp4 "${run[@]}"
printf 'OK candidate tree %s\n' "$rev"
