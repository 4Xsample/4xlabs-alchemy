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
# Only the disposable container trusts this short-lived lab key. Sign a copy.
work=$(mktemp -d)
cp /candidate.pkg.tar.zst "$work/lab.pkg.tar.zst"
cd "$work"
install -d -m 700 keys
gpg_lab=(gpg --homedir "$work/keys" --batch --no-options)
"${gpg_lab[@]}" --pinentry-mode loopback --passphrase '' --quick-generate-key 'Alchemy disposable test <lab@example.invalid>' ed25519 sign 1d
fingerprint=$("${gpg_lab[@]}" --with-colons --list-secret-keys | awk -F: '$1=="fpr" {print $10}')
[[ $fingerprint =~ ^[0-9A-F]{40}$ ]]
"${gpg_lab[@]}" --export "$fingerprint" >lab.gpg
"${gpg_lab[@]}" --local-user "$fingerprint" --detach-sign lab.pkg.tar.zst
gpgconf --homedir "$work/keys" --kill gpg-agent
# Enforce signatures even though the base image allows unsigned local packages.
awk '/^\[options\]/{print; print "LocalFileSigLevel = Required TrustedOnly"; next} !/^[[:space:]]*LocalFileSigLevel[[:space:]]*=/' /etc/pacman.conf >strict.conf
pacman-conf --config strict.conf LocalFileSigLevel | grep -Fx PackageRequired
pacman-conf --config strict.conf LocalFileSigLevel | grep -Fx PackageTrustedOnly
install_pkg() { LC_ALL=C pacman --config "$work/strict.conf" -U --noconfirm --noprogressbar "$work/$1"; }
reject() {
    if install_pkg "$1.pkg.tar.zst" >rejection.log 2>&1 || pacman -Q "$app" 2>/dev/null; then exit 1; fi
    grep -Ei 'signature|unknown trust|unknown public key|not signed' rejection.log
    printf 'OK rejected: %s\n' "$1"
}
cp lab.pkg.tar.zst unsigned.pkg.tar.zst
reject unsigned
pacman-key --init
pacman-key --add lab.gpg
reject lab
pacman-key --lsign-key "$fingerprint"
cp lab.pkg.tar.zst tampered.pkg.tar.zst
printf 'tamper' >>tampered.pkg.tar.zst
cp lab.pkg.tar.zst.sig tampered.pkg.tar.zst.sig
reject tampered
test "$(sha256sum <lab.pkg.tar.zst)" = "$(sha256sum </candidate.pkg.tar.zst)"
install_pkg lab.pkg.tar.zst
pacman -Qi "$app" | grep -E '^Validated By +: Signature$'
cd /
pacman -Q "$app" ffmpeg
pacman -Qkk "$app"
ldd /usr/bin/alchemy-bd | grep -F 'libbluray.so' | grep -F ' => /'
test "$(</usr/share/$app/SOURCE_TREE)" = "$1"
test -s /usr/share/licenses/$app/THIRD-PARTY.txt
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
curl -fsS --max-time 10 "$base/" -o index
test "$(sha256sum <index)" = "$(sha256sum <"$client/index.html")"
curl -fsS --max-time 10 "$base/api/status" | grep -o '"pipeline":"idle"'
USER
pacman -R --noconfirm "$app"
if pacman -Q "$app" 2>/dev/null; then exit 1; fi
for path in /usr/bin/{4xlabs-alchemy,alchemy-bd} /usr/share/{,licenses/,doc/}4xlabs-alchemy; do test ! -e "$path"; done
test -f '/lab/Beta 1/.alchemy-test'
test -f /lab/.config/4xlabs-alchemy/config.json
test ! -e /usr/bin/4xlabs-alchemy-service
printf 'OK Arch: install, doctor, user web, remove; tree %s\n' "$1"
ARCH
