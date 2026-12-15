#!/usr/bin/env bash
# Build an uninstalled Arch x86-64 candidate, entirely from Git.
set -euo pipefail
cd "$(dirname "$0")/.."
rev=$(git rev-parse --verify "${1:-HEAD}^{tree}")
out=$(realpath -m "${2:-dist}")
mkdir -p "$out"
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
git archive "$rev" alchemy Pipboy-Transfer LICENSE | tar -xf - -C "$work"
cd "$work"
builder_home=$HOME
export CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}" RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.rustup}"
export HOME="$work/home" XDG_CONFIG_HOME="$work/config" XDG_DATA_HOME="$work/data" XDG_STATE_HOME="$work/state"
mkdir -p "$HOME"
(cd Pipboy-Transfer && npm ci --no-audit --no-fund && npm run check && npm run build)
(
    cd alchemy
    # Several integration tests launch external encoders and process groups.
    cargo test --locked -- --test-threads=1
    export RUSTFLAGS="--remap-path-prefix=$CARGO_HOME=/cargo"
    cargo build --locked --release
)
target=${CARGO_TARGET_DIR:-$work/alchemy/target}
mkdir -p pkg
cc -O2 -Wall -Wextra alchemy/reader.c -lbluray -o pkg/alchemy-bd
cp "$target/release/4xlabs-alchemy" pkg/
cp -r Pipboy-Transfer/dist/public pkg/
cp LICENSE alchemy/{README.md,BETA.md,CREDITS.md,presets.json,pilot.sh} pkg/
cp /usr/share/licenses/spdx/LGPL-2.1-only.txt pkg/
python3 alchemy/notices.py Pipboy-Transfer pkg/THIRD-PARTY.txt
rm pkg/public/client-licenses.json
printf '%s\n' "$rev" > pkg/SOURCE_TREE
cp alchemy/PKGBUILD pkg/
cd pkg
# makepkg records its real working directory. Use stable paths without host HOME.
mkdir "$work/artifacts"
bwrap --die-with-parent --unshare-net --unshare-ipc --unshare-pid --clearenv \
    --ro-bind /usr /usr --ro-bind /etc /etc --symlink usr/bin /bin --symlink usr/bin /sbin \
    --symlink usr/lib /lib --symlink usr/lib /lib64 --proc /proc --dev /dev --tmpfs /tmp \
    --ro-bind /var/lib/pacman /var/lib/pacman \
    --bind "$work/pkg" /build --bind "$work/artifacts" /packages --chdir /build \
    --setenv PATH /usr/bin --setenv HOME /tmp --setenv PKGDEST /packages --setenv LC_ALL C \
    makepkg --nodeps --noconfirm --cleanbuild --nosign
packages=("$work"/artifacts/*.pkg.tar.zst)
[[ ${#packages[@]} == 1 && -f ${packages[0]} ]]
bsdtar -xOf "${packages[0]}" .BUILDINFO | grep -E '^installed = pacman-' >/dev/null
if ! bsdtar -xOf "${packages[0]}" | python3 -c '
import os, sys
payload = sys.stdin.buffer.read()
if any(os.fsencode(path) in payload for path in sys.argv[1:] if path and path != "/"):
    sys.exit("Private build path in package")' "$builder_home" "$work" "$CARGO_HOME"; then exit 1; fi
mv "${packages[0]}" "$out/"
