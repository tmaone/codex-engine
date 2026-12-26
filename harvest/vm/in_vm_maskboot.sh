#!/bin/sh
# harvest/vm/in_vm_maskboot.sh — run a command with /boot and /boot/efi masked by a tmpfs in a
# private mount namespace (root): unshare -m sh in_vm_maskboot.sh <cmd...>
# The probe sweeps invoke every program with help-looking arguments as root; a bootloader-config
# tool can take such an argument as a command and rewrite the boot configuration / initramfs
# (2-R53 fedora-45: after a sweep the VM never came back on the next start, with no disk writes).
set -u
mount -t tmpfs codex-boot-guard /boot 2>/dev/null || true
mkdir -p /boot/efi 2>/dev/null
mount -t tmpfs codex-efi-guard /boot/efi 2>/dev/null || true
echo "-- boot mask active: /boot shows $(ls /boot 2>/dev/null | wc -l | tr -d ' ') entries"
exec "$@"
