#!/bin/sh
# harvest/vm/in_vm_system.sh — the WHOLE-SYSTEM landscape a container cannot give
# (owner clarification, 2-R52): booted init/unit state, kernel, devices, network config,
# logging config, PAM/login, time/locale, package DBs, extra /etc trees.
# Runs INSIDE the VM as root.  Writes $OUT/sys/<area>/… (+ a flat facts tsv).
set -u
OUT=${OUT:-/var/tmp/codex-out}
HARVEST_DIR=${HARVEST_DIR:-/tmp/codex-harvest}
. "$HARVEST_DIR/vm_common.sh"
. "$HARVEST_DIR/cfg.env"
S="$OUT/sys"
for a in state kernel devices network logging pam time packages etc-extra; do mkdir -p "$S/$a"; done
FACTS="$S/system-facts.tsv"
: >"$FACTS"
TAB=$(printf '\t')
fact() { printf '%s\t%s\n' "$1" "$2" >>"$FACTS"; }
# cap <blocks-of-2KiB> <outfile> <cmd...>: capped run, exit code appended
cap() {
  _blocks=$1; _f=$2; shift 2
  ( ulimit -f "$_blocks"; "$@" ) >"$_f" 2>&1
  _rc=$?
  printf 'exit=%s\n' "$_rc" >>"$_f"
  return 0
}

# ---- state: init + units ---------------------------------------------------
if command -v systemctl >/dev/null 2>&1; then
  cap 512 "$S/state/init-ps.txt" ps -p 1 -o pid,ppid,user,comm,args
  cap 512 "$S/state/is-system-running.txt" systemctl is-system-running
  cap 512 "$S/state/systemctl-show-environment.txt" systemctl show-environment
  cap 1024 "$S/state/systemctl-list-units.txt" systemctl list-units --all --no-pager
  cap 512 "$S/state/systemctl-list-units-failed.txt" systemctl list-units --failed --no-pager
  for u in ssh.service ssh.socket systemd-journald.service systemd-networkd.service systemd-resolved.service \
           cron.service dbus.service getty@tty1.service cloud-init.service snapd.service unattended-upgrades.service; do
    cap 256 "$S/state/show-$(echo "$u" | tr '@/' '__').txt" systemctl show --no-pager "$u"
  done
  cap 512 "$S/state/systemd-analyze-time.txt" systemd-analyze time
  cap 1024 "$S/state/systemd-analyze-blame.txt" systemd-analyze blame
  cap 512 "$S/state/systemd-analyze-critical-chain.txt" systemd-analyze critical-chain
  fact systemd_state "$(cat "$S/state/is-system-running.txt" | head -1)"
  fact units_all "$(grep -c '\.service\|\.timer\|\.socket\|\.target\|\.mount\|\.path' "$S/state/systemctl-list-units.txt" 2>/dev/null)"
elif command -v rc-status >/dev/null 2>&1; then
  # OpenRC (alpine): no systemd at all.  PID 1 is busybox `init`; the service manager state is
  # the runlevel view (rc-status --all / --crashed, rc-update show, rc-service --list) plus the
  # init.d scripts and runlevel symlinks.  busybox ps has no -p: read /proc/1 directly.
  { printf 'proc1_comm\t%s\n' "$(cat /proc/1/comm 2>/dev/null)"
    printf 'proc1_cmdline\t%s\n' "$(tr '\0' ' ' < /proc/1/cmdline 2>/dev/null)"
    ps -o pid,ppid,user,comm,args 2>&1 | head -8; } >"$S/state/init-ps.txt" 2>&1
  cap 1024 "$S/state/rc-status-all.txt" rc-status --all
  cap 256 "$S/state/rc-status-crashed.txt" rc-status --crashed
  cap 512 "$S/state/rc-status-default.txt" rc-status default
  cap 1024 "$S/state/rc-update-show.txt" rc-update show -v
  cap 512 "$S/state/rc-service-list.txt" rc-service --list
  cap 256 "$S/state/openrc-version.txt" openrc --version
  ls /etc/init.d >"$S/state/initd-listing.txt" 2>&1
  for rl in boot sysinit default shutdown nonetwork; do
    [ -d "/etc/runlevels/$rl" ] && { echo "## $rl"; ls "/etc/runlevels/$rl"; }
  done >"$S/state/runlevels.txt" 2>&1
  for s in sshd networking crond chronyd acpid syslog local; do
    [ -x "/etc/init.d/$s" ] || continue
    cap 128 "$S/state/rc-service-$s-status.txt" rc-service "$s" status
  done
  fact init_manager openrc
  fact openrc_version "$(head -1 "$S/state/openrc-version.txt")"
  fact openrc_state "$(if grep -q 'crashed' "$S/state/rc-status-all.txt" 2>/dev/null; then echo degraded; else echo running; fi)"
  fact services_started "$(grep -c 'started' "$S/state/rc-status-all.txt" 2>/dev/null)"
  fact units_all "$(ls /etc/init.d 2>/dev/null | wc -l | tr -d ' ')"
