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
rpm)
  # ---- Fedora (dnf5) / openSUSE Tumbleweed (zypper): the 2-R53/2-R56 branches of
  # in_vm_provision.sh applied to the dev frame on top of the already-provisioned baseline
  # (the baseline installed the baseline frame + doc packages and restored the as-shipped docs;
  # this stage only ADDS the dev frame). No baseline reinstall here: on Fedora that reinstall is
  # what rewrote the ESP grub stub and dropped /boot/initramfs-*.img (2-R53).
  rpm -qa --qf '%{NAME}\t%{VERSION}-%{RELEASE}\t%{ARCH}\t%{VENDOR}\n' 2>/dev/null | LC_ALL=C sort >"$OUT/meta/packages_before.tsv"
  awk -F"$TAB" '$1!="gpg-pubkey" && $1 !~ /^gpg-pubkey-/{print $1}' "$OUT/meta/packages_before.tsv" | LC_ALL=C sort -u >"$OUT/meta/base_packages.txt"
  log "installed packages before dev frame: $(grep -c '' "$OUT/meta/base_packages.txt")"
  if command -v zypper >/dev/null 2>&1; then
    # openSUSE Tumbleweed: the vendor drop-in /usr/etc/zypp/zypp.conf.d/50-excludedocs.conf sets
    # rpm.install.excludedocs = yes. The baseline provision overlaid
    # /etc/zypp/zypp.conf.d/99-docs.conf (later file wins); re-assert it so every dev package
    # keeps its man pages/info/doc on install.
    mkdir -p /etc/zypp/zypp.conf.d
    printf '[main]\nrpm.install.excludedocs = no\n' >/etc/zypp/zypp.conf.d/99-docs.conf
    log "docs override: /etc/zypp/zypp.conf.d/99-docs.conf (rpm.install.excludedocs = no)"
    apt_step show zypper -n --gpg-auto-import-keys refresh
    # patterns carry their members as Recommends: install WITHOUT --no-recommends
    apt_step quiet zypper -n install -y $(cat "$HARVEST_DIR/frame_packages.txt") $(cat "$HARVEST_DIR/doc_packages.txt")
  else
    # Fedora (dnf5): tsflags=nodocs was cleared by the baseline provision, which also restored
    # the base packages' docs. Re-assert the cleared line (idempotent), refresh the metadata
    # (group data included), install the frame GROUPS (`@name` entries land in tasks.txt), the
    # plain frame packages and the doc packages.
    if [ -n "${DOCS_EXCLUDE:-}" ] && [ -f "$DOCS_EXCLUDE" ] && grep -q '^tsflags=nodocs' "$DOCS_EXCLUDE"; then
      sed -i 's/^tsflags=nodocs/#tsflags=nodocs (cleared by codex vm provision dev)/' "$DOCS_EXCLUDE"
      log "cleared tsflags=nodocs in $DOCS_EXCLUDE"
    fi
    apt_step show dnf -q makecache --refresh
    for g in $(cat "$HARVEST_DIR/tasks.txt" 2>/dev/null); do
      apt_step quiet dnf group install -y "$g"
    done
    apt_step quiet dnf install -y $(cat "$HARVEST_DIR/frame_packages.txt")
    apt_step quiet dnf install -y $(cat "$HARVEST_DIR/doc_packages.txt")
    # @Development Tools ships no compiler on Fedora 45 (2-R48 / spec §12.3): if the group set
    # left gcc out, install the compiler set harvest/prep-dev-fedora.sh installs explicitly.
    if ! command -v gcc >/dev/null 2>&1; then
      log "-- gcc absent after the groups: installing the compiler set explicitly (prep-dev-fedora.sh)"
      apt_step quiet dnf install -y gcc gcc-c++ autoconf automake libtool flex bison
    fi
  fi
  # shared rpm tail: package DB, descriptions, licences, resolved dev-frame versions, added set
  rpm -qa --qf '%{NAME}\t%{VERSION}-%{RELEASE}\t%{ARCH}\t%{VENDOR}\n' 2>/dev/null | LC_ALL=C sort >"$OUT/meta/packages.tsv"
  rpm -qa --qf '%{NAME}\t%{SUMMARY}\n' 2>/dev/null | LC_ALL=C sort >"$OUT/meta/descriptions.tsv"
  rpm -qa --qf '%{NAME}\t%{LICENSE}\n' 2>/dev/null | LC_ALL=C sort >"$OUT/meta/licenses.tsv"
  if command -v zypper >/dev/null 2>&1; then
    { rpm --version | head -1; zypper --version; } >"$OUT/meta/pkgmgr" 2>&1 || true
  else
    rpm --version | head -1 >"$OUT/meta/pkgmgr" 2>&1 || true
  fi
  : >"$OUT/meta/dev_packages.tsv"
  for p in $(cat "$HARVEST_DIR/version_packages.txt"); do
    v=$(rpm -q --qf '%{VERSION}-%{RELEASE}' "$p" 2>/dev/null)
    printf '%s\t%s\n' "$p" "${v:-absent}" >>"$OUT/meta/dev_packages.tsv"
  done
  awk -F"$TAB" '$1!="gpg-pubkey" && $1 !~ /^gpg-pubkey-/{print $1}' "$OUT/meta/packages.tsv" | LC_ALL=C sort -u >"$OUT/meta/packages_after_names.txt"
  LC_ALL=C comm -13 "$OUT/meta/base_packages.txt" "$OUT/meta/packages_after_names.txt" >"$OUT/meta/added_packages.txt"
  : >"$OUT/meta/added_packages.tsv"
  while IFS= read -r p; do
    [ -n "$p" ] || continue
    v=$(rpm -q --qf '%{VERSION}-%{RELEASE}' "$p" 2>/dev/null)
    printf '%s\t%s\n' "$p" "${v:-absent}" >>"$OUT/meta/added_packages.tsv"
  done <"$OUT/meta/added_packages.txt"
  log "packages after: $(grep -c '' "$OUT/meta/packages_after_names.txt") (added $(grep -c '' "$OUT/meta/added_packages.txt"))"
  if command -v mandb >/dev/null 2>&1; then
    apt_step quiet mandb --quiet
  fi
  ;;
