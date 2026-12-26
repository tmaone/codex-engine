#!/bin/sh
# reset the gentoo image build workspace (unmount binds, detach loop, remove tree)
set -u
W=/var/tmp/gentoo-build
for _d in dev sys proc; do umount -R -l "$W/mnt/$_d" 2>/dev/null || true; done
umount "$W/mnt/boot" 2>/dev/null || true
umount "$W/mnt" 2>/dev/null || true
for l in /dev/loop*; do [ -b "$l" ] || continue; losetup -d "$l" 2>/dev/null || true; done
rm -rf "$W"
rm -f /var/tmp/pretend.flag
echo "reset done"; mount | grep -c "$W" || true
