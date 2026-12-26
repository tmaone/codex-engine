#!/bin/sh
# gentoo_ref_extract.sh — extract the releng boot pieces from the official Gentoo aarch64
# cloud image (di-arm64-cloudinit-<ts>.qcow2, systemd profile) for gentoo_img_build.sh:
#   /var/tmp/gentoo-ref/boot/{kernel-*,initramfs-*,grub/,EFI/}   (from the ESP)
#   /var/tmp/gentoo-ref/modules/<kver>/                          (from the root fs)
# usage: gentoo_ref_extract.sh <di-arm64-cloudinit.qcow2>
set -eu
Q=${1:?usage: gentoo_ref_extract.sh <official qcow2>}
REF=/var/tmp/gentoo-ref
RAW=/var/tmp/di.raw
W=/var/tmp/gentoo-refwork
rm -rf "$W" "$REF"; mkdir -p "$W" "$REF/boot" "$REF/modules"
qemu-img convert -O raw "$Q" "$RAW"
LOOP=$(losetup --find --show --partscan "$RAW")
echo "-- loop $LOOP"
sleep 1
lsblk "$LOOP" | head -5
mount -o ro "${LOOP}p1" "$W"
echo "-- ESP:"; ls "$W"; ls "$W/grub" | head -5; ls "$W/EFI/BOOT"
cp -a "$W"/kernel-*-gentoo-dist "$W"/initramfs-*-gentoo-dist.img "$REF/boot/"
mkdir -p "$REF/boot/EFI/BOOT" "$REF/boot/grub"
cp -a "$W"/EFI/BOOT/* "$REF/boot/EFI/BOOT/"
for x in "$W"/grub/*; do
  case "$(basename "$x")" in grub.cfg) cp -a "$x" "$REF/boot/grub/grub.cfg.official" ;; *) cp -a "$x" "$REF/boot/grub/" ;; esac
done
cat "$W/grub/grub.cfg" | head -30
umount "$W"
mkdir -p "$W/root"
mount -o ro "${LOOP}p2" "$W/root"
KVER=$(ls "$W/root/usr/lib/modules" | head -1)
echo "-- root modules: $KVER"
cp -a "$W/root/usr/lib/modules/$KVER" "$REF/modules/"
umount "$W/root"
losetup -d "$LOOP"
rm -f "$RAW"
rm -rf "$W"
du -sh "$REF"; ls -R "$REF" | head -30
echo "== ref extracted: $REF"
