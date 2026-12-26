#!/bin/sh
# harvest/vm/pin.sh <family> — fetch + sha256-verify + record the image pin (protocol 32 §2).
# Idempotent: an unchanged pin with a cached, checksum-valid image is a no-op.
set -eu
FAM=${1:?usage: pin.sh <family>}
REPO=$(cd "$(dirname "$0")/../.." && pwd)
mkdir -p "$REPO/data/vm/images"
python3 "$REPO/harvest/vm/vmpin.py" pin "$FAM"
