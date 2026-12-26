#!/bin/sh
# harvest/vm/nixos_img_build.sh — build the NixOS 26.11 aarch64 Lima image (2-R59).
# NixOS publishes only install ISOs for aarch64 and Lima has no nixos template, so the image
# is built from the nixpkgs 26.11 channel revision the container snapshot came from
# (nixos-26.11.2320.ff8c1669a92f): the system toplevel is built inside the nixos/nix:latest
# container (closure from cache.nixos.org, nothing compiled) and the disk image is assembled
# by harvest/vm/nixos_img/assemble_image.sh (nix-env --store chroot store, systemd-boot on the
# ESP, mke2fs -d for the ext4 root, mcopy for the ESP).
# Do NOT switch to nixos/lib/make-disk-image.nix: its helper VM needs the kvm system feature
# and virtiofsd (/dev/fuse, absent in the container), and its cptofs (LKL) fails with EINVAL
# on readdir in the build staging root (2-R59 §1).
#
# usage: sh harvest/vm/nixos_img_build.sh      (docker + colima on the host, host qemu-img)
set -eu
REPO=$(cd "$(dirname "$0")/../.." && pwd)
NIXPKGS_SRC=/nix/store/8dnrjwmmxbrh2a8n6q5wi8kqsmg4bakl-source   # nixpkgs of the nixos/nix:latest image
CNAME=codex-nixos-build
IMAGE="$REPO/data/vm/images/nixos-26.11.2320-aarch64-cloudimg-2026-12-26.qcow2"
LOG="$REPO/data/vm/nixos-img-build.log"

echo "== nixos image build (nixpkgs $NIXPKGS_SRC) -> $IMAGE" | tee "$LOG"
docker rm -f "$CNAME" >/dev/null 2>&1 || true
docker run -d --name "$CNAME" nixos/nix:latest sleep infinity >/dev/null
sleep 1
docker cp "$REPO/harvest/vm/nixos_img/." "$CNAME:/build"

# 1. system toplevel (default minimal NixOS + the Lima bits of configuration.nix)
docker exec "$CNAME" /root/.nix-profile/bin/bash -c \
  "nix-build /build/system.nix -I nixpkgs=$NIXPKGS_SRC --no-out-link" | tee -a "$LOG" | tail -2
TOP=$(docker exec "$CNAME" /root/.nix-profile/bin/bash -c \
  "nix-build /build/system.nix -I nixpkgs=$NIXPKGS_SRC --no-out-link" | tail -1)
# 2. channel profile (channels/nixos -> the pinned nixpkgs source) and the image tools
CHANNEL=$(docker exec "$CNAME" /root/.nix-profile/bin/bash -c \
  "nix-build /build/channel.nix -I nixpkgs=$NIXPKGS_SRC --no-out-link" | tail -1)
TOOLS=$(docker exec "$CNAME" /root/.nix-profile/bin/bash -c \
  "nix-build -I nixpkgs=$NIXPKGS_SRC --no-out-link -E 'with import <nixpkgs> {}; buildEnv { name = \"imgtools\"; paths = [ e2fsprogs util-linux dosfstools mtools qemu-utils coreutils ]; }'" | tail -1)
# 3. assemble the qcow2 (6 GiB root + 260 MiB ESP)
docker exec "$CNAME" /root/.nix-profile/bin/bash -c \
  "PATH=$TOOLS/bin:\$PATH CHANNEL=$CHANNEL sh /build/assemble_image.sh $TOP /tmp/nixos.qcow2 6144 260" | tee -a "$LOG" | tail -4
docker cp "$CNAME:/tmp/nixos.qcow2" "$IMAGE"
shasum -a 256 "$IMAGE" | tee "$IMAGE.sha256"
ls -l "$IMAGE" | tee -a "$LOG"
echo "-- container $CNAME left running (sleep infinity) for rebuilds; remove with: docker rm -f $CNAME"