pacman)
  # ---- Arch Linux ARM (rolling): the baseline provision already sysupgraded (-Syu) and
  # installed the baseline doc packages (man-db man-pages bash-completion). Arch ships its own
  # documentation (no doc-strip option, nothing to un-exclude, no base reinstall). The dev frame
  # refreshes the sync database only (-Sy) and never -Su, so the VM stays on the baseline
  # snapshot's package versions.
  pacman --version | head -1 >"$OUT/meta/pkgmgr" 2>&1 || true
  pacman -Q >"$OUT/meta/packages_before.tsv" 2>/dev/null || true
  awk '{print $1}' "$OUT/meta/packages_before.tsv" | LC_ALL=C sort -u >"$OUT/meta/base_packages.txt"
  log "installed packages before dev frame: $(grep -c '' "$OUT/meta/base_packages.txt")"
  apt_step show pacman -Sy --noconfirm
  apt_step quiet pacman -S --noconfirm --needed $(cat "$HARVEST_DIR/frame_packages.txt")
  # doc packages one group at a time: man-pages-posix is not in the Arch Linux ARM repo and a
  # single pacman call aborts the whole transaction when one target is missing (2-R48)
  DOC_AVAIL=""; DOC_ABSENT=""
  for p in $(cat "$HARVEST_DIR/doc_packages.txt"); do
    if pacman -Si "$p" >/dev/null 2>&1; then DOC_AVAIL="$DOC_AVAIL $p"; else DOC_ABSENT="$DOC_ABSENT $p"; fi
  done
  [ -n "$DOC_ABSENT" ] && log "doc packages absent from the repo (recorded):$DOC_ABSENT"
  echo "$DOC_ABSENT" | sed 's/^ *//; s/ /,/g' >"$OUT/meta/doc_packages_absent.txt"
  [ -n "$DOC_AVAIL" ] && apt_step quiet pacman -S --noconfirm --needed $DOC_AVAIL
  pacman -Q >"$OUT/meta/packages.tsv" 2>/dev/null || true
  pacman -Qi >"$OUT/meta/pkg-info.txt" 2>/dev/null || true
  awk -F' : ' '/^Name[ ]*:/{n=$2} /^Description[ ]*:/{printf "%s\t%s\n", n, $2}' \
    "$OUT/meta/pkg-info.txt" | LC_ALL=C sort >"$OUT/meta/descriptions.tsv" 2>/dev/null || true
  : >"$OUT/meta/dev_packages.tsv"
  for p in $(cat "$HARVEST_DIR/version_packages.txt"); do
    v=$(pacman -Q "$p" 2>/dev/null | awk '{print $2}')
    printf '%s\t%s\n' "$p" "${v:-absent}" >>"$OUT/meta/dev_packages.tsv"
  done
  awk '{print $1}' "$OUT/meta/packages.tsv" | LC_ALL=C sort -u >"$OUT/meta/packages_after_names.txt"
  LC_ALL=C comm -13 "$OUT/meta/base_packages.txt" "$OUT/meta/packages_after_names.txt" >"$OUT/meta/added_packages.txt"
  : >"$OUT/meta/added_packages.tsv"
  while IFS= read -r p; do
    [ -n "$p" ] || continue
    v=$(pacman -Q "$p" 2>/dev/null | awk '{print $2}')
    printf '%s\t%s\n' "$p" "${v:-absent}" >>"$OUT/meta/added_packages.tsv"
  done <"$OUT/meta/added_packages.txt"
  log "packages after: $(grep -c '' "$OUT/meta/packages_after_names.txt") (added $(grep -c '' "$OUT/meta/added_packages.txt"))"
  if command -v mandb >/dev/null 2>&1; then
    apt_step quiet mandb --quiet
  fi
  ;;
