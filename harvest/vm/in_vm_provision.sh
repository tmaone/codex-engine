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
  # frame packages: plain package names + tasksel task entries (`@standard` — the Debian
  # analogue of ubuntu-standard, as harvest/prep-debian.sh installs it)
  FRAME_PLAIN=""; FRAME_TASKS=""
  for p in $(cat "$HARVEST_DIR/frame_packages.txt"); do
    case "$p" in
      @*) FRAME_TASKS="$FRAME_TASKS ${p#@}" ;;
      *)  FRAME_PLAIN="$FRAME_PLAIN $p" ;;
    esac
  done
  [ -n "$FRAME_PLAIN" ] && apt_step quiet apt-get install -y --no-install-recommends $FRAME_PLAIN
  for t in $FRAME_TASKS; do
    apt_step quiet apt-get install -y --no-install-recommends tasksel
    tasksel --task-packages "$t" >"$OUT/meta/tasksel-$t.txt" 2>/dev/null || true
    if [ -s "$OUT/meta/tasksel-$t.txt" ]; then
      echo "tasksel task $t: $(wc -l <"$OUT/meta/tasksel-$t.txt" | tr -d ' ') packages"
      apt_step quiet apt-get install -y --no-install-recommends $(cat "$OUT/meta/tasksel-$t.txt")
    else
      echo "-- WARN: tasksel task $t has no package list"
    fi
  done
  apt_step quiet apt-get install -y --no-install-recommends $(cat "$HARVEST_DIR/doc_packages.txt")
  # restore the as-shipped documentation of the base packages
  apt_step quiet apt-get install -y --no-install-recommends --reinstall $(cat "$OUT/meta/base_packages.txt")
  dpkg-query -W -f='${Package}\t${Version}\t${Architecture}\t${Status}\n' >"$OUT/meta/packages.tsv" 2>/dev/null
  dpkg-query -W -f='${Package}\t${Version}\t${Description}\n' >"$OUT/meta/descriptions.tsv" 2>/dev/null
  cp /var/lib/dpkg/status "$OUT/meta/dpkg-status.txt" 2>/dev/null || true
  dpkg --version | head -1 >"$OUT/meta/pkgmgr" 2>&1 || true
  : >"$OUT/meta/versions.tsv"
  for p in $(cat "$HARVEST_DIR/frame_packages.txt") $(cat "$HARVEST_DIR/doc_packages.txt"); do
    case "$p" in @*) continue ;; esac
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
rpm)
  if command -v zypper >/dev/null 2>&1; then
    # ---- openSUSE Tumbleweed (zypper; pin owner is rpm: rpm package DB, zypper installer).
    # The image ships the vendor drop-in /usr/etc/zypp/zypp.conf.d/50-excludedocs.conf
    # (rpm.install.excludedocs = yes): the as-shipped image has 0 man files.  Override it in
    # /etc/zypp/zypp.conf.d/99-docs.conf (later file wins; harvest/prep-opensuse.sh), refresh,
    # install the doc + frame packages, then force-reinstall (-f) every installed package that
    # owns documentation paths so its own docs land.
    rpm -qa --qf '%{NAME}\t%{VERSION}-%{RELEASE}\t%{ARCH}\t%{VENDOR}\n' 2>/dev/null | LC_ALL=C sort >"$OUT/meta/packages_before.tsv"
    awk -F"$TAB" '$1!="gpg-pubkey" && $1 !~ /^gpg-pubkey-/{print $1}' "$OUT/meta/packages_before.tsv" | LC_ALL=C sort -u >"$OUT/meta/base_packages.txt"
    echo "base packages: $(grep -c '' "$OUT/meta/base_packages.txt")"
    [ -n "${DOCS_EXCLUDE:-}" ] && [ -f "$DOCS_EXCLUDE" ] && cp "$DOCS_EXCLUDE" "$OUT/meta/zypp-excludedocs.vendor.conf" 2>/dev/null
    mkdir -p /etc/zypp/zypp.conf.d
    printf '[main]\nrpm.install.excludedocs = no\n' >/etc/zypp/zypp.conf.d/99-docs.conf
    echo "docs override: /etc/zypp/zypp.conf.d/99-docs.conf (rpm.install.excludedocs = no)"
    apt_step show zypper -n --gpg-auto-import-keys refresh
    # patterns-base-* carry their members as Recommends: install WITHOUT --no-recommends
    apt_step quiet zypper -n install -y $(cat "$HARVEST_DIR/frame_packages.txt") $(cat "$HARVEST_DIR/doc_packages.txt")
    # packages that own documentation paths (the doc files were excluded at image build time):
    # reinstall them with -f.  Kernel packages are skipped: their post-install scripts rebuild the
    # initramfs and a reinstall can leave the VM unbootable (2-R53 fedora-45).
    : >"$OUT/meta/doc_owning_packages.txt"
    for p in $(cat "$OUT/meta/base_packages.txt"); do
      case "$p" in kernel-*) continue ;; esac
      if rpm -ql "$p" 2>/dev/null | grep -qE '^/usr/share/(man|doc|info|licenses|help)/'; then
        echo "$p" >>"$OUT/meta/doc_owning_packages.txt"
      fi
    done
    echo "doc-owning base packages: $(grep -c '' "$OUT/meta/doc_owning_packages.txt")"
    if [ -s "$OUT/meta/doc_owning_packages.txt" ]; then
      apt_step quiet zypper -n install -y -f --no-recommends $(cat "$OUT/meta/doc_owning_packages.txt")
    fi
    rpm -qa --qf '%{NAME}\t%{VERSION}-%{RELEASE}\t%{ARCH}\t%{VENDOR}\n' 2>/dev/null | LC_ALL=C sort >"$OUT/meta/packages.tsv"
    rpm -qa --qf '%{NAME}\t%{SUMMARY}\n' 2>/dev/null | LC_ALL=C sort >"$OUT/meta/descriptions.tsv"
    rpm -qa --qf '%{NAME}\t%{LICENSE}\n' 2>/dev/null | LC_ALL=C sort >"$OUT/meta/licenses.tsv"
    { rpm --version | head -1; zypper --version; } >"$OUT/meta/pkgmgr" 2>&1 || true
    : >"$OUT/meta/versions.tsv"
    for p in $(cat "$HARVEST_DIR/frame_packages.txt") $(cat "$HARVEST_DIR/doc_packages.txt"); do
      v=$(rpm -q --qf '%{VERSION}-%{RELEASE}' "$p" 2>/dev/null)
      printf '%s\t%s\n' "$p" "${v:-absent}" >>"$OUT/meta/versions.tsv"
    done
    # available package names from the configured repositories (`zypper packages`: S|Repo|Name|Ver|Arch)
    zypper --no-refresh -n packages 2>/dev/null \
      | awk -F'|' 'NF>=5 && $3 !~ /^ *Name *$/ && $1 !~ /^-/ {gsub(/^ +| +$/,"",$3); print $3}' \
      | LC_ALL=C sort -u >"$OUT/meta/repo_pkgnames.txt"
    wc -l <"$OUT/meta/repo_pkgnames.txt" | tr -d ' ' >"$OUT/meta/apt_pkgnames_count.txt"
    cp "$OUT/meta/repo_pkgnames.txt" "$OUT/meta/apt_pkgnames.txt" 2>/dev/null || true
    if command -v mandb >/dev/null 2>&1; then
      apt_step quiet mandb --quiet
    fi
  else
  # Fedora/RHEL: /etc/dnf/dnf.conf sets tsflags=nodocs in the container image (and may in the
  # cloud image) — clear it, install the doc packages + frame group, then reinstall the
  # as-shipped package set so its own documentation lands (mirrors harvest/prep-fedora.sh).
  rpm -qa --qf '%{NAME}\t%{VERSION}-%{RELEASE}\t%{ARCH}\t%{VENDOR}\n' 2>/dev/null | LC_ALL=C sort >"$OUT/meta/packages_before.tsv"
  awk -F"$TAB" '$1!="gpg-pubkey" && $1 !~ /^gpg-pubkey-/{print $1}' "$OUT/meta/packages_before.tsv" | LC_ALL=C sort -u >"$OUT/meta/base_packages.txt"
  # kernel packages own /boot/initramfs-*.img: a reinstall deletes the image and (dnf5 on this
  # cloud image) does not re-run the dracut generation, leaving the VM unbootable after a stop
  # (2-R53 fedora-45). They ship no man pages, so excluding them costs nothing; the guard below
  # rebuilds the initramfs if it is never the less missing.
  grep -vE '^(kernel|kernel-core|kernel-modules|kernel-modules-core|kernel-modules-extra|kernel-devel)$' \
    "$OUT/meta/base_packages.txt" >"$OUT/meta/base_packages.nokernel.txt"
  mv "$OUT/meta/base_packages.nokernel.txt" "$OUT/meta/base_packages.txt"
  echo "base packages: $(grep -c '' "$OUT/meta/base_packages.txt")"
  if [ -n "${DOCS_EXCLUDE:-}" ] && [ -f "$DOCS_EXCLUDE" ]; then
    sed -i 's/^tsflags=nodocs/#tsflags=nodocs (cleared by codex vm provision)/' "$DOCS_EXCLUDE" && echo "cleared tsflags=nodocs in $DOCS_EXCLUDE"
  fi
  apt_step show dnf -q makecache --refresh
  apt_step quiet dnf install -y $(cat "$HARVEST_DIR/doc_packages.txt")
  apt_step quiet dnf install -y $(cat "$HARVEST_DIR/frame_packages.txt")
  apt_step quiet dnf reinstall -y --skip-unavailable $(cat "$OUT/meta/base_packages.txt")
  # The grub2-* reinstall rewrites /boot/efi/EFI/fedora/grub.cfg with the image-build (mock/kiwi)
  # prefix: the next boot then cannot find /boot/grub2 and the VM never reaches systemd (2-R53
  # fedora-45). Restore the canonical Fedora ESP stub that points at the root fs UUID.
  ESPCFG=/boot/efi/EFI/fedora/grub.cfg
  if [ -f "$ESPCFG" ] && ! grep -q 'set prefix=($root)/boot/grub2' "$ESPCFG"; then
    _uuid=$(findmnt -no UUID / 2>/dev/null || awk -F'root=UUID=' '{print $2}' /proc/cmdline 2>/dev/null | cut -d' ' -f1)
    if [ -n "$_uuid" ]; then
      cp "$ESPCFG" "$OUT/meta/esp-grub.cfg.after-reinstall" 2>/dev/null || true
      {
        echo "search --no-floppy --fs-uuid --set=root $_uuid"
        echo "set prefix=(\$root)/boot/grub2"
        echo "configfile (\$root)/boot/grub2/grub.cfg"
      } >"$ESPCFG"
      echo "-- restored ESP stub $ESPCFG (root UUID $_uuid)"
    fi
  fi
  cp "$ESPCFG" "$OUT/meta/esp-grub.cfg.final" 2>/dev/null || true
  if ! ls /boot/initramfs-*.img >/dev/null 2>&1; then
    echo "-- initramfs missing after the reinstall: regenerating with dracut"
    apt_step show dracut --force --kver "$(uname -r)" "/boot/initramfs-$(uname -r).img"
  fi
  ls -l /boot/initramfs-*.img >"$OUT/meta/initramfs.txt" 2>&1 || true
  rpm -qa --qf '%{NAME}\t%{VERSION}-%{RELEASE}\t%{ARCH}\t%{VENDOR}\n' 2>/dev/null | LC_ALL=C sort >"$OUT/meta/packages.tsv"
  rpm -qa --qf '%{NAME}\t%{SUMMARY}\n' 2>/dev/null | LC_ALL=C sort >"$OUT/meta/descriptions.tsv"
  rpm -qa --qf '%{NAME}\t%{LICENSE}\n' 2>/dev/null | LC_ALL=C sort >"$OUT/meta/licenses.tsv"
  rpm --version | head -1 >"$OUT/meta/pkgmgr" 2>&1 || true
  : >"$OUT/meta/versions.tsv"
  for p in $(cat "$HARVEST_DIR/frame_packages.txt") $(cat "$HARVEST_DIR/doc_packages.txt"); do
    case "$p" in @*) continue ;; esac
    v=$(rpm -q --qf '%{VERSION}-%{RELEASE}' "$p" 2>/dev/null)
    printf '%s\t%s\n' "$p" "${v:-absent}" >>"$OUT/meta/versions.tsv"
  done
  ( dnf -q repoquery --available --qf '%{name}\n' 2>/dev/null | LC_ALL=C sort -u || true ) >"$OUT/meta/repo_pkgnames.txt"
  wc -l <"$OUT/meta/repo_pkgnames.txt" | tr -d ' ' >"$OUT/meta/apt_pkgnames_count.txt"
  cp "$OUT/meta/repo_pkgnames.txt" "$OUT/meta/apt_pkgnames.txt" 2>/dev/null || true
  if command -v mandb >/dev/null 2>&1; then
    apt_step quiet mandb --quiet
  fi
  fi
  ;;
