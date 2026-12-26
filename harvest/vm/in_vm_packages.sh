#!/bin/sh
# harvest/vm/in_vm_packages.sh — 2-R62 package-manager landscape re-extract, in-VM, read-only.
# Run as root inside a codex-* VM:
#   sudo env OUT=/var/tmp/codex-pkgs sh /tmp/codex-harvest/in_vm_packages.sh
# The VM snapshots (data/programs/<family>-2026-12-26/os) already hold /etc, package lists and
# repo name universes; this script fills ONLY what the capture lacks, in the exact 2-R50 raw
# layout (packages_in_container.sh): full installed-package metadata (size/maintainer/homepage/
# license/descriptions), the manager data-tree inventories, and the managers' --help/--version
# (the program sweep denies apt/dnf/zypper/pacman/apk/emerge/nix).  No network, no refresh.
set -u
OUT=${OUT:-/var/tmp/codex-pkgs}
mkdir -p "$OUT/meta" "$OUT/managers/help" "$OUT/managers/version" "$OUT/trees" "$OUT/pkgs"

# ---- meta -------------------------------------------------------------------
[ -f /etc/os-release ] && cp /etc/os-release "$OUT/meta/os-release"
[ -f /usr/lib/os-release ] && cp /usr/lib/os-release "$OUT/meta/os-release-usrlib"
uname -a > "$OUT/meta/uname.txt" 2>&1
echo "${1:-unknown}" > "$OUT/meta/family.txt"
date -u +%Y-%m-%dT%H:%M:%SZ > "$OUT/meta/captured_at.txt"
echo vm > "$OUT/meta/source.txt"

# capped run: 256 KiB per file (ulimit -f is in 512-byte blocks)
cap() { f="$1"; shift; ( ulimit -f 512; timeout 20 "$@" ) > "$f" 2>&1; printf 'exit=%s\n' "$?" >> "$f"; }

# ---- managers as programs (same candidate list as harvest/packages_in_container.sh) ----
# NixOS links its man corpus into the system path (/usr/share/man does not exist) — 2-R62
MANROOT=/usr/share/man
if [ ! -d "$MANROOT" ] && [ -d /run/current-system/sw/share/man ]; then
  MANROOT=/run/current-system/sw/share/man
fi
for t in \
  dpkg dpkg-deb dpkg-query dpkg-divert dpkg-split dpkg-scanpackages dpkg-scansources apt apt-get apt-cache \
  apt-config apt-mark apt-key aptitude apt-sortpkgs \
  rpm rpm2cpio rpmkeys rpmquery rpmdb dnf dnf5 yum repoquery microdnf \
  pacman pacman-key makepkg repo-add vercmp expac \
  zypper zypp-pkg \
  emerge ebuild equery eselect portageq qlist eclean emerge-webrsync \
  nix nix-env nix-store nix-build nix-shell nix-collect-garbage nixos-rebuild nix-channel \
  nix-instantiate nix-prefetch-url nix-copy-closure \
  apk brew; do
  p=$(command -v "$t" 2>/dev/null) || true
  if [ -n "${p:-}" ]; then
    v=$( ( ulimit -f 2048; timeout 10 "$t" --version ) 2>&1 | head -1 | tr '\t' ' ' )
    case "$t" in
      eselect|portageq|pacman-key|rpmkeys) v=$( ( ulimit -f 2048; timeout 10 "$t" --version ) 2>&1 | head -1 | tr '\t' ' \ ' ) ;;
    esac
    mans=$(ls "$MANROOT"/man1/"$t".1* "$MANROOT"/man8/"$t".8* "$MANROOT"/man5/"$t".5* \
              /usr/local/share/man/man1/"$t".1* 2>/dev/null | tr '\n' ',' | sed "s|$MANROOT/||g; s|,$||")
    cap "$OUT/managers/help/$t.help.txt" "$t" --help
    cap "$OUT/managers/version/$t.version.txt" "$t" --version
    docs=$(ls -d /usr/share/doc/"$t"* /usr/share/info/"$t"*.info* 2>/dev/null | head -4 | tr '\n' ',' | sed 's|/usr/share/||g; s|,$||')
    case "$t" in
      apt|apt-get|apt-cache|apt-mark|apt-config) cap "$OUT/managers/help/$t.help-cmd.txt" "$t" help ;;
      dnf|dnf5|yum|zypper|pacman|emerge|nix-env|nix|apk) cap "$OUT/managers/help/$t.help-usage.txt" "$t" -h ;;
    esac
    hb=$(wc -c < "$OUT/managers/help/$t.help.txt" | tr -d ' ')
    printf '%s\t%s\t%s\t%s\t%s\t%s\n' "$t" "$p" "$v" "${mans:-none}" "$hb" "${docs:-none}" >> "$OUT/managers/tools.tsv"
  fi
