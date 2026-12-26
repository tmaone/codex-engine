#!/bin/sh
# build-VM wrapper: download the official image (kernel/grub/modules source), extract ref, build image
set -u
cd /var/tmp
curl -sS --max-time 1800 -o /var/tmp/di.qcow2 https://distfiles.gentoo.org/releases/arm64/autobuilds/20261220T234601Z/di-arm64-cloudinit-20261220T234601Z.qcow2
sha256sum /var/tmp/di.qcow2
sh /var/tmp/gentoo_ref_extract.sh /var/tmp/di.qcow2
rm -f /var/tmp/di.qcow2
sh /var/tmp/gentoo_img_build.sh /var/tmp/stage3-arm64-openrc.tar.xz /var/tmp/gentoo-out/gentoo-openrc-arm64-cloudimg-2026-12-26.qcow2 7 /var/tmp/gentoo-ref /tmp/lima-user.pub
