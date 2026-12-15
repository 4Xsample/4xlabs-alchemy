#!/usr/bin/env bash
# Independent user pilot on Arch. No changes to the legacy application.
set -euo pipefail
umask 077
app=4xlabs-alchemy
xdg() { if [[ $1 = /* ]]; then printf '%s' "$1"; else printf '%s' "$HOME/$2"; fi; }
config=$(xdg "${XDG_CONFIG_HOME:-}" .config)
data=$(xdg "${XDG_DATA_HOME:-}" .local/share)
state=$(xdg "${XDG_STATE_HOME:-}" .local/state)
unit=$config/systemd/user/$app.service
release=$data/$app/pilot
bin=$release/usr/bin/$app
web=$release/usr/share/$app/public
case ${1:-} in
  prepare)
    # Arguments: extracted verified package, preset file, NEW workspace, tree ID.
    src=$(realpath "$2")
    root=$(realpath -m "$4")
    [[ $5 =~ ^[0-9a-f]{40}$ && $(<"$src/usr/share/$app/SOURCE_TREE") == "$5" ]]
    [[ -f $3 && -x $src/usr/bin/$app && -x $src/usr/bin/alchemy-bd && -s $src/usr/share/$app/public/index.html ]]
    for p in "$config/$app" "$data/$app" "$state/$app" "$unit" "$root"; do
      if [[ -e $p || -L $p ]]; then printf 'Ja existeix: %s\n' "$p" >&2; exit 1; fi
    done
    command -v bwrap >/dev/null
    "$src/usr/bin/$app" doctor
    mkdir -p "$release" "$config/$app" "$state/$app" "$(dirname "$unit")"
    cp -R "$src/usr" "$release/"
    install -m 700 "$0" "$release/pilot.sh"
    "$bin" import-presets "$3"
    mkdir -p "$root"/{Entrada,Treball,Lliurament}/{radarr,tv-sonarr,lidarr}
    touch "$root/.alchemy-test"
    printf '%s\n' "$root" >"$release/workspace"
    python3 - "$root" "$config/$app/config.json" <<'PY'
import json, sys
from pathlib import Path
paths = dict(zip(('torrent_base','tmp_staging','plex_destination'),
                 (str(Path(sys.argv[1])/d) for d in ('Entrada','Treball','Lliurament'))))
with open(sys.argv[2], 'x') as out:
    json.dump({'paths':paths}, out, indent=2)
PY
    python3 - "$unit" "$release/pilot.sh" <<'PY'
import sys
from pathlib import Path
script = sys.argv[2]
if any(c in script for c in '\n\r"\\$%'):
    raise SystemExit('Ruta no admesa per systemd')
with Path(sys.argv[1]).open('x') as out:
    out.write(f"""[Unit]
Description=4Xlabs Alchemy · Alfa supervisada

[Service]
Type=exec
ExecStart=/usr/bin/bash "{script}" run
UMask=0077
KillMode=control-group
TimeoutStopSec=30
Restart=on-failure
RestartSec=5
NoNewPrivileges=yes
Nice=5

[Install]
WantedBy=default.target
""")
PY
    ;;
  wait-mounts)
    # A bind made too early would keep showing the empty mount point after boot.
    python3 - "$config/$app" <<'PY'
import json, subprocess, sys, time
from pathlib import Path
conf = Path(sys.argv[1])
roots = []
for name in ('sources', 'targets'):
    file = conf / name
    if file.exists():
        roots.extend(Path(p) for p in file.read_text().splitlines() if p.startswith('/'))
if roots:
    table = subprocess.run(['findmnt','--fstab','--json','--output','TARGET'], capture_output=True)
    if table.returncode and Path('/etc/fstab').exists() and any(line.strip() and not line.lstrip().startswith('#') for line in Path('/etc/fstab').read_text().splitlines()):
        raise SystemExit('No es pot consultar fstab')
    mounts = [Path(row['target']) for row in json.loads(table.stdout or b'{}').get('filesystems', []) if (row.get('target') or '').startswith('/')]
    required = {m for m in mounts if m != Path('/') and any(r.is_relative_to(m) for r in roots)}
    while True:
        live = {Path(line.split()[4].replace(r'\040',' ')) for line in Path('/proc/self/mountinfo').read_text().splitlines() if ' - autofs ' not in line}
        if all(r.is_dir() for r in roots) and required <= live:
            break
        print('Esperant els volums del pilot; reintent en 10 s', flush=True)
        time.sleep(10)
PY
    ;;
  control)
    exec python3 - "$2" <<'PY'
import json, os, socket, subprocess, sys
from pathlib import Path
unit = '4xlabs-alchemy.service'
path = Path(sys.argv[1])
path.unlink(missing_ok=True)
def system(*args):
    return subprocess.run(['systemctl','--user',*args,unit],stdout=subprocess.PIPE,text=True,timeout=6).stdout.strip()
with socket.socket(socket.AF_UNIX) as server:
    server.bind(str(path))
    server.listen(4)
    while True:
        conn,_ = server.accept()
        with conn:
            conn.settimeout(3)
            try:
                op=conn.recv(16)
                if op in (b'enable',b'disable'):
                    system(op.decode())
                state=system('is-enabled')
                linger=subprocess.check_output(['loginctl','show-user',str(os.getuid()),'-p','Linger','--value'],text=True,timeout=5).strip()=='yes'
                conn.sendall(json.dumps(dict(enabled=state=='enabled',linger=linger,available=state in ('enabled','disabled'))).encode())
            except (OSError,subprocess.SubprocessError):
                continue
PY
    ;;
  run)
    root=$(<"$release/workspace")
    [[ -f $root/.alchemy-test && ! -e $root/.exclusive-synthetic ]]
    bash "$0" wait-mounts
    socket=$state/$app/boot.sock
    rm -f -- "$socket"
    bash "$0" control "$socket" &
    helper=$!
    trap 'kill "$helper" 2>/dev/null || true' EXIT
    for _ in {1..100}; do [[ -S $socket ]] && break; sleep .03; done
    mounts=()
    sources=''
    if [[ -f $config/$app/sources ]]; then
      while IFS= read -r dir || [[ -n $dir ]]; do
        [[ -n $dir && $dir != *:* && $dir != / && -d $dir && $(realpath -- "$dir") == "$dir" ]] || continue
        mounts+=(--ro-bind "$dir" "$dir")
        sources+=${sources:+:}$dir
      done < "$config/$app/sources"
    fi
    targets=''
    if [[ -f $config/$app/targets ]]; then
      while IFS= read -r dir || [[ -n $dir ]]; do
        [[ -n $dir && $dir != *:* && $dir != / && -d $dir && $(realpath -- "$dir") == "$dir" ]] || continue
        mounts+=(--bind "$dir" "$dir")
        targets+=${targets:+:}$dir
      done < "$config/$app/targets"
    fi
    bwrap --die-with-parent --unshare-pid --unshare-ipc --clearenv --setenv ALCHEMY_BOOT_SOCKET "$socket" --setenv ALCHEMY_TARGETS "$targets" "${mounts[@]}" --setenv ALCHEMY_SOURCES "$sources" \
      --ro-bind /usr /usr --symlink usr/bin /bin --symlink usr/lib /lib --symlink usr/lib /lib64 \
      --proc /proc --dev /dev --tmpfs /tmp --ro-bind /etc /etc \
      --setenv HOME "$HOME" --setenv PATH /usr/bin --setenv ALCHEMY_SUPERVISED_LAN 1 \
      --setenv XDG_CONFIG_HOME "$config" --setenv XDG_DATA_HOME "$data" --setenv XDG_STATE_HOME "$state" \
      --ro-bind "$data/$app" "$data/$app" --bind "$config/$app" "$config/$app" --bind "$state/$app" "$state/$app" \
      --ro-bind "$root" "$root" --bind "$root/Treball" "$root/Treball" \
      --bind "$root/Lliurament" "$root/Lliurament" \
      --chdir "$root" "$bin" web "$root" "$web" 1313
    ;;
  *) printf 'pilot.sh prepare EXTRACT PRESETS NEW_ROOT SOURCE_TREE | run\n' >&2; exit 2;;
esac