fi
# ---- kernel ----------------------------------------------------------------
cap 512 "$S/kernel/uname.txt" uname -a
cp /proc/version "$S/kernel/proc-version.txt" 2>/dev/null || true
cp /proc/cmdline "$S/kernel/proc-cmdline.txt" 2>/dev/null || true
cp /proc/filesystems "$S/kernel/proc-filesystems.txt" 2>/dev/null || true
cp /proc/devices "$S/kernel/proc-devices.txt" 2>/dev/null || true
[ -f /proc/config.gz ] && zcat /proc/config.gz >"$S/kernel/kernel-config.txt" 2>/dev/null
ls /boot >"$S/kernel/boot-listing.txt" 2>&1
cap 4096 "$S/kernel/sysctl-a.txt" sysctl -a
cap 1024 "$S/kernel/lsmod.txt" lsmod
ls /sys/module 2>/dev/null | LC_ALL=C sort >"$S/kernel/sys-modules.txt"
ls /proc/sys >"$S/kernel/proc-sys-areas.txt" 2>/dev/null
{
  for d in /etc/modprobe.d /usr/lib/modprobe.d /lib/modprobe.d /run/modprobe.d /etc/modules-load.d /usr/lib/modules-load.d; do
    [ -d "$d" ] || continue
    printf '%s\t%s\n' "$d" "$(ls -A "$d" 2>/dev/null | wc -l | tr -d ' ')"
  done
} >"$S/kernel/modprobe-dirs.tsv"
fact sysctl_keys "$(grep -c '^[a-z]' "$S/kernel/sysctl-a.txt")"
fact modules_loaded "$(grep -c '' "$S/kernel/lsmod.txt")"
fact modprobe_files "$(awk -F"$TAB" '{s+=$2} END{print s+0}' "$S/kernel/modprobe-dirs.tsv")"
fact kernel "$(uname -r)"
fact cmdline "$(tr '\n' ' ' < /proc/cmdline 2>/dev/null)"

# ---- devices ---------------------------------------------------------------
cap 2048 "$S/devices/dev-listing.txt" ls -l /dev
cap 512 "$S/devices/disk-by-id.txt" ls -l /dev/disk/by-id
cap 512 "$S/devices/lsblk.txt" lsblk -a -o NAME,MAJ:MIN,SIZE,TYPE,FSTYPE,MOUNTPOINT,RO,MODEL
cap 512 "$S/devices/proc-partitions.txt" cat /proc/partitions
cap 4096 "$S/devices/udev-db.txt" udevadm info --export-db
ls /run/udev/data 2>/dev/null | wc -l | tr -d ' ' >"$S/devices/udev-data-entries.txt"
{
  for c in /sys/class/*; do
    [ -d "$c" ] || continue
    printf '%s\t%s\n' "${c##*/}" "$(ls "$c" 2>/dev/null | wc -l | tr -d ' ')"
  done
} >"$S/devices/sys-class-counts.tsv"
{
  for d in /etc/udev/rules.d /usr/lib/udev/rules.d /lib/udev/rules.d /run/udev/rules.d /etc/udev/hwdb.d /usr/lib/udev/hwdb.d; do
    [ -d "$d" ] || continue
    printf '%s\t%s\n' "$d" "$(ls -A "$d" 2>/dev/null | wc -l | tr -d ' ')"
  done
} >"$S/devices/udev-dirs.tsv"
fact udev_rule_files "$(awk -F"$TAB" '{s+=$2} END{print s+0}' "$S/devices/udev-dirs.tsv")"
fact sys_class_count "$(grep -c '' "$S/devices/sys-class-counts.tsv")"

