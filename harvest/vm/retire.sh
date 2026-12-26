#!/bin/sh
# harvest/vm/retire.sh <family> — retire the legacy container layer (protocol 32 §7).
# Guarded: only when the VM snapshot verified OK for this family and ALLOW_RETIRE=1.
#   retire.sh <family> [image]     docker rmi the family image (container snapshots stay in data/)
#   retire.sh --colima             after the last family: colima delete (the whole container layer)
set -eu
REPO=$(cd "$(dirname "$0")/../.." && pwd)
if [ "${1:-}" = "--colima" ]; then
  [ "${ALLOW_RETIRE:-0}" = "1" ] || { echo "refusing: set ALLOW_RETIRE=1 after every family is migrated+verified"; exit 2; }
  case "${COLIMA_CONFIRM:-}" in yes-delete-colima) ;; *) echo "refusing: set COLIMA_CONFIRM=yes-delete-colima"; exit 2 ;; esac
  colima delete
  echo "colima deleted (container layer retired)"
  exit 0
fi
FAM=${1:?usage: retire.sh <family> [image] | --colima}
IMG=${2:-}
[ "${ALLOW_RETIRE:-0}" = "1" ] || { echo "refusing: set ALLOW_RETIRE=1 after verify.sh passed for $FAM"; exit 2; }
VJ="$REPO/data/vm/verify-$FAM.json"
[ -f "$VJ" ] || { echo "refusing: no $VJ (run verify.sh $FAM first)"; exit 2; }
python3 -c 'import json,sys; d=json.load(open(sys.argv[1])); sys.exit(0 if d.get("ok") else 1)' "$VJ" || {
  echo "refusing: verify for $FAM is not OK"; exit 2; }
[ -n "$IMG" ] || { echo "usage: retire.sh <family> <container-image>   (docker rmi <image>)"; exit 2; }
docker rmi "$IMG"
echo "retired container image $IMG (container snapshots in data/ are kept until a later cleanup decision)"
