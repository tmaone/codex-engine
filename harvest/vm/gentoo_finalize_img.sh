#!/bin/sh
# gentoo_finalize_img.sh — apply the Lima user + SSH setup to an already-built gentoo cloud image
# (qcow2) in place via qemu-nbd (used when the image was built without the ssh pubkey present):
#   user mds (uid 1000, wheel,users), authorized_keys = the host's Lima public key, NOPASSWD sudo,
#   explicit sshd_config block (pubkey only).  Nothing else is touched.
# usage: gentoo_finalize_img.sh <image.qcow2> <sshpub>
set -eu
IMG=${1:?usage: gentoo_finalize_img.sh <image.qcow2> <sshpub>}
SSHPUB=${2:?usage: gentoo_finalize_img.sh <image.qcow2> <sshpub>}
W=/var/tmp/gentoo-fin
modprobe nbd max_part=8 2>/dev/null || true
qemu-nbd --disconnect /dev/nbd0 2>/dev/null || true
qemu-nbd --connect=/dev/nbd0 "$IMG"
sleep 2
mkdir -p "$W"
mount /dev/nbd0p2 "$W"
M=$W
chroot "$M" useradd -m -u 1000 -s /bin/bash -G wheel,users mds 2>&1 | tail -2 || true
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
if ! grep -q '^AuthorizedKeysFile .ssh/authorized_keys' "$M/etc/ssh/sshd_config"; then
  cat >>"$M/etc/ssh/sshd_config" <<EOF

# --- codex vm image build (harvest/vm/gentoo_img_build.sh) ---
PubkeyAuthentication yes
AuthorizedKeysFile .ssh/authorized_keys
UsePAM yes
PasswordAuthentication no
KbdInteractiveAuthentication no
PermitRootLogin no
EOF
fi
echo "-- user:"; chroot "$M" sh -c 'id mds; grep "^mds" /etc/passwd /etc/shadow | cut -d: -f1,2'
echo "-- files:"; ls -ld "$M/home/mds" "$M/home/mds/.ssh"; ls -l "$M/home/mds/.ssh/authorized_keys"; cut -c1-50 "$M/home/mds/.ssh/authorized_keys"
echo "-- pam:"; ls "$M/etc/pam.d" | tr '\n' ' '; echo
echo "-- sshd_config effective:"; grep -vE '^\s*#|^\s*$' "$M/etc/ssh/sshd_config"
umount "$W"
qemu-nbd --disconnect /dev/nbd0
echo "== finalized"