done
[ -f "$OUT/managers/tools.tsv" ] || : > "$OUT/managers/tools.tsv"
LC_ALL=C sort -o "$OUT/managers/tools.tsv" "$OUT/managers/tools.tsv"

# ---- data trees / databases -------------------------------------------------
TSV="$OUT/trees/trees.tsv"
: > "$TSV"
tw_walk() {
  TW_FILES=0; TW_DIRS=0; TW_LINKS=0; TW_BYTES=0; TW_DEPTH=0; TW_N=0; TW_CAPPED=0
  walk_count "$1" 0
  echo "$TW_FILES $TW_DIRS $TW_LINKS $TW_BYTES $TW_DEPTH $TW_CAPPED"
}
walk_count() {
  _d="$1"; _dep="$2"
  [ "$_dep" -gt "$TW_DEPTH" ] && TW_DEPTH=$_dep
  for _e in "$_d"/* "$_d"/.[!.]* "$_d"/..?*; do
    [ -e "$_e" ] || [ -L "$_e" ] || continue
    TW_N=$((TW_N+1))
    if [ "$TW_N" -gt 40000 ]; then TW_CAPPED=1; return 0; fi
    if [ -L "$_e" ]; then TW_LINKS=$((TW_LINKS+1))
    elif [ -d "$_e" ]; then TW_DIRS=$((TW_DIRS+1)); walk_count "$_e" $((_dep+1))
    elif [ -f "$_e" ]; then
      TW_FILES=$((TW_FILES+1))
      sz=$(stat -c '%s' "$_e" 2>/dev/null || echo 0)
      TW_BYTES=$((TW_BYTES+sz))
    fi
  done
}
tree_of() {
  name="$1"; path="$2"
  if [ ! -e "$path" ]; then
    printf '%s\t%s\t0\t0\t0\t0\t0\t0\t0\t\n' "$name" "$path" >> "$TSV"
    return
  fi
  if [ -d "$path" ] && [ ! -L "$path" ]; then
    if command -v find >/dev/null 2>&1; then
      nf=$( ( ulimit -f 64; timeout 120 find "$path" -type f 2>/dev/null | wc -l ) | tr -d ' ')
      nd=$( ( ulimit -f 64; timeout 120 find "$path" -type d 2>/dev/null | wc -l ) | tr -d ' ')
      nl=$( ( ulimit -f 64; timeout 120 find "$path" -type l 2>/dev/null | wc -l ) | tr -d ' ')
      dp=$( ( ulimit -f 64; timeout 120 find "$path" -printf '%d\n' 2>/dev/null | sort -n | tail -1 ) | tr -d ' ' )
      bz=$(du -sk "$path" 2>/dev/null | cut -f1); bz=$(( ${bz:-0} * 1024 ))
      nd=$(( ${nd:-0} - 1 )); [ "$nd" -lt 0 ] && nd=0
      printf '%s\t%s\t1\t%s\t%s\t%s\t%s\t%s\t0\t%s\n' "$name" "$path" "$nf" "$nd" "${nl:-0}" "$bz" "${dp:-0}" "$(ls -A "$path" 2>/dev/null | head -6 | tr '\n' ',' | sed 's|,$||')" >> "$TSV"
    else
      set -- $(tw_walk "$path")
      printf '%s\t%s\t1\t%s\t%s\t%s\t%s\t%s\t%s\t%s\n' "$name" "$path" "${1:-0}" "${2:-0}" "${3:-0}" "${4:-0}" "${5:-0}" "${6:-0}" "$(ls -A "$path" 2>/dev/null | head -6 | tr '\n' ',' | sed 's|,$||')" >> "$TSV"
    fi
    { echo "== $name $path (top-level)"; ls -lA "$path" 2>/dev/null | head -25; } > "$OUT/trees/sample-$name.txt"
  else
    sz=$(stat -c '%s' "$path" 2>/dev/null || echo 0)
    printf '%s\t%s\t1\t1\t0\t0\t%s\t0\t0\t%s\n' "$name" "$path" "$sz" "$(readlink "$path" 2>/dev/null || echo file)" >> "$TSV"
  fi
}
tree_of dpkg-lib /var/lib/dpkg
tree_of dpkg-status /var/lib/dpkg/status
tree_of dpkg-info /var/lib/dpkg/info
tree_of apt-lists /var/lib/apt/lists
tree_of apt-cache /var/cache/apt
tree_of apt-log /var/log/apt
tree_of rpm-lib /var/lib/rpm
tree_of rpm-sysimage /usr/lib/sysimage/rpm
tree_of dnf-cache /var/cache/dnf
tree_of dnf-lib /var/lib/dnf
tree_of libdnf5-cache /var/cache/libdnf5
tree_of pacman-lib /var/lib/pacman
tree_of pacman-local /var/lib/pacman/local
tree_of pacman-sync /var/lib/pacman/sync
tree_of pacman-cache /var/cache/pacman
tree_of pacman-pkg /var/cache/pacman/pkg
tree_of zypp-lib /var/lib/zypp
tree_of zypp-cache /var/cache/zypp
tree_of gentoo-vdb /var/db/pkg
tree_of gentoo-distfiles /var/cache/distfiles
tree_of gentoo-repos /var/db/repos
tree_of gentoo-binpkgs /var/cache/binhost
tree_of nix-store /nix/store
tree_of nix-var /nix/var/nix
tree_of nix-db /nix/var/nix/db
tree_of nix-profiles /nix/var/nix/profiles
tree_of nix-current /run/current-system
tree_of apk-db /lib/apk/db
tree_of apk-cache /var/cache/apk
LC_ALL=C sort -o "$TSV" "$TSV"

{
  echo "== /var/lib/dpkg/status"
  [ -f /var/lib/dpkg/status ] && { wc -l /var/lib/dpkg/status; wc -c /var/lib/dpkg/status; }
  echo "== /lib/apk/db/installed"
  [ -f /lib/apk/db/installed ] && { wc -l /lib/apk/db/installed; wc -c /lib/apk/db/installed; }
  echo "== rpmdb dirs"
  ls -ld /var/lib/rpm /usr/lib/sysimage/rpm 2>/dev/null
  echo "== pacman local/sync"
  ls /var/lib/pacman/local 2>/dev/null | wc -l
  ls /var/lib/pacman/sync 2>/dev/null | head -10
  echo "== gentoo vdb / repos"
  ls -d /var/db/pkg/*/* 2>/dev/null | wc -l
  ls -d /var/db/repos/gentoo/*/ 2>/dev/null | wc -l
  if [ -d /var/db/repos/gentoo ]; then
    echo "ebuilds: $( ( timeout 180 find /var/db/repos/gentoo -name '*.ebuild' 2>/dev/null | wc -l ) | tr -d ' ' )"
    echo "categories: $(ls -d /var/db/repos/gentoo/*/ 2>/dev/null | wc -l | tr -d ' ')"
  fi
  echo "== nix"
  ls /nix/store 2>/dev/null | wc -l
  ls -l /nix/var/nix/profiles 2>/dev/null | head -10
} > "$OUT/trees/db-special.txt" 2>&1

