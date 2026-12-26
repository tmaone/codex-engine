#!/bin/sh
# harvest/vm/nixos_img/assemble_image.sh — assemble the NixOS 26.11 aarch64 cloud image (qcow2)
# from the built system toplevel, INSIDE the nixos/nix container (root, no kvm, no mounts):
#   * nix-env --store <dir>  (a chroot store rooted at the image root: copies the closure and
#     registers it in /nix/var/nix/db exactly as nixos-install does, but with no mount)
#   * systemd-boot on a 260 MiB FAT32 ESP (EFI/BOOT/BOOTAA64.EFI, loader/entries/nixos.conf,
#     kernel + initrd copied as EFI/nixos/{kernel,initrd}.efi) — the layout systemd-boot-builder
#     writes, done by hand because the builder wants a mounted ESP and a machine-id
#   * ext4 root labelled nixos populating from the staging root (mke2fs -d, no loop mount)
#   * GPT: ESP at 1 MiB + root; qcow2 conversion on the host
# usage: assemble_image.sh <toplevel> <out.qcow2> [root_mib=6144] [esp_mib=260]
# env: NIXPKGS_SRC (for the root channel), PATH must carry sfdisk/mke2fs/mkfs.vfat/mcopy
set -eu
T=${1:?usage: assemble_image.sh <toplevel> <out.qcow2> [root_mib] [esp_mib]}
OUTQ=${2:?}
ROOT_MIB=${3:-6144}
ESP_MIB=${4:-260}
NIXPKGS_SRC=${NIXPKGS_SRC:-/nix/store/8dnrjwmmxbrh2a8n6q5wi8kqsmg4bakl-source}
W=${W:-/tmp/nixos-img}
STORE=$W/root
ESP=$W/esp
RAW=$W/nixos.raw
CHANNEL=${CHANNEL:-}
rm -rf "$W"; mkdir -p "$STORE/etc/nixos" "$ESP"
cp /build/configuration.nix "$STORE/etc/nixos/configuration.nix"

echo "-- nix-env --store $STORE (closure copy + registration, chroot store)"
nix-env --store "$STORE" --extra-substituters "auto?trusted=1" \
  -p "$STORE/nix/var/nix/profiles/system" --set "$T" --quiet
# the root channel = a channels profile whose nixos/ entry is the pinned 26.11.2320.ff8c1669a92f
# nixpkgs source (what nixos-install's channel copy would do; <nixpkgs> = channels/nixos)
if [ -n "$CHANNEL" ]; then
  mkdir -p "$STORE/nix/var/nix/profiles/per-user/root"
  nix-env --store "$STORE" --extra-substituters "auto?trusted=1" \
    -p "$STORE/nix/var/nix/profiles/per-user/root/channels" --set "$CHANNEL" --quiet
  mkdir -p "$STORE/root/.nix-defexpr"
  ln -sfn /nix/var/nix/profiles/per-user/root/channels "$STORE/root/.nix-defexpr/channels"
fi
touch "$STORE/etc/NIXOS"
# Lima's SSH probe runs `/bin/bash -c` in the guest (a default NixOS only has /bin/sh)
mkdir -p "$STORE/bin"
ln -sfn /run/current-system/sw/bin/bash "$STORE/bin/bash"
echo "-- store paths in the image: $(ls "$STORE/nix/store" | wc -l | tr -d ' ')"

# ---- boot files on the ESP --------------------------------------------------------
TNAME=$(basename "$T")
SBOOT=$(ls "$STORE"/nix/store/*-systemd-*/lib/systemd/boot/efi/systemd-bootaa64.efi 2>/dev/null | head -1)
[ -n "$SBOOT" ] || { echo "ASSEMBLE-FAIL: no systemd-bootaa64.efi in the store"; exit 1; }
KERN=$(ls "$STORE"/nix/store/*-linux-*/bzImage "$STORE"/nix/store/*-linux-*/Image 2>/dev/null | head -1)
[ -n "$KERN" ] || KERN="$T/kernel"
mkdir -p "$ESP/EFI/BOOT" "$ESP/EFI/systemd" "$ESP/EFI/nixos" "$ESP/loader/entries"
cp -L "$SBOOT" "$ESP/EFI/BOOT/BOOTAA64.EFI"
cp -L "$SBOOT" "$ESP/EFI/systemd/systemd-bootaa64.efi"
cp -L "$T/kernel" "$ESP/EFI/nixos/kernel.efi"
cp -L "$T/initrd" "$ESP/EFI/nixos/initrd.efi"
printf 'default nixos.conf\ntimeout 0\n' >"$ESP/loader/loader.conf"
printf 'title NixOS 26.11.2320.ff8c1669a92f\ndefault nixos.conf\nlinux /EFI/nixos/kernel.efi\ninitrd /EFI/nixos/initrd.efi\noptions init=/%s/init loglevel=4 console=ttyAMA0 console=hvc0\n' \
  "nix/store/$TNAME" >"$ESP/loader/entries/nixos.conf"
ls -l "$ESP/EFI/BOOT/BOOTAA64.EFI" "$ESP/EFI/nixos/kernel.efi" "$ESP/EFI/nixos/initrd.efi"
cat "$ESP/loader/entries/nixos.conf"

# ---- ESP filesystem image (FAT32, label ESP) ---------------------------------------
mkfs.vfat -F 32 -n ESP -C "$W/esp.img" $((ESP_MIB * 1024)) >/dev/null
mcopy -i "$W/esp.img" -s "$ESP/EFI" "$ESP/loader" ::/

# ---- root filesystem (ext4, label nixos) from the staging root -------------------
rm -rf "$STORE/boot"; mkdir -p "$STORE/boot"
TOT_MIB=$((ESP_MIB + ROOT_MIB + 16))
truncate -s "${TOT_MIB}M" "$RAW"
# ESP at 1 MiB (2048 sectors), root after it (offset aligned to 1 MiB)
ESP_START=2048
ESP_SECT=$((ESP_MIB * 2048))
ROOT_START=$((ESP_START + ESP_SECT))
ROOT_SECT=$((ROOT_MIB * 2048))
sfdisk --quiet "$RAW" <<EOF
label: gpt
unit: sectors
start=$ESP_START, size=$ESP_SECT, type=C12A7328-F81F-11D2-BA4B-00A0C93EC93B, name="ESP"
start=$ROOT_START, size=$ROOT_SECT, type=0FC63DAF-8483-4772-8E79-3D69D8477DE4, name="nixos"
EOF
dd if="$W/esp.img" of="$RAW" bs=512 seek="$ESP_START" conv=notrunc 2>/dev/null
mke2fs -q -t ext4 -b 4096 -L nixos -d "$STORE" -F -E offset=$((ROOT_START * 512)) "$RAW" $((ROOT_SECT / 2))K
echo "-- raw image: $RAW, root offset $((ROOT_START * 512))"
qemu-img convert -c -f raw -O qcow2 "$RAW" "$OUTQ"
ls -l "$OUTQ"
echo "-- assembled $OUTQ"
