#!/bin/sh
set -eu

export HOME="${HOME:-/config}"
export XDG_CONFIG_HOME="${XDG_CONFIG_HOME:-/config/config}"
export XDG_DATA_HOME="${XDG_DATA_HOME:-/config/data}"
export XDG_STATE_HOME="${XDG_STATE_HOME:-/config/state}"
export XDG_CACHE_HOME="${XDG_CACHE_HOME:-/config/cache}"
export ALCHEMY_PORT="${ALCHEMY_PORT:-1313}"
export ALCHEMY_ROOT="${ALCHEMY_ROOT:-/data}"
export ALCHEMY_SUPERVISED_LAN="${ALCHEMY_SUPERVISED_LAN:-1}"
export ALCHEMY_HOST_PATHS="${ALCHEMY_HOST_PATHS:-1}"

if [ $# -gt 0 ] && [ "$1" != "serve" ]; then
    case "$1" in
        doctor|--version|paths|import-presets|import-config|web)
            exec /usr/bin/4xlabs-alchemy "$@"
            ;;
        *)
            exec "$@"
            ;;
    esac
fi

if ! mkdir -p "$XDG_CONFIG_HOME" "$XDG_DATA_HOME" "$XDG_STATE_HOME" "$XDG_CACHE_HOME" 2>/dev/null; then
    printf 'Error: no es pot escriure als directoris XDG sota %s (UID actual: %s). Revisa els permisos del volum /config o executa amb --user UID:GID.\n' \
        "$HOME" "$(id -u)" >&2
    exit 1
fi

if [ ! -f "$XDG_DATA_HOME/4xlabs-alchemy/presets.json" ]; then
    /usr/bin/4xlabs-alchemy import-presets /usr/share/4xlabs-alchemy/presets.json
fi

if [ ! -f "$ALCHEMY_ROOT/.alchemy-test" ]; then
    if ! touch "$ALCHEMY_ROOT/.alchemy-test" 2>/dev/null; then
        printf 'Error: no es pot crear %s/.alchemy-test (UID actual: %s). Revisa els permisos del volum /data.\n' \
            "$ALCHEMY_ROOT" "$(id -u)" >&2
        exit 1
    fi
fi

if [ ! -f "$XDG_CONFIG_HOME/4xlabs-alchemy/config.json" ]; then
    if [ -w "$ALCHEMY_ROOT" ]; then
        for phase in Entrada Treball Lliurament; do
            for cat in radarr tv-sonarr lidarr; do
                mkdir -p "$ALCHEMY_ROOT/$phase/$cat"
            done
        done
    fi
    (
        umask 077
        mkdir -p "$XDG_CONFIG_HOME/4xlabs-alchemy"
        chmod 700 "$XDG_CONFIG_HOME/4xlabs-alchemy"
        cat > "$XDG_CONFIG_HOME/4xlabs-alchemy/config.json" <<EOF
{
  "paths": {
    "torrent_base": "${ALCHEMY_ROOT}/Entrada",
    "tmp_staging": "${ALCHEMY_ROOT}/Treball",
    "plex_destination": "${ALCHEMY_ROOT}/Lliurament"
  },
  "local_staging": false
}
EOF
    )
fi

cd "$ALCHEMY_ROOT"
exec /usr/bin/4xlabs-alchemy web "$ALCHEMY_ROOT" /usr/share/4xlabs-alchemy/public "$ALCHEMY_PORT"