# ---- network config --------------------------------------------------------
if command -v ip >/dev/null 2>&1; then
  cap 256 "$S/network/ip-brief-link.txt" ip -br link
  cap 256 "$S/network/ip-brief-addr.txt" ip -br addr
  cap 512 "$S/network/ip-route.txt" ip route show table all
  cap 512 "$S/network/ip-neigh.txt" ip neigh
fi
command -v ss >/dev/null 2>&1 && cap 1024 "$S/network/ss-listen.txt" ss -tulpn
command -v networkctl >/dev/null 2>&1 && { cap 512 "$S/network/networkctl-status.txt" networkctl status --no-pager; cap 256 "$S/network/networkctl-list.txt" networkctl list --no-pager; }
command -v resolvectl >/dev/null 2>&1 && cap 512 "$S/network/resolvectl-status.txt" resolvectl status
cat /etc/hosts >"$S/network/hosts.txt" 2>&1
cat /etc/nsswitch.conf >"$S/network/nsswitch.conf.txt" 2>&1
ls -la /etc/resolv.conf >"$S/network/resolv-conf-link.txt" 2>&1; readlink -f /etc/resolv.conf >>"$S/network/resolv-conf-link.txt" 2>&1
cat /etc/resolv.conf >"$S/network/resolv.conf.txt" 2>&1
cap 512 "$S/network/hostnamectl.txt" hostnamectl
cat /etc/hostname >"$S/network/hostname.txt" 2>/dev/null || true
{
  for d in /etc/netplan /etc/network /etc/systemd/network /etc/NetworkManager; do
    [ -d "$d" ] || continue
    echo "## $d"
    ls -A "$d"
    for f in "$d"/*; do [ -f "$f" ] && { echo "### $f"; cat "$f"; }; done
  done
} >"$S/network/config-files.txt" 2>&1
fact net_interfaces "$(grep -c '' "$S/network/ip-brief-link.txt" 2>/dev/null)"

# ---- logging config --------------------------------------------------------
command -v journalctl >/dev/null 2>&1 && {
  cap 256 "$S/logging/journal-disk-usage.txt" journalctl --disk-usage
  cap 1024 "$S/logging/journal-boot-tail.txt" journalctl -b --no-pager -n 120
  cap 512 "$S/logging/journal-header.txt" journalctl --header
}
ls -la /var/log >"$S/logging/var-log-listing.txt" 2>&1
{
  for d in /etc/rsyslog.conf /etc/rsyslog.d /etc/logrotate.conf /etc/logrotate.d /etc/systemd/journald.conf /etc/systemd/journald.conf.d /usr/lib/systemd/journald.conf.d /etc/default/rsyslog /etc/init.d/rsyslog /etc/syslog.conf /etc/conf.d/syslog /etc/conf.d/rsyslog /etc/crontabs; do
    [ -e "$d" ] || continue
    echo "## $d"
    if [ -d "$d" ]; then ls -A "$d"; for f in "$d"/*; do [ -f "$f" ] && { echo "### $f"; cat "$f"; }; done; else cat "$d"; fi
  done
} >"$S/logging/config-files.txt" 2>&1
cat /etc/rsyslog.conf >"$S/logging/rsyslog.conf.txt" 2>/dev/null || true
ls /etc/rsyslog.d >"$S/logging/rsyslog.d-listing.txt" 2>/dev/null || true

# ---- PAM / login -----------------------------------------------------------
ls -A /etc/pam.d 2>/dev/null | LC_ALL=C sort >"$S/pam/pam.d-listing.txt"
cat /etc/pam.d/common-auth /etc/pam.d/common-account /etc/pam.d/common-password /etc/pam.d/common-session /etc/pam.d/login /etc/pam.d/sshd /etc/pam.d/su >"$S/pam/pam.d-key-files.txt" 2>&1
ls /usr/lib/*/security /usr/lib64/security /usr/lib/security /lib/*/security /lib64/security 2>/dev/null | LC_ALL=C sort -u >"$S/pam/pam-modules.txt"
if [ "${OWNER:-}" = nix ] && [ ! -s "$S/pam/pam-modules.txt" ]; then
  # NixOS (2-R59): PAM modules live in the linux-pam store path, not under /usr/lib
  for _d in $(ls -d /nix/store/*-linux-pam-*/lib/security 2>/dev/null | head -2); do
    ls "$_d" 2>/dev/null
  done | LC_ALL=C sort -u >"$S/pam/pam-modules.txt"
