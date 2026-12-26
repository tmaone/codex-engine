#!/bin/sh
# harvest/vm/gentoo_img_build.sh — build a bootable Gentoo (OpenRC) aarch64 cloud image (qcow2)
# from the official arm64 OpenRC stage3 tarball + the official arm64 binhost (2-R58).
#
# Why: the Lima `experimental/gentoo.yaml` template is x86_64-only (qemu, amd64 openstack) and
# Gentoo releng publishes no aarch64 cloud image with OpenRC: the only aarch64 disk image
# (releases/arm64/autobuilds/<ts>/di-arm64-cloudinit-<ts>.qcow2) is built from the systemd
# profile (make.profile -> .../23.0/systemd, sys-apps/systemd-261.2), while the container
# snapshot is the official stage3 OpenRC image (sys-apps/openrc + systemd-utils + sysvinit).
# This script turns the official stage3-arm64-openrc tarball into a cloud image of the same
# lineage, reusing the releng-bootable pieces of the official image (kernel, initramfs, GRUB
# arm64-efi ESP files, kernel modules — the arm64 binhost has no sys-kernel/gentoo-kernel-bin):
#   GPT: ESP (512 MiB FAT32, releng GRUB arm64-efi removable, kernel + initramfs) + ext4 root
#   OpenRC (PID 1 sysvinit -> openrc), sshd, netifrc + dhcpcd DHCP, sudo, growpart, udev
#   Lima user `mds` + the host's Lima public key baked in (cloud-init is ~arm64 and absent
#   from the 23.0/arm64 binhost: 0 binpkgs, so no cloud-init on this image).
#
# Run INSIDE an aarch64 Linux VM as root (needs e2fsprogs, dosfstools, tar, xz, sfdisk,
# qemu-utils; no host mounts, the inputs are scp'd in):
#   sh gentoo_img_build.sh <stage3-arm64-openrc.tar.xz> <out.qcow2> [root_gib] [refdir] [sshpubkey]
# refdir holds the releng boot files extracted from the official di-arm64-cloudinit image:
#   $refdir/boot/{kernel-*-gentoo-dist,initramfs-*-gentoo-dist.img,grub/,EFI/}
#   $refdir/modules/<kver>/            (= /usr/lib/modules/<kver> of the official image)
set -eu
TARBALL=${1:?usage: gentoo_img_build.sh <stage3.txz> <out.qcow2> [root_gib] [refdir] [sshpubkey]}
OUTQ=${2:?usage: gentoo_img_build.sh <stage3.txz> <out.qcow2> [root_gib] [refdir] [sshpubkey]}
ROOT_GIB=${3:-7}
REFDIR=${4:-}
SSHPUB=${5:-}
ESP_MIB=${ESP_MIB:-512}
W=/var/tmp/gentoo-build
IMG=$W/gentoo.raw
M=$W/mnt

echo "== gentoo image build: stage3=$TARBALL root=${ROOT_GIB}GiB esp=${ESP_MIB}MiB ref=$REFDIR out=$OUTQ"
if mount | grep -q "^$W/"; then
  echo "BUILD-FAIL: $W still has mounts:"; mount | grep "$W/"; exit 1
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
echo "-- unpacking stage3"
tar -xJpf "$TARBALL" -C "$M" --numeric-owner 2>"$W/tar.err" || { echo "tar failed"; tail -5 "$W/tar.err"; exit 1; }
echo "-- rootfs unpacked: $(du -sh "$M" | cut -f1)"
ROOT_UUID=$(blkid -s UUID -o value "${LOOP}p2")
ESP_UUID=$(blkid -s UUID -o value "${LOOP}p1")
echo "-- root UUID $ROOT_UUID  ESP UUID $ESP_UUID"

cat >"$M/etc/fstab" <<EOF
# /etc/fstab (built by harvest/vm/gentoo_img_build.sh)
UUID=$ROOT_UUID  /      ext4  rw,relatime  0 1
UUID=$ESP_UUID   /boot  vfat  rw,relatime,fmask=0022,dmask=0022,codepage=437,iocharset=ascii,shortname=mixed,utf8,errors=remount-ro  0 2
EOF