pacman)
  # Arch Linux ARM (rolling): the image ships its own documentation (no doc-stripping, no
  # `!docs` option), so there is nothing to un-exclude and no base reinstall: bring the image
  # to the current sync databases once (`pacman -Syu`), then install the frame + doc packages
  # (harvest/prep-arch.sh: man-db man-pages bash-completion) with --needed.
  pacman --version | head -1 >"$OUT/meta/pkgmgr" 2>&1 || true
  pacman -Q >"$OUT/meta/packages_before.tsv" 2>/dev/null || true
  awk '{print $1}' "$OUT/meta/packages_before.tsv" >"$OUT/meta/base_packages.txt"
  echo "base packages: $(grep -c '' "$OUT/meta/packages_before.tsv")"
  apt_step show pacman -Syu --noconfirm
  apt_step quiet pacman -S --noconfirm --needed $(cat "$HARVEST_DIR/frame_packages.txt" "$HARVEST_DIR/doc_packages.txt")
  pacman -Q >"$OUT/meta/packages.tsv" 2>/dev/null || true
  pacman -Qi >"$OUT/meta/pkg-info.txt" 2>/dev/null || true
  # name <TAB> description from `pacman -Qi`
  awk -F' : ' '/^Name[ ]*:/{n=$2} /^Description[ ]*:/{printf "%s\t%s\n", n, $2}' \
    "$OUT/meta/pkg-info.txt" | LC_ALL=C sort >"$OUT/meta/descriptions.tsv" 2>/dev/null || true
  : >"$OUT/meta/versions.tsv"
  for p in $(cat "$HARVEST_DIR/frame_packages.txt") $(cat "$HARVEST_DIR/doc_packages.txt"); do
    v=$(pacman -Q "$p" 2>/dev/null | awk '{print $2}')
    printf '%s\t%s\n' "$p" "${v:-absent}" >>"$OUT/meta/versions.tsv"
  done
  pacman -Slq 2>/dev/null | LC_ALL=C sort -u >"$OUT/meta/repo_pkgnames.txt" || true
  wc -l <"$OUT/meta/repo_pkgnames.txt" | tr -d ' ' >"$OUT/meta/apt_pkgnames_count.txt"
  cp "$OUT/meta/repo_pkgnames.txt" "$OUT/meta/apt_pkgnames.txt" 2>/dev/null || true
  if command -v mandb >/dev/null 2>&1; then
    apt_step quiet mandb --quiet
  fi
  ;;
