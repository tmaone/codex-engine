#!/bin/sh
# harvest/vm/in_vm_extra.sh — VM-only system evidence the container could not give (protocol 32 §1/§5):
# booted init identity, systemd state, real kernel, module/udev rule counts, package metadata.
# Runs INSIDE the VM as root.  Writes $OUT/meta/vm-* and $OUT/vm.json (flat key<TAB>value facts).
set -u
OUT=${OUT:-/var/tmp/codex-out}
HARVEST_DIR=${HARVEST_DIR:-/tmp/codex-harvest}
. "$HARVEST_DIR/vm_common.sh"
. "$HARVEST_DIR/cfg.env"
M="$OUT/meta"
mkdir -p "$M"
TAB=$(printf '\t')
FACTS="$OUT/vm-facts.tsv"
: >"$FACTS"
fact() { printf '%s\t%s\n' "$1" "$2" >>"$FACTS"; }

# ---- init identity (protocol 32 §5 check 1) ---------------------------------
# /proc/1/comm is the init identity on every Linux: busybox `ps` (alpine) has no -p option
{
  if ps -p 1 -o pid,comm,args >/dev/null 2>&1; then ps -p 1 -o pid,comm,args 2>&1; else ps -o pid,comm,args 2>&1 | head -4; fi
  printf 'proc1_comm\t%s\n' "$(cat /proc/1/comm 2>/dev/null)"
  printf 'proc1_cmdline\t%s\n' "$(tr '\0' ' ' < /proc/1/cmdline 2>/dev/null)"
} >"$M/vm-init.txt" 2>&1
INIT=$(cat /proc/1/comm 2>/dev/null | tr -d ' ')
fact init "$INIT"
if command -v systemctl >/dev/null 2>&1; then
  fact init_manager "systemd"
  systemctl is-system-running >"$M/vm-system-running.txt" 2>&1
  fact systemd_state "$(cat "$M/vm-system-running.txt")"
  systemctl --version | head -2 >"$M/vm-systemctl-version.txt" 2>&1
  systemctl get-default >"$M/vm-systemctl-default.txt" 2>&1
  fact systemctl_version "$(head -1 "$M/vm-systemctl-version.txt")"
  fact default_target "$(cat "$M/vm-systemctl-default.txt")"
  # unit runtime state (booted systemd, unlike the container's error captures)
  systemctl list-units --type=service --state=running --no-pager --no-legend 2>&1 | head -200 >"$M/vm-units-running.txt"
  systemctl list-units --failed --no-pager --no-legend 2>&1 | head -100 >"$M/vm-units-failed.txt"
  fact units_running "$(wc -l <"$M/vm-units-running.txt" | tr -d ' ')"
  fact units_failed "$(wc -l <"$M/vm-units-failed.txt" | tr -d ' ')"
  # boot timing + manager status
  systemd-analyze time >"$M/vm-boot-time.txt" 2>&1 || true
  systemctl show --no-pager systemd-journald.service >"$M/vm-systemctl-show-systemd-journald.txt" 2>&1 || true
fi
if command -v rc-status >/dev/null 2>&1; then
  # OpenRC (alpine): the VM's real service manager — no systemd on the image at all.  State is
  # the runlevel view: `rc-status --all` lists every started/stopped service; `rc-status
  # --crashed` is ALSO kept but is not the state source — on the alpine cloud image it lists
  # chronyd/syslog/acpid (started in two runlevels, daemonised via start-stop-daemon) while
  # `--all` shows them started.  openrc_state = running unless some service shows "crashed".
  rc-status --all >"$M/vm-rc-status.txt" 2>&1 || true
  rc-status --crashed >"$M/vm-rc-crashed.txt" 2>&1 || true
  openrc --version >"$M/vm-openrc-version.txt" 2>&1 || true
  fact init_manager "openrc"
  fact openrc_version "$(head -1 "$M/vm-openrc-version.txt")"
  _started=$(grep -c 'started' "$M/vm-rc-status.txt" 2>/dev/null)
  _crashed=$(grep -c 'crashed' "$M/vm-rc-status.txt" 2>/dev/null)
  fact services_started "${_started:-0}"
  fact services_crashed "${_crashed:-0}"
  if [ "${_crashed:-0}" -gt 0 ]; then fact openrc_state "degraded"; else fact openrc_state "running"; fi
fi
# ---- kernel ----------------------------------------------------------------
uname -a >"$M/vm-uname.txt" 2>&1
uname -r >"$M/vm-kernel-release.txt" 2>&1
[ -f /proc/cmdline ] && tr ' ' '\n' < /proc/cmdline >"$M/vm-proc-cmdline-lines.txt"
fact kernel "$(cat "$M/vm-kernel-release.txt")"
fact cmdline "$(tr '\n' ' ' < /proc/cmdline 2>/dev/null)"
# ---- sysctl / modules / udev rule counts -----------------------------------
if command -v sysctl >/dev/null 2>&1; then
  sysctl -a >"$M/vm-sysctl-count-src.txt" 2>/dev/null
  fact sysctl_keys "$(wc -l <"$M/vm-sysctl-count-src.txt" | tr -d ' ')"
  rm -f "$M/vm-sysctl-count-src.txt"
