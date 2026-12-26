#!/bin/sh
# harvest/vm/arch_img_build.sh — build a bootable aarch64 cloud image (qcow2) from the Arch Linux
# ARM rootfs tarball for the Lima archlinux VM (2-R55).
#
# Why: the Lima `archlinux.yaml` template's only aarch64 image is the community arch-boxes-arm
# v20220323 build, which ships no EFI loader (a u-boot QEMU layout: /Image + /dtbs, no
# /EFI/BOOT/BOOTAA64.EFI) — VZ and QEMU-EFI both report "no bootable option".  The official
# Arch Linux ARM aarch64 rootfs tarball is current and matches the container snapshot's lineage
# (Arch Linux ARM, ID=archarm); this script turns it into a cloud image:
#   GPT: ESP (512 MiB FAT32, systemd-boot + kernel + initramfs) + ext4 root
#   cloud-init (NoCloud) + openssh + systemd-networkd DHCP + growpart
#
# Run INSIDE an aarch64 Linux VM as root (the build host needs e2fsprogs, dosfstools, tar,
# qemu-utils for the final qcow2 conversion; no host mounts, the tarball is scp'd in):
#   sh arch_img_build.sh /var/tmp/alarm/ArchLinuxARM-aarch64-latest.tar.gz /var/tmp/alarm/out.qcow2 [root_gib]
set -eu
TARBALL=${1:?usage: arch_img_build.sh <ArchLinuxARM-aarch64-latest.tar.gz> <out.qcow2> [root_gib]}
OUTQ=${2:?usage: arch_img_build.sh <tarball> <out.qcow2> [root_gib]}
ROOT_GIB=${3:-7}
ESP_MIB=${ESP_MIB:-512}
W=/var/tmp/alarm-build
IMG=$W/arch.raw
M=$W/mnt
TAB=$(printf '\t')

echo "== arch image build: tarball=$TARBALL root=${ROOT_GIB}GiB esp=${ESP_MIB}MiB out=$OUTQ"
# safety: never remove a tree that still has a mount under it (a bind-mounted /dev would be
# traversed and the host's device nodes deleted — 2-R55 lesson)
if mount | grep -q "^$W/"; then
  echo "BUILD-FAIL: $W still has mounts:"; mount | grep "^$W/"; exit 1
fi
rm -rf "$W"; mkdir -p "$W" "$M/boot"
ROOT_MIB=$((ROOT_GIB * 1024))
TOTAL_MIB=$((ROOT_MIB + ESP_MIB + 16))

# ---- disk + partitions (GPT: ESP first, then root) ---------------------------------
truncate -s "${TOTAL_MIB}M" "$IMG"
sfdisk --quiet --wipe always "$IMG" <<EOF
label: gpt
start=2048, size=$((ESP_MIB * 2048)), type=C12A7328-F81F-11D2-BA4B-00A0C93EC93B, name="EFI System"
type=0FC63DAF-8483-4772-8E79-3D69D8477DE4, name="root"
EOF
LOOP=$(losetup --find --show --partscan "$IMG")
echo "-- loop $LOOP"
sleep 1
mkfs.vfat -F 32 -n EFI "${LOOP}p1" >/dev/null
mkfs.ext4 -q -L root -E lazy_itable_init=1 "${LOOP}p2"
mount "${LOOP}p2" "$M"
mkdir -p "$M/boot"
mount "${LOOP}p1" "$M/boot"

# ---- rootfs -------------------------------------------------------------------------
echo "-- unpacking rootfs"
tar -xzpf "$TARBALL" -C "$M" --numeric-owner 2>"$W/tar.err" || { echo "tar failed"; tail -5 "$W/tar.err"; exit 1; }
echo "-- rootfs unpacked: $(du -sh "$M" | cut -f1)"
ls "$M/boot" | head -20
ls "$M/usr/lib/systemd/boot/efi" 2>/dev/null || true

# kernel + initramfs names (ALARM: /boot/Image + initramfs-linux.img, or vmlinuz-linux-aarch64)
KERN=""; INITRD=""
for k in "$M"/boot/vmlinuz-linux-aarch64 "$M"/boot/Image "$M"/boot/vmlinuz-linux; do
  [ -f "$k" ] && { KERN=$(basename "$k"); break; }
