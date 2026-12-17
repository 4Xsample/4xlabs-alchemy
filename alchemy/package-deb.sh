#!/usr/bin/env bash
# Build an uninstalled Kubuntu 26.04 (Ubuntu 26.04 amd64) .deb candidate, entirely from Git.
set -euo pipefail
cd "$(dirname "$0")/.."
rev=$(git rev-parse --verify "${1:-HEAD}^{tree}")
out=$(realpath -m "${2:-dist}")
image=ubuntu@sha256:a8417def3fc37c2d8cf513fe69ef871d415a45a27847779fae461c5047710edd
pkgver='0.1.0~beta1'
pkgrel=3
debname="4xlabs-alchemy_${pkgver}-${pkgrel}+ubuntu26.04_amd64.deb"
libbluray_ver=1.5.1
libbluray_url="https://code.videolan.org/videolan/libbluray/-/archive/${libbluray_ver}/libbluray-${libbluray_ver}.tar.bz2"
libbluray_sha256=0f415b559d7f074ba78db259f61c3c61458057263a0181aaafdee1856b0fb17f
libudfread_ver=1.2.0
libudfread_url="https://code.videolan.org/videolan/libudfread/-/archive/${libudfread_ver}/libudfread-${libudfread_ver}.tar.bz2"
libudfread_sha256=b7febc6c05af412d0dac20039a76438739986be9b22f8451a4babe69e06a2543

