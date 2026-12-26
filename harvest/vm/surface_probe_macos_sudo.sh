#!/bin/sh
# harvest/vm/surface_probe_macos_sudo.sh — run the macOS host surface probe WITH root
# to close the root-gated residue listed in data/system/macos-27.3-arm64-2026-12-25/surface/ROOT-GATED.json
# (protocol 33, 2-R65a). Every enumerator in the catalogue is read-only (sfltool dumpbtm,
# pfctl -s, socketfilterfw --get*, profiles show/list, spctl --list, fdesetup status, kmutil
# showloaded, bputil -d/-l, log config --status, systemsetup -get*, tmutil isexcluded,
# security dump-keychain | grep -c, TCC.db SELECT, crontab -l, launchctl dirs …); the probe
# applies a deny list and per-command timeouts, and redacts credential material.
#
# Usage (in a normal terminal, it will ask for your password):
#   sudo sh /Users/mds/codex-engine/harvest/vm/surface_probe_macos_sudo.sh
set -e
REPO=/Users/mds/codex-engine
PY=/usr/bin/python3
SNAP=macos-27.3-arm64-2026-12-25
OWNER=mds:staff
cd "$REPO"
"$PY" harvest/vm/surface_probe.py --family macos-27.3 --snapshot "$SNAP" --as-root
chown -R "$OWNER" "data/system/$SNAP/surface"
echo "surface probe (root) done — outputs re-owned to $OWNER"
