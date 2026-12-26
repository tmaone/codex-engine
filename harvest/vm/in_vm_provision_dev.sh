#!/bin/sh
# harvest/vm/in_vm_provision_dev.sh — the development frame inside a codex-* VM (2-R61a).
# Runs INSIDE the VM as root:
#   sudo env OUT=/var/tmp/codex-devprov HARVEST_DIR=/tmp/codex-harvest sh in_vm_provision_dev.sh
#
# The baseline (protocol 32) provision already installed the family's baseline frame + doc
# packages.  This script installs the DEVELOPMENT frame on top (harvest/vm/devframes.json,
# taken verbatim from the 2-R48 container frames / harvest/prep-dev-*.sh), reusing the
# in_vm_provision.sh pattern: every command is recorded (apt_commands.tsv / apt_rc.tsv /
# devprov.log) with its exit code, and the state before/after is captured for organize_dev.py:
#   meta/dev_frame.txt       frame definition (family, matched_with, docs_packages, notes, vm=)
#   meta/dev_packages.tsv    resolved versions of the frame packages (absent recorded)
#   meta/docs_before.tsv     man section counts BEFORE the dev frame (as shipped for dev)
#   meta/docs_before_total.txt
#   meta/added_packages.tsv  packages installed by the dev frame (packages_after - before)
#   meta/packages_before.tsv meta/packages.tsv, programs_before.tsv programs_after.tsv
#   meta/apt_commands.tsv meta/apt_rc.tsv, devprov.log, meta/devprov_started/finished
# Idempotent: a completed provision (meta/devprov_finished) is detected and skipped
# (FORCE_DEV=1 re-runs the install; apt-get install itself is idempotent).
set -u
OUT=${OUT:-/var/tmp/codex-devprov}
HARVEST_DIR=${HARVEST_DIR:-/tmp/codex-harvest}
. "$HARVEST_DIR/vm_common.sh"
. "$HARVEST_DIR/cfg_dev.env"
mkdir -p "$OUT/meta"
LOG=$OUT/devprov.log
TAB=$(printf '\t')
SEQ=0

log() { echo "$*" | tee -a "$LOG"; }

if [ -f "$OUT/meta/devprov_finished" ] && [ "${FORCE_DEV:-0}" != 1 ]; then
  log "-- dev frame already provisioned in this OUT (meta/devprov_finished; FORCE_DEV=1 to re-run)"
  exit 0
fi

log "== dev provision $FAM start $(date -u +%FT%TZ) owner=$OWNER"
echo "$(date -u +%FT%TZ)" >"$OUT/meta/devprov_started"
cp /etc/os-release "$OUT/meta/os-release" 2>/dev/null || true
uname -a >"$OUT/meta/uname.txt" 2>&1 || true
echo "$OWNER" >"$OUT/meta/owner.txt"
{
  command -v dpkg >/dev/null && dpkg --version | head -1
  command -v rpm >/dev/null && rpm --version
  command -v pacman >/dev/null && pacman --version | head -1
  command -v apk >/dev/null && apk --version
} >"$OUT/meta/pkgmgr" 2>&1 || true

# frame definition as pushed by provision_dev.sh (family/matched_with/docs_packages/notes/vm)
[ -f "$HARVEST_DIR/dev_frame.txt" ] && cp "$HARVEST_DIR/dev_frame.txt" "$OUT/meta/dev_frame.txt"

# ---- state BEFORE the dev frame (the "as shipped for dev" side) -------------
vm_docs_counts "$OUT/meta/docs_before.tsv" >"$OUT/meta/docs_before_total.txt"
echo "docs pages before dev frame: $(cat "$OUT/meta/docs_before_total.txt")"
vm_census "$OUT/programs_before.tsv"
cp "$OUT/programs_before.tsv" "$OUT/meta/programs_before.tsv"