apk)
  # ---- Alpine Linux (apk; owner = apk, apk-tools 3): the alpine-cloudimage aarch64 image is
  # minimal — 211 packages as shipped, init = busybox `init` under OpenRC, and NO /usr/share/man
  # at all.  apk has no doc-stripping option: there is nothing to un-exclude and no base
  # reinstall; docs arrive with the packages that ship them (harvest/prep-alpine.sh: man-pages
  # mandoc; 2-R49: openrc is the service manager in the VM, the container needed `apk add openrc`).
  apk --version 2>&1 | head -1 >"$OUT/meta/pkgmgr"
  apk info -v 2>/dev/null | LC_ALL=C sort >"$OUT/meta/packages_before.tsv"
  apk info 2>/dev/null | LC_ALL=C sort -u >"$OUT/meta/base_packages.txt"
  echo "base packages: $(grep -c '' "$OUT/meta/packages_before.tsv")"
  # as shipped: man pages present before any install (0 on this image)
  cp /etc/apk/repositories "$OUT/meta/apk-repositories.txt" 2>/dev/null || true
  apt_step show apk update
  apt_step quiet apk add --no-cache $(cat "$HARVEST_DIR/frame_packages.txt") $(cat "$HARVEST_DIR/doc_packages.txt")
  apk info -v 2>/dev/null | LC_ALL=C sort >"$OUT/meta/packages.tsv"
  # descriptions: `apk info` is the installed name list on apk-tools 3 (as in the container
  # harvest, in_container.sh apk arm: apk info > descriptions.tsv); `apk list --installed`
  # carries origin/licence per package for the packages layer.
  apk info 2>/dev/null | LC_ALL=C sort >"$OUT/meta/descriptions.tsv"
  apk list --installed 2>/dev/null | LC_ALL=C sort >"$OUT/meta/apk-list-installed.txt"
  : >"$OUT/meta/versions.tsv"
  for p in $(cat "$HARVEST_DIR/frame_packages.txt") $(cat "$HARVEST_DIR/doc_packages.txt"); do
    v=$(apk list --installed "$p" 2>/dev/null | head -1 | awk '{print $1}' | sed "s/^$p-//")
    printf '%s\t%s\n' "$p" "${v:-absent}" >>"$OUT/meta/versions.tsv"
  done
  # available package names in the configured repositories (main + community indexes)
  apk search -q 2>/dev/null | LC_ALL=C sort -u >"$OUT/meta/repo_pkgnames.txt"
  wc -l <"$OUT/meta/repo_pkgnames.txt" | tr -d ' ' >"$OUT/meta/apt_pkgnames_count.txt"
  cp "$OUT/meta/repo_pkgnames.txt" "$OUT/meta/apt_pkgnames.txt" 2>/dev/null || true
  # mandoc's index rebuild (makewhatis) when mandoc is installed
  if command -v makewhatis >/dev/null 2>&1; then
    apt_step quiet makewhatis
  fi
  ;;