apk)
  # ---- Alpine Linux 3.24 (2-R61c): the baseline provision installed man-pages + mandoc + openrc
  # (211 -> 213 packages, 1,481 man pages).  apk has no doc-stripping: the dev frame's own docs
  # arrive with its packages.  Frame = build-base (binutils gcc g++ make musl-dev linux-headers)
  # + git + cmake + pkgconf + gdb + strace; docs = man-pages-posix + texinfo + bash-completion
  # (man-pages, mandoc are already in the baseline).
  apk --version 2>&1 | head -1 >"$OUT/meta/pkgmgr"
  apk info -v 2>/dev/null | LC_ALL=C sort >"$OUT/meta/packages_before.tsv"
  apk info 2>/dev/null | LC_ALL=C sort -u >"$OUT/meta/base_packages.txt"
  log "installed packages before dev frame: $(grep -c '' "$OUT/meta/base_packages.txt")"
  apt_step show apk update
  # doc packages: record the ones the configured repositories do not know, install the rest
  # with the frame in one transaction (`apk add` aborts when a target is missing)
  DOC_AVAIL=""; DOC_ABSENT=""
  for p in $(cat "$HARVEST_DIR/doc_packages.txt"); do
    if [ -n "$(apk search -x -q "$p" 2>/dev/null | head -1)" ]; then DOC_AVAIL="$DOC_AVAIL $p"; else DOC_ABSENT="$DOC_ABSENT $p"; fi
  done
  [ -n "$DOC_ABSENT" ] && log "doc packages absent from the repo (recorded):$DOC_ABSENT"
  echo "$DOC_ABSENT" | sed 's/^ *//; s/ /,/g' >"$OUT/meta/doc_packages_absent.txt"
  apt_step quiet apk add --no-cache $(cat "$HARVEST_DIR/frame_packages.txt") $DOC_AVAIL
  apk info -v 2>/dev/null | LC_ALL=C sort >"$OUT/meta/packages.tsv"
  apk info 2>/dev/null | LC_ALL=C sort -u >"$OUT/meta/packages_after_names.txt"
  apk list --installed 2>/dev/null | LC_ALL=C sort >"$OUT/meta/apk-list-installed.txt"
  # the apk branch of in_vm_provision.sh records the installed name list as descriptions.tsv
  cp "$OUT/meta/packages_after_names.txt" "$OUT/meta/descriptions.tsv"
  : >"$OUT/meta/dev_packages.tsv"
  for p in $(cat "$HARVEST_DIR/version_packages.txt"); do
    v=$(apk list --installed "$p" 2>/dev/null | head -1 | awk '{print $1}' | sed "s/^$p-//")
    printf '%s\t%s\n' "$p" "${v:-absent}" >>"$OUT/meta/dev_packages.tsv"
  done
  LC_ALL=C comm -13 "$OUT/meta/base_packages.txt" "$OUT/meta/packages_after_names.txt" >"$OUT/meta/added_packages.txt"
  : >"$OUT/meta/added_packages.tsv"
  while IFS= read -r p; do
    [ -n "$p" ] || continue
    v=$(apk list --installed "$p" 2>/dev/null | head -1 | awk '{print $1}' | sed "s/^$p-//")
    printf '%s\t%s\n' "$p" "${v:-absent}" >>"$OUT/meta/added_packages.tsv"
  done <"$OUT/meta/added_packages.txt"
  log "packages after: $(grep -c '' "$OUT/meta/packages_after_names.txt") (added $(grep -c '' "$OUT/meta/added_packages.txt"))"
  if command -v makewhatis >/dev/null 2>&1; then
    apt_step quiet makewhatis
  fi
  ;;