# ---- releng boot pieces (kernel, initramfs, GRUB arm64-efi, modules) ------------------
KVER=""
if [ -n "$REFDIR" ]; then
  KERN_SRC=$(ls "$REFDIR"/boot/kernel-*-gentoo-dist 2>/dev/null | head -1)
  INITRD_SRC=$(ls "$REFDIR"/boot/initramfs-*-gentoo-dist.img 2>/dev/null | head -1)
  [ -n "$KERN_SRC" ] && [ -n "$INITRD_SRC" ] || { echo "BUILD-FAIL: refdir boot files missing"; exit 1; }
  cp -a "$KERN_SRC" "$INITRD_SRC" "$M/boot/"
  KERN=$(basename "$KERN_SRC"); KVER=$(echo "$KERN" | sed 's/^kernel-//')
  mkdir -p "$M/boot/EFI/BOOT"
  cp -a "$REFDIR"/boot/EFI/BOOT/* "$M/boot/EFI/BOOT/" 2>/dev/null || true
  mkdir -p "$M/boot/grub"
  for x in "$REFDIR"/boot/grub/*; do
    case "$(basename "$x")" in grub.cfg) continue ;; esac
    cp -a "$x" "$M/boot/grub/"
  done
  mkdir -p "$M/usr/lib/modules"
  cp -a "$REFDIR/modules/$KVER" "$M/usr/lib/modules/"
  echo "-- releng boot: kernel=$KERN kver=$KVER grub=$(ls "$M/boot/grub" | tr '\n' ' ') efi=$(ls "$M/boot/EFI/BOOT" | tr '\n' ' ')"
else
  echo "BUILD-FAIL: no refdir (kernel/initramfs/grub from the official image)"; exit 1
fi

cat >"$M/boot/grub/grub.cfg" <<EOF
# grub.cfg (built by harvest/vm/gentoo_img_build.sh)
set default=0
set timeout=0
insmod part_gpt
insmod ext2
insmod fat
search --no-floppy --fs-uuid --set=root ${ESP_UUID}
menuentry "Gentoo GNU/Linux ${KVER}" {
  linux /${KERN} root=UUID=${ROOT_UUID} ro console=ttyAMA0 console=hvc0 net.ifnames=0
  initrd /initramfs-${KVER}.img
}
EOF

# ---- portage: binhost + the cloud plumbing (no compile, binpkgs only) -----------------
mkdir -p "$M/etc/portage/repos.conf"
if [ ! -f "$M/etc/portage/repos.conf/gentoo.conf" ]; then
  cat >"$M/etc/portage/repos.conf/gentoo.conf" <<EOF
[gentoo]
location = /var/db/repos/gentoo
sync-type = webrsync
sync-uri = rsync://rsync.gentoo.org/gentoo-portage
priority = -1000
auto-sync = yes
EOF
fi
cat >>"$M/etc/portage/make.conf" <<EOF

# --- codex vm image build (harvest/vm/gentoo_img_build.sh) ---
FEATURES="\${FEATURES} getbinpkg"
ACCEPT_LICENSE="*"
EOF
mount --bind /dev "$M/dev"; mount --bind /proc "$M/proc"; mount --bind /sys "$M/sys"
DNS=$(awk '/^nameserver/{print $2; exit}' /etc/resolv.conf)
rm -f "$M/etc/resolv.conf"
printf 'nameserver %s\nnameserver 1.1.1.1\n' "${DNS:-1.1.1.1}" >"$M/etc/resolv.conf"
echo "-- chroot resolver: $DNS"
CHROOT_FEATURES="-sandbox -usersandbox -ipc-sandbox -pid-sandbox -network-sandbox -mount-sandbox getbinpkg"

echo "-- portage tree (cached copy in the build VM, else emerge-webrsync)"
if [ -d /var/tmp/gentoo-tree/profiles ]; then
  rm -rf "$M/var/db/repos/gentoo"; mkdir -p "$M/var/db/repos"
  cp -a /var/tmp/gentoo-tree "$M/var/db/repos/gentoo"
  echo "-- tree from cache: $(ls "$M/var/db/repos/gentoo" | wc -l) entries"
else
  ok=0
  for i in 1 2 3; do
    chroot "$M" sh -c 'rm -rf /var/tmp/emerge-webrsync.*' 2>/dev/null || true
    if chroot "$M" env FEATURES="$CHROOT_FEATURES" emerge-webrsync -q 2>&1 | tail -2; then
      if chroot "$M" sh -c 'ls /var/db/repos/gentoo/profiles/default/linux/arm64/23.0 >/dev/null 2>&1'; then ok=1; break; fi
    fi
    echo "-- webrsync retry $i"
  done
  [ "$ok" = 1 ] || { echo "BUILD-FAIL: emerge-webrsync"; exit 1; }
  cp -a "$M/var/db/repos/gentoo" /var/tmp/gentoo-tree 2>/dev/null || true
  echo "-- tree cached to /var/tmp/gentoo-tree"
fi
chroot "$M" sh -c 'ls /var/db/repos/gentoo/profiles/default/linux/arm64/23.0 >/dev/null && echo profile-ok'

echo "-- emerge --getbinpkg (sudo + growpart; stage3 already ships openssh/dhcpcd/netifrc/portage-utils)"
if [ -f /var/tmp/pretend.flag ]; then
  chroot "$M" env FEATURES="$CHROOT_FEATURES" ACCEPT_KEYWORDS="~arm64" USE="-systemd -sendmail -selinux" \
    emerge --pretend --tree --getbinpkg --usepkgonly --binpkg-respect-use=n app-admin/sudo sys-fs/growpart 2>&1 | head -60
  echo "=== sudo with -sendmail -pam"
  chroot "$M" env FEATURES="$CHROOT_FEATURES" ACCEPT_KEYWORDS="~arm64" USE="-systemd -sendmail" \
    emerge --pretend --tree --getbinpkg --usepkgonly --binpkg-respect-use=n app-admin/sudo 2>&1 | head -30
  exit 0
fi
# NOTE (2-R58): the official arm64 binhost is built with the systemd profile's USE; a dep
# resolution of app-admin/sudo pulls virtual/mta -> nullmailer -> virtual/logger -> sys-apps/systemd
# (blocked by this openrc stage3's sysvinit/systemd-utils) — the 2-R48 blocker.  sudo and growpart
# are leaf tools whose runtime libs (pam, openssl, libselinux, libsepol) are installed below with
# --nodeps from the same binhost, so the resolution never reaches virtual/logger.
chroot "$M" env FEATURES="$CHROOT_FEATURES" ACCEPT_KEYWORDS="~arm64" \
  emerge --getbinpkg --usepkgonly --binpkg-respect-use=n --nodeps --quiet-build=y -q \
    app-admin/sudo sys-fs/growpart sys-libs/libselinux sys-libs/libsepol >"$W/emerge.log" 2>&1 || {
  echo "BUILD-FAIL: emerge"; tail -25 "$W/emerge.log"; exit 1; }
tail -8 "$W/emerge.log"
chroot "$M" sh -c 'sudo -V 2>&1 | head -2' || true
chroot "$M" sh -c 'command -v sshd dhcpcd; ls /etc/init.d/sshd /etc/init.d/net.lo /etc/init.d/udev /etc/init.d/sshd'

# ---- OpenRC services + network + Lima user --------------------------------------------
cat >"$M/etc/conf.d/net" <<EOF
# OpenRC netifrc (harvest/vm/gentoo_img_build.sh)
config_eth0="dhcp"
EOF
ln -sfn net.lo "$M/etc/init.d/net.eth0"
# the releng dist kernel ships virtio_net as a module and udev coldplug did not auto-load it
# under VZ (boot: "ERROR: interface eth0 does not exist" — virtio1 device present, no driver):
# load the virtio transport + net drivers explicitly in the boot runlevel (2-R58)
mkdir -p "$M/etc/modules-load.d"
printf 'virtio_net\n' >"$M/etc/modules-load.d/virtio_net.conf"
printf '\n# codex vm image build: VZ NIC (virtio-net) must be up before net.eth0\nmodules="virtio_pci virtio_mmio virtio_net"\n' >>"$M/etc/conf.d/modules"
printf 'gentoo\n' >"$M/etc/hostname"
cat >"$M/etc/hosts" <<EOF
127.0.0.1 localhost gentoo
::1 localhost gentoo
EOF
for svc in sshd dhcpcd; do chroot "$M" rc-update add "$svc" default 2>&1 | tail -1; done
# lima user (mds) with the host's Lima public key and NOPASSWD sudo (Lima's cloud-init job)
if [ -n "$SSHPUB" ] && [ -f "$SSHPUB" ]; then
  chroot "$M" useradd -m -u 1000 -s /bin/bash -G wheel,users mds 2>&1 | tail -2 || true
  # '*' = no usable password but NOT locked (passwd -l makes sshd refuse the account:
  # "Not allowed at this time"/account locked under PAM)
  chroot "$M" usermod -p '*' mds >/dev/null 2>&1 || true
  install -d -m 700 "$M/home/mds/.ssh"
  install -m 600 "$SSHPUB" "$M/home/mds/.ssh/authorized_keys"
  chroot "$M" chown -R mds:mds /home/mds 2>/dev/null || chown -R 1000:1000 "$M/home/mds"
  chmod 700 "$M/home/mds/.ssh"; chmod 600 "$M/home/mds/.ssh/authorized_keys"
  install -d -m 755 "$M/etc/sudoers.d"
  printf 'mds ALL=(ALL:ALL) NOPASSWD: ALL\n' >"$M/etc/sudoers.d/10-mds"
  chmod 440 "$M/etc/sudoers.d/10-mds"
  grep -q '^mds ALL=(ALL:ALL) NOPASSWD: ALL' "$M/etc/sudoers" || \
    printf 'mds ALL=(ALL:ALL) NOPASSWD: ALL\n' >>"$M/etc/sudoers"
  cat >>"$M/etc/ssh/sshd_config" <<EOF

# --- codex vm image build (harvest/vm/gentoo_img_build.sh) ---
PubkeyAuthentication yes
AuthorizedKeysFile .ssh/authorized_keys
UsePAM yes
PasswordAuthentication no
KbdInteractiveAuthentication no
PermitRootLogin no
EOF
  echo "-- lima user mds + authorized key baked:"
  chroot "$M" sh -c 'id mds; grep "^mds" /etc/passwd; ls -ld /home/mds /home/mds/.ssh; ls -l /home/mds/.ssh/authorized_keys; cut -c1-50 /home/mds/.ssh/authorized_keys; ls /etc/pam.d | tr "\n" " "; echo'
fi
# never bake credentials: no ssh host keys, empty machine-id
rm -f "$M"/etc/ssh/ssh_host_* 2>/dev/null || true
: >"$M/etc/machine-id"
rm -f "$M/var/lib/dbus/machine-id" 2>/dev/null || true
chroot "$M" sh -c 'ls -l /sbin/init; readlink -f /sbin/init'

# ---- cleanup + convert --------------------------------------------------------------
echo "-- cleaning portage caches"
chroot "$M" sh -c 'rm -rf /var/tmp/portage/* /var/cache/distfiles/* /var/cache/binhost/gentoo/*.tbz2 /var/cache/binhost/gentoo/*.gpkg.tar 2>/dev/null' || true
sync
pkill -f gpg-agent >/dev/null 2>&1 || true
for _d in dev sys proc; do umount -R -l "$M/$_d" 2>/dev/null || true; done
umount "$M/boot" "$M"
losetup -d "$LOOP"
mkdir -p "$(dirname "$OUTQ")"
qemu-img convert -c -f raw -O qcow2 "$IMG" "$OUTQ"
qemu-img info "$OUTQ" | head -4
sha256sum "$OUTQ" | tee "$OUTQ.sha256"
rm -f "$IMG"
echo "== gentoo image build done: $OUTQ"
