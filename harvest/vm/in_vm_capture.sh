#!/bin/sh
# harvest/vm/in_vm_capture.sh — the whole in-VM capture (protocol 32 §4), run as root:
#   1. VM extras (in_vm_extra.sh: init evidence, systemd state, kernel counts)  — state first
#   2. the whole-system landscape (in_vm_system.sh)
#   3. the OS-services / system-configuration capture (os_services_in_container.sh)
#   4. the program-surface sweep (in_container.sh — same script as the container capture)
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

# the sweep invokes every program with help forms as root; a bootloader-config tool can still
# take a help-looking argument as a command and rewrite the boot configuration (2-R53 fedora-45:
# a sweep rewrote the BLS entry and the ESP grub stub, leaving the VM unbootable after the next
# stop).  Back up the boot configuration before the sweep and restore any change afterwards.
BOOTBAK=$HARVEST_DIR/bootbak
rm -rf "$BOOTBAK"; mkdir -p "$BOOTBAK"
# same <f> <backup>: byte-identical?  cmp is not on every minimal image (openSUSE Minimal-VM
# ships no diffutils): fall back to sha256sum, or the sweep is wrongly reported as having
# changed every boot file and the restore happens unconditionally.
same() {
  if command -v cmp >/dev/null 2>&1; then
    cmp -s "$1" "$2"
  else
    [ "$(sha256sum <"$1" 2>/dev/null)" = "$(sha256sum <"$2" 2>/dev/null)" ]
  fi
}
BOOTFILES=""
for f in /boot/efi/EFI/fedora/grub.cfg /boot/efi/EFI/BOOT/grub.cfg /boot/grub2/grub.cfg /boot/grub/grub.cfg /boot/extlinux/extlinux.conf; do
  [ -f "$f" ] || continue
  b=$(echo "$f" | tr '/' '_')
  cp -a "$f" "$BOOTBAK/$b" 2>/dev/null && BOOTFILES="$BOOTFILES $b"
done
[ -d /boot/loader/entries ] && cp -a /boot/loader/entries "$BOOTBAK/loader-entries" 2>/dev/null

echo "-- 4/4 program-surface sweep (in_container.sh)"
if command -v unshare >/dev/null 2>&1 && unshare -m true 2>/dev/null; then
  env OUT="$OUT" FAM="$FAM" OWNER="$OWNER" HELP_PAR="${HELP_PAR:-6}" HARVEST_DIR="$HARVEST_DIR" \
    unshare -m sh "$HARVEST_DIR/in_vm_maskboot.sh" sh "$HARVEST_DIR/in_container.sh"
else
  echo "-- WARN: unshare unavailable — running the sweep without the /boot mask"
  env OUT="$OUT" FAM="$FAM" OWNER="$OWNER" HELP_PAR="${HELP_PAR:-6}" sh "$HARVEST_DIR/in_container.sh"
fi

# restore the boot configuration if the sweep touched it, and record what it was
BOOTCHANGES="$OUT/meta/vm-boot-config-changes.txt"
: >"$BOOTCHANGES"
for b in $BOOTFILES; do
  f="/$(echo "$b" | sed 's#^_##; s#_#/#g')"
  if ! same "$f" "$BOOTBAK/$b"; then
    echo "restored $f (changed by the sweep)" >>"$BOOTCHANGES"
    cp -a "$BOOTBAK/$b" "$f" 2>/dev/null || true
  fi
done
if [ -d "$BOOTBAK/loader-entries" ] && [ -d /boot/loader/entries ]; then
  for e in "$BOOTBAK"/loader-entries/*; do
    [ -f "$e" ] || continue
    base=${e##*/}
    if [ -f "/boot/loader/entries/$base" ] && ! same "/boot/loader/entries/$base" "$e"; then
      echo "restored /boot/loader/entries/$base (changed by the sweep)" >>"$BOOTCHANGES"
      cp -a "$e" "/boot/loader/entries/$base" 2>/dev/null || true
    fi
  done
  # an entry the sweep added (not in the backup) is removed
  for e in /boot/loader/entries/*; do
    [ -f "$e" ] || continue
    base=${e##*/}
    if [ ! -f "$BOOTBAK/loader-entries/$base" ]; then
      echo "removed /boot/loader/entries/$base (added by the sweep)" >>"$BOOTCHANGES"
      rm -f "$e"
    fi
  done
fi
echo "boot-config changes by the sweep: $(grep -c '' "$BOOTCHANGES")"
sed 's/^/  /' "$BOOTCHANGES"

date -u +%FT%TZ >"$OUT/meta/vm_capture_finished"
echo "== capture $FAM done $(date -u +%FT%TZ)"
