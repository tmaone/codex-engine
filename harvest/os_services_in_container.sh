#!/bin/sh
# 2-R49 — OS-services / system-configuration landscape: in-container capture (POSIX sh).
# usage: sh os_services_in_container.sh <family>
# Writes /out/raw/{meta,units,enum,knobs,cron,etc}/ (no privileged or mutating command is run).
set -u
OUT=${OUT:-/out/raw}
fam="${1:-unknown}"
mkdir -p "$OUT/meta" "$OUT/enum" "$OUT/units" "$OUT/knobs" "$OUT/cron" "$OUT/etc" "$OUT/etc/files"

# ---- meta: identity + tool availability -------------------------------------
[ -f /etc/os-release ] && cp /etc/os-release "$OUT/meta/os-release"
[ -f /usr/lib/os-release ] && cp /usr/lib/os-release "$OUT/meta/os-release-usrlib"
uname -a > "$OUT/meta/uname.txt" 2>&1
echo "$fam" > "$OUT/meta/family.txt"
: > "$OUT/meta/tools.txt"
for t in systemctl systemd-analyze systemd-sysctl systemd-delta sysctl udevadm modprobe rc-update rc-status rc-service openrc crond cron crontab atd at launchctl defaults plutil hostnamectl localectl timedatectl dpkg rpm pacman apk zypper dnf update-alternatives; do
  if command -v "$t" >/dev/null 2>&1; then
    printf '%s\tpresent\t%s\n' "$t" "$(command -v "$t")" >> "$OUT/meta/tools.txt"
  else
    printf '%s\tabsent\t\n' "$t" >> "$OUT/meta/tools.txt"
  fi
done
# capped run: cap 256 KiB per file (same guard as the help harvest)
cap() { # cap <outfile> <cmd...>
  f="$1"; shift
  ( ulimit -f 512; "$@" ) > "$f" 2>&1
  printf 'exit=%s\n' "$?" >> "$f"
}

# ---- unit trees to tar (systemd, presets, drop-in dirs, generators, tmpfiles) --
dirs=""
for d in \
  usr/lib/systemd/system lib/systemd/system etc/systemd/system run/systemd/system \
  usr/local/lib/systemd/system usr/lib/systemd/user etc/systemd/user run/systemd/user \
  usr/lib/systemd/system-preset etc/systemd/system-preset \
  usr/lib/systemd/user-preset etc/systemd/user-preset \
  usr/lib/systemd/generator usr/lib/systemd/generator.early usr/lib/systemd/generator.late \
  etc/systemd/system-generators usr/lib/systemd/system-generators \
  etc/systemd/user-generators usr/lib/systemd/user-generators \
  usr/lib/systemd/network etc/systemd/network \
  etc/tmpfiles.d usr/lib/tmpfiles.d etc/sysusers.d usr/lib/sysusers.d \
  etc/systemd/system.conf.d usr/lib/systemd/system.conf.d \
  etc/systemd/user.conf.d usr/lib/systemd/user.conf.d \
  etc/init.d etc/runlevels etc/conf.d \
  etc/cron.d etc/cron.daily etc/cron.hourly etc/cron.weekly etc/cron.monthly etc/cron.yearly \
  var/spool/cron var/spool/cron/crontabs var/spool/at \
  etc/sysctl.d usr/lib/sysctl.d run/sysctl.d etc/sysctl.conf \
  etc/modprobe.d usr/lib/modprobe.d run/modprobe.d etc/modules-load.d usr/lib/modules-load.d \
  etc/udev/rules.d usr/lib/udev/rules.d lib/udev/rules.d \
  etc/security/limits.d etc/security/limits.conf etc/default/grub etc/default/grub.d \
  etc/dracut.conf.d etc/mkinitcpio.conf etc/mkinitcpio.conf.d \
  etc/logrotate.d etc/pam.d etc/ssh etc/sudoers.d \
  etc/rc.conf etc/apk etc/apt etc/dnf etc/pacman.d etc/zypp \
  etc/systemd/journald.conf etc/systemd/journald.conf.d ; do
  [ -e "/$d" ] && dirs="$dirs $d"
