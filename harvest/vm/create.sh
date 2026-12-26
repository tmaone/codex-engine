#!/bin/sh
# harvest/vm/create.sh <family> — limactl create the family VM (no auto-start), protocol 32 §3/§4.
# Idempotent: an existing instance is left untouched (use `limactl delete` to recreate).
set -eu
FAM=${1:?usage: create.sh <family>}
REPO=$(cd "$(dirname "$0")/../.." && pwd)
V="$REPO/harvest/vm"
NAME="codex-$FAM"
INST="$REPO/data/vm/instances"
YAML="$INST/$FAM.yaml"
mkdir -p "$INST"
python3 "$V/vmpin.py" verify "$FAM" >/dev/null      # cached image checksum-verified (protocol 32 §2)
python3 "$V/lima_yaml.py" "$FAM" >"$YAML"
if limactl list --json 2>/dev/null | grep -q "\"name\":\"$NAME\""; then
  echo "instance $NAME already exists — keeping it (limactl delete $NAME to recreate)"
  exit 0
fi
limactl create --name "$NAME" --tty=false --mount-none "$YAML"
echo "-- created $NAME; instance lima.yaml:"
grep -vE '^\s*#|^$' "$HOME/.lima/$NAME/lima.yaml" | grep -E '^(vmType|cpus|memory|disk|mounts|arch|os|- location|- digest|  arch|containerd)' | head -20
