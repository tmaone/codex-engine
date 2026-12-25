#!/bin/sh
# 2-R50 — package-manager landscape: in-container capture (POSIX sh).
# usage: sh packages_in_container.sh <family>
# Writes /out/raw/{meta,managers,config,trees,pkgs}/ (read-only queries; repo refresh only if REPO=1).
set -u
OUT=${OUT:-/out/raw}
fam="${1:-unknown}"
REPO=${REPO:-1}
mkdir -p "$OUT/meta" "$OUT/managers/help" "$OUT/managers/version" "$OUT/config/files" "$OUT/trees" "$OUT/pkgs/repo"

# ---- meta -------------------------------------------------------------------
[ -f /etc/os-release ] && cp /etc/os-release "$OUT/meta/os-release"
[ -f /usr/lib/os-release ] && cp /usr/lib/os-release "$OUT/meta/os-release-usrlib"
uname -a > "$OUT/meta/uname.txt" 2>&1
echo "$fam" > "$OUT/meta/family.txt"
date -u +%Y-%m-%dT%H:%M:%SZ > "$OUT/meta/captured_at.txt"

# capped run: 256 KiB per file
cap() { f="$1"; shift; ( ulimit -f 512; timeout 20 "$@" ) > "$f" 2>&1; printf 'exit=%s\n' "$?" >> "$f"; }
# ulimit -f takes 512-byte blocks; repo metadata writers need room (an earlier 1 MiB cap killed
# apt's http method with SIGXFSZ / signal 25)
capbig() { f="$1"; lim="$2"; shift 2; ( ulimit -f "$lim"; timeout 480 "$@" ) > "$f" 2>&1; printf 'exit=%s\n' "$?" >> "$f"; }

# ---- managers as programs ---------------------------------------------------
# tool \t path \t version-first-line \t man-pages (comma) \t help_bytes
for t in \
  dpkg dpkg-deb dpkg-query dpkg-divert dpkg-split dpkg-scanpackages dpkg-scansources apt apt-get apt-cache \
  apt-config apt-mark apt-key aptitude apt-sortpkgs \
  rpm rpm2cpio rpmkeys rpmquery rpmdb dnf dnf5 yum repoquery microdnf \
  pacman pacman-key makepkg repo-add vercmp expac \
  zypper zypp-pkg \
  emerge ebuild equery eselect portageq qlist eclean emerge-webrsync \
  nix nix-env nix-store nix-build nix-shell nix-collect-garbage nixos-rebuild nix-channel \
  nix-instantiate nix-prefetch-url nix-copy-closure \
  apk; do
  p=$(command -v "$t" 2>/dev/null) || true
  if [ -n "${p:-}" ]; then
    v=$( ( ulimit -f 2048; timeout 10 "$t" --version ) 2>&1 | head -1 | tr '\t' ' ' )
    case "$t" in
      eselect|portageq|pacman-key|rpmkeys) v=$( ( ulimit -f 2048; timeout 10 "$t" --version ) 2>&1 | head -1 | tr '\t' ' \\ ' ) ;;
    esac
    mans=$(ls /usr/share/man/man1/"$t".1* /usr/share/man/man8/"$t".8* /usr/share/man/man5/"$t".5* \
              /usr/local/share/man/man1/"$t".1* 2>/dev/null | tr '\n' ',' | sed 's|/usr/share/man/||g; s|,$||')
    cap "$OUT/managers/help/$t.help.txt" "$t" --help
    cap "$OUT/managers/version/$t.version.txt" "$t" --version
    docs=$(ls -d /usr/share/doc/"$t"* /usr/share/info/"$t"*.info* 2>/dev/null | head -4 | tr '\n' ',' | sed 's|/usr/share/||g; s|,$||')
    # apt-family has no --help on apt-get? it does; argv0 help also for a few
    case "$t" in
      apt|apt-get|apt-cache|apt-mark|apt-config) cap "$OUT/managers/help/$t.help-cmd.txt" "$t" help ;;
      dnf|dnf5|yum|zypper|pacman|emerge|nix-env|nix|apk|brew) cap "$OUT/managers/help/$t.help-usage.txt" "$t" -h ;;
    esac
    hb=$(wc -c < "$OUT/managers/help/$t.help.txt" | tr -d ' ')
    printf '%s\t%s\t%s\t%s\t%s\t%s\n' "$t" "$p" "$v" "${mans:-none}" "$hb" "${docs:-none}" >> "$OUT/managers/tools.tsv"
  fi
