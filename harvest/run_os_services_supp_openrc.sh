#!/bin/sh
# 2-R49 — alpine supplemental capture: the alpine base image ships no OpenRC (no /etc/init.d,
# no rc-update). Install the openrc package in a throwaway container and capture the OpenRC
# layer; organized into raw-supp/ and flagged `supplemental` in the snapshot.
# usage: run_os_services_supp_openrc.sh <snapshot-dir>
set -eu
SNAP=$1
H=$(cd "$(dirname "$0")" && pwd)
NAME=osh-openrc
mkdir -p "$SNAP/servicelog"
docker rm -f "$NAME" >/dev/null 2>&1 || true
docker run -d --name "$NAME" alpine:3.24 sleep 900 >/dev/null
docker exec "$NAME" mkdir -p /out/raw-supp
docker cp "$H/os_services_in_container.sh" "$NAME:/harvest.sh"
docker exec "$NAME" sh -c 'apk add --no-cache openrc >/out/apk.log 2>&1; apk info -v openrc >>/out/apk.log 2>&1' \
  >"$SNAP/servicelog/supp-openrc.log" 2>&1 || echo "apk add rc=$?"
docker exec -e OUT=/out/raw-supp "$NAME" sh /harvest.sh alpine >"$SNAP/servicelog/supp-container.log" 2>&1 || echo "capture rc=$?"
docker cp "$NAME:/out/apk.log" "$SNAP/servicelog/supp-apk.log" 2>/dev/null || true
rm -rf "$SNAP/raw-supp"
docker cp "$NAME:/out/raw-supp" "$SNAP/raw-supp"
docker rm -f "$NAME" >/dev/null
echo "== supplemental capture done: $(du -sh "$SNAP/raw-supp" | cut -f1)"
