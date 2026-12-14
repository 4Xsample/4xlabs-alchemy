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
  run)
    root=$(<"$release/workspace")
    [[ -f $root/.alchemy-test && ! -e $root/.exclusive-synthetic ]]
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
    exec bwrap --die-with-parent --unshare-pid --unshare-ipc --clearenv --setenv ALCHEMY_TARGETS "$targets" "${mounts[@]}" --setenv ALCHEMY_SOURCES "$sources" \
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
