#!/usr/bin/env bash
# Atomic local selector for already verified, extracted laboratory releases.
set -euo pipefail
umask 077
if [[ $# != 2 || $1 != /* || $1 == / || ! $2 =~ ^[0-9a-f]{40}$ ]]; then
    printf 'Ús: release.sh /arrel/absoluta SHA_ARBRE\n' >&2
    exit 2
fi
cd "$1"
test -f .alchemy-test
test ! -L releases
test ! -L "releases/$2"
exec 9>.release-lock
flock -n 9
release="releases/$2"
marker="$release/usr/share/4xlabs-alchemy/SOURCE_TREE"
if [[ ! -e $marker ]]; then marker="$release/usr/share/doc/4xlabs-alchemy/SOURCE_TREE"; fi
test "$(<"$marker")" = "$2"
test -s "$release/usr/share/4xlabs-alchemy/public/index.html"
"$release/usr/bin/4xlabs-alchemy" doctor
if [[ -e current && ! -L current ]]; then exit 1; fi
mkdir -p "profiles/$2"
tmp=$(mktemp -d .release.XXXXXXXX)
trap 'rm -rf -- "$tmp"' EXIT
ln -s "$release" "$tmp/next"
mv -Tf "$tmp/next" current
printf 'Arbre actiu per a la pròxima arrencada manual: %s\n' "$2"
