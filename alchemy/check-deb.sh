#!/usr/bin/env bash
# Disposable Ubuntu 26.04 container check for .deb package. No host config or media mounts.
set -euo pipefail
cd "$(dirname "$0")/.."
pkg=$(realpath "$1")
tree=$(git rev-parse --verify "${2:-HEAD}^{tree}")
image=ubuntu@sha256:a8417def3fc37c2d8cf513fe69ef871d415a45a27847779fae461c5047710edd
[[ -f $pkg && $pkg == *.deb && $pkg != *,* ]]
[[ -z ${DOCKER_HOST:-} && $(docker context inspect --format '{{.Endpoints.docker.Host}}') == unix:///var/run/docker.sock ]]
[[ $(bsdtar -xOf "$pkg" 'data.tar*' | bsdtar -xOf - ./usr/share/4xlabs-alchemy/SOURCE_TREE) == "$tree" ]]

docker run --rm -i --platform linux/amd64 --mount "type=bind,src=$pkg,dst=/candidate.deb,readonly" "$image" bash -seu -- "$tree" <<'UBUNTU'
set -o pipefail
export DEBIAN_FRONTEND=noninteractive
app=4xlabs-alchemy
if dpkg-query -W "$app" 2>/dev/null || dpkg-query -W ffmpeg 2>/dev/null; then exit 1; fi
apt-get update -qq
apt-get install -y -qq /candidate.deb >/dev/null
dpkg-query -s "$app" >/dev/null
dpkg-query -s ffmpeg >/dev/null
ldd /usr/bin/alchemy-bd | grep -F '/lib/4xlabs-alchemy/libbluray.so.4'
if ldd /usr/bin/alchemy-bd | grep -F 'not found'; then exit 1; fi
if ldd /usr/lib/4xlabs-alchemy/libbluray.so.4 | grep -F 'not found'; then exit 1; fi
rc=0
/usr/bin/alchemy-bd >/dev/null 2>&1 || rc=$?
test "$rc" = 1
test "$(</usr/share/$app/SOURCE_TREE)" = "$1"
test -s /usr/share/licenses/$app/THIRD-PARTY.txt
test -s /usr/share/licenses/$app/LGPL-2.1-only.txt

install -d -o 1000 -g 1000 -m 700 /lab
setpriv --reuid=1000 --regid=1000 --clear-groups --no-new-privs env -i PATH=/usr/bin HOME=/lab XDG_STATE_HOME=/lab/state bash -seu <<'USER'
cd "$HOME"
test "$(id -u)" = 1000
4xlabs-alchemy --version | grep -Fx '4xlabs-alchemy 0.1.0-beta.1'
4xlabs-alchemy-service init "$HOME/Beta 1"
unit="$HOME/.config/systemd/user/4xlabs-alchemy.service"
grep -F '/usr/bin/4xlabs-alchemy-service' "$unit"
test ! -d "$HOME/.local/share/4xlabs-alchemy/pilot/usr"
if 4xlabs-alchemy-service init "$HOME/Second"; then exit 1; fi
test "$(sha256sum </usr/share/4xlabs-alchemy/presets.json)" = "$(sha256sum <"$HOME/.local/share/4xlabs-alchemy/presets.json")"
4xlabs-alchemy doctor
4xlabs-alchemy paths | grep -Fx 'STATE: /lab/state/4xlabs-alchemy'
cd "$HOME/Beta 1"
client=/usr/share/4xlabs-alchemy/public
4xlabs-alchemy web "$PWD" "$client" 0 >address &
pid=$!
trap 'kill "$pid" 2>/dev/null || true' EXIT
for i in {1..100}; do test -s address && break; sleep .1; done
base=$(<address)
[[ $base =~ ^http://127\.0\.0\.1:[0-9]+$ ]]
python3 - "$base" "$client/index.html" <<'PY'
import hashlib, sys, urllib.request
base, idx = sys.argv[1], sys.argv[2]
with urllib.request.urlopen(base + '/', timeout=10) as r:
    body = r.read()
assert hashlib.sha256(body).hexdigest() == hashlib.sha256(open(idx, 'rb').read()).hexdigest()
with urllib.request.urlopen(base + '/api/status', timeout=10) as r:
    status = r.read().decode()
assert '"pipeline":"idle"' in status
PY
USER

apt-get remove -y -qq "$app" >/dev/null
if dpkg-query -W -f='${Status}\n' "$app" 2>/dev/null | grep -q 'install ok installed'; then exit 1; fi
for path in /usr/bin/{4xlabs-alchemy,alchemy-bd,4xlabs-alchemy-service} /usr/lib/4xlabs-alchemy /usr/share/{,licenses/,doc/}4xlabs-alchemy; do test ! -e "$path"; done
test -f '/lab/Beta 1/.alchemy-test'
test -f /lab/.config/4xlabs-alchemy/config.json
printf 'OK Ubuntu 26.04: install, doctor, user web, remove; tree %s\n' "$1"
UBUNTU
