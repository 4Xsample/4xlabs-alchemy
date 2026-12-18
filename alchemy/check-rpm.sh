#!/usr/bin/env bash
# Disposable Fedora container check for .rpm package (full ffmpeg or ffmpeg-free + freeworld).
set -euo pipefail
cd "$(dirname "$0")/.."
pkg=$(realpath "$1")
ver=${2:-44}
tree=$(git rev-parse --verify "${3:-HEAD}^{tree}")
mode=${4:-full}

case $ver in
    43) image=fedora@sha256:f01112b9a1f1d0504ad962d9adfa401425033f8ab067e0a821904ebdde5b8ca5 ;;
    44) image=fedora@sha256:15da97ed9aa94dd3d92c3925eb89520f6c80e07ea7ee24cba848d1f8b6912b3e ;;
    45) image=fedora@sha256:a7d72ba2745b100a3351087472e5ee7b2450af7cf331e7673007e3817612839c ;;
    *) printf 'Ús: %s PKG.rpm [43|44|45] [REV] [full|freeworld]\n' "$0" >&2; exit 2 ;;
esac
[[ $mode == full || $mode == freeworld ]]
[[ -f $pkg && $pkg == *.rpm && $pkg != *,* ]]
[[ -z ${DOCKER_HOST:-} && $(docker context inspect --format '{{.Endpoints.docker.Host}}') == unix:///var/run/docker.sock ]]
[[ $(bsdtar -xOf "$pkg" '*usr/share/4xlabs-alchemy/SOURCE_TREE') == "$tree" ]]

docker run --rm -i --platform linux/amd64 --mount "type=bind,src=$pkg,dst=/candidate.rpm,readonly" "$image" bash -seu -- "$tree" "$ver" "$mode" <<'FEDORA'
set -o pipefail
tree=$1
ver=$2
mode=$3
app=4xlabs-alchemy

if rpm -q "$app" >/dev/null 2>&1 || rpm -q ffmpeg >/dev/null 2>&1 || rpm -q ffmpeg-free >/dev/null 2>&1; then exit 1; fi

provides=$(rpm -qp --provides /candidate.rpm)
if printf '%s\n' "$provides" | grep -F 'libbluray.so' >/dev/null; then exit 1; fi

reqs=$(rpm -qp --requires /candidate.rpm)
printf '%s\n' "$reqs" | grep -Fx '/usr/bin/ffmpeg' >/dev/null
printf '%s\n' "$reqs" | grep -Fx '/usr/bin/ffprobe' >/dev/null
if printf '%s\n' "$reqs" | grep -Fx 'ffmpeg' >/dev/null; then exit 1; fi
if printf '%s\n' "$reqs" | grep -F 'libbluray.so' >/dev/null; then exit 1; fi

dnf install -q -y "https://mirrors.rpmfusion.org/free/fedora/rpmfusion-free-release-${ver}.noarch.rpm" >/dev/null
if [[ $mode == full ]]; then
    dnf install -q -y ffmpeg >/dev/null
else
    dnf install -q -y ffmpeg-free libavcodec-freeworld >/dev/null
fi
dnf install -q -y /candidate.rpm >/dev/null

rpm -q "$app" >/dev/null
rpm -V "$app"
ldd /usr/bin/alchemy-bd | grep -F '/lib/4xlabs-alchemy/libbluray.so.4'
if ldd /usr/bin/alchemy-bd | grep -F 'not found'; then exit 1; fi
if ldd /usr/lib/4xlabs-alchemy/libbluray.so.4 | grep -F 'not found'; then exit 1; fi
rc=0
/usr/bin/alchemy-bd >/dev/null 2>&1 || rc=$?
test "$rc" = 1
test "$(</usr/share/$app/SOURCE_TREE)" = "$tree"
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

dnf remove -q -y "$app" >/dev/null
if rpm -q "$app" >/dev/null 2>&1; then exit 1; fi
for path in /usr/bin/{4xlabs-alchemy,alchemy-bd,4xlabs-alchemy-service} /usr/lib/4xlabs-alchemy /usr/share/{,licenses/}4xlabs-alchemy; do test ! -e "$path"; done
test -f '/lab/Beta 1/.alchemy-test'
test -f /lab/.config/4xlabs-alchemy/config.json
printf 'OK Fedora %s (%s): install, doctor, user web, remove; tree %s\n' "$ver" "$mode" "$tree"
FEDORA
