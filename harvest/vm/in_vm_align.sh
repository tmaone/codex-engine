#!/bin/sh
# harvest/vm/in_vm_align.sh — frame alignment inside the VM (owner rule, 2-R52):
# install the container-frame packages the cloud image lacks (never GUI), record the delta.
# Input: $HARVEST_DIR/align_packages.txt (package names, one per line; from harvest/vm/vmframe.py).
# Writes $OUT/align/{installable.txt,uninstallable.txt,installed.tsv}
# Branches: OWNER=dpkg (apt) | rpm (dnf) — the rest is filled in the family's migration task.
set -u
OUT=${OUT:-/var/tmp/codex-out.prov}
HARVEST_DIR=${HARVEST_DIR:-/tmp/codex-harvest}
. "$HARVEST_DIR/vm_common.sh"
. "$HARVEST_DIR/cfg.env"
LOG=$OUT/apt.log
TAB=$(printf '\t')
A=$OUT/align
mkdir -p "$A"
APP=$OUT/meta/apt_commands.tsv
SEQ=$(tail -1 "$APP" 2>/dev/null | cut -f1); SEQ=${SEQ:-0}
: >"$A/installable.txt"; : >"$A/uninstallable.txt"

# package_available <name>: is the name resolvable in the configured archive?
package_available() {
  case "$OWNER" in
    dpkg) apt-cache show --no-all-versions "$1" >/dev/null 2>&1 ;;
    rpm)  if command -v zypper >/dev/null 2>&1; then
            zypper --no-refresh -n info "$1" >/dev/null 2>&1
          else
            dnf -q list --available "$1" >/dev/null 2>&1 || dnf -q list --installed "$1" >/dev/null 2>&1
          fi ;;
    pacman) pacman -Si "$1" >/dev/null 2>&1 || pacman -Q "$1" >/dev/null 2>&1 ;;
    apk)  apk info -e "$1" >/dev/null 2>&1 || apk search -q "$1" 2>/dev/null | grep -qx "$1" ;;
    emerge) ls -d /var/db/pkg/"$1"-* >/dev/null 2>&1 || \
            grep -q "^CPV: $1-" /var/cache/binhost/gentoo/Packages 2>/dev/null || \
            ( [ -f /var/cache/binhost/gentoo/Packages.gz ] && gzip -dc /var/cache/binhost/gentoo/Packages.gz 2>/dev/null | grep -q "^CPV: $1-" ) ;; 
    nix)  # NixOS: the name is a profile package name (name-version); its attribute name is the
          # name without the version — available when the provisioner's nixpkgs attr name
          # universe (repo_pkgnames.txt) carries it
          _a=$(echo "$1" | sed -E 's/-[0-9].*$//')
          grep -qx "$_a" /var/tmp/codex-out.prov/meta/repo_pkgnames.txt 2>/dev/null || \
          grep -qx "$_a" /var/tmp/codex-prov/meta/repo_pkgnames.txt 2>/dev/null ;;
    *)    return 1 ;;
  esac
}
# pkg_version <name>: installed version (or "absent")
pkg_version() {
  case "$OWNER" in
    dpkg) dpkg-query -W -f='${Version}' "$1" 2>/dev/null || echo absent ;;
    rpm)  rpm -q --qf '%{VERSION}-%{RELEASE}' "$1" 2>/dev/null || echo absent ;;
    pacman) _v=$(pacman -Q "$1" 2>/dev/null | awk '{print $2}'); echo "${_v:-absent}" ;;
    apk)  _v=$(apk list --installed "$1" 2>/dev/null | head -1 | awk '{print $1}' | sed "s/^$1-//"); echo "${_v:-absent}" ;;
    emerge) _v=$(ls -d /var/db/pkg/"$1"-* 2>/dev/null | head -1 | sed "s#^/var/db/pkg/$1-##"); echo "${_v:-absent}" ;;
    nix)  _n=$(echo "$1" | sed -E 's/-[0-9].*$//')
          _v=$(nix_sys_pkgs | grep -E "^${_n}-[0-9]" | head -1 | sed -E "s/^${_n}-//")
          echo "${_v:-absent}" ;;
    *)    echo absent ;;
  esac
}
pkg_dump() {
  case "$OWNER" in
    dpkg)
      dpkg-query -W -f='${Package}\t${Version}\t${Architecture}\t${Status}\n' >"$OUT/meta/packages.tsv" 2>/dev/null
      dpkg-query -W -f='${Package}\t${Version}\t${Description}\n' >"$OUT/meta/descriptions.tsv" 2>/dev/null
      cp /var/lib/dpkg/status "$OUT/meta/dpkg-status.txt" 2>/dev/null || true
      ;;
    rpm)
      rpm -qa --qf '%{NAME}\t%{VERSION}-%{RELEASE}\t%{ARCH}\t%{VENDOR}\n' 2>/dev/null | LC_ALL=C sort >"$OUT/meta/packages.tsv"
      rpm -qa --qf '%{NAME}\t%{SUMMARY}\n' 2>/dev/null | LC_ALL=C sort >"$OUT/meta/descriptions.tsv"
      rpm -qa --qf '%{NAME}\t%{LICENSE}\n' 2>/dev/null | LC_ALL=C sort >"$OUT/meta/licenses.tsv"
      ;;
    pacman)
      pacman -Q >"$OUT/meta/packages.tsv" 2>/dev/null || true
      pacman -Qi >"$OUT/meta/pkg-info.txt" 2>/dev/null || true
      awk -F' : ' '/^Name[ ]*:/{n=$2} /^Description[ ]*:/{printf "%s\t%s\n", n, $2}' \
        "$OUT/meta/pkg-info.txt" | LC_ALL=C sort >"$OUT/meta/descriptions.tsv" 2>/dev/null || true
      ;;
    apk)
      apk info -v 2>/dev/null | LC_ALL=C sort >"$OUT/meta/packages.tsv"
      apk info 2>/dev/null | LC_ALL=C sort >"$OUT/meta/descriptions.tsv"
      apk list --installed 2>/dev/null | LC_ALL=C sort >"$OUT/meta/apk-list-installed.txt"
      ;;
    emerge)
      ls -d /var/db/pkg/*/* 2>/dev/null | sed 's#^/var/db/pkg/##' | LC_ALL=C sort >"$OUT/meta/packages.tsv"
      : >"$OUT/meta/descriptions.tsv"
      for d in /var/db/pkg/*/*; do
        [ -f "$d/DESCRIPTION" ] || continue
        n=$(echo "${d#/var/db/pkg/}" | sed 's#-[0-9][^-]*\(-r[0-9]\+\)\?$##')
        printf '%s\t%s\n' "$n" "$(head -1 "$d/DESCRIPTION" 2>/dev/null)" >>"$OUT/meta/descriptions.tsv"
      done
      LC_ALL=C sort -o "$OUT/meta/descriptions.tsv" "$OUT/meta/descriptions.tsv" 2>/dev/null || true
      ;;
    nix)
      nix_sys_pkgs >"$OUT/meta/packages.tsv"
      ;;
  esac
}