# ---- installed package metadata ---------------------------------------------
if command -v dpkg-query >/dev/null 2>&1; then
  ( ulimit -f 8192; dpkg-query -W -f '${Package}\t${Version}\t${binary:Summary}\t${Installed-Size}\t${Maintainer}\t${Homepage}\t${Status}\n' ) > "$OUT/pkgs/deb.tsv" 2>"$OUT/pkgs/deb.err"
  ( ulimit -f 4096; dpkg-query -W -f '${Package}\t${Priority}\t${Section}\n' ) > "$OUT/pkgs/deb-section.tsv" 2>/dev/null
fi
if command -v rpm >/dev/null 2>&1; then
  ( ulimit -f 524288; rpm -qa --qf '%{NAME}\t%{VERSION}-%{RELEASE}\t%{SUMMARY}\t%{SIZE}\t%{PACKAGER}\t%{URL}\t%{ARCH}\t%{LICENSE}\n' ) > "$OUT/pkgs/rpm.tsv" 2>"$OUT/pkgs/rpm.err"
fi
if command -v pacman >/dev/null 2>&1; then
  pacman -Q > "$OUT/pkgs/pacman-q.txt" 2>&1
  ( ulimit -f 8192; pacman -Qi ) > "$OUT/pkgs/pacman-qi.txt" 2>&1
