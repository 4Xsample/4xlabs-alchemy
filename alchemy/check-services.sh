#!/usr/bin/env bash
# Real, disposable services. No host network, user profile or media during tests.
set -euo pipefail
cd "$(dirname "$0")/.."
pkg=$(realpath "$1")
presets=$(realpath "$2")
[[ -f $pkg && $pkg == *.pkg.tar.zst && $pkg != *,* && -f $presets ]]
[[ -z ${DOCKER_HOST:-} && $(docker context inspect --format '{{.Endpoints.docker.Host}}') == unix:///var/run/docker.sock ]]
image=archlinux@sha256:7ce4d7b3fadf988721f261c0905557907eaa30f6edc3ada279b0515cdfe567bc
box=$(docker run --rm -d --mount "type=bind,src=$pkg,dst=/app.pkg.tar.zst,readonly" "$image" sleep 1200)
trap 'docker rm -f "$box" >/dev/null' EXIT
docker exec "$box" bash -ec '
    pacman -Syu --needed --noconfirm --noprogressbar qbittorrent-nox python icu sqlite libxml2 libmediainfo >/dev/null
    pacman -U --noconfirm --noprogressbar /app.pkg.tar.zst >/dev/null
    install -d -o 1000 -g 1000 -m 700 /lab
    pacman -Q qbittorrent-nox 4xlabs-alchemy
    cat /usr/share/4xlabs-alchemy/SOURCE_TREE'
docker network disconnect bridge "$box"
[[ $(docker inspect -f '{{json .NetworkSettings.Networks}}' "$box") == '{}' ]]
lab=(docker exec -i -u 1000:1000 -w /lab -e HOME=/lab "$box")
fetch() {
    curl --proto '=https' --proto-redir '=https' --max-time 180 -fsSL "https://github.com/$1/$1/releases/download/$2" |
        "${lab[@]}" bash -ec 'cat >bundle; printf "%s  bundle\n" "$1" | sha256sum -c -; bsdtar -xzf bundle; rm bundle' _ "$3"
}
fetch Radarr v7.0.3.10918/Radarr.master.7.0.3.10918.linux-core-x64.tar.gz 1737e72150ea991c8f224fcf529c419b7e6c567ba672cbf27a61f11c9a51fe8e
fetch Sonarr v4.0.20.3014/Sonarr.main.4.0.20.3014.linux-x64.tar.gz 1fc48544b5a3401b2fc3df8d0642c1e6a73a28e41a351169edd9cd8f54770db5
"${lab[@]}" bash -c 'cat >presets.json' <"$presets"
tar -C alchemy -cf - smoke.py real_services.py | "${lab[@]}" bsdtar -xf -
"${lab[@]}" env ALCHEMY_REAL_LAB=1 timeout 180 python smoke.py /usr/bin/4xlabs-alchemy /usr/share/4xlabs-alchemy/public /lab/presets.json
