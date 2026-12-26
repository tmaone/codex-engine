#!/bin/sh
# harvest/vm/verify.sh <family> [snapshot-dir] — protocol 32 §5 sanity checks → report + exit code.
set -eu
FAM=${1:?usage: verify.sh <family> [snapshot-dir]}
REPO=$(cd "$(dirname "$0")/../.." && pwd)
if [ -n "${2:-}" ]; then SNAP=$2; else
  SNAP=$(ls -d "$REPO/data/programs/$FAM"-arm64-* 2>/dev/null | tail -1)
fi
exec python3 "$REPO/harvest/vm/verify_vm.py" "$FAM" "$SNAP"
