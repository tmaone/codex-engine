#!/bin/sh
# Host driver: run the in-container harvest for one family via docker cp (no bind mounts).
# usage: run_family.sh <family> <image> <owner> <snapshot-dir>
set -eu
FAM=$1; IMG=$2; OWNER=$3; SNAP=$4
H=$(cd "$(dirname "$0")" && pwd)
NAME=harv-$FAM
docker rm -f "$NAME" >/dev/null 2>&1 || true
docker run -d --name "$NAME" "$IMG" sleep 3600 >/dev/null
docker exec "$NAME" mkdir -p /harvest /out
docker cp "$H/in_container.sh" "$NAME:/harvest/in_container.sh"
docker cp "$H/prep-$FAM.sh" "$NAME:/harvest/prep.sh"
docker exec -e FAM="$FAM" -e OWNER="$OWNER" -e OUT=/out "$NAME" sh /harvest/in_container.sh
mkdir -p "$SNAP"
docker cp "$NAME:/out/raw" "$SNAP/raw"
docker rm -f "$NAME" >/dev/null
echo "harvest done -> $SNAP/raw"