# align_label: the install command recorded in the provision log (apt / dnf / zypper / pacman)
align_label() {
  case "$OWNER" in
    dpkg) echo "apt-get install -y --no-install-recommends" ;;
    rpm)  if command -v zypper >/dev/null 2>&1; then echo "zypper -n install -y"; else echo "dnf install -y --setopt=install_weak_deps=False"; fi ;;
    pacman) echo "pacman -S --noconfirm --needed" ;;
    apk) echo "apk add --no-cache" ;;
    emerge) echo "env USE=-systemd ACCEPT_KEYWORDS=~arm64 emerge --getbinpkg --usepkgonly --binpkg-respect-use=n -q --noreplace" ;;
    nix) echo "nixos-rebuild switch (configuration.nix environment.systemPackages)" ;;
  esac
}

for p in $(cat "$HARVEST_DIR/align_packages.txt"); do
  if package_available "$p"; then
    echo "$p" >>"$A/installable.txt"
  else
    echo "$p" >>"$A/uninstallable.txt"
  fi
done
echo "frame-align: $(grep -c '' "$A/installable.txt") installable, $(grep -c '' "$A/uninstallable.txt") not in the archive"

if [ -s "$A/installable.txt" ]; then
  SEQ=$((SEQ + 1))
  PKGS=$(tr '\n' ' ' <"$A/installable.txt")
  AL=$(align_label)
  echo "${SEQ}${TAB}$AL $PKGS" >>"$APP"
  echo "\$ $AL $PKGS" >>"$LOG"
  case "$OWNER" in
    dpkg)
      DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends $PKGS >>"$LOG" 2>&1
      rc=$?
      ;;
    rpm)
      if command -v zypper >/dev/null 2>&1; then
        zypper -n install -y $PKGS >>"$LOG" 2>&1
      else
        dnf install -y --setopt=install_weak_deps=False $PKGS >>"$LOG" 2>&1
      fi
      rc=$?
      ;;
    pacman)
      pacman -S --noconfirm --needed $PKGS >>"$LOG" 2>&1
      rc=$?
      ;;
    apk)
      apk add --no-cache $PKGS >>"$LOG" 2>&1
      rc=$?
      ;;
    emerge)
      USE="-systemd -sendmail -selinux" ACCEPT_KEYWORDS="~arm64" emerge --getbinpkg --usepkgonly --binpkg-respect-use=n \
        --quiet-build=y -q --noreplace $PKGS >>"$LOG" 2>&1
      rc=$?
      ;;
    nix)
      PKGATTRS=""
      for p in $PKGS; do PKGATTRS="$PKGATTRS $(echo "$p" | sed -E 's/-[0-9].*$//')"; done
      if grep -q 'environment.systemPackages = \[ \];' /etc/nixos/configuration.nix; then
        sed -i "s|^  environment.systemPackages = \[ \];|  environment.systemPackages = with pkgs; [ $PKGATTRS ];|" /etc/nixos/configuration.nix
      elif grep -q 'environment.systemPackages = with pkgs; \[ ' /etc/nixos/configuration.nix; then
        sed -i "s|^  environment.systemPackages = with pkgs; \[ \(.*\) \];|  environment.systemPackages = with pkgs; [ \1 $PKGATTRS ];|" /etc/nixos/configuration.nix
      fi
      NIXPKGS=$(ls -d /nix/store/*-source/nixos 2>/dev/null | head -1 | sed 's,/nixos$,,')
      env NIX_PATH="nixpkgs=$NIXPKGS nixos-config=/etc/nixos/configuration.nix" nixos-rebuild switch >>"$LOG" 2>&1
      rc=$?
      ;;
    *) rc=3 ;;
  esac
  echo "rc=$rc" >>"$LOG"
  echo "${SEQ}${TAB}rc=$rc${TAB}install -y $PKGS" >>"$OUT/meta/apt_rc.tsv"
  if [ "$rc" != 0 ]; then
    # a name the archive cannot resolve (renamed/virtual) is dropped, the rest retried
    : >"$A/retry.txt"
    for p in $(cat "$A/installable.txt"); do package_available "$p" && echo "$p" >>"$A/retry.txt"; done
    echo "retry with $(grep -c '' "$A/retry.txt") candidates"
  fi
fi
{ echo "package${TAB}version"; for p in $(cat "$A/installable.txt"); do printf '%s\t%s\n' "$p" "$(pkg_version "$p")"; done; } >"$A/installed.tsv"
case "$OWNER" in
  dpkg) DEBIAN_FRONTEND=noninteractive dpkg --configure -a >>"$LOG" 2>&1 || true ;;
esac
pkg_dump
date -u +%FT%TZ >"$OUT/meta/align_finished"
echo "frame-align done $(date -u +%FT%TZ)"
