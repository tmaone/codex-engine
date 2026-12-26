#!/bin/sh
set -u
for d in /var/tmp/gentoo-out /var/tmp/gentoo-ref /var/tmp/gentoo-build /var/tmp/gentoo-tree /var/tmp/gentoo-inspect; do
  [ -e "$d" ] && { rm -rf "$d"; echo "removed $d"; }
done
for f in /var/tmp/di-arm64-cloudinit.qcow2 /var/tmp/gentoo-inspect.qcow2 /var/tmp/di.qcow2 /var/tmp/di.raw; do
  [ -f "$f" ] && { rm -f "$f"; echo "removed $f"; }
done
df -h / | tail -1
