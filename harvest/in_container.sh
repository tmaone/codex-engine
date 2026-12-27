#!/bin/sh
# Program-surface harvest — runs INSIDE a Linux container (POSIX sh / busybox safe).
# Env: OUT=/out  FAM=<family>  OWNER=dpkg|rpm|pacman|apk|emerge|nix
# The host driver mounts the snapshot dir at /out and drops /harvest/prep.sh (frame + doc packages).
set -u
OUT=${OUT:-/out}
FAM=${FAM:-unknown}
OWNER=${OWNER:-none}
R=$OUT/raw
mkdir -p "$R/meta" "$R/help" "$R/tar"
exec >>"$R/harvest.log" 2>&1

echo "== harvest $FAM start $(date -u +%FT%TZ)"
cp /etc/os-release "$R/meta/os-release" 2>/dev/null || true
uname -a >"$R/meta/uname" 2>&1 || true
date -u +%FT%TZ >"$R/meta/started" || true
{
  command -v dpkg >/dev/null && dpkg --version | head -1
  command -v rpm >/dev/null && rpm --version
  command -v pacman >/dev/null && pacman --version | head -1
  command -v apk >/dev/null && apk --version
  command -v zypper >/dev/null && zypper --version | head -1
  command -v nix >/dev/null && nix --version
  command -v emerge >/dev/null && emerge --version | head -1
} >"$R/meta/pkgmgr" 2>&1 || true

DIRS="/bin /usr/bin /sbin /usr/sbin /usr/libexec /usr/lib64 /usr/lib /opt/bin /run/current-system/sw/bin"

census() {
  # $1 output tsv: path <TAB> name <TAB> real <TAB> dev:ino <TAB> size <TAB> mode
  : >"$1"
  for d in $DIRS; do
    [ -d "$d" ] || continue
    for f in "$d"/*; do
      [ -e "$f" ] || continue
      [ -d "$f" ] && continue
      [ -x "$f" ] || continue
      name=${f##*/}
      real=$(readlink -f "$f" 2>/dev/null) || real=$f
      st=$(stat -c '%d:%i %s %a' "$f" 2>/dev/null) || continue
      ino=${st%% *}; rest=${st#* }; size=${rest%% *}; mode=${rest#* }
      printf '%s\t%s\t%s\t%s\t%s\t%s\n' "$f" "$name" "$real" "$ino" "$size" "$mode" >>"$1"
    done
  done
  echo "census $(wc -l <"$1") entries -> $1"
}

census "$R/programs_before.tsv"

# ---- frame + documentation packages (per family) ----
if [ -f /harvest/prep.sh ]; then
  echo "-- prep.sh"
  . /harvest/prep.sh
else
  echo "-- no prep.sh"
fi

census "$R/programs_after.tsv"

# ---- owner / package of each program (call per unique real path; family tool) ----
owner_of() {
  p=$1
  case "$OWNER" in
    dpkg) dpkg -S "$p" 2>/dev/null | head -1 | sed 's/:.*//' ;;
    rpm) rpm -qf --qf '%{NAME}\t%{VERSION}\t%{VENDOR}\n' "$p" 2>/dev/null | head -1 ;;
    pacman) pacman -Qoq "$p" 2>/dev/null | head -1 ;;
    apk) apk info --who-owns "$p" 2>/dev/null | head -1 | awk '{print $1}' ;;
    emerge) qfile -v "$p" 2>/dev/null | head -1 | awk '{print $1}' ;;
    nix) echo "" ;;
    *) echo "" ;;
  esac
}
: >"$R/owners.tsv"
cut -f3 "$R/programs_after.tsv" | sort -u >"$R/reals.txt"
while IFS= read -r rp; do
  [ -n "$rp" ] || continue
  o=$(owner_of "$rp" | tr '\t' ' ')
  printf '%s\t%s\n' "$rp" "$o" >>"$R/owners.tsv"
done <"$R/reals.txt"

# ---- static documentation corpora ----
# NixOS (2-R59): there is no /usr/share — the corpora are the symlink farm of the system
# path (/run/current-system/sw/share/…, each file a symlink into /nix/store).  Tar them
# dereferenced (-h) under the usr/share/… member names organize.py expects (--transform).
DOCROOT=/
if [ "$OWNER" = nix ] && [ ! -d /usr/share/man ] && [ -d /run/current-system/sw/share/man ]; then
  DOCROOT=/run/current-system/sw
