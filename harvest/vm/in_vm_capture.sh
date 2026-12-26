#!/bin/sh
# harvest/vm/in_vm_capture.sh — the whole in-VM capture (protocol 32 §4), run as root:
#   1. the program-surface sweep (harvest/in_container.sh — same script as the container capture)
#   2. the OS-services / system-configuration capture (harvest/os_services_in_container.sh)
#   3. VM extras (init evidence, kernel, modprobe/udev counts, package metadata)
# usage (inside the VM):  sudo env OUT=/var/tmp/codex-out sh /tmp/codex-harvest/in_vm_capture.sh
set -u
OUT=${OUT:-/var/tmp/codex-out}
HARVEST_DIR=${HARVEST_DIR:-/tmp/codex-harvest}
. "$HARVEST_DIR/vm_common.sh"
. "$HARVEST_DIR/cfg.env"
mkdir -p "$OUT"
echo "== capture $FAM start $(date -u +%FT%TZ)  out=$OUT  owner=$OWNER"

# state first: probing must not pollute the system state (e.g. invoking `lxc` triggers the
# lxd-installer@*.service transient units, which marks the boot 'degraded' in 2-R52)
echo "-- 1/4 VM extras: init identity, systemd state, kernel, counts (in_vm_extra.sh, root)"
OUT="$OUT" HARVEST_DIR="$HARVEST_DIR" sh "$HARVEST_DIR/in_vm_extra.sh"

echo "-- 2/4 whole-system landscape (in_vm_system.sh, root)"
OUT="$OUT" HARVEST_DIR="$HARVEST_DIR" sh "$HARVEST_DIR/in_vm_system.sh"

echo "-- 3/4 OS services / system configuration (os_services_in_container.sh, root)"
env OUT="$OUT/osraw" sh "$HARVEST_DIR/os_services_in_container.sh" "$FAM"

echo "-- 4/4 program-surface sweep (in_container.sh)"
env OUT="$OUT" FAM="$FAM" OWNER="$OWNER" sh "$HARVEST_DIR/in_container.sh"

date -u +%FT%TZ >"$OUT/meta/vm_capture_finished"
echo "== capture $FAM done $(date -u +%FT%TZ)"