[[ -z ${DOCKER_HOST:-} && $(docker context inspect --format '{{.Endpoints.docker.Host}}') == unix:///var/run/docker.sock ]]
mkdir -p "$out"
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
git archive "$rev" alchemy Pipboy-Transfer LICENSE | tar -xf - -C "$work"

curl -fsSL "$libbluray_url" -o "$work/libbluray-${libbluray_ver}.tar.bz2"
printf '%s  %s\n' "$libbluray_sha256" "$work/libbluray-${libbluray_ver}.tar.bz2" | sha256sum -c -
curl -fsSL "$libudfread_url" -o "$work/libudfread-${libudfread_ver}.tar.bz2"
printf '%s  %s\n' "$libudfread_sha256" "$work/libudfread-${libudfread_ver}.tar.bz2" | sha256sum -c -

builder_home=$HOME
export CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}" RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.rustup}"
export HOME="$work/home" XDG_CONFIG_HOME="$work/config" XDG_DATA_HOME="$work/data" XDG_STATE_HOME="$work/state"
mkdir -p "$HOME" "$work/staging" "$work/out"

(cd "$work/Pipboy-Transfer" && npm ci --no-audit --no-fund && npm run check && npm run build)
python3 "$work/alchemy/notices.py" "$work/Pipboy-Transfer" "$work/staging/THIRD-PARTY.txt"
cp -r "$work/Pipboy-Transfer/dist/public" "$work/staging/"
rm "$work/staging/public/client-licenses.json"
cp "$work/LICENSE" "$work/alchemy/README.md" "$work/alchemy/BETA.md" \
    "$work/alchemy/CREDITS.md" "$work/alchemy/presets.json" "$work/alchemy/pilot.sh" "$work/staging/"
if [[ -f /usr/share/licenses/spdx/LGPL-2.1-only.txt ]]; then
    cp /usr/share/licenses/spdx/LGPL-2.1-only.txt "$work/staging/"
fi
printf '%s\n' "$rev" > "$work/staging/SOURCE_TREE"

(
    cd "$work/alchemy"
    cargo vendor --locked "$work/vendor" >/dev/null
    mkdir -p .cargo
    cat > .cargo/config.toml <<'EOF'
[source.crates-io]
replace-with = "vendored-sources"

[source.vendored-sources]
directory = "/tmp/build/vendor"
EOF
)

chmod -R a+rX "$work"
chmod 777 "$work/out"

docker run --rm -i --platform linux/amd64 \
    --mount "type=bind,src=$work,dst=/src,readonly" \
    --mount "type=bind,src=$work/out,dst=/out" \
    "$image" bash -seu -- "$(id -u)" "$(id -g)" "$pkgver" "$pkgrel" "$debname" "$libbluray_ver" "$libudfread_ver" <<'UBUNTU'
set -o pipefail
host_uid=$1
host_gid=$2
pkgver=$3
pkgrel=$4
debname=$5
libbluray_ver=$6
libudfread_ver=$7
export DEBIAN_FRONTEND=noninteractive

apt-get update -qq
apt-get install -y -qq --no-install-recommends \
    rustc cargo gcc libc6-dev meson ninja-build pkg-config bzip2 ca-certificates dpkg-dev ffmpeg >/dev/null

mkdir -p /tmp/build
cp -a /src/alchemy /src/vendor /src/staging /tmp/build/
tar -xf "/src/libbluray-${libbluray_ver}.tar.bz2" -C /tmp/build
mkdir -p "/tmp/build/libbluray-${libbluray_ver}/contrib/libudfread"
tar -xf "/src/libudfread-${libudfread_ver}.tar.bz2" -C "/tmp/build/libbluray-${libbluray_ver}/contrib/libudfread" --strip-components=1

CFLAGS="-O2 -ffile-prefix-map=/tmp/build=/build" meson setup /tmp/build/lb-build "/tmp/build/libbluray-${libbluray_ver}" \
    --prefix=/usr --libdir=lib/4xlabs-alchemy --buildtype=release \
    -Ddefault_library=shared -Dbdj_jar=disabled -Dfontconfig=disabled \
    -Dfreetype=disabled -Dlibxml2=disabled -Dembed_udfread=true \
    --force-fallback-for=libudfread
ninja -C /tmp/build/lb-build
DESTDIR=/tmp/build/lb-inst ninja -C /tmp/build/lb-build install

cd /tmp/build/alchemy
cargo test --locked --offline -- --test-threads=1
export RUSTFLAGS="--remap-path-prefix=/tmp/build=/build"
cargo build --locked --offline --release

cc -O2 -Wall -Wextra -ffile-prefix-map=/tmp/build=/build \
    -I/tmp/build/lb-inst/usr/include /tmp/build/alchemy/reader.c \
    -L/tmp/build/lb-inst/usr/lib/4xlabs-alchemy \
    -Wl,-rpath,'$ORIGIN/../lib/4xlabs-alchemy' \
    -lbluray -o /tmp/build/staging/alchemy-bd
cp /tmp/build/alchemy/target/release/4xlabs-alchemy /tmp/build/staging/
if [[ ! -f /tmp/build/staging/LGPL-2.1-only.txt ]]; then
    cp /usr/share/common-licenses/LGPL-2.1 /tmp/build/staging/LGPL-2.1-only.txt
fi

root=/tmp/build/debroot
install -d -m 755 "$root/DEBIAN" "$root/usr/bin" "$root/usr/lib/4xlabs-alchemy" \
    "$root/usr/share/4xlabs-alchemy" "$root/usr/share/licenses/4xlabs-alchemy" "$root/usr/share/doc/4xlabs-alchemy"
install -m 755 /tmp/build/staging/alchemy-bd "$root/usr/bin/alchemy-bd"
install -m 755 /tmp/build/staging/4xlabs-alchemy "$root/usr/bin/4xlabs-alchemy"
install -m 755 /tmp/build/staging/pilot.sh "$root/usr/bin/4xlabs-alchemy-service"
cp -a /tmp/build/lb-inst/usr/lib/4xlabs-alchemy/libbluray.so.4* "$root/usr/lib/4xlabs-alchemy/"
install -m 644 -t "$root/usr/share/licenses/4xlabs-alchemy" \
    /tmp/build/staging/LICENSE /tmp/build/staging/THIRD-PARTY.txt \
    /tmp/build/staging/CREDITS.md /tmp/build/staging/LGPL-2.1-only.txt
install -m 644 -t "$root/usr/share/4xlabs-alchemy" \
    /tmp/build/staging/README.md /tmp/build/staging/SOURCE_TREE \
    /tmp/build/staging/presets.json /tmp/build/staging/BETA.md
cp -R /tmp/build/staging/public "$root/usr/share/4xlabs-alchemy/"

cat > "$root/usr/share/doc/4xlabs-alchemy/copyright" <<'EOF'
4Xlabs Alchemy · Media Processing Suite
Copyright (c) 2026 Jordi Rossell Ferrer (4Xsample) · MIT License

Vegeu els textos complets de llicència i avisos de tercers a:
/usr/share/licenses/4xlabs-alchemy/
EOF
chmod 644 "$root/usr/share/doc/4xlabs-alchemy/copyright"

cat > "$root/DEBIAN/control" <<EOF
Package: 4xlabs-alchemy
Version: ${pkgver}-${pkgrel}+ubuntu26.04
Section: video
Priority: optional
Architecture: amd64
Maintainer: 4Xlabs <noreply@4xsample.cat>
Depends: libc6 (>= 2.38), libgcc-s1, ffmpeg, bash, python3, util-linux, systemd
Description: 4Xlabs Alchemy · processament multimèdia, beta tancada 1
 Alchemy prepara pel·lícules, sèries i música per a una biblioteca multimèdia
 utilitzant FFmpeg, FFprobe i libbluray.
EOF
chmod 644 "$root/DEBIAN/control"

dpkg-deb --root-owner-group --build "$root" "/out/$debname" >/dev/null
chown "$host_uid:$host_gid" "/out/$debname"
UBUNTU

pkg="$work/out/$debname"
[[ -f $pkg ]]
if ! (bsdtar -xOf "$pkg" 'control.tar*' | bsdtar -xOf -; bsdtar -xOf "$pkg" 'data.tar*' | bsdtar -xOf -) | python3 -c '
import os, sys
payload = sys.stdin.buffer.read()
if any(os.fsencode(path) in payload for path in sys.argv[1:] if path and path != "/"):
    sys.exit("Private build path in package")' "$builder_home" "$work" "$CARGO_HOME"; then exit 1; fi
mv "$pkg" "$out/"
printf 'OK built %s\n' "$out/$debname"