: >"$OUT/meta/apt_commands.tsv"
: >"$OUT/meta/apt_rc.tsv"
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
  awk -F"$TAB" '$4=="install ok installed"{print $1}' "$OUT/meta/packages_before.tsv" | LC_ALL=C sort >"$OUT/meta/base_packages.txt"
  log "installed packages before dev frame: $(grep -c '' "$OUT/meta/base_packages.txt")"
  # as-shipped documentation of the VM was already restored by the baseline provision
  # (in_vm_provision.sh reinstall); a dev frame must still keep its own docs, so the
  # dpkg exclude file is removed when present.
  if [ -n "${DOCS_EXCLUDE:-}" ] && [ -f "$DOCS_EXCLUDE" ]; then
    rm -f "$DOCS_EXCLUDE" && log "removed $DOCS_EXCLUDE"
  fi
  apt_step show apt-get update
  # frame install list (plain names; @task entries via tasksel, as harvest/prep-dev-debian.sh)
  FRAME_PLAIN=""
  for p in $(cat "$HARVEST_DIR/frame_packages.txt"); do
    case "$p" in
      @*) : ;;
      *) FRAME_PLAIN="$FRAME_PLAIN $p" ;;
    esac
  done
  [ -n "$FRAME_PLAIN" ] && apt_step quiet apt-get install -y --no-install-recommends $FRAME_PLAIN
  for t in $(cat "$HARVEST_DIR/tasks.txt" 2>/dev/null); do
    apt_step quiet apt-get install -y --no-install-recommends tasksel
    tasksel --task-packages "$t" >"$OUT/meta/tasksel-$t.txt" 2>/dev/null || true
    if [ -s "$OUT/meta/tasksel-$t.txt" ]; then
      log "tasksel task $t: $(grep -c '' "$OUT/meta/tasksel-$t.txt") packages"
      apt_step quiet apt-get install -y --no-install-recommends $(cat "$OUT/meta/tasksel-$t.txt")
    else
      log "-- WARN: tasksel task $t has no package list"
    fi
  done
  # documentation level: install every doc package the configured apt sources know,
  # record the absent ones (Debian 13 has no manpages-posix)
  DOC_AVAIL=""; DOC_ABSENT=""
  for p in $(cat "$HARVEST_DIR/doc_packages.txt"); do
    if apt-cache show "$p" >/dev/null 2>&1; then DOC_AVAIL="$DOC_AVAIL $p"; else DOC_ABSENT="$DOC_ABSENT $p"; fi
  done
  [ -n "$DOC_ABSENT" ] && log "doc packages absent from the repo (recorded):$DOC_ABSENT"
  echo "$DOC_ABSENT" | sed 's/^ *//; s/ /,/g' >"$OUT/meta/doc_packages_absent.txt"
  [ -n "$DOC_AVAIL" ] && apt_step quiet apt-get install -y --no-install-recommends $DOC_AVAIL
  # resolved versions of the frame + doc packages (dev_packages.tsv, same list as prep-dev-*.sh)
  : >"$OUT/meta/dev_packages.tsv"
  for p in $(cat "$HARVEST_DIR/version_packages.txt"); do
    v=$(dpkg-query -W -f='${Version}' "$p" 2>/dev/null)
    printf '%s\t%s\n' "$p" "${v:-absent}" >>"$OUT/meta/dev_packages.tsv"
  done
  dpkg-query -W -f='${Package}\t${Version}\t${Architecture}\t${Status}\n' >"$OUT/meta/packages.tsv" 2>/dev/null
  dpkg-query -W -f='${Package}\t${Version}\t${Description}\n' >"$OUT/meta/descriptions.tsv" 2>/dev/null
  # packages the dev frame added (as-shipped vs added)
  awk -F"$TAB" '$4=="install ok installed"{print $1}' "$OUT/meta/packages.tsv" | LC_ALL=C sort >"$OUT/meta/packages_after_names.txt"
  comm -13 "$OUT/meta/base_packages.txt" "$OUT/meta/packages_after_names.txt" >"$OUT/meta/added_packages.txt"
  : >"$OUT/meta/added_packages.tsv"
  while IFS= read -r p; do
    [ -n "$p" ] || continue
    v=$(dpkg-query -W -f='${Version}' "$p" 2>/dev/null)
    printf '%s\t%s\n' "$p" "${v:-absent}" >>"$OUT/meta/added_packages.tsv"
  done <"$OUT/meta/added_packages.txt"
  log "packages after: $(grep -c '' "$OUT/meta/packages_after_names.txt") (added $(grep -c '' "$OUT/meta/added_packages.txt"))"
  if command -v mandb >/dev/null 2>&1; then
    apt_step quiet mandb --quiet
  fi
  ;;
*)
  log "PROVISION-DEV-FAIL: owner '$OWNER' not implemented in in_vm_provision_dev.sh (planned family)"
  exit 3
  ;;
esac

vm_docs_counts "$OUT/meta/docs_after.tsv" >"$OUT/meta/docs_after_total.txt"
vm_census "$OUT/programs_after.tsv"
log "programs census before dev frame: $(grep -c '' "$OUT/programs_before.tsv") after: $(grep -c '' "$OUT/programs_after.tsv")"
date -u +%FT%TZ >"$OUT/meta/devprov_finished"
log "== dev provision $FAM done $(date -u +%FT%TZ) docs_pages_before=$(cat "$OUT/meta/docs_before_total.txt") after=$(cat "$OUT/meta/docs_after_total.txt")"
