#!/bin/sh
# harvest/vm/in_vm_provision.sh — provision the VM (protocol 32 §4): baseline frame + doc packages.
# Runs INSIDE the VM as root (limactl shell <name> sudo sh /harvest/in_vm_provision.sh).
# Inputs copied to /harvest: vm_common.sh, cfg.env, frame_packages.txt, doc_packages.txt.
# Writes $OUT (default /var/tmp/codex-prov): apt.log, meta/apt_commands.tsv, packages_*.tsv,
# versions.tsv, docs_before.tsv, programs_before.tsv, programs_after.tsv.
set -u
OUT=${OUT:-/var/tmp/codex-prov}
HARVEST_DIR=${HARVEST_DIR:-/tmp/codex-harvest}
. "$HARVEST_DIR/vm_common.sh"
. "$HARVEST_DIR/cfg.env"
mkdir -p "$OUT/meta"
LOG=$OUT/apt.log
: >"$LOG"
TAB=$(printf '\t')
mkdir -p "$OUT/meta"

echo "== provision $FAM start $(date -u +%FT%TZ)"
echo "$(date -u +%FT%TZ)" >"$OUT/meta/provision_started"
cp /etc/os-release "$OUT/meta/os-release" 2>/dev/null || true
uname -a >"$OUT/meta/uname.txt" 2>&1 || true
echo "$OWNER" >"$OUT/meta/owner.txt"
vm_docs_counts "$OUT/meta/docs_before.tsv" >"$OUT/meta/docs_before_total.txt"
vm_census "$OUT/programs_before.tsv"
: >"$OUT/meta/apt_commands.tsv"
SEQ=0

# apt_step <show|quiet> <cmd...>: record the command, its exit code and full output
apt_step() {
  _mode=$1; shift
  SEQ=$((SEQ + 1))
  echo "${SEQ}${TAB}$*" >>"$OUT/meta/apt_commands.tsv"
  echo "\$ $*" >>"$LOG"
  echo "--- step $SEQ" >>"$LOG"
  if [ "$_mode" = show ]; then
    "$@" >>"$LOG" 2>&1
    _rc=$?
    tail -4 "$LOG"
  else
    "$@" >>"$LOG" 2>&1
    _rc=$?
  fi
  echo "rc=$_rc" >>"$LOG"
  echo "${SEQ}${TAB}rc=${_rc}${TAB}$*" >>"$OUT/meta/apt_rc.tsv"
  return 0
}

case "$OWNER" in
dpkg)
  export DEBIAN_FRONTEND=noninteractive
  dpkg-query -W -f='${Package}\t${Version}\t${Architecture}\t${Status}\n' >"$OUT/meta/packages_before.tsv" 2>/dev/null
  # as-shipped installed set (restored with --reinstall after the doc exclude is dropped, as prep-<family>.sh does)
  awk -F"$TAB" '$4=="install ok installed"{print $1}' "$OUT/meta/packages_before.tsv" >"$OUT/meta/base_packages.txt"
  echo "base packages: $(wc -l <"$OUT/meta/base_packages.txt")"
  # the cloud image drops /usr/share/man + /usr/share/doc through this file (docs suppressed by default)
  if [ -n "${DOCS_EXCLUDE:-}" ]; then
    rm -f "$DOCS_EXCLUDE" && echo "removed $DOCS_EXCLUDE"
  fi
  apt_step show apt-get update
  apt_step quiet apt-get install -y --no-install-recommends $(cat "$HARVEST_DIR/frame_packages.txt")
  apt_step quiet apt-get install -y --no-install-recommends $(cat "$HARVEST_DIR/doc_packages.txt")
  # restore the as-shipped documentation of the base packages
  apt_step quiet apt-get install -y --no-install-recommends --reinstall $(cat "$OUT/meta/base_packages.txt")
  dpkg-query -W -f='${Package}\t${Version}\t${Architecture}\t${Status}\n' >"$OUT/meta/packages.tsv" 2>/dev/null
  dpkg-query -W -f='${Package}\t${Version}\t${Description}\n' >"$OUT/meta/descriptions.tsv" 2>/dev/null
  cp /var/lib/dpkg/status "$OUT/meta/dpkg-status.txt" 2>/dev/null || true
  dpkg --version | head -1 >"$OUT/meta/pkgmgr" 2>&1 || true
  : >"$OUT/meta/versions.tsv"
  for p in $(cat "$HARVEST_DIR/frame_packages.txt") $(cat "$HARVEST_DIR/doc_packages.txt"); do
    v=$(dpkg-query -W -f='${Version}' "$p" 2>/dev/null)
    printf '%s\t%s\n' "$p" "${v:-absent}" >>"$OUT/meta/versions.tsv"
  done
  apt-cache pkgnames >"$OUT/meta/apt_pkgnames.txt" 2>/dev/null || true
  wc -l <"$OUT/meta/apt_pkgnames.txt" >"$OUT/meta/apt_pkgnames_count.txt"
  # whatis / man-db index rebuilt for the restored pages
  if command -v mandb >/dev/null 2>&1; then
    apt_step quiet mandb --quiet
  fi
  ;;
rpm|pacman|apk|emerge)
  echo "PROVISION-FAIL: owner $OWNER not implemented yet (this branch is filled in the family's migration task)"
  exit 3
  ;;
*)
  echo "PROVISION-FAIL: unknown owner '$OWNER'"; exit 3 ;;
esac

vm_docs_counts "$OUT/meta/docs_after.tsv" >"$OUT/meta/docs_after_total.txt"
vm_census "$OUT/programs_after.tsv"
date -u +%FT%TZ >"$OUT/meta/provision_finished"
echo "== provision $FAM done $(date -u +%FT%TZ) docs_pages_before=$(cat "$OUT/meta/docs_before_total.txt") after=$(cat "$OUT/meta/docs_after_total.txt")"