emerge)
  # ---- Gentoo (2-R61c): the baseline provision already installed the doc packages from the
  # official arm64 binhost (2-R58: USE="-systemd -sendmail -selinux" + --binpkg-respect-use=n
  # keeps portage from scheduling sys-apps/systemd on this OpenRC stage3).  The dev frame
  # (dev-vcs/git dev-build/cmake dev-util/pkgconf dev-debug/gdb) is merged with the same flags;
  # the doc packages are listed again so a missing one is attempted with the frame (--noreplace
  # is a no-op for what is installed).
  emerge --version 2>&1 | head -2 >"$OUT/meta/pkgmgr"
  ls -d /var/db/pkg/*/* 2>/dev/null | sed 's#^/var/db/pkg/##' | LC_ALL=C sort >"$OUT/meta/packages_before.tsv"
  ls -d /var/db/pkg/*/* 2>/dev/null | sed 's#^/var/db/pkg/##; s#-[0-9][^-]*\(-r[0-9]\+\)\?$##' | LC_ALL=C sort -u >"$OUT/meta/base_packages.txt"
  log "installed packages before dev frame: $(grep -c '' "$OUT/meta/base_packages.txt")"
  cp /etc/portage/make.conf "$OUT/meta/make.conf" 2>/dev/null || true
  readlink -f /etc/portage/make.profile >"$OUT/meta/make.profile" 2>&1
  cp /var/lib/portage/world "$OUT/meta/world.txt" 2>/dev/null || true
  emerge --info >"$OUT/meta/emerge-info.txt" 2>&1 || true
  FRAME_DOC="$(cat "$HARVEST_DIR/frame_packages.txt") $(cat "$HARVEST_DIR/doc_packages.txt")"
  # the rc of the last recorded apt_step (apt_step itself always returns 0 so the log keeps going)
  _last_rc() { tail -1 "$OUT/meta/apt_rc.tsv" | awk -F'\t' '{print $2}' | sed 's/^rc=//'; }
  _emerge() {  # logs through apt_step; extra flags may precede the atoms
    apt_step show env USE="-systemd -sendmail -selinux" ACCEPT_KEYWORDS="~arm64" emerge --getbinpkg \
      --usepkgonly --binpkg-respect-use=n --quiet-build=y -q --noreplace "$@"
  }
  _emerge $FRAME_DOC
  if [ "$(_last_rc)" != 0 ]; then
    # 2-R61c: the official arm64 binhost is built with the SYSTEMD profile's USE.  --binpkg-respect-use=n
    # avoids scheduling a rebuild, but the binpkg's own USE still pulls its deps: dev-vcs/git[keyring]
    # -> gnome-keyring -> gcr -> colord/at-spi2-core -> sys-apps/systemd, which soft-blocks the OpenRC
    # stage3's sys-apps/sysvinit.  Fall back to per-atom merges; an atom that still blocks is merged
    # --nodeps (the 2-R58 pattern for sudo/growpart) and its binary is smoke-tested below.
    log "-- combined emerge rc=$(_last_rc): systemd-USE binhost blocked part of the frame on this OpenRC stage3 — per-atom fallback"
    : >"$OUT/meta/nodeps_atoms.txt"
    for a in $FRAME_DOC; do
      _emerge "$a"
      if [ "$(_last_rc)" != 0 ]; then
        log "-- $a: blocked by the systemd-USE binhost — retrying with --nodeps (deps recorded, not merged)"
        _emerge --nodeps "$a"
        if [ "$(_last_rc)" = 0 ]; then echo "$a" >>"$OUT/meta/nodeps_atoms.txt"; else log "PROVISION-DEV-WARN: $a failed even with --nodeps"; fi
      fi
    done
    log "-- merged --nodeps: $(tr '\n' ' ' <"$OUT/meta/nodeps_atoms.txt")"
  fi
  # smoke test the frame commands (a --nodeps merge can leave a binary with an unresolved library)
  : >"$OUT/meta/frame_smoke.txt"
  for c in git cmake gdb pkgconf make; do
    _p=$(command -v "$c" 2>/dev/null || true)
    if [ -n "$_p" ]; then
      printf '%s\t%s\t%s\n' "$c" "$_p" "$("$c" --version 2>&1 | head -1)" >>"$OUT/meta/frame_smoke.txt"
    else
      printf '%s\tabsent\t-\n' "$c" >>"$OUT/meta/frame_smoke.txt"
    fi
  done
  log "frame smoke: $(tr '\n' ';' <"$OUT/meta/frame_smoke.txt")"
  ls -d /var/db/pkg/*/* 2>/dev/null | sed 's#^/var/db/pkg/##' | LC_ALL=C sort >"$OUT/meta/packages.tsv"
  ls -d /var/db/pkg/*/* 2>/dev/null | sed 's#^/var/db/pkg/##; s#-[0-9][^-]*\(-r[0-9]\+\)\?$##' | LC_ALL=C sort -u >"$OUT/meta/packages_after_names.txt"
  : >"$OUT/meta/descriptions.tsv"
  for d in /var/db/pkg/*/*; do
    [ -f "$d/DESCRIPTION" ] || continue
    n=$(echo "${d#/var/db/pkg/}" | sed 's#-[0-9][^-]*\(-r[0-9]\+\)\?$##')
    printf '%s\t%s\n' "$n" "$(head -1 "$d/DESCRIPTION" 2>/dev/null)" >>"$OUT/meta/descriptions.tsv"
  done
  LC_ALL=C sort -o "$OUT/meta/descriptions.tsv" "$OUT/meta/descriptions.tsv" 2>/dev/null || true
  ls -d /var/db/pkg/*/* >"$OUT/meta/vdb-listing.txt" 2>/dev/null || true
  : >"$OUT/meta/dev_packages.tsv"
  for p in $(cat "$HARVEST_DIR/version_packages.txt"); do
    v=$(basename "$(ls -d /var/db/pkg/$p-* 2>/dev/null | head -1)" 2>/dev/null)
    printf '%s\t%s\n' "$p" "${v:-absent}" >>"$OUT/meta/dev_packages.tsv"
  done
  LC_ALL=C comm -13 "$OUT/meta/base_packages.txt" "$OUT/meta/packages_after_names.txt" >"$OUT/meta/added_packages.txt"
  : >"$OUT/meta/added_packages.tsv"
  while IFS= read -r p; do
    [ -n "$p" ] || continue
    v=$(basename "$(ls -d /var/db/pkg/$p-* 2>/dev/null | head -1)" 2>/dev/null)
    printf '%s\t%s\n' "$p" "${v:-absent}" >>"$OUT/meta/added_packages.tsv"
  done <"$OUT/meta/added_packages.txt"
  log "packages after: $(grep -c '' "$OUT/meta/packages_after_names.txt") (added $(grep -c '' "$OUT/meta/added_packages.txt"))"
  if command -v mandb >/dev/null 2>&1; then
    apt_step quiet mandb --quiet
  fi
  ;;