fi
[ -f /etc/pam.conf ] && cp /etc/pam.conf "$S/pam/pam.conf" 2>/dev/null
cat /etc/login.defs >"$S/pam/login.defs.txt" 2>&1
ls -la /etc/security >"$S/pam/security-dir.txt" 2>&1
ls -l /etc/shadow /etc/gshadow /etc/passwd /etc/group >"$S/pam/authz-files-metadata.txt" 2>&1
cut -d: -f1,3,4,6,7 /etc/passwd >"$S/pam/passwd-fields.txt" 2>&1
cut -d: -f1,3,4 /etc/group >"$S/pam/group-fields.txt" 2>&1
command -v getent >/dev/null 2>&1 && getent passwd | cut -d: -f1,3,4,6,7 >"$S/pam/getent-passwd.txt" 2>&1
command -v pam-auth-update >/dev/null 2>&1 && cap 256 "$S/pam/pam-auth-update-packages.txt" pam-auth-update --package
fact pam_profiles "$(grep -c '' "$S/pam/pam.d-listing.txt" 2>/dev/null)"
fact pam_modules "$(grep -c '' "$S/pam/pam-modules.txt" 2>/dev/null)"
# PAM-less images (alpine): record the auth stack the init system actually uses
if [ ! -d /etc/pam.d ]; then fact auth_stack "shadow(/etc/shadow + /etc/passwd, busybox login, no PAM)"; fi
ls -l /etc/pam.d 2>/dev/null | head -20 >"$S/pam/pam.d-listing-detail.txt" 2>&1

# ---- time / locale ---------------------------------------------------------
command -v timedatectl >/dev/null 2>&1 && { cap 256 "$S/time/timedatectl.txt" timedatectl; cap 256 "$S/time/timedatectl-show.txt" timedatectl show; }
command -v localectl >/dev/null 2>&1 && { cap 256 "$S/time/localectl.txt" localectl; cap 256 "$S/time/localectl-status.txt" localectl status; }
cap 256 "$S/time/locale.txt" locale
command -v locale >/dev/null 2>&1 && locale -a >"$S/time/locale-a.txt" 2>&1
cat /etc/timezone >"$S/time/etc-timezone.txt" 2>&1
ls -la /etc/localtime >"$S/time/etc-localtime.txt" 2>&1; readlink -f /etc/localtime >>"$S/time/etc-localtime.txt" 2>&1
cat /etc/default/locale >"$S/time/default-locale.txt" 2>&1
cat /etc/default/keyboard >"$S/time/default-keyboard.txt" 2>&1
fact timezone "$(readlink -f /etc/localtime 2>/dev/null)"
fact locale "$(grep -h '^LANG=' /etc/default/locale /etc/profile.d/*.sh /etc/conf.d/* 2>/dev/null | head -1)"
# musl images (alpine) have no locale archive and no `locale` command: record the support fact
if command -v locale >/dev/null 2>&1; then
  fact locales_available "$(grep -c '' "$S/time/locale-a.txt" 2>/dev/null)"
else
  fact locales_available "musl (C.UTF-8/POSIX built in; no locale archive)"
  fact locale_support "musl"
fi

