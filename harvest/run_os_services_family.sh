#!/bin/sh
# Host driver for an OS-SERVICES / system-configuration landscape snapshot (2-R49).
# usage: run_os_services_family.sh <family> <image> <snapshot-dir> [docker run opts...]
#   e.g. run_os_services_family.sh ubuntu ubuntu:26.04 data/operating-system/ubuntu-26.04-arm64-2026-12-25
#        run_os_services_family.sh nixos nixos/nix  data/operating-system/nixos-system-26.11-arm64-2026-12-25 --memory 8g
# Container I/O goes through docker cp (bind mounts are empty on the colima host, protocol 22).
set -eu
FAM=$1; IMG=$2; SNAP=$3; shift 3
DOCKER_OPTS=${*:-}
H=$(cd "$(dirname "$0")" && pwd)
NAME=osh-$FAM
LOG=$SNAP/servicelog
mkdir -p "$LOG"

echo "== os-services $FAM ($IMG) -> $SNAP"
docker rm -f "$NAME" >/dev/null 2>&1 || true
# shellcheck disable=SC2086
docker run -d --name "$NAME" $DOCKER_OPTS "$IMG" sleep 3600 >/dev/null
docker exec "$NAME" mkdir -p /out/raw
docker cp "$H/os_services_in_container.sh" "$NAME:/harvest.sh"
docker exec "$NAME" sh /harvest.sh "$FAM" >"$LOG/container.log" 2>&1 || echo "capture rc=$? (see $LOG/container.log)"
rm -rf "$SNAP/raw"
docker cp "$NAME:/out/raw" "$SNAP/raw"
docker inspect "$IMG" >"$SNAP/image.inspect.json" 2>/dev/null || true
docker inspect -f '{{.Id}} {{.RepoDigests}}' "$IMG" >"$SNAP/_image.txt" 2>/dev/null || true
docker rm -f "$NAME" >/dev/null
echo "== capture done: $(du -sh "$SNAP/raw" | cut -f1)"