nix)
  # ---- NixOS 26.11 (2-R61c): the baseline provision (in_vm_provision.sh nix branch) appended
  # the baseline frame + doc attrs to environment.systemPackages in /etc/nixos/configuration.nix
  # and ran `nixos-rebuild switch`.  The dev frame is the SAME mechanism: add the frame attrs
  # (gcc gnumake cmake pkg-config python3 gdb) + the dev doc attrs (man-pages-posix +
  # texinfoInteractive + bash-completion zsh fish — the 2-R48 docs_packages, whose container
  # spelling `texinfo-interactive` maps to the nixpkgs attribute texinfoInteractive) that the
  # baseline does not already carry, then one nixos-rebuild switch (closure from cache.nixos.org,
  # no compilation).  NO git: the 2-R48 frame leaves nixpkgs.git out (it collides with the
  # image's git-minimal on share/bash-completion/completions/git-prompt.sh); the VM's
  # git-minimal is the git the snapshot carries (2-R48, 2-R59).
  nix --version 2>&1 | head -1 >"$OUT/meta/pkgmgr"
  nix_sys_pkgs >"$OUT/meta/packages_before.tsv"
  log "installed packages before dev frame: $(grep -c '' "$OUT/meta/packages_before.tsv")"
  cp /etc/nixos/configuration.nix "$OUT/meta/configuration.before.nix" 2>/dev/null || true
  NIXPKGS=$(ls -d /nix/store/*-source/nixos 2>/dev/null | head -1 | sed 's,/nixos$,,' )
  echo "$NIXPKGS" >"$OUT/meta/nixpkgs-path.txt"
  DEV="$(cat "$HARVEST_DIR/frame_packages.txt") $(sed 's/texinfo-interactive/texinfoInteractive/' "$HARVEST_DIR/doc_packages.txt")"
  ADD=""
  for a in $DEV; do
    if ! sed -n '/environment.systemPackages/p' /etc/nixos/configuration.nix | grep -qE "(^|[[:space:]])$a([[:space:]]|\];|$)"; then
      ADD="$ADD $a"
    fi
  done
  if [ -n "$ADD" ]; then
    sed -i "/environment.systemPackages/ s/\];/$ADD ];/" /etc/nixos/configuration.nix
    log "-- configuration.nix: environment.systemPackages +=$ADD"
  else
    log "-- configuration.nix already carries every dev frame attr"
  fi
  grep -n 'environment.systemPackages' /etc/nixos/configuration.nix | head -2 >"$OUT/meta/configuration.patch.txt" 2>&1 || true
  cp /etc/nixos/configuration.nix "$OUT/meta/configuration.after.nix" 2>/dev/null || true
  apt_step show env NIX_PATH="nixpkgs=$NIXPKGS nixos-config=/etc/nixos/configuration.nix" nixos-rebuild switch
  nix_sys_pkgs >"$OUT/meta/packages.tsv"
  # names (name-version -> name): the first -<digit> boundary
  sed 's/-[0-9].*$//' "$OUT/meta/packages_before.tsv" | LC_ALL=C sort -u >"$OUT/meta/base_packages.txt"
  sed 's/-[0-9].*$//' "$OUT/meta/packages.tsv" | LC_ALL=C sort -u >"$OUT/meta/packages_after_names.txt"
  LC_ALL=C comm -13 "$OUT/meta/base_packages.txt" "$OUT/meta/packages_after_names.txt" >"$OUT/meta/added_packages.txt"
  : >"$OUT/meta/added_packages.tsv"
  while IFS= read -r p; do
    [ -n "$p" ] || continue
    v=$(awk -v p="$p" 'index($0, p"-")==1 {print substr($0, length(p)+2); exit}' "$OUT/meta/packages.tsv")
    printf '%s\t%s\n' "$p" "${v:-absent}" >>"$OUT/meta/added_packages.tsv"
  done <"$OUT/meta/added_packages.txt"
  log "packages after: $(grep -c '' "$OUT/meta/packages_after_names.txt") (added $(grep -c '' "$OUT/meta/added_packages.txt"))"
  # descriptions + resolved versions of the frame/doc attrs from the nixpkgs metadata of the
  # source the image was built from (same eval as the baseline nix branch)
  JQ=/run/current-system/sw/bin/jq
  [ -x "$JQ" ] || JQ=$(command -v jq 2>/dev/null || true)
  _list=$(echo $DEV | tr ' ' '\n' | sed 's/^/"/; s/$/"/' | tr '\n' ' ')
  nix-instantiate --eval --strict --json -E \
    "let p = import <nixpkgs> {}; as = [ $_list ]; in map (a: { name = p.\${a}.name or a; attr = a; version = p.\${a}.version or \"\"; description = p.\${a}.meta.description or \"\"; }) as" \
    >"$OUT/meta/attr-meta.json" 2>"$OUT/meta/attr-meta.err" || true
  if [ -s "$OUT/meta/attr-meta.json" ] && [ -n "$JQ" ]; then
    "$JQ" -r '.[] | [.name, .description] | @tsv' "$OUT/meta/attr-meta.json" | LC_ALL=C sort >"$OUT/meta/descriptions.tsv"
  fi
  : >"$OUT/meta/dev_packages.tsv"
  for p in $(cat "$HARVEST_DIR/version_packages.txt"); do
    v=""
    [ -s "$OUT/meta/attr-meta.json" ] && [ -n "$JQ" ] && v=$("$JQ" -r --arg a "$p" '.[] | select(.attr==$a) | .version' "$OUT/meta/attr-meta.json" | head -1)
    printf '%s\t%s\n' "$p" "${v:-absent}" >>"$OUT/meta/dev_packages.tsv"
  done
  if command -v mandb >/dev/null 2>&1; then
    apt_step quiet mandb --quiet
  fi
  ;;
*)
  log "PROVISION-DEV-FAIL: owner '$OWNER' not implemented in in_vm_provision_dev.sh (planned family)"
  exit 3
  ;;
esac

# ---- ssh must still answer after the dev frame (2-R61a Debian incident: re-running a task
# removed openssh-server). Record the unit/process/port state; restart the service if it is
# down, so a dev provision can never leave the VM unreachable.
_ssh=""
for u in sshd ssh; do
  if systemctl list-unit-files 2>/dev/null | grep -q "^$u\.service"; then _ssh=$u; break; fi
done
# OpenRC (alpine, gentoo — no systemd): sshd is an init script
_svc=""
if [ -z "$_ssh" ]; then
  for u in sshd ssh; do
    if [ -x "/etc/init.d/$u" ]; then _svc=$u; break; fi
  done
fi
{
  echo "unit=${_ssh:-${_svc:+openrc:$_svc}}"
  if [ -n "$_ssh" ]; then
    echo "state_before=$(systemctl is-active "$_ssh" 2>/dev/null)"
    if [ "$(systemctl is-active "$_ssh" 2>/dev/null)" != active ]; then
      echo "-- ssh not active after the dev frame: systemctl restart $_ssh"
      systemctl restart "$_ssh" 2>&1 || true
    fi
    echo "state_after=$(systemctl is-active "$_ssh" 2>/dev/null)"
  elif [ -n "$_svc" ]; then
    if rc-service "$_svc" status >/dev/null 2>&1; then echo "state_before=started"; else echo "state_before=stopped"; fi
    if ! rc-service "$_svc" status >/dev/null 2>&1; then
      echo "-- ssh not running after the dev frame: rc-service $_svc start"
      rc-service "$_svc" start 2>&1 || true
    fi
    if rc-service "$_svc" status >/dev/null 2>&1; then echo "state_after=started"; else echo "state_after=stopped"; fi
  fi
  echo "sshd_processes=$(pgrep -c -f 'sshd' 2>/dev/null || echo 0)"
  echo "listen22=$( (ss -ltn 2>/dev/null || netstat -ltn 2>/dev/null) | grep -c ':22 ' || true)"
} >"$OUT/meta/ssh_after.txt" 2>&1
log "ssh after dev frame: $(tr '\n' ' ' <"$OUT/meta/ssh_after.txt")"

vm_docs_counts "$OUT/meta/docs_after.tsv" >"$OUT/meta/docs_after_total.txt"
vm_census "$OUT/programs_after.tsv"
log "programs census before dev frame: $(grep -c '' "$OUT/programs_before.tsv") after: $(grep -c '' "$OUT/programs_after.tsv")"
date -u +%FT%TZ >"$OUT/meta/devprov_finished"
log "== dev provision $FAM done $(date -u +%FT%TZ) docs_pages_before=$(cat "$OUT/meta/docs_before_total.txt") after=$(cat "$OUT/meta/docs_after_total.txt")"
