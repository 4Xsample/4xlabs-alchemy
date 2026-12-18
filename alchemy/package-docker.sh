#!/usr/bin/env bash
# Build an Alpine Linux OCI image for 4Xlabs Alchemy, entirely from Git.
set -euo pipefail
cd "$(dirname "$0")/.."

rev=$(git rev-parse --verify "${1:-HEAD}^{tree}")
tag=${2:-4xlabs-alchemy:0.1.0-beta.1}

[[ -z ${DOCKER_HOST:-} && $(docker context inspect --format '{{.Endpoints.docker.Host}}') == unix:///var/run/docker.sock ]]
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
git archive "$rev" alchemy Pipboy-Transfer LICENSE .dockerignore | tar -xf - -C "$work"

builder_home=$HOME
export CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}" RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.rustup}"

if [[ -f /usr/share/licenses/spdx/LGPL-2.1-only.txt ]]; then
    cp /usr/share/licenses/spdx/LGPL-2.1-only.txt "$work/alchemy/LGPL-2.1-only.txt"
fi

(
    cd "$work/alchemy"
    cargo vendor --locked "$work/alchemy/vendor" >/dev/null
    mkdir -p .cargo
    cat > .cargo/config.toml <<'EOF'
[source.crates-io]
replace-with = "vendored-sources"

[source.vendored-sources]
directory = "/src/alchemy/vendor"
EOF
)

docker build --platform linux/amd64 \
    --build-arg "SOURCE_TREE=$rev" \
    -f "$work/alchemy/Dockerfile" \
    -t "$tag" \
    "$work"

if ! docker run --rm --entrypoint cat "$tag" /usr/bin/4xlabs-alchemy /usr/bin/alchemy-bd | python3 -c '
import os, sys
payload = sys.stdin.buffer.read()
if any(os.fsencode(path) in payload for path in sys.argv[1:] if path and path != "/"):
    sys.exit("Private build path in image")' "$builder_home" "$work" "$CARGO_HOME"; then exit 1; fi

size=$(docker image inspect --format '{{.Size}}' "$tag" | awk '{printf "%.1f MiB", $1 / 1048576}')
printf 'OK built image %s (%s, tree %s)\n' "$tag" "$size" "$rev"