done
[ -f "$OUT/managers/tools.tsv" ] || : > "$OUT/managers/tools.tsv"
LC_ALL=C sort -o "$OUT/managers/tools.tsv" "$OUT/managers/tools.tsv"
# help2man-ish alternate form probe (a help form that only some tools have)
command -v apt >/dev/null 2>&1 && cap "$OUT/managers/help/apt.help-arbitrary.txt" apt -hh

# ---- config surfaces --------------------------------------------------------
# path \t type \t size \t mtime \t mode \t sha256 \t restricted \t link-target
TSV="$OUT/config/config-tree.tsv"
: > "$TSV"
restricted_of() {
  case "$1" in
    */credentials.d/*|*/credentials|*/shadow|*/shadow-|*/gshadow|*.key|*ssh_host_*|*/ssl/private/*|*machine-id|*.keytab) echo 1 ;;
    *) echo 0 ;;
  esac
}
walk_cfg() {
  for e in "$1"/* "$1"/.[!.]* "$1"/..?*; do
    [ -e "$e" ] || [ -L "$e" ] || continue
    if [ -L "$e" ]; then
      tgt=$(readlink "$e" 2>/dev/null)
      printf '%s\tl\t0\t0\t0\t-\t%s\t%s\n' "$e" "$(restricted_of "$e")" "$tgt" >> "$TSV"
    elif [ -d "$e" ]; then
      walk_cfg "$e"
    elif [ -f "$e" ]; then
      r=$(restricted_of "$e")
      set -- $(stat -c '%s %Y %a' "$e" 2>/dev/null) || continue
      sz="${1:-0}"; mt="${2:-0}"; md="${3:-0}"
      h=$(sha256sum "$e" 2>/dev/null | cut -d' ' -f1)
      printf '%s\tf\t%s\t%s\t%s\t%s\t%s\t\n' "$e" "$sz" "$mt" "$md" "${h:--}" "$r" >> "$TSV"
      if [ "$r" = 0 ] && [ "$sz" -le 65536 ]; then
        dst="$OUT/config/files$e"
        mkdir -p "$(dirname "$dst")" 2>/dev/null
        cp "$e" "$dst" 2>/dev/null
      fi
    fi
  done
}
for d in /etc/apt /etc/dpkg /etc/dnf /etc/yum.repos.d /etc/yum.conf /etc/pacman.conf /etc/pacman.d \
         /etc/zypp /etc/portage /etc/nix /etc/apk /etc/rpm /etc/dpkg.cfg.d /etc/apt.conf.d; do
  if [ -d "$d" ]; then
    echo "$d" >> "$OUT/config/dirs.txt"
    walk_cfg "$d"
  elif [ -f "$d" ]; then
    set -- $(stat -c '%s %Y %a' "$d" 2>/dev/null) || true
    h=$(sha256sum "$d" 2>/dev/null | cut -d' ' -f1)
    printf '%s\tf\t%s\t%s\t%s\t%s\t0\t\n' "$d" "${1:-0}" "${2:-0}" "${3:-0}" "${h:--}" >> "$TSV"
    [ "${1:-0}" -le 65536 ] && { mkdir -p "$OUT/config/files$(dirname "$d")"; cp "$d" "$OUT/config/files$d" 2>/dev/null; }
  fi
done
LC_ALL=C sort -o "$TSV" "$TSV"

# ---- data trees / databases -------------------------------------------------
# name \t path \t exists \t files \t dirs \t symlinks \t bytes \t max_depth \t capped \t top_entries
# find is used when present (all but openSUSE); the POSIX walker runs in a subshell so its
# recursion has its own variables (dash/bash re-assign the for-loop variable per iteration).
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
    printf '%s\t%s\t0\t0\t0\t0\t0\t0\t0\t\n' "$name" "$path" >> "$OUT/trees/trees.tsv"
    return
  fi
  if [ -d "$path" ] && [ ! -L "$path" ]; then
    if command -v find >/dev/null 2>&1; then
      nf=$( ( ulimit -f 64; timeout 40 find "$path" -type f 2>/dev/null | wc -l ) | tr -d ' ')
      nd=$( ( ulimit -f 64; timeout 40 find "$path" -type d 2>/dev/null | wc -l ) | tr -d ' ')
      nl=$( ( ulimit -f 64; timeout 40 find "$path" -type l 2>/dev/null | wc -l ) | tr -d ' ')
      dp=$( ( ulimit -f 64; timeout 40 find "$path" -printf '%d\n' 2>/dev/null | sort -n | tail -1 ) | tr -d ' ')
      bz=$(du -sk "$path" 2>/dev/null | cut -f1); bz=$(( ${bz:-0} * 1024 ))
      nf=$(( ${nf:-0} - 0 )); nd=$(( ${nd:-0} - 1 )); [ "$nd" -lt 0 ] && nd=0
      printf '%s\t%s\t1\t%s\t%s\t%s\t%s\t%s\t0\t%s\n' "$name" "$path" "$nf" "$nd" "${nl:-0}" "$bz" "${dp:-0}" "$(ls -A "$path" 2>/dev/null | head -6 | tr '\n' ',' | sed 's|,$||')" >> "$OUT/trees/trees.tsv"
    else
      set -- $(tw_walk "$path")
      printf '%s\t%s\t1\t%s\t%s\t%s\t%s\t%s\t%s\t%s\n' "$name" "$path" "${1:-0}" "${2:-0}" "${3:-0}" "${4:-0}" "${5:-0}" "${6:-0}" "$(ls -A "$path" 2>/dev/null | head -6 | tr '\n' ',' | sed 's|,$||')" >> "$OUT/trees/trees.tsv"
    fi
    { echo "== $name $path (top-level)"; ls -lA "$path" 2>/dev/null | head -25; } > "$OUT/trees/sample-$name.txt"
  else
    sz=$(stat -c '%s' "$path" 2>/dev/null || echo 0)
    printf '%s\t%s\t1\t1\t0\t0\t%s\t0\t0\t%s\n' "$name" "$path" "$sz" "$(readlink "$path" 2>/dev/null || echo file)" >> "$OUT/trees/trees.tsv"
  fi
}
: > "$OUT/trees/trees.tsv"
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
tree_of gentoo-binpkgs /var/cache/binpkgs
tree_of nix-store /nix/store
tree_of nix-var /nix/var/nix
tree_of nix-db /nix/var/nix/db
tree_of nix-profiles /nix/var/nix/profiles
tree_of nix-current /run/current-system
tree_of apk-db /lib/apk/db
tree_of apk-cache /var/cache/apk
# special line counts
{
  echo "== /var/lib/dpkg/status"
  [ -f /var/lib/dpkg/status ] && { wc -l /var/lib/dpkg/status; wc -c /var/lib/dpkg/status; }
  echo "== /var/lib/dpkg/available"
  [ -f /var/lib/dpkg/available ] && { wc -l /var/lib/dpkg/available; wc -c /var/lib/dpkg/available; }
  echo "== /lib/apk/db/installed"
  [ -f /lib/apk/db/installed ] && { wc -l /lib/apk/db/installed; wc -c /lib/apk/db/installed; }
  echo "== rpmdb files"
  ls -l /var/lib/rpm 2>/dev/null | head -10
  echo "== pacman local/sync"
  ls /var/lib/pacman/local 2>/dev/null | wc -l
  ls /var/lib/pacman/sync 2>/dev/null | head -10
  echo "== gentoo vdb"
  ls /var/db/pkg 2>/dev/null | wc -l
  ls /var/db/repos 2>/dev/null | head -5
  echo "== nix"
  ls /nix/store 2>/dev/null | wc -l
  ls -l /nix/var/nix/profiles 2>/dev/null | head -10
} > "$OUT/trees/db-special.txt" 2>&1

# ---- installed package metadata ---------------------------------------------
if command -v dpkg-query >/dev/null 2>&1; then
  ( ulimit -f 8192; dpkg-query -W -f '${Package}\t${Version}\t${binary:Summary}\t${Installed-Size}\t${Maintainer}\t${Homepage}\t${Status}\n' ) > "$OUT/pkgs/deb.tsv" 2>"$OUT/pkgs/deb.err"
  dpkg-query -W -f '${Package}\t${Priority}\t${Section}\n' > "$OUT/pkgs/deb-section.tsv" 2>/dev/null
fi
if command -v rpm >/dev/null 2>&1; then
  # openSUSE's rpm/zypper die with SIGXFSZ under a small RLIMIT_FSIZE (8192 blocks) while writing
  # a 4 KB listing — the cap must be generous there; 524288 blocks = 256 MiB.
  ( ulimit -f 524288; rpm -qa --qf '%{NAME}\t%{VERSION}-%{RELEASE}\t%{SUMMARY}\t%{SIZE}\t%{PACKAGER}\t%{URL}\t%{ARCH}\t%{LICENSE}\n' ) > "$OUT/pkgs/rpm.tsv" 2>"$OUT/pkgs/rpm.err"
fi
if command -v pacman >/dev/null 2>&1; then
  pacman -Q > "$OUT/pkgs/pacman-q.txt" 2>&1
  ( ulimit -f 8192; pacman -Qi ) > "$OUT/pkgs/pacman-qi.txt" 2>&1
  ( ulimit -f 2048; pacman -Qe ) > "$OUT/pkgs/pacman-qe.txt" 2>&1
fi
if command -v zypper >/dev/null 2>&1; then
  ( ulimit -f 524288; timeout 60 zypper --no-refresh --non-interactive se -i -s ) > "$OUT/pkgs/zypper-se-i.txt" 2>&1
fi
if [ -d /var/db/pkg ]; then
  # category/pkg-version : PF, description, homepage, license, size, slot, repo
  for pd in /var/db/pkg/*/*; do
    [ -d "$pd" ] || continue
    cat=$(basename "$(dirname "$pd")"); pf=$(basename "$pd")
    rd() { [ -f "$pd/$1" ] && head -1 "$pd/$1" | tr '\t\n' '  ' || true; }
    printf '%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\n' "$cat" "$pf" "$(rd PF)" "$(rd DESCRIPTION)" "$(rd HOMEPAGE)" "$(rd LICENSE)" "$(rd SIZE)" "$(rd SLOT)" "$(rd repository)" >> "$OUT/pkgs/gentoo-vdb.tsv"
  done
  LC_ALL=C sort -o "$OUT/pkgs/gentoo-vdb.tsv" "$OUT/pkgs/gentoo-vdb.tsv"
fi
if command -v nix-env >/dev/null 2>&1; then
  ( ulimit -f 4096; timeout 30 nix-env -q ) > "$OUT/pkgs/nix-env-q.txt" 2>&1
  ( ulimit -f 4096; timeout 30 nix-env -q --json ) > "$OUT/pkgs/nix-env-q.json" 2>&1
  ( ulimit -f 4096; timeout 30 nix-store -q --references /nix/var/nix/profiles/default 2>/dev/null ) > "$OUT/pkgs/nix-profile-refs.txt" 2>&1
  ls /nix/store > "$OUT/pkgs/nix-store-list.txt" 2>&1
  ( ulimit -f 1024; timeout 20 nix-channel --list ) > "$OUT/pkgs/nix-channel.txt" 2>&1
fi
if [ -f /lib/apk/db/installed ]; then cp /lib/apk/db/installed "$OUT/pkgs/apk-installed.txt"; fi
if command -v apk >/dev/null 2>&1; then
  ( ulimit -f 2048; timeout 20 apk info -v ) > "$OUT/pkgs/apk-info.txt" 2>&1
fi

# ---- repo universe (availability metadata) ----------------------------------
if [ "$REPO" = 1 ]; then
  if command -v apt-get >/dev/null 2>&1; then
    capbig "$OUT/pkgs/repo/apt-update.log" 524288 apt-get update -qq
    ( ulimit -f 16384; apt-cache pkgnames ) > "$OUT/pkgs/repo/apt-pkgnames.txt" 2>&1
    cap "$OUT/pkgs/repo/apt-cache-stats.txt" apt-cache stats
    ( ulimit -f 2048; apt-cache pkgnames | wc -l ) > "$OUT/pkgs/repo/apt-count.txt" 2>&1
  fi
  if command -v dnf >/dev/null 2>&1; then
    capbig "$OUT/pkgs/repo/dnf-makecache.log" 524288 dnf -q makecache
    # dnf5 (fedora 45): `repoquery --all` is gone and --queryformat does NOT interpret \t/\n;
    # the default full_nevra format is one package per line, so count lines of it.
    ( ulimit -f 131072; timeout 480 dnf -q repoquery --available ) > "$OUT/pkgs/repo/dnf-repoquery.txt" 2>"$OUT/pkgs/repo/dnf-repoquery.err"
    cap "$OUT/pkgs/repo/dnf-repolist.txt" dnf repolist
    ( ulimit -f 2048; wc -l < "$OUT/pkgs/repo/dnf-repoquery.txt" ) > "$OUT/pkgs/repo/dnf-count.txt" 2>&1
  fi
  if command -v zypper >/dev/null 2>&1; then
    capbig "$OUT/pkgs/repo/zypper-ref.log" 524288 zypper --non-interactive --gpg-auto-import-keys refresh
    ( ulimit -f 65536; timeout 420 zypper --non-interactive --no-refresh pa ) > "$OUT/pkgs/repo/zypper-pa.txt" 2>"$OUT/pkgs/repo/zypper-pa.err"
    ( ulimit -f 2048; wc -l < "$OUT/pkgs/repo/zypper-pa.txt" ) > "$OUT/pkgs/repo/zypper-count.txt" 2>&1
    cap "$OUT/pkgs/repo/zypper-repos.txt" zypper --non-interactive lr
  fi
  if command -v pacman >/dev/null 2>&1; then
    capbig "$OUT/pkgs/repo/pacman-sy.log" 65536 pacman -Sy --disable-sandbox
    ( ulimit -f 8192; pacman -Sl ) > "$OUT/pkgs/repo/pacman-sl.txt" 2>&1
    ( ulimit -f 2048; pacman -Slq | wc -l ) > "$OUT/pkgs/repo/pacman-count.txt" 2>&1
    cap "$OUT/pkgs/repo/pacman-repos.txt" pacman-conf --repo-list 2>/dev/null || true
  fi
  if command -v apk >/dev/null 2>&1; then
    capbig "$OUT/pkgs/repo/apk-update.log" 65536 apk update
    ( ulimit -f 16384; timeout 120 apk search -v ) > "$OUT/pkgs/repo/apk-search.txt" 2>&1
    ( ulimit -f 2048; wc -l < "$OUT/pkgs/repo/apk-search.txt" ) > "$OUT/pkgs/repo/apk-count.txt" 2>&1
    cap "$OUT/pkgs/repo/apk-repos.txt" apk policy 2>/dev/null || true
  fi
fi
echo done > "$OUT/meta/finished"
echo "capture ok: $OUT"
