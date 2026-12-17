#!/usr/bin/env bash
# Disposable container checks for 4Xlabs Alchemy Docker image (non-root 1000:1000 and 1026:100).
set -euo pipefail
cd "$(dirname "$0")/.."

tag=${1:-4xlabs-alchemy:0.1.0-beta.1}
tree=$(git rev-parse --verify "${2:-HEAD}^{tree}")

[[ -z ${DOCKER_HOST:-} && $(docker context inspect --format '{{.Endpoints.docker.Host}}') == unix:///var/run/docker.sock ]]

suffix=$$
c1="alchemy-check-1000-$suffix"
c2="alchemy-check-1026-$suffix"
v1_cfg="alchemy-check-cfg1-$suffix"
v1_data="alchemy-check-data1-$suffix"
v2_cfg="alchemy-check-cfg2-$suffix"
v2_data="alchemy-check-data2-$suffix"

cleanup() {
    docker rm -f "$c1" "$c2" >/dev/null 2>&1 || true
    docker volume rm -f "$v1_cfg" "$v1_data" "$v2_cfg" "$v2_data" >/dev/null 2>&1 || true
}
trap cleanup EXIT

test "$(docker image inspect --format '{{.Config.User}}' "$tag")" = "1000:1000"
test "$(docker run --rm --entrypoint cat "$tag" /usr/share/4xlabs-alchemy/SOURCE_TREE)" = "$tree"
docker run --rm --entrypoint sh "$tag" -ec '
    test -s /usr/share/licenses/4xlabs-alchemy/THIRD-PARTY.txt
    test -s /usr/share/licenses/4xlabs-alchemy/LGPL-2.1-only.txt
    ldd /usr/bin/alchemy-bd | grep -F "libbluray.so."
    if ldd /usr/bin/alchemy-bd | grep -F "not found"; then exit 1; fi
    rc=0
    /usr/bin/alchemy-bd >/dev/null 2>&1 || rc=$?
    test "$rc" = 1
'

test "$(docker run --rm "$tag" --version)" = "4xlabs-alchemy 0.1.0-beta.1"
docker run --rm "$tag" doctor

check_http() {
    local port=$1 expected_hash=$2
    python3 - "$port" "$expected_hash" <<'PY'
import hashlib, json, sys, time, urllib.request
port, expected_hash = sys.argv[1], sys.argv[2]
base = f"http://127.0.0.1:{port}"
deadline = time.monotonic() + 30
last_err = None
while time.monotonic() < deadline:
    try:
        with urllib.request.urlopen(base + "/api/status", timeout=3) as r:
            status = json.loads(r.read().decode())
        if status.get("pipeline") == "idle":
            break
    except Exception as e:
        last_err = e
    time.sleep(0.25)
else:
    raise SystemExit(f"Timeout waiting for {base}/api/status: {last_err}")

with urllib.request.urlopen(base + "/api/autostart", timeout=5) as r:
    autostart = json.loads(r.read().decode())
assert autostart.get("available") is False, autostart

with urllib.request.urlopen(base + "/", timeout=5) as r:
    body = r.read()
assert hashlib.sha256(body).hexdigest() == expected_hash
PY
}

expected_hash=$(docker run --rm --entrypoint sha256sum "$tag" /usr/share/4xlabs-alchemy/public/index.html | awk '{print $1}')

docker volume create "$v1_cfg" >/dev/null
docker volume create "$v1_data" >/dev/null
docker run --rm --entrypoint sh -v "$v1_cfg:/config" -v "$v1_data:/data" --user 0:0 "$tag" -ec 'chown 1000:1000 /config /data'
docker run -d --name "$c1" --user 1000:1000 \
    -p 127.0.0.1:18131:18131 -e ALCHEMY_PORT=18131 \
    -v "$v1_cfg:/config" -v "$v1_data:/data" "$tag" >/dev/null
check_http 18131 "$expected_hash"
docker exec "$c1" sh -ec '
    test "$(id -u)" = 1000
    test "$(stat -c "%a %u:%g" /config/config/4xlabs-alchemy)" = "700 1000:1000"
    test "$(stat -c "%a %u:%g" /config/config/4xlabs-alchemy/config.json)" = "600 1000:1000"
    test -s /config/data/4xlabs-alchemy/presets.json
    test -d /data/Entrada/radarr
'
docker restart "$c1" >/dev/null
check_http 18131 "$expected_hash"

docker volume create "$v2_cfg" >/dev/null
docker volume create "$v2_data" >/dev/null
docker run --rm --entrypoint sh -v "$v2_cfg:/mnt/config" -v "$v2_data:/mnt/data" --user 0:0 "$tag" -ec 'chown 1026:100 /mnt/config /mnt/data'
docker run -d --name "$c2" --user 1026:100 \
    -p 127.0.0.1:18132:18132 -e ALCHEMY_PORT=18132 \
    -v "$v2_cfg:/config:nocopy" -v "$v2_data:/data:nocopy" "$tag" >/dev/null
check_http 18132 "$expected_hash"
docker exec "$c2" sh -ec '
    test "$(id -u)" = 1026
    test "$(stat -c "%a %u:%g" /config/config/4xlabs-alchemy/config.json)" = "600 1026:100"
    test "$(stat -c "%u:%g" /config/data/4xlabs-alchemy/presets.json)" = "1026:100"
'

printf 'OK Docker (%s): non-root 1000:1000 + 1026:100, doctor, web, restart; tree %s\n' "$tag" "$tree"