fi
for d in usr/share/man usr/local/share/man usr/share/info usr/share/doc usr/share/help \
         usr/share/bash-completion usr/share/zsh usr/share/fish usr/share/doc-base; do
  b=$(echo "$d" | tr '/' '_')
  if [ "$DOCROOT" = / ]; then
    [ -d "/$d" ] || continue
    tar -C / -cf "$R/tar/$b.tar" "$d" 2>/dev/null || echo "tar failed: $d"
  else
    sub=${d#usr/}
    [ -d "$DOCROOT/$sub" ] || continue
    tar -C "$DOCROOT" -h --transform "s,^$sub,$d," -cf "$R/tar/$b.tar" "$sub" 2>/dev/null || echo "tar failed: $d"
  fi
done
for f in usr/share/man/whatis var/cache/man/index.db usr/share/man/whatis.db; do
  [ -f "/$f" ] && cp "/$f" "$R/meta/$(basename "$f")" 2>/dev/null
done

# ---- package database + descriptions ----
case "$OWNER" in
  dpkg)
    dpkg-query -W -f='${Package}\t${Version}\t${Architecture}\t${Status}\n' >"$R/meta/packages.tsv" 2>/dev/null || true
    dpkg-query -W -f='${Package}\t${Version}\t${Description}\n' >"$R/meta/descriptions.tsv" 2>/dev/null || true
    cp /var/lib/dpkg/status "$R/meta/dpkg-status.txt" 2>/dev/null || true
    ;;
  rpm)
    rpm -qa --qf '%{NAME}\t%{VERSION}-%{RELEASE}\t%{ARCH}\t%{VENDOR}\n' >"$R/meta/packages.tsv" 2>/dev/null || true
    rpm -qa --qf '%{NAME}\t%{SUMMARY}\n' >"$R/meta/descriptions.tsv" 2>/dev/null || true
    rpm -qa --qf '%{NAME}\t%{LICENSE}\n' >"$R/meta/licenses.tsv" 2>/dev/null || true
    ;;
  pacman)
    pacman -Q >"$R/meta/packages.tsv" 2>/dev/null || true
    pacman -Qi >"$R/meta/pkg-info.txt" 2>/dev/null || true
    ;;
  apk)
    apk info -v >"$R/meta/packages.tsv" 2>/dev/null || true
    apk info >"$R/meta/descriptions.tsv" 2>/dev/null || true
    ;;
  emerge)
    cat /var/lib/portage/world >"$R/meta/world.txt" 2>/dev/null || true
    ls /var/db/pkg 2>/dev/null >"$R/meta/pkgdirs.txt" || true
    # installed package list from the vdb (world only lists explicit @world additions)
    ls -d /var/db/pkg/*/* 2>/dev/null | sed 's#^/var/db/pkg/##' >"$R/meta/packages.tsv" || true
    ;;
  nix)
    # NixOS VM (2-R59): the installed set is the system path (/run/current-system/sw, a
    # buildEnv with manifest.nix) — `nix-env -q -p` prints its packages as name-version.
    # The container image had no /run/current-system; its profile list is `nix profile list`.
    if [ -d /run/current-system/sw ]; then
      nix-env -q -p /run/current-system/sw >"$R/meta/packages.tsv" 2>/dev/null || true
      nix-env -q -p /run/current-system/sw >"$R/meta/nix-profile.txt" 2>/dev/null || true
    else
      nix profile list >"$R/meta/nix-profile.txt" 2>/dev/null || true
      echo "" >"$R/meta/packages.tsv"
    fi
    ;;
esac

# ---- help capture: all forms for every unique program name on PATH-like dirs ----
# forms list (index order is recorded in meta/forms.txt)
printf '%s\n' '--help' '-h' '-help' '-?' '--usage' '-H' 'help' 'h' '?' 'usage' >"$R/meta/forms.txt"
# deny: destructive / state-changing programs are never invoked (R-PROG-10)
# alpine (2-R57): update-conf with an unknown argument walks /etc and rewrites config files
# (it wrote /etc/sudoers.apk-new and replaced sshd's config, so the guest no longer started
# sshd); update-kernel/mkinitfs rebuild the kernel, lbu* writes the whole rootfs, setup-* are
# interactive installers.  None of them may be invoked by the help sweep.
DENY=" rm rmdir dd mkfs mkfs.ext4 shutdown reboot halt poweroff kill killall pkill su sudo login passwd chpasswd useradd userdel groupadd groupdel vipw visudo mount umount fdisk parted swapon swapoff modprobe insmod lsmod init telinit systemctl service crontab at batch chmod chown setfacl restorecon semanage sestatus update-alternatives dpkg-reconfigure apt-get apt dnf yum zypper pacman apk emerge portage ninja iptables nft sysctl grubby grub2-mkconfig grub2-install grub2-switch-to-blscfg kernel-install dracut efibootmgr bootctl mokutil sdbootutil kdumpctl update-conf update-kernel mkinitfs lbu lbu_commit lbu_include lbu_exclude setup-acf setup-alpine setup-apkcache setup-apkrepos setup-bootable setup-cloud-init setup-desktop setup-devd setup-disk setup-dns setup-hostname setup-interfaces setup-keymap setup-lbu setup-mta setup-ntp setup-proxy setup-sshd setup-timezone setup-user setup-wayland-base setup-xen-dom0 setup-xorg-base emerge-webrsync etc-update dispatch-conf env-update fixpackages glsa-check gcc-config eselect halt.sh revdep-rebuild.sh openrc-shutdown openrc-init nixos-rebuild nixos-install nixos-enter nixos-build-vms switch-to-configuration nix-collect-garbage nix-channel nix-store nix-daemon nix-env nix-copy-closure nix-prefetch-url nix-prefetch-git nix-hash nix-optimise"
# unique names: first path wins (inode aliases keep their first name entry)
awk -F'\t' '!seen[$2]++ {print $2 "\t" $1}' "$R/programs_after.tsv" | sort >"$R/names_firstpath.tsv"
grep -q 'run/current-system/sw/bin' "$R/names_firstpath.tsv" && echo "nix paths present" || true


# NB: IFS must be set from a real TAB via printf — $'\t' is a bashism and dash (Ubuntu/Debian
# /bin/sh) reads it as IFS='$\t', which splits program names on 't' and corrupts help/ dirs.
# HELP_PAR (default 1 = the container contract, serial): the VM capture sets >1 to run the
# sweep across workers (one worker per slice of the name list, forms of one program stay serial).
HELP_PAR=${HELP_PAR:-1}
# `timeout 1` sends only SIGTERM: vim ignores it and the worker hangs forever (2-R55 archlinux:
# `/bin/vi` = vim, `vi -C -u NONE help` never returns) — use -k 2 (SIGKILL after 2 s) where the
# coreutils timeout supports it; busybox timeout (alpine) has no -k and keeps the plain form.
TO="timeout 1"
if timeout -k 1 1 true >/dev/null 2>&1; then TO="timeout -k 2 1"; fi
# 2-R76: a help probe that timed out or died from a signal is a capture FAILURE, not help text.
# coreutils timeout(1) prints "timeout: the monitored command dumped core" on stderr when the
# child dies from a core-dumping signal (rc 128+N: 132 SIGILL, 134 SIGABRT, 139 SIGSEGV, 153
# SIGXFSZ); the shell leaves "Segmentation fault" / "Aborted" / "Killed".  The organiser keeps
# .err next to .out, so the card builder read that message as the program's synopsis/description/
# usage (4,381 cards in both stores, 2-R75 §6 finding 1).  Such a capture is recorded as
# failed/empty (<i>.out and <i>.err emptied, <i>.failed marker written) and never stored as help.
# Only rc 124 (the probe's own timeout) and the failure TEXT are used as criteria: a program may
# legitimately print usage to stderr and exit 255 (iproute2), so rc >= 125 is not a failure.
CAPTURE_FAILURE_RE='^(timeout: the monitored command dumped core|Segmentation fault|Aborted|Killed|Illegal instruction|Floating point exception)'
capture_failed() {
  # $1 rc, $2 out file, $3 err file
  [ "${1:-0}" -eq 124 ] && return 0
  grep -Eq "$CAPTURE_FAILURE_RE|dumped core" "$2" "$3" 2>/dev/null
}
help_loop() {
  while IFS="$(printf '\t')" read -r nm path; do
    case " $DENY " in *" $nm "*) continue ;; esac
    hd="$R/help/$nm"
    mkdir -p "$hd"
    i=0
    while IFS= read -r form; do
      i=$((i + 1))
      # timeout: coreutils timeout (fractional ok) / busybox timeout (integer)
      # cap each output at 256 KiB (ulimit -f is in 512-byte blocks) so a verbosity bomb cannot fill the disk
      ( ulimit -f 512; $TO "$path" "$form" </dev/null >"$hd/$i.out" 2>"$hd/$i.err" ) 2>/dev/null
      rc=$?
      echo "$rc $form" >"$hd/$i.rc"
      if capture_failed "$rc" "$hd/$i.out" "$hd/$i.err"; then
        : >"$hd/$i.out"
        : >"$hd/$i.err"
        echo "capture-failed rc=$rc (signal/timeout or failure text; 2-R76)" >"$hd/$i.failed"
      fi
    done <"$R/meta/forms.txt"
  done <"$1"
}
if [ "$HELP_PAR" -gt 1 ] 2>/dev/null; then
  echo "-- help sweep parallel: $HELP_PAR workers"
  k=0
  while [ "$k" -lt "$HELP_PAR" ]; do
    k=$((k + 1))
    awk -v k="$k" -v n="$HELP_PAR" 'NR % n == (k - 1)' "$R/names_firstpath.tsv" >"$R/.help_chunk.$k"
    help_loop "$R/.help_chunk.$k" &
  done
  wait
  rm -f "$R"/.help_chunk.*
else
  help_loop "$R/names_firstpath.tsv"
fi

date -u +%FT%TZ >"$R/meta/finished"
echo "== harvest $FAM done"