done
for i in "$M"/boot/initramfs-linux-aarch64.img "$M"/boot/initramfs-linux.img; do
  [ -f "$i" ] && { INITRD=$(basename "$i"); break; }
done
echo "-- kernel=$KERN initrd=$INITRD"
[ -n "$KERN" ] || { echo "BUILD-FAIL: no kernel image in /boot"; exit 1; }
if [ -z "$INITRD" ]; then
  echo "-- no initramfs shipped: generating with mkinitcpio in chroot"
  mount --bind /dev "$M/dev"; mount --bind /proc "$M/proc"; mount --bind /sys "$M/sys"
  cp /etc/resolv.conf "$M/etc/resolv.conf"
  chroot "$M" mkinitcpio -P || true
  umount "$M/sys" "$M/proc" "$M/dev"
  for i in "$M"/boot/initramfs-linux-aarch64.img "$M"/boot/initramfs-linux.img; do
    [ -f "$i" ] && { INITRD=$(basename "$i"); break; }
  done
  echo "-- initrd after mkinitcpio: $INITRD"
fi

ROOT_UUID=$(blkid -s UUID -o value "${LOOP}p2")
ESP_UUID=$(blkid -s UUID -o value "${LOOP}p1")
echo "-- root UUID $ROOT_UUID  ESP UUID $ESP_UUID"

# ---- fstab + bootloader (systemd-boot on the ESP, removable fallback path) ----------
cat >"$M/etc/fstab" <<EOF
# /etc/fstab (built by harvest/vm/arch_img_build.sh)
UUID=$ROOT_UUID  /      ext4  rw,relatime  0 1
UUID=$ESP_UUID   /boot  vfat  rw,relatime,fmask=0022,dmask=0022,codepage=437,iocharset=ascii,shortname=mixed,utf8,errors=remount-ro  0 2
EOF
SB=$(ls "$M"/usr/lib/systemd/boot/efi/systemd-boot*.efi 2>/dev/null | head -1)
if [ -n "$SB" ]; then
  mkdir -p "$M/boot/EFI/BOOT" "$M/boot/loader/entries"
  cp "$SB" "$M/boot/EFI/BOOT/BOOTAA64.EFI"
  echo "-- systemd-boot from $SB"
else
  echo "BUILD-FAIL: no systemd-boot aa64 binary in the rootfs"; exit 1
fi
cat >"$M/boot/loader/loader.conf" <<EOF
default arch.conf
timeout 0
console-mode max
editor no
EOF
cat >"$M/boot/loader/entries/arch.conf" <<EOF
title   Arch Linux ARM
linux   /$KERN
initrd  /$INITRD
options root=UUID=$ROOT_UUID rw quiet console=ttyAMA0 console=hvc0
EOF

# ---- cloud-init + network + ssh -----------------------------------------------------
mount --bind /dev "$M/dev"; mount --bind /proc "$M/proc"; mount --bind /sys "$M/sys"
DNS=$(resolvectl status 2>/dev/null | awk '/Current DNS Server/{print $NF; exit}')
[ -n "$DNS" ] || DNS=$(awk '/^nameserver/{print $2; exit}' /etc/resolv.conf)
rm -f "$M/etc/resolv.conf"
printf 'nameserver %s\nnameserver 1.1.1.1\n' "${DNS:-1.1.1.1}" >"$M/etc/resolv.conf"
echo "-- chroot resolver: $DNS"
echo "-- pacman-key --init / --populate archlinuxarm (the ALARM tarball ships no keyring)"
chroot "$M" pacman-key --init >/dev/null 2>&1 || true
chroot "$M" pacman-key --populate archlinuxarm 2>&1 | tail -3 || true
echo "-- pacman: cloud-init + deps"
chroot "$M" pacman -Sy --noconfirm --needed cloud-init openssh sudo 2>&1 | tail -15 || {
  echo "BUILD-FAIL: pacman install failed"; umount "$M/sys" "$M/proc" "$M/dev"; exit 1; }
