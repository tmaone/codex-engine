#!/bin/sh
# harvest/vm/in_vm_align.sh — frame alignment inside the VM (owner rule, 2-R52):
# install the container-frame packages the cloud image lacks (never GUI), record the delta.
# Input: $HARVEST_DIR/align_packages.txt (package names, one per line; from harvest/vm/vmframe.py).
# Writes $OUT/align/{installable.txt,uninstallable.txt,installed.tsv}
set -u
OUT=${OUT:-/var/tmp/codex-out.prov}
HARVEST_DIR=${HARVEST_DIR:-/tmp/codex-harvest}
. "$HARVEST_DIR/cfg.env"
LOG=$OUT/apt.log
TAB=$(printf '\t')
A=$OUT/align
mkdir -p "$A"
APP=$OUT/meta/apt_commands.tsv
SEQ=$(tail -1 "$APP" 2>/dev/null | cut -f1); SEQ=${SEQ:-0}
: >"$A/installable.txt"; : >"$A/uninstallable.txt"

for p in $(cat "$HARVEST_DIR/align_packages.txt"); do
  if apt-cache show --no-all-versions "$p" >/dev/null 2>&1; then
    echo "$p" >>"$A/installable.txt"
  else
    echo "$p" >>"$A/uninstallable.txt"
  fi
done
echo "frame-align: $(grep -c '' "$A/installable.txt") installable, $(grep -c '' "$A/uninstallable.txt") not in the archive"

if [ -s "$A/installable.txt" ]; then
  SEQ=$((SEQ + 1))
  PKGS=$(tr '\n' ' ' <"$A/installable.txt")
  echo "${SEQ}${TAB}apt-get install -y --no-install-recommends $PKGS" >>"$APP"
  echo "\$ apt-get install -y --no-install-recommends $PKGS" >>"$LOG"
  DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends $PKGS >>"$LOG" 2>&1
  rc=$?
  echo "rc=$rc" >>"$LOG"
  echo "${SEQ}${TAB}rc=$rc${TAB}apt-get install -y --no-install-recommends $PKGS" >>"$OUT/meta/apt_rc.tsv"
  if [ "$rc" != 0 ]; then
    # a name the archive cannot resolve (renamed/virtual) is dropped, the rest retried
    : >"$A/retry.txt"
    for p in $(cat "$A/installable.txt"); do apt-cache show --no-all-versions "$p" >/dev/null 2>&1 && echo "$p" >>"$A/retry.txt"; done
    echo "retry with $(grep -c '' "$A/retry.txt") candidates"
  fi
fi
{ echo "package${TAB}version"; for p in $(cat "$A/installable.txt"); do printf '%s\t%s\n' "$p" "$(dpkg-query -W -f='${Version}' "$p" 2>/dev/null || echo absent)"; done; } >"$A/installed.tsv"
DEBIAN_FRONTEND=noninteractive dpkg --configure -a >>"$LOG" 2>&1 || true
dpkg-query -W -f='${Package}\t${Version}\t${Architecture}\t${Status}\n' >"$OUT/meta/packages.tsv" 2>/dev/null
dpkg-query -W -f='${Package}\t${Version}\t${Description}\n' >"$OUT/meta/descriptions.tsv" 2>/dev/null
cp /var/lib/dpkg/status "$OUT/meta/dpkg-status.txt" 2>/dev/null || true
date -u +%FT%TZ >"$OUT/meta/align_finished"
echo "frame-align done $(date -u +%FT%TZ)"
