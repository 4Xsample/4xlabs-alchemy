#!/usr/bin/env bash
# Build only from a named Git tree, never from operator data or an old dist/.
set -euo pipefail
cd "$(dirname "$0")/.."
rev=$(git rev-parse --verify "${1:-HEAD}^{tree}")
out=$(realpath -m "${2:-dist}")
mkdir -p "$out"
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
mkdir "$tmp/transmutator"
git archive "$rev" Pipboy-Transfer | tar -x -C "$tmp"
(
    cd "$tmp/Pipboy-Transfer"
    npm ci --no-audit --no-fund
    npm run check
    npm run build
    test -s dist/public/index.html
)
app="$tmp/transmutator"
git archive "$rev" src LICENSE config.example.yaml setup_venv.sh run_web.sh \
    requirements.lock.txt requirements-web.lock.txt requirements-dev.lock.txt \
    docs/guides/install-and-run.md docs/screenshots/01-web-home.png | tar -x -C "$app"
mkdir -p "$app/Pipboy-Transfer/dist"
cp -R "$tmp/Pipboy-Transfer/dist/public" "$app/Pipboy-Transfer/dist/"
printf '%s\n' "$rev" > "$app/SOURCE_TREE"
name="transmutator-web-$rev.tar.gz"
tar --sort=name --mtime=@0 --owner=0 --group=0 --numeric-owner -C "$tmp" -czf "$tmp/$name" transmutator
mv "$tmp/$name" "$out/"
(cd "$out" && sha256sum "$name" > "$name.sha256" && sha256sum -c "$name.sha256")
