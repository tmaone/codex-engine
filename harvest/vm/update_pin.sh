#!/bin/sh
# harvest/vm/update_pin.sh <family> — deliberate pin bump (protocol 32 §2): re-resolves the
# latest release image, downloads + hashes it, records the change (old pin kept in `history`).
# The VM itself is NOT re-provisioned here: run create.sh (after limactl delete) + provision.sh.
set -eu
FAM=${1:?usage: update_pin.sh <family>}
REPO=$(cd "$(dirname "$0")/../.." && pwd)
python3 "$REPO/harvest/vm/vmpin.py" pin "$FAM" --update