emerge)
  # ---- Gentoo (portage 3 + emerge): the cloud image is built from the official
  # stage3-arm64-openrc tarball (harvest/vm/gentoo_img_build.sh) and ships its documentation
  # (man-db + man-pages + texinfo, docs are never stripped by portage).  The frame packages
  # (harvest/prep-gentoo.sh) and the POSIX man pages (2-R45) come from the official arm64
  # binhost as binaries only: --getbinpkg --usepkgonly --binpkg-respect-use=n.  The binhost is
  # built with the systemd profile's USE (sys-apps/dbus: USE=systemd) — USE="-systemd -sendmail -selinux" keeps
  # portage from scheduling sys-apps/systemd, which blocks this openrc stage3 (2-R48 lesson).
  emerge --version 2>&1 | head -2 >"$OUT/meta/pkgmgr"
  ls -d /var/db/pkg/*/* 2>/dev/null | sed 's#^/var/db/pkg/##' | LC_ALL=C sort >"$OUT/meta/packages_before.tsv"
  ls -d /var/db/pkg/*/* 2>/dev/null | sed 's#^/var/db/pkg/##; s#-[0-9][^-]*\(-r[0-9]\+\)\?$##' | LC_ALL=C sort -u >"$OUT/meta/base_packages.txt"
  echo "base packages: $(grep -c '' "$OUT/meta/packages_before.tsv")"
  cp /etc/portage/make.conf "$OUT/meta/make.conf" 2>/dev/null || true
  readlink -f /etc/portage/make.profile >"$OUT/meta/make.profile" 2>&1
  cp /etc/portage/binrepos.conf/gentoo.conf "$OUT/meta/binrepos-gentoo.conf" 2>/dev/null || true
  cp /var/lib/portage/world "$OUT/meta/world.txt" 2>/dev/null || true
  emerge --info >"$OUT/meta/emerge-info.txt" 2>&1 || true
  FRAME_DOC="$(cat "$HARVEST_DIR/frame_packages.txt") $(cat "$HARVEST_DIR/doc_packages.txt")"
  apt_step show env USE="-systemd -sendmail -selinux" ACCEPT_KEYWORDS="~arm64" emerge --getbinpkg --usepkgonly \
    --binpkg-respect-use=n --quiet-build=y -q --noreplace $FRAME_DOC
  ls -d /var/db/pkg/*/* 2>/dev/null | sed 's#^/var/db/pkg/##' | LC_ALL=C sort >"$OUT/meta/packages.tsv"
  # descriptions from the vdb DESCRIPTION files
  : >"$OUT/meta/descriptions.tsv"
  for d in /var/db/pkg/*/*; do
    [ -f "$d/DESCRIPTION" ] || continue
    n=$(echo "${d#/var/db/pkg/}" | sed 's#-[0-9][^-]*\(-r[0-9]\+\)\?$##')
    printf '%s\t%s\n' "$n" "$(head -1 "$d/DESCRIPTION" 2>/dev/null)" >>"$OUT/meta/descriptions.tsv"
  done
  LC_ALL=C sort -o "$OUT/meta/descriptions.tsv" "$OUT/meta/descriptions.tsv" 2>/dev/null || true
  ls -d /var/db/pkg/*/* >"$OUT/meta/vdb-listing.txt" 2>/dev/null || true
  : >"$OUT/meta/versions.tsv"
  for p in $FRAME_DOC; do
    v=$(ls -d /var/db/pkg/"$p"-* 2>/dev/null | head -1 | sed "s#^/var/db/pkg/$p-##")
    printf '%s\t%s\n' "$p" "${v:-absent}" >>"$OUT/meta/versions.tsv"
  done
  # available package names: the cached binhost index (official arm64 binpackages), else the
  # ebuild tree's <cat>/<pkg> names
  : >"$OUT/meta/repo_pkgnames.txt"
  for f in /var/cache/binhost/gentoo/Packages /var/cache/binhost/gentoo/Packages.gz; do
    [ -f "$f" ] || continue
    case "$f" in
      *.gz) gzip -dc "$f" 2>/dev/null ;;
      *) cat "$f" 2>/dev/null ;;
    esac | sed -n 's/^CPV: //p' | sed 's#-[0-9][^-]*\(-r[0-9]\+\)\?$##' | LC_ALL=C sort -u >"$OUT/meta/repo_pkgnames.txt"
    break
  done
  if [ ! -s "$OUT/meta/repo_pkgnames.txt" ]; then
    find /var/db/repos/gentoo -maxdepth 3 -name '*.ebuild' 2>/dev/null \
      | sed 's#^/var/db/repos/gentoo/##; s#/[^/]*\.ebuild$##' | LC_ALL=C sort -u >"$OUT/meta/repo_pkgnames.txt"
  fi
  wc -l <"$OUT/meta/repo_pkgnames.txt" | tr -d ' ' >"$OUT/meta/apt_pkgnames_count.txt"
  cp "$OUT/meta/repo_pkgnames.txt" "$OUT/meta/apt_pkgnames.txt" 2>/dev/null || true
  if command -v mandb >/dev/null 2>&1; then
    apt_step quiet mandb --quiet
  fi
  ;;

nix)
# ---- NixOS (2-R59): owner = nix; the installed set is the system path profile
# (`nix-env -q -p /run/current-system/sw`, name-version lines).  The image is a default
# minimal NixOS built from the container snapshot's nixpkgs channel revision
# (26.11.2320.ff8c1669a92f).  The container frame (37 corePackages/defaultPackages +
# 47 system + 7 image-default attrs, plus the 5 doc attrs) goes into
# /etc/nixos/configuration.nix (environment.systemPackages) and the system is rebuilt with
# `nixos-rebuild switch` — the nixpkgs source store path is in the image (nix.nixPath),
# so the rebuild evaluates <nixpkgs> with no channel fetch.  nix has no doc-stripping:
# the docs arrive with the packages (share/man, share/info, share/doc linked into
# /run/current-system/sw by environment.pathsToLink).
  nix --version 2>&1 | head -1 >"$OUT/meta/pkgmgr"
  nix_sys_pkgs >"$OUT/meta/packages_before.tsv"
  echo "base packages: $(grep -c '' "$OUT/meta/packages_before.tsv")"
  cp /etc/nixos/configuration.nix "$OUT/meta/configuration.before.nix" 2>/dev/null || true
  cp /etc/os-release "$OUT/meta/os-release" 2>/dev/null || true
  # the nixpkgs source the image was built from = <nixpkgs> of the running system
  NIXPKGS=$(ls -d /nix/store/*-source/nixos 2>/dev/null | head -1 | sed 's,/nixos$,,')
  echo "$NIXPKGS" >"$OUT/meta/nixpkgs-path.txt"
  echo "nixpkgs source: ${NIXPKGS:-NOT FOUND}"
  FRAME_DOC="$(cat "$HARVEST_DIR/frame_packages.txt") $(cat "$HARVEST_DIR/doc_packages.txt")"
  if grep -q 'environment.systemPackages = \[ \];' /etc/nixos/configuration.nix; then
    sed -i "s|^  environment.systemPackages = \[ \];|  environment.systemPackages = with pkgs; [ $FRAME_DOC ];|" \
      /etc/nixos/configuration.nix
    echo "-- configuration.nix: environment.systemPackages = the container frame ($(echo $FRAME_DOC | wc -w | tr -d ' ') attrs)"
  else
    echo "-- configuration.nix already carries environment.systemPackages (kept)"
  fi
  grep -n 'environment.systemPackages' /etc/nixos/configuration.nix | head -2 >"$OUT/meta/configuration.patch.txt" 2>&1 || true
  cp /etc/nixos/configuration.nix "$OUT/meta/configuration.after.nix" 2>/dev/null || true
  apt_step show env NIX_PATH="nixpkgs=$NIXPKGS nixos-config=/etc/nixos/configuration.nix" nixos-rebuild switch
  nix_sys_pkgs >"$OUT/meta/packages.tsv"
  # descriptions + versions of the frame/doc attrs, from the nixpkgs metadata of the source
  # the image was built from (nixpkgs attr eval — the container snapshot's descriptions came
  # from `nix-env -q --json --meta` on its profile; NixOS's system path has no manifest, so
  # the attr list is the frame itself).  Base default-system packages: no description.
  JQ=/run/current-system/sw/bin/jq
  [ -x "$JQ" ] || JQ=$(command -v jq 2>/dev/null || true)
  _list=$(echo $FRAME_DOC | tr ' ' '\n' | sed 's/^/"/; s/$/"/' | tr '\n' ' ')
  nix-instantiate --eval --strict --json -E \
    "let p = import <nixpkgs> {}; as = [ \"$_list\" ]; in map (a: { name = p.\${a}.name or a; attr = a; version = p.\${a}.version or \"\"; description = p.\${a}.meta.description or \"\"; }) as" \
    >"$OUT/meta/attr-meta.json" 2>"$OUT/meta/attr-meta.err" || true
  if [ -s "$OUT/meta/attr-meta.json" ] && [ -n "$JQ" ]; then
    "$JQ" -r '.[] | [.name, .description] | @tsv' "$OUT/meta/attr-meta.json" | LC_ALL=C sort >"$OUT/meta/descriptions.tsv"
    "$JQ" -r '.[] | [.attr, .version] | @tsv' "$OUT/meta/attr-meta.json" | LC_ALL=C sort >"$OUT/meta/versions.tsv"
  fi
  # repository package-name universe: the nixpkgs top-level attribute names
  # (`builtins.attrNames (import <nixpkgs> {})` — one eval, ~29k attributes in 1 s); if the
  # evaluation does not finish the source-derived attribute names are recorded instead
  nix-instantiate --eval --strict --json -E "builtins.attrNames (import <nixpkgs> {})" \
    >"$OUT/meta/nixpkgs-attrs.json" 2>"$OUT/meta/nixpkgs-attrs.err" &
  _npid=$!
  _w=0
  while kill -0 "$_npid" 2>/dev/null && [ "$_w" -lt 420 ]; do sleep 5; _w=$((_w + 5)); done
  if kill -0 "$_npid" 2>/dev/null; then kill "$_npid" 2>/dev/null; echo "attr eval timeout after ${_w}s"; fi
  if [ -s "$OUT/meta/nixpkgs-attrs.json" ] && [ -x /run/current-system/sw/bin/jq ]; then
    /run/current-system/sw/bin/jq -r '.[]' "$OUT/meta/nixpkgs-attrs.json" | LC_ALL=C sort -u >"$OUT/meta/repo_pkgnames.txt"
    echo "repo names: nixpkgs attrNames (nix-instantiate eval)"
  else
    { [ -n "$NIXPKGS" ] && grep -oE "^  [a-zA-Z_][a-zA-Z0-9_'-]* =" "$NIXPKGS/pkgs/top-level/all-packages.nix" | sed "s/ =//; s/^  //"
      [ -n "$NIXPKGS" ] && ls "$NIXPKGS/pkgs/by-name"/*/*/package.nix 2>/dev/null | awk -F/ '{print $(NF-2)}'
    } | LC_ALL=C sort -u >"$OUT/meta/repo_pkgnames.txt"
    echo "-- attr eval did not complete; repo names from the nixpkgs source tree: $(grep -c '' "$OUT/meta/repo_pkgnames.txt")"
  fi
  wc -l <"$OUT/meta/repo_pkgnames.txt" | tr -d ' ' >"$OUT/meta/apt_pkgnames_count.txt"
  cp "$OUT/meta/repo_pkgnames.txt" "$OUT/meta/apt_pkgnames.txt" 2>/dev/null || true
  if command -v mandb >/dev/null 2>&1; then
    apt_step quiet mandb --quiet
  fi
  ;;
*)
  echo "PROVISION-FAIL: unknown owner '$OWNER'"; exit 3 ;;
esac

vm_docs_counts "$OUT/meta/docs_after.tsv" >"$OUT/meta/docs_after_total.txt"
vm_census "$OUT/programs_after.tsv"
date -u +%FT%TZ >"$OUT/meta/provision_finished"
echo "== provision $FAM done $(date -u +%FT%TZ) docs_pages_before=$(cat "$OUT/meta/docs_before_total.txt") after=$(cat "$OUT/meta/docs_after_total.txt")"