# growpart (Lima resizes the disk to 28 GiB; cloud-init's growpart module expands the root fs)
chroot "$M" pacman -S --noconfirm --needed cloud-utils 2>&1 | tail -3 || echo "-- cloud-utils not available (root stays ${ROOT_GIB} GiB)"
chroot "$M" pacman -Scc --noconfirm >/dev/null 2>&1 || true
chroot "$M" sh -c 'command -v growpart >/dev/null 2>&1 && echo growpart=yes || echo growpart=no'
# gpg-agent (pacman-key) and pacman's helpers can hold the bind mounts: stop them, lazy-umount
pkill -f gpg-agent >/dev/null 2>&1 || true
for _d in dev sys proc; do umount -R -l "$M/$_d" 2>/dev/null || true; done

# cloud-init: NoCloud first, no locked default user, ssh key auth only
if [ -f "$M/etc/cloud/cloud.cfg" ]; then
  echo "-- cloud.cfg present ($(head -1 "$M/etc/cloud/cloud.cfg"))"
else
  echo "BUILD-FAIL: /etc/cloud/cloud.cfg missing after cloud-init install"; exit 1
fi
# datasource_list at the top-level (NoCloud for Lima's cidata iso)
if ! grep -q '^datasource_list' "$M/etc/cloud/cloud.cfg"; then
  printf 'datasource_list: [ NoCloud, ConfigDrive, None ]\n' | cat - "$M/etc/cloud/cloud.cfg" >"$M/etc/cloud/cloud.cfg.new"
  mv "$M/etc/cloud/cloud.cfg.new" "$M/etc/cloud/cloud.cfg"
fi
# cloud-init 26.x ships cloud-init-main.service (single process, --all-stages) + the
# cloud-init-local / cloud-config / cloud-final stages, all WantedBy=cloud-init.target, and
# relies on cloud-init-generator (ds-identify) to link cloud-init.target into
# multi-user.target.wants.  `systemctl enable cloud-init …` fails in a chroot (no such unit
# `cloud-init.service` in 26.x), so the wants links are written explicitly here — cloud-init
# then runs its own datasource detection (NoCloud = Lima's cidata ISO, label cidata).
CIW="$M/etc/systemd/system/cloud-init.target.wants"
mkdir -p "$CIW" "$M/etc/systemd/system/multi-user.target.wants"
for u in cloud-init-main.service cloud-init-local.service cloud-config.service cloud-final.service; do
  [ -f "$M/usr/lib/systemd/system/$u" ] && ln -sfn "/usr/lib/systemd/system/$u" "$CIW/$u"
done
ln -sfn /usr/lib/systemd/system/cloud-init.target "$M/etc/systemd/system/multi-user.target.wants/cloud-init.target"
ln -sfn /usr/lib/systemd/system/cloud-config.target "$M/etc/systemd/system/cloud-init.target.wants/cloud-config.target"
printf 'datasource_list: [ NoCloud, ConfigDrive, None ]\n' >"$M/etc/cloud/ds-identify.cfg.README" 2>/dev/null || true
rm -f "$M/etc/cloud/ds-identify.cfg.README"

# systemd: cloud-init units, sshd, networkd+DHCP fallback
chroot "$M" systemctl enable sshd >/dev/null 2>&1 || true
chroot "$M" systemctl enable systemd-networkd systemd-resolved >/dev/null 2>&1 || true
mkdir -p "$M/etc/systemd/network"
cat >"$M/etc/systemd/network/20-wired.network" <<EOF
[Match]
Name=en* eth*

[Network]
DHCP=yes
EOF
rm -f "$M/etc/resolv.conf"
ln -s /run/systemd/resolve/stub-resolv.conf "$M/etc/resolv.conf"
# machine-id must be empty for cloud-init to regenerate (and not clone)
: >"$M/etc/machine-id"
rm -f "$M/var/lib/systemd/random-seed" "$M/var/lib/dbus/machine-id" 2>/dev/null || true

# ---- cleanup + convert --------------------------------------------------------------
sync
umount "$M/boot" "$M"
losetup -d "$LOOP"
mkdir -p "$(dirname "$OUTQ")"
qemu-img convert -c -f raw -O qcow2 "$IMG" "$OUTQ"
qemu-img info "$OUTQ" | head -4
sha256sum "$OUTQ" | tee "$OUTQ.sha256"
rm -f "$IMG"
echo "== arch image build done: $OUTQ"
