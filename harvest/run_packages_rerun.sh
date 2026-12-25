#!/bin/sh
# re-run fedora + opensuse after adding /usr/lib/sysimage/rpm (rpmdb lives there on rpm 4.20/6)
set -u
cd /Users/mds/codex-engine
sh harvest/run_packages_family.sh fedora fedora:45 data/packages/fedora-45-arm64-2026-12-25
sh harvest/run_packages_family.sh opensuse opensuse/tumbleweed data/packages/opensuse-tumbleweed-arm64-2026-12-25
for s in data/packages/*/; do python3 harvest/organize_packages.py "$s" >/dev/null || echo FAIL "$s"; done
python3 harvest/pkg_inventory.py --write > /Users/mds/.hermes/cache/scratch/r50/inv.txt 2>&1
echo DONE