fi
if [ -d /var/db/pkg ]; then
  : > "$OUT/pkgs/gentoo-vdb.tsv"
  for pd in /var/db/pkg/*/*; do
    [ -d "$pd" ] || continue
    cat=$(basename "$(dirname "$pd")"); pf=$(basename "$pd")
    rd() { [ -f "$pd/$1" ] && head -1 "$pd/$1" | tr '\t\n' '  ' || true; }
    printf '%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\n' "$cat" "$pf" "$(rd PF)" "$(rd DESCRIPTION)" "$(rd HOMEPAGE)" "$(rd LICENSE)" "$(rd SIZE)" "$(rd SLOT)" "$(rd repository)" >> "$OUT/pkgs/gentoo-vdb.tsv"
  done
  LC_ALL=C sort -o "$OUT/pkgs/gentoo-vdb.tsv" "$OUT/pkgs/gentoo-vdb.tsv"
fi
if [ -f /lib/apk/db/installed ]; then cp /lib/apk/db/installed "$OUT/pkgs/apk-installed.txt"; fi
if command -v nix-store >/dev/null 2>&1; then
  # the installed system closure (every runtime path of /run/current-system), normalised names
  # (same rule as harvest/vm/vm_common.sh nix_sys_pkgs) and the full store listing
  ( ulimit -f 16384; timeout 120 nix-store -qR /run/current-system 2>/dev/null ) \
    | sed 's|^/nix/store/||' | LC_ALL=C sort > "$OUT/pkgs/nix-store-list.txt" 2>/dev/null || true
  ( ulimit -f 16384; timeout 120 nix-store -qR /run/current-system 2>/dev/null ) \
    | sed -e 's|^/nix/store/[a-z0-9]\{32\}-||' \
          -E -e 's#-(bin|man|info|doc|su|nc|lib|dev|out|terminfo|-p11kit|p11kit)$##' \
    | LC_ALL=C sort -u > "$OUT/pkgs/nix-env-q.txt" 2>/dev/null || true
  ls /nix/store 2>/dev/null > "$OUT/pkgs/nix-store-all.txt" || true
fi
echo done > "$OUT/meta/finished"
echo "packages extract ok: $OUT"
