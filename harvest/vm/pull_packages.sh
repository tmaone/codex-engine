#!/bin/sh
# harvest/vm/pull_packages.sh <canonical> — 2-R62: run in_vm_packages.sh inside a codex-* VM
# (read-only), pull the extract to data/packages/<canonical>-arm64-2026-12-26/vmraw/, stop the
# VM again if it was stopped before.  usage: sh harvest/vm/pull_packages.sh ubuntu-26.04
set -eu
FAM=${1:?usage: pull_packages.sh <canonical>}
REPO=$(cd "$(dirname "$0")/../.." && pwd)
V="$REPO/harvest/vm"
NAME="codex-$FAM"
SNAP="$REPO/data/packages/${FAM}-arm64-2026-12-26"
mkdir -p "$SNAP/vmraw"

st=$(limactl list --json 2>/dev/null | python3 -c 'import sys,json
for x in map(json.loads,sys.stdin):
    if x.get("name")=="'"$NAME"'": print(x.get("status",""))' | head -1)
STARTED=0
if [ "$st" != "Running" ]; then
  echo "-- starting $NAME (was: ${st:-unknown})"
  limactl start --tty=false "$NAME" >/dev/null 2>&1 || true
  STARTED=1
fi

limactl copy --backend=scp "$V/in_vm_packages.sh" "$NAME:/tmp/in_vm_packages.sh" >/dev/null
limactl shell --tty=false "$NAME" sudo rm -rf /var/tmp/codex-pkgs
limactl shell --tty=false "$NAME" sudo env OUT=/var/tmp/codex-pkgs sh /tmp/in_vm_packages.sh "$FAM" \
  2>&1 | tee "$SNAP/vmraw/pull.log" | tail -3

rm -rf "$SNAP/vmraw_pull"
limactl shell --tty=false "$NAME" sudo tar -C /var/tmp/codex-pkgs -czf /tmp/codex-pkgs.tgz .
mkdir -p "$SNAP/vmraw_pull"
limactl copy --backend=scp "$NAME:/tmp/codex-pkgs.tgz" "$SNAP/vmraw_pull/.pull.tgz" >/dev/null
tar -C "$SNAP/vmraw_pull" -xzf "$SNAP/vmraw_pull/.pull.tgz"
rm -f "$SNAP/vmraw_pull/.pull.tgz"
limactl shell --tty=false "$NAME" sudo rm -f /tmp/codex-pkgs.tgz
limactl shell --tty=false "$NAME" sudo rm -rf /var/tmp/codex-pkgs
# keep the log, replace the rest of vmraw with the fresh extract
cp "$SNAP/vmraw/pull.log" "$SNAP/vmraw_pull/pull.log" 2>/dev/null || true
rm -rf "$SNAP/vmraw"
mv "$SNAP/vmraw_pull" "$SNAP/vmraw"

if [ "$STARTED" = 1 ]; then
  echo "-- stopping $NAME"
  limactl stop "$NAME" >/dev/null 2>&1 || limactl stop -f "$NAME" >/dev/null 2>&1 || true
fi
echo "== pulled $FAM -> $SNAP/vmraw"
find "$SNAP/vmraw" -type f | wc -l