# ---- package DBs -----------------------------------------------------------
case "${OWNER:-}" in
  dpkg)
    dpkg-query -W -f='${Package}\t${Version}\t${Architecture}\t${Status}\n' >"$S/packages/dpkg-packages.tsv" 2>/dev/null
    cp /var/lib/dpkg/status "$S/packages/dpkg-status.txt" 2>/dev/null || true
    apt-mark showmanual >"$S/packages/apt-manual.txt" 2>/dev/null || true
    apt-mark showhold >"$S/packages/apt-hold.txt" 2>/dev/null || true
    cap 512 "$S/packages/apt-cache-stats.txt" apt-cache stats
    cap 512 "$S/packages/apt-cache-policy.txt" apt-cache policy
    apt-cache pkgnames >"$S/packages/apt-pkgnames.txt" 2>/dev/null || true
    dpkg --print-architecture >"$S/packages/dpkg-arch.txt" 2>&1
    ( cd /etc/apt && { cat apt.conf 2>/dev/null; cat sources.list 2>/dev/null; ls -A sources.list.d 2>/dev/null; for f in sources.list.d/*; do [ -f "$f" ] && cat "$f"; done; } ) >"$S/packages/apt-sources.txt" 2>&1
    fact installed_packages "$(grep -c 'install ok installed' "$S/packages/dpkg-packages.tsv" 2>/dev/null)"
    fact apt_manual "$(grep -c '' "$S/packages/apt-manual.txt" 2>/dev/null)"
    fact apt_pkgnames "$(grep -c '' "$S/packages/apt-pkgnames.txt" 2>/dev/null)"
    ;;
  rpm)
    rpm -qa --qf '%{NAME}\t%{VERSION}-%{RELEASE}\t%{ARCH}\t%{VENDOR}\n' 2>/dev/null | LC_ALL=C sort >"$S/packages/rpm-packages.tsv"
    if command -v zypper >/dev/null 2>&1; then
      # openSUSE Tumbleweed (zypper): repos, patterns, installed/available package lists, config
      cap 512 "$S/packages/zypper-repos.txt" zypper -n lr -d
      cap 512 "$S/packages/zypper-repos-list.txt" zypper --no-refresh -n lr
      cap 512 "$S/packages/zypper-patterns-installed.txt" zypper --no-refresh -n patterns -i
      cap 512 "$S/packages/zypper-patterns-available.txt" zypper --no-refresh -n patterns -a
      cap 1024 "$S/packages/zypper-packages-installed.txt" zypper --no-refresh -n packages -i
      cap 512 "$S/packages/zypper-products.txt" zypper --no-refresh -n products -i
      cap 512 "$S/packages/zypper-vendors.txt" zypper --no-refresh -n vendors
      cap 512 "$S/packages/zypper-services.txt" zypper --no-refresh -n services -d
      cap 512 "$S/packages/zypper-repos-priorities.txt" zypper --no-refresh -n repos
      ( cat /usr/etc/zypp/zypp.conf 2>/dev/null; echo "## /usr/etc/zypp/zypp.conf.d";
        ls -A /usr/etc/zypp/zypp.conf.d 2>/dev/null;
        for f in /usr/etc/zypp/zypp.conf.d/*; do [ -f "$f" ] && { echo "### $f"; cat "$f"; }; done;
        echo "## /etc/zypp/zypp.conf"; cat /etc/zypp/zypp.conf 2>/dev/null;
        echo "## /etc/zypp/zypp.conf.d"; ls -A /etc/zypp/zypp.conf.d 2>/dev/null;
        for f in /etc/zypp/zypp.conf.d/*; do [ -f "$f" ] && { echo "### $f"; cat "$f"; }; done;
        echo "## /etc/zypp/zypper.conf"; cat /etc/zypp/zypper.conf 2>/dev/null;
        echo "## /etc/zypp/repos.d"; ls -A /etc/zypp/repos.d 2>/dev/null;
        for f in /etc/zypp/repos.d/*.repo; do [ -f "$f" ] && { echo "### $f"; cat "$f"; }; done ) >"$S/packages/zypper-config.txt" 2>&1
      cp -R /etc/zypp "$S/packages/zypp" 2>/dev/null || true
      ls -la /var/lib/zypp /var/cache/zypp /var/cache/zypp/raw /var/cache/zypp/solv >"$S/packages/zypp-db-listing.txt" 2>&1
      cp /usr/etc/zypp/zypp.conf "$S/packages/zypp.conf.vendor.txt" 2>/dev/null || true
      zypper --no-refresh -n packages 2>/dev/null \
        | awk -F'|' 'NF>=5 && $3 !~ /^ *Name *$/ && $1 !~ /^-/ {gsub(/^ +| +$/,"",$3); print $3}' \
        | LC_ALL=C sort -u >"$S/packages/repo-pkgnames.txt" || true
      fact zypper_version "$(zypper --version 2>/dev/null | tail -1)"
    else
      cap 512 "$S/packages/dnf-repolist.txt" dnf repolist
      cap 512 "$S/packages/dnf-group-list-installed.txt" dnf group list --installed
      cap 512 "$S/packages/dnf-history.txt" dnf history list
      ( cat /etc/dnf/dnf.conf 2>/dev/null; echo "## /etc/yum.repos.d"; ls -A /etc/yum.repos.d 2>/dev/null;
        for f in /etc/yum.repos.d/*.repo; do [ -f "$f" ] && { echo "### $f"; cat "$f"; }; done ) >"$S/packages/dnf-config.txt" 2>&1
      ( dnf -q repoquery --available --qf '%{name}\n' 2>/dev/null | LC_ALL=C sort -u || true ) >"$S/packages/repo-pkgnames.txt"
    fi
    r=$(rpm -qa --qf '%{NAME}\n' 2>/dev/null | grep -vc '^gpg-pubkey')
    fact installed_packages "$r"
    fact installed_packages_rpm "$(grep -vc '^gpg-pubkey' "$S/packages/rpm-packages.tsv" 2>/dev/null)"
    fact repo_pkg_names "$(grep -c '' "$S/packages/repo-pkgnames.txt" 2>/dev/null)"
    if [ -f /var/tmp/codex-out.prov/meta/repo_pkgnames.txt ]; then
      fact repo_pkg_names_provision "$(grep -c '' /var/tmp/codex-out.prov/meta/repo_pkgnames.txt)"
    fi
    ;;
  pacman)
    # Arch Linux ARM: the whole pacman state — installed set, sync databases, config, mirrors
    pacman -Q >"$S/packages/pacman-packages.tsv" 2>/dev/null || true
    pacman -Qi >"$S/packages/pacman-qi.txt" 2>/dev/null || true
    pacman -Qe >"$S/packages/pacman-explicit.txt" 2>/dev/null || true
    pacman -Qd >"$S/packages/pacman-deps.txt" 2>/dev/null || true
    pacman -Qm >"$S/packages/pacman-foreign.txt" 2>/dev/null || true
    cap 512 "$S/packages/pacman-version.txt" pacman --version
    cap 512 "$S/packages/pacman-conf.txt" pacman-conf
    cap 512 "$S/packages/pacman-database.txt" pacman -Dk
    ls -la /var/lib/pacman /var/lib/pacman/sync >"$S/packages/pacman-db-listing.txt" 2>&1
    ls -la /var/cache/pacman/pkg >"$S/packages/pacman-cache-listing.txt" 2>&1
    cp /etc/pacman.conf "$S/packages/pacman.conf.txt" 2>/dev/null || true
    cp -R /etc/pacman.d "$S/packages/pacman.d" 2>/dev/null || true
    ( pacman -Slq 2>/dev/null | LC_ALL=C sort -u ) >"$S/packages/pacman-sync-names.txt" || true
    fact installed_packages "$(grep -c '' "$S/packages/pacman-packages.tsv" 2>/dev/null)"
    fact installed_explicit "$(grep -c '' "$S/packages/pacman-explicit.txt" 2>/dev/null)"
    fact repo_pkg_names "$(grep -c '' "$S/packages/pacman-sync-names.txt" 2>/dev/null)"
    ;;
  apk)
    # Alpine Linux: apk-tools 3 installed world, repositories, index, cache.  `apk list
    # --installed` carries origin/licence per package; `apk policy` the repository policy.
    apk info -v 2>/dev/null | LC_ALL=C sort >"$S/packages/apk-packages.tsv"
    apk info 2>/dev/null | LC_ALL=C sort >"$S/packages/apk-world.txt"
    apk list --installed 2>/dev/null | LC_ALL=C sort >"$S/packages/apk-list-installed.txt"
    cap 512 "$S/packages/apk-policy.txt" apk policy
    cap 512 "$S/packages/apk-version.txt" apk --version
    cp /etc/apk/repositories "$S/packages/apk-repositories.txt" 2>/dev/null || true
    cp -R /etc/apk "$S/packages/apk.d" 2>/dev/null || true
    ls -la /var/cache/apk /lib/apk/db /var/lib/apk 2>&1 >"$S/packages/apk-db-listing.txt"
    {
      echo "## /etc/apk/world"; cat /etc/apk/world 2>/dev/null
      echo "## /etc/apk/arch"; cat /etc/apk/arch 2>/dev/null
      echo "## /etc/apk/repositories"; cat /etc/apk/repositories 2>/dev/null
      echo "## /etc/apk/keys"; ls -A /etc/apk/keys 2>/dev/null
      for f in /etc/apk/keys/*; do [ -f "$f" ] && echo "### $f (key)"; done
    } >"$S/packages/apk-config.txt" 2>&1
    # repository package-name universe from the cached APKINDEX archives (P:<name> records)
    : >"$S/packages/repo-pkgnames.txt"
    for f in /var/cache/apk/APKINDEX.*.tar.gz; do
      [ -f "$f" ] || continue
      tar -xzOf "$f" APKINDEX 2>/dev/null | sed -n 's/^P://p' >>"$S/packages/repo-pkgnames.txt"
    done
    LC_ALL=C sort -u -o "$S/packages/repo-pkgnames.txt" "$S/packages/repo-pkgnames.txt" 2>/dev/null || true
    if [ ! -s "$S/packages/repo-pkgnames.txt" ]; then
      apk search -q 2>/dev/null | LC_ALL=C sort -u >"$S/packages/repo-pkgnames.txt" || true
    fi
    fact installed_packages "$(grep -c '' "$S/packages/apk-packages.tsv" 2>/dev/null)"
    fact repo_pkg_names "$(grep -c '' "$S/packages/repo-pkgnames.txt" 2>/dev/null)"
    fact apk_version "$(apk --version 2>/dev/null | head -1)"
    ;;
  emerge)
    # Gentoo (portage 3 + /var/db/pkg): installed set, world, make.conf/profile/binrepos,
    # emerge --info, ebuild tree names (= the repository universe) and the binhost index.
    ls -d /var/db/pkg/*/* 2>/dev/null | sed 's#^/var/db/pkg/##' | LC_ALL=C sort >"$S/packages/portage-packages.tsv"
    cp /var/lib/portage/world "$S/packages/portage-world.txt" 2>/dev/null || true
    cp /etc/portage/make.conf "$S/packages/portage-make.conf.txt" 2>/dev/null || true
    readlink -f /etc/portage/make.profile >"$S/packages/portage-profile.txt" 2>&1
    cap 1024 "$S/packages/portage-emerge-info.txt" emerge --info
    cap 512 "$S/packages/portage-version.txt" emerge --version
    cp -R /etc/portage "$S/packages/portage.d" 2>/dev/null || true
    ls -la /var/db/pkg /var/cache/binhost/gentoo /var/cache/distfiles /var/tmp/portage >"$S/packages/portage-db-listing.txt" 2>&1
    ls -la /var/db/repos/gentoo >"$S/packages/portage-repo-listing.txt" 2>&1
    # repository package names: <cat>/<pkg> of every ebuild in the synced tree
    find /var/db/repos/gentoo -maxdepth 3 -name '*.ebuild' 2>/dev/null \
      | sed 's#^/var/db/repos/gentoo/##; s#/[^/]*\.ebuild$##' | LC_ALL=C sort -u >"$S/packages/repo-pkgnames.txt"
    # binhost index (official arm64 binpackages): distinct CPV names available as binaries
    : >"$S/packages/binhost-pkgnames.txt"
    for f in /var/cache/binhost/gentoo/Packages /var/cache/binhost/gentoo/Packages.gz; do
      [ -f "$f" ] || continue
      case "$f" in
        *.gz) gzip -dc "$f" 2>/dev/null ;;
        *) cat "$f" 2>/dev/null ;;
      esac | sed -n 's/^CPV: //p' | sed 's#-[0-9][^-]*\(-r[0-9]\+\)\?$##' | LC_ALL=C sort -u >>"$S/packages/binhost-pkgnames.txt"
      break
    done
    fact installed_packages "$(grep -c '' "$S/packages/portage-packages.tsv" 2>/dev/null)"
    fact repo_pkg_names "$(grep -c '' "$S/packages/repo-pkgnames.txt" 2>/dev/null)"
    fact binhost_pkg_names "$(grep -c '' "$S/packages/binhost-pkgnames.txt" 2>/dev/null)"
    fact emerge_version "$(emerge --version 2>/dev/null | head -1)"
    ;;
  nix)
    # NixOS (2-R59): the installed set is the system path profile (`nix-env -q -p
    # /run/current-system/sw`); the config is /etc/nixos + /etc/nix/nix.conf; the store is
    # /nix/store (NixOS has no /var/lib/<pkgmgr>).  The repository universe is the nixpkgs
    # attribute-name list the provisioner recorded (repo_pkgnames.txt).
    nix_sys_pkgs >"$S/packages/nix-profile.txt"
    cp /etc/nixos/configuration.nix "$S/packages/nixos-configuration.nix" 2>/dev/null || true
    cp /etc/nix/nix.conf "$S/packages/nix.conf.txt" 2>/dev/null || true
    cp /nix/var/nix/profiles/per-user/root/channels/nixos/programs.sqlite "$S/packages/" 2>/dev/null || true
    nix --version >"$S/packages/nix-version.txt" 2>&1
    nixos-version >"$S/packages/nixos-version.txt" 2>&1
    nix-channel --list >"$S/packages/nix-channels.txt" 2>&1
    nix-store -q --references /run/current-system 2>/dev/null | LC_ALL=C sort >"$S/packages/nix-system-references.txt" || true
    nix-store -qR /run/current-system 2>/dev/null | wc -l | tr -d ' ' >"$S/packages/nix-store-closure-count.txt" || true
    ls -A /nix/store 2>/dev/null | wc -l | tr -d ' ' >"$S/packages/nix-store-paths-count.txt" || true
    ls -la /nix/var/nix/profiles /nix/var/nix/gcroots >"$S/packages/nix-profiles-listing.txt" 2>&1 || true
    for _f in /var/tmp/codex-out.prov/meta/repo_pkgnames.txt /var/tmp/codex-prov/meta/repo_pkgnames.txt; do
      [ -f "$_f" ] && cp "$_f" "$S/packages/repo-pkgnames.txt" && break
    done
    fact installed_packages "$(grep -c '' "$S/packages/nix-profile.txt")"
    fact repo_pkg_names "$(grep -c '' "$S/packages/repo-pkgnames.txt" 2>/dev/null)"
    fact nix_version "$(head -1 "$S/packages/nix-version.txt")"
    fact nixos_version "$(head -1 "$S/packages/nixos-version.txt")"
    ;;