fi
{
  for d in /etc/modprobe.d /usr/lib/modprobe.d /lib/modprobe.d /run/modprobe.d /etc/modules-load.d /usr/lib/modules-load.d; do
    [ -d "$d" ] || continue
    printf '%s\t%s\n' "$d" "$(ls -A "$d" 2>/dev/null | wc -l | tr -d ' ')"
  done
} >"$M/vm-modprobe-counts.txt"
fact modprobe_files "$(awk -F'\t' '{s+=$2} END{print s+0}' "$M/vm-modprobe-counts.txt")"
{
  for d in /etc/udev/rules.d /usr/lib/udev/rules.d /lib/udev/rules.d /run/udev/rules.d; do
    [ -d "$d" ] || continue
    printf '%s\t%s\n' "$d" "$(ls -A "$d" 2>/dev/null | wc -l | tr -d ' ')"
  done
} >"$M/vm-udev-counts.txt"
fact udev_rule_files "$(awk -F'\t' '{s+=$2} END{print s+0}' "$M/vm-udev-counts.txt")"
{ command -v lsmod >/dev/null 2>&1 && lsmod | tail -n +2 | wc -l | tr -d ' '; } >"$M/vm-lsmod-count.txt" 2>&1
fact modules_loaded "$(cat "$M/vm-lsmod-count.txt")"
# ---- packages --------------------------------------------------------------
case "$OWNER" in
  dpkg)
    dpkg-query -W -f='${Status}\n' 2>/dev/null | grep -c 'install ok installed' >"$M/vm-installed-count.txt"
    apt-cache pkgnames 2>/dev/null | wc -l | tr -d ' ' >"$M/vm-apt-pkgnames-count.txt"
    fact installed_packages "$(cat "$M/vm-installed-count.txt")"
    fact apt_pkgnames "$(cat "$M/vm-apt-pkgnames-count.txt")"
    ;;
  rpm)
    rpm -qa 2>/dev/null | grep -vc '^gpg-pubkey' >"$M/vm-installed-count.txt"
    fact installed_packages "$(cat "$M/vm-installed-count.txt")"
    if [ -f "$OUT/meta/repo_pkgnames.txt" ]; then
      fact repo_pkg_names "$(grep -c '' "$OUT/meta/repo_pkgnames.txt")"
    elif [ -f /var/tmp/codex-prov/meta/apt_pkgnames_count.txt ]; then
      fact repo_pkg_names "$(cat /var/tmp/codex-prov/meta/apt_pkgnames_count.txt)"
    fi
    ;;
  pacman)
    pacman -Q 2>/dev/null | wc -l | tr -d ' ' >"$M/vm-installed-count.txt"
    pacman -Slq 2>/dev/null | LC_ALL=C sort -u | wc -l | tr -d ' ' >"$M/vm-repo-pkgnames-count.txt"
    fact installed_packages "$(cat "$M/vm-installed-count.txt")"
    fact repo_pkg_names "$(cat "$M/vm-repo-pkgnames-count.txt")"
    ;;
  apk)
    apk info -v 2>/dev/null | wc -l | tr -d ' ' >"$M/vm-installed-count.txt"
    apk search -q 2>/dev/null | LC_ALL=C sort -u | wc -l | tr -d ' ' >"$M/vm-repo-pkgnames-count.txt"
    fact installed_packages "$(cat "$M/vm-installed-count.txt")"
    fact repo_pkg_names "$(cat "$M/vm-repo-pkgnames-count.txt")"
    fact apk_version "$(apk --version 2>/dev/null | head -1)"
    ;;
  emerge)
    # Gentoo: the installed set is the vdb (/var/db/pkg/<cat>/<pkg-ver>); the universe is the
    # binhost index (or the ebuild tree) counted by the provisioner -> repo_pkgnames.txt
    ls -d /var/db/pkg/*/* 2>/dev/null | wc -l | tr -d ' ' >"$M/vm-installed-count.txt"
    fact installed_packages "$(cat "$M/vm-installed-count.txt")"
    if [ -f "$OUT/meta/repo_pkgnames.txt" ]; then
      fact repo_pkg_names "$(grep -c '' "$OUT/meta/repo_pkgnames.txt")"
    elif [ -f /var/tmp/codex-prov/meta/apt_pkgnames_count.txt ]; then
      fact repo_pkg_names "$(cat /var/tmp/codex-prov/meta/apt_pkgnames_count.txt)"
    fi
    fact emerge_version "$(emerge --version 2>/dev/null | head -1)"
    ;;
  nix)
    # NixOS (2-R59): installed set = the system path profile (`nix-env -q -p
    # /run/current-system/sw`); the universe = the nixpkgs attribute names the provisioner
    # recorded (repo_pkgnames.txt in the provision / capture output)
    nix_sys_pkgs | wc -l | tr -d ' ' >"$M/vm-installed-count.txt"
    fact installed_packages "$(cat "$M/vm-installed-count.txt")"
    for _f in "$OUT/meta/repo_pkgnames.txt" /var/tmp/codex-out.prov/meta/repo_pkgnames.txt \
              /var/tmp/codex-prov/meta/repo_pkgnames.txt; do
      [ -f "$_f" ] && { fact repo_pkg_names "$(grep -c '' "$_f")"; break; }
    done
    fact nix_version "$(nix --version 2>/dev/null)"
    fact nixos_version "$(nixos-version 2>/dev/null)"
    ;;
esac
# ---- block devices / filesystem -------------------------------------------
df -h / >"$M/vm-df.txt" 2>&1 || true
lsblk -o NAME,SIZE,FSTYPE,MOUNTPOINT >"$M/vm-lsblk.txt" 2>&1 || true
echo "extra facts:"; sed 's/^/  /' "$FACTS"
