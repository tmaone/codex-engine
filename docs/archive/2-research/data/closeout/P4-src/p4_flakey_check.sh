#!/usr/bin/env bash
# After a hard stop, mount the flakey image directly (no dm) and read back what
# is really on the device. Run inside the guest as root.
set -u
IMG=/var/tmp/p4img/flakey.img
MNT=/mnt/p4-check
mkdir -p "$MNT"
L=$(losetup --direct-io=on --find --show "$IMG") || exit 1
echo "== attached $L"
echo "== dumpe2fs state: $(dumpe2fs -h "$L" 2>/dev/null | grep -E '^Filesystem state|^Filesystem features' | tr '\n' ' ')"
if mount -o noatime "$L" "$MNT" 2>&1; then
  echo "MOUNT_OK"
else
  echo "MOUNT_FAILED ro=$? trying ro,noload"
  mount -o ro,noload "$L" "$MNT" 2>&1 && echo "MOUNT_OK_RO_NOLOAD"
fi
echo "== ls"; ls -la "$MNT"
for f in target.txt b.txt .p4.tmp; do
  if [ -e "$MNT/$f" ]; then
    printf 'file %s exists size=%s content=%s\n' "$f" "$(stat -c %s "$MNT/$f")" "$(cat "$MNT/$f" 2>&1)"
  else
    printf 'file %s ABSENT\n' "$f"
  fi
done
umount "$MNT" 2>/dev/null
losetup -d "$L" 2>/dev/null
