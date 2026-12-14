#!/usr/bin/env bash
# Disposable local Arch container. No host configuration, service or media mounts.
set -euo pipefail
cd "$(dirname "$0")/.."
pkg=$(realpath "$1")
tree=$(git rev-parse --verify "${2:-HEAD}^{tree}")
image=archlinux@sha256:7ce4d7b3fadf988721f261c0905557907eaa30f6edc3ada279b0515cdfe567bc
[[ -f $pkg && $pkg == *.pkg.tar.zst && $pkg != *,* ]]
[[ -z ${DOCKER_HOST:-} && $(docker context inspect --format '{{.Endpoints.docker.Host}}') == unix:///var/run/docker.sock ]]
[[ $(bsdtar -xOf "$pkg" usr/share/4xlabs-alchemy/SOURCE_TREE) == "$tree" ]]
docker run --rm -i --platform linux/amd64 --mount "type=bind,src=$pkg,dst=/candidate.pkg.tar.zst,readonly" "$image" bash -seu -- "$tree" <<'ARCH'
set -o pipefail
app=4xlabs-alchemy
if pacman -Q "$app" 2>/dev/null || pacman -Q ffmpeg 2>/dev/null; then exit 1; fi
pacman -Syu --noconfirm --noprogressbar
pacman -U --noconfirm --noprogressbar /candidate.pkg.tar.zst
pacman -Q "$app" ffmpeg
pacman -Qkk "$app"
ldd /usr/bin/alchemy-bd | grep -F 'libbluray.so' | grep -F ' => /'
test "$(</usr/share/$app/SOURCE_TREE)" = "$1"
test -s /usr/share/licenses/$app/THIRD-PARTY.txt
install -d -o 1000 -g 1000 -m 700 /lab
setpriv --reuid=1000 --regid=1000 --clear-groups --no-new-privs env -i PATH=/usr/bin HOME=/lab XDG_STATE_HOME=/lab/state bash -seu <<'USER'
cd "$HOME"
test "$(id -u)" = 1000
4xlabs-alchemy --version
4xlabs-alchemy doctor
4xlabs-alchemy paths | grep -Fx 'STATE: /lab/state/4xlabs-alchemy'
touch .alchemy-test
client=/usr/share/4xlabs-alchemy/public
4xlabs-alchemy web "$HOME" "$client" 0 >address &
pid=$!
trap 'kill "$pid" 2>/dev/null || true' EXIT
for i in {1..100}; do test -s address && break; sleep .1; done
base=$(<address)
[[ $base =~ ^http://127\.0\.0\.1:[0-9]+$ ]]
curl -fsS --max-time 10 "$base/" -o index
test "$(sha256sum <index)" = "$(sha256sum <"$client/index.html")"
curl -fsS --max-time 10 "$base/api/status" | grep -o '"pipeline":"idle"'
USER
pacman -R --noconfirm "$app"
if pacman -Q "$app" 2>/dev/null; then exit 1; fi
for path in /usr/bin/{4xlabs-alchemy,alchemy-bd} /usr/share/{,licenses/,doc/}4xlabs-alchemy; do test ! -e "$path"; done
test -f /lab/.alchemy-test
printf 'OK Arch: install, doctor, user web, remove; tree %s\n' "$1"
ARCH