done
# tar preserving symlinks (masked units -> /dev/null stay links); some dirs may be unreadable
( cd / && tar -cf "$OUT/units/units.tar" $dirs ) 2> "$OUT/units/tar.err"
printf '%s\n' $dirs > "$OUT/units/dirs.txt"
# NixOS (2-R59): the unit trees are symlinks into /nix/store (/etc/systemd/system/*.service ->
# /nix/store/…-unit-<name>/<name>).  The symlinks stay in units.tar; the unit FILE contents
# are recorded separately (dereferenced) so the services parser can read them on the host.
# Masked units (-> /dev/null) are skipped: /dev/null is not a regular file.
if [ -d /run/current-system ]; then
  _w=/tmp/codex-unitcontent
  rm -rf "$_w"; mkdir -p "$_w"
  for d in $dirs; do
    [ -d "/$d" ] || continue
    for f in "/$d"/*; do
      [ -L "$f" ] || continue
      _t=$(readlink -f "$f" 2>/dev/null) || continue
      [ -f "$_t" ] || continue
      _rel=${f#/}
      mkdir -p "$_w/$(dirname "$_rel")" 2>/dev/null
      cp -L "$f" "$_w/$_rel" 2>/dev/null || true
    done
  done
  ( cd "$_w" && tar -cf "$OUT/units/units-content.tar" . ) 2>> "$OUT/units/tar.err"
  rm -rf "$_w"
fi
# listing without `find` (the openSUSE image has no findutils)
: > "$OUT/units/listing.txt"
for d in $dirs; do
  [ -d "/$d" ] && ls -A "/$d" 2>/dev/null | LC_ALL=C sort | sed "s|^|/$d/|" >> "$OUT/units/listing.txt"
done
LC_ALL=C sort -o "$OUT/units/listing.txt" "$OUT/units/listing.txt"

# what systemd *would* see, if the tools exist
if command -v systemctl >/dev/null 2>&1; then
  cap "$OUT/enum/systemctl-version.txt" systemctl --version
  cap "$OUT/enum/systemctl-list-unit-files.txt" systemctl list-unit-files --no-pager
  cap "$OUT/enum/systemctl-list-units.txt" systemctl list-units --all --no-pager
  cap "$OUT/enum/systemctl-list-timers.txt" systemctl list-timers --all --no-pager
  cap "$OUT/enum/systemctl-list-sockets.txt" systemctl list-sockets --all --no-pager
  for u in ssh.service cron.service systemd-journald.service networking.service dbus.service getty@tty1.service; do
    cap "$OUT/enum/systemctl-show-$(echo "$u" | tr '@/' '__').txt" systemctl show --no-pager "$u"
  done
fi
if command -v systemd-analyze >/dev/null 2>&1; then
  cap "$OUT/enum/systemd-analyze-version.txt" systemd-analyze --version
  for c in systemd/system.conf systemd/user.conf systemd/journald.conf systemd/logind.conf; do
    [ -f "/etc/$c" ] || [ -f "/usr/lib/$c" ] || continue
    cap "$OUT/enum/systemd-cat-config-$(echo "$c" | tr '/' '_').txt" systemd-analyze cat-config "$c"
  done
  cap "$OUT/enum/systemd-analyze-unit-paths.txt" systemd-analyze unit-paths
fi
command -v rc-update >/dev/null 2>&1 && cap "$OUT/enum/rc-update-show.txt" rc-update show -v
command -v rc-status >/dev/null 2>&1 && cap "$OUT/enum/rc-status-all.txt" rc-status --all
command -v rc-service >/dev/null 2>&1 && { ls /etc/runlevels/* 2>/dev/null | sort > "$OUT/enum/runlevels-listing.txt"; }

# ---- kernel / system knobs --------------------------------------------------
[ -f /proc/cmdline ] && cp /proc/cmdline "$OUT/knobs/proc-cmdline.txt"
command -v sysctl >/dev/null 2>&1 && cap "$OUT/knobs/sysctl-a.txt" sysctl -a
command -v udevadm >/dev/null 2>&1 && cap "$OUT/knobs/udevadm-version.txt" udevadm --version
for d in usr/lib/udev/rules.d usr/lib/udev/rules.d lib/udev/rules.d etc/udev/rules.d; do :; done
{
  for d in /usr/lib/udev/rules.d /lib/udev/rules.d /etc/udev/rules.d; do
    [ -d "$d" ] || continue
    n=$(ls "$d" 2>/dev/null | wc -l | tr -d ' ')
    printf '%s\t%s\n' "$d" "$n"
    ls "$d" 2>/dev/null
  done
} > "$OUT/knobs/udev-rules-list.txt" 2>&1
[ -d /proc/sys ] && ls /proc/sys > "$OUT/knobs/proc-sys-areas.txt" 2>/dev/null
[ -f /etc/modules ] && cp /etc/modules "$OUT/knobs/etc-modules.txt" 2>/dev/null
lsmod > "$OUT/knobs/lsmod.txt" 2>&1 || true

# ---- /etc config tree inventory --------------------------------------------
# path \t type \t size \t mtime \t mode \t sha256 \t restricted \t link-target
# POSIX recursion (no `find` in the openSUSE image); covered dirs are xdev /etc only
TSV="$OUT/etc/etc-tree.tsv"
: > "$TSV"
restricted_of() {
  case "$1" in
    */shadow|*/shadow-|*/gshadow|*/gshadow-|*/opasswd|*.key|*.pem|*ssh_host_*|*/ssl/private/*|*machine-id|*.keytab|*/shadow.bak) echo 1 ;;
    *) echo 0 ;;
  esac
}
walk_etc() {
  for e in "$1"/* "$1"/.[!.]* "$1"/..?*; do
    [ -e "$e" ] || [ -L "$e" ] || continue
    if [ -L "$e" ]; then
      tgt=$(readlink "$e" 2>/dev/null)
      printf '%s\tl\t0\t0\t0\t-\t%s\t%s\n' "$e" "$(restricted_of "$e")" "$tgt" >> "$TSV"
    elif [ -d "$e" ]; then
      walk_etc "$e"
    elif [ -f "$e" ]; then
      r=$(restricted_of "$e")
      set -- $(stat -c '%s %Y %a' "$e" 2>/dev/null) || continue
      sz="${1:-0}"; mt="${2:-0}"; md="${3:-0}"
      h=$(sha256sum "$e" 2>/dev/null | cut -d' ' -f1)
      printf '%s\tf\t%s\t%s\t%s\t%s\t%s\t\n' "$e" "$sz" "$mt" "$md" "${h:--}" "$r" >> "$TSV"
      # copy content of non-restricted regular files up to 64 KiB into the snapshot
      # (NixOS 2-R59: skip the empty /etc/NIXOS install marker — on the case-insensitive
      # APFS host it collides with the /etc/nixos/ directory in the same tree)
      if [ "$r" = 0 ] && [ "$sz" -le 65536 ] && [ "$e" != /etc/NIXOS ]; then
        dst="$OUT/etc/files$e"
        mkdir -p "$(dirname "$dst")" 2>/dev/null
        cp "$e" "$dst" 2>/dev/null
      fi
    fi
  done
}
walk_etc /etc
LC_ALL=C sort -o "$TSV" "$TSV"
# top-level /etc dirs
ls -A /etc 2>/dev/null | while IFS= read -r n; do [ -d "/etc/$n" ] && echo "/etc/$n"; done | LC_ALL=C sort > "$OUT/etc/etc-dirs.txt"
echo done > "$OUT/meta/finished"
echo "capture ok: $OUT"
