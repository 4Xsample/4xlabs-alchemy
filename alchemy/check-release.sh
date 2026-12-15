#!/usr/bin/env bash
set -euo pipefail
script=$(realpath "$(dirname "$0")/release.sh")
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
touch "$tmp/.alchemy-test"
export HOME="$tmp" XDG_CONFIG_HOME="$tmp/config" XDG_DATA_HOME="$tmp/data" XDG_STATE_HOME="$tmp/state"
source_tree() {
    local marker="$1/usr/share/4xlabs-alchemy/SOURCE_TREE"
    if [[ ! -e $marker ]]; then marker="$1/usr/share/doc/4xlabs-alchemy/SOURCE_TREE"; fi
    local id
    id=$(<"$marker")
    [[ $id =~ ^[0-9a-f]{40}$ ]] || return 1
    printf '%s' "$id"
}
for path in "$1" "$2"; do
    tree=$(source_tree "$path")
    mkdir -p "$tmp/releases/$tree"
    cp -a "$path/usr" "$tmp/releases/$tree/"
done
a=$(source_tree "$1")
b=$(source_tree "$2")
test "$a" != "$b"
for tree in "$a" "$b" "$a"; do
    bash "$script" "$tmp" "$tree"
    test "$(readlink "$tmp/current")" = "releases/$tree"
done
if bash "$script" "$tmp" invalid 2>/dev/null; then exit 1; fi
test "$(readlink "$tmp/current")" = "releases/$a"
export XDG_CONFIG_HOME="$tmp/profiles/$a/config"
"$tmp/current/usr/bin/4xlabs-alchemy" import-config "$3"
if "$tmp/current/usr/bin/4xlabs-alchemy" import-config "$3" 2>/dev/null; then exit 1; fi
printf 'OK A → B → A, invalid target and duplicate import rejected\n'