esac

# ---- extra /etc trees (tar, filtered: no machine-id / no secrets) ---------
: >"$S/etc-extra/tar.err"
( cd / && tar -cf "$S/etc-extra/etc-extra.tar" \
    etc/netplan etc/network etc/hosts etc/nsswitch.conf etc/resolv.conf etc/hostname etc/host.conf \
    etc/login.defs etc/security etc/default etc/timezone etc/localtime etc/rsyslog.conf etc/rsyslog.d \
    etc/apt etc/systemd/network etc/ld.so.conf etc/ld.so.conf.d etc/environment etc/profile \
    etc/profile.d etc/bash.bashrc etc/skel etc/alternatives etc/machine-info etc/locale.alias \
    etc/fonts etc/xdg etc/dpkg etc/ucf.conf etc/deluser.conf etc/adduser.conf etc/gai.conf \
    etc/netconfig etc/protocols etc/services etc/rpc \
    etc/dnf etc/yum.repos.d etc/selinux etc/cloud etc/firewalld etc/NetworkManager etc/sysconfig \
    etc/locale.conf etc/vconsole.conf etc/kdump etc/chrony.conf etc/chrony.keys etc/ssh/sshd_config \
    etc/pacman.conf etc/pacman.d etc/systemd/boot etc/mkinitcpio.conf etc/mkinitcpio.conf.d etc/makepkg.conf \
    etc/zypp etc/apk etc/conf.d etc/init.d etc/runlevels etc/periodic etc/crontabs \
    etc/portage etc/gentoo-release etc/rc.conf etc/kernel etc/modprobe.d etc/sandbox.d etc/udev etc/mke2fs.conf \
    etc/nixos etc/nix etc/set-environment etc/bashrc etc/nix-registry.json \
    2>"$S/etc-extra/tar.err" ) || true
( cd / && tar -tf "$S/etc-extra/etc-extra.tar" 2>/dev/null | wc -l | tr -d ' ' >"$S/etc-extra/etc-extra-entries.txt" )
fact etc_extra_entries "$(cat "$S/etc-extra/etc-extra-entries.txt" 2>/dev/null)"
fact etc_extra_bytes "$(wc -c <"$S/etc-extra/etc-extra.tar" 2>/dev/null | tr -d ' ')"
echo "system facts:"; sed 's/^/  /' "$FACTS"
