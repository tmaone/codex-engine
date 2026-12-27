#!/bin/sh
# Program-surface harvest, phase 2 — subcommand help probe. Runs INSIDE a Linux container
# (POSIX sh / busybox safe).  Driver: run_subcommands.sh (host).
#
# usage (inside container): sh /harvest/probe.sh <tasks.tsv> [outroot]
#   tasks.tsv lines: name<TAB>path<TAB>sub<TAB>sub2<TAB>fid
#     sub2 = '-' for depth 1 (program -> sub), else the depth-2 sub-subcommand
#     fid  1 = [sub] [sub2] --help      2 = [sub] [sub2] -h
#          3 = depth1: help sub   depth2: sub help sub2
#          4 = [sub] [sub2] help
# Writes <outroot>/sub/<name>/<sub>/[<sub2>/]<fid>.{out,err,rc}
# Same contract as in_container.sh: 1 s timeout, stdin /dev/null, ulimit -f 512 (256 KiB cap),
# LC_ALL inherited, deny list R-PROG-10 (a denied program or subcommand is never executed),
# XARGS_PAR parallel workers.
set -u
PAR=${PAR:-6}
SELF=$0
OUT=${OUT:-/out}
# deny: destructive / state-changing programs are never invoked (R-PROG-10, same list as in_container.sh)
DENY=" rm rmdir dd mkfs mkfs.ext4 shutdown reboot halt poweroff kill killall killall5 pkill su sudo login passwd chpasswd useradd userdel groupadd groupdel vipw visudo mount umount fdisk parted swapon swapoff modprobe insmod lsmod init telinit linuxrc systemctl service crontab at batch chmod chown setfacl restorecon semanage sestatus update-alternatives dpkg-reconfigure apt-get apt dnf yum zypper pacman apk emerge portage ninja iptables nft sysctl halt.sh revdep-rebuild.sh openrc-shutdown openrc-init eselect etc-update dispatch-conf env-update emerge-webrsync nixos-rebuild nixos-install nixos-enter nixos-build-vms switch-to-configuration nix-collect-garbage nix-channel nix-store nix-daemon nix-env nix-copy-closure nix-prefetch-url nix-prefetch-git nix-hash nix-optimise"

# 2-R76: a sub-command help probe that timed out or died from a signal is a capture FAILURE,
# not help text ("timeout: the monitored command dumped core" on stderr; the shell leaves
# "Segmentation fault" / "Aborted" / "Killed").  Same guard as in_container.sh: record the
# capture as failed/empty with an <fid>.failed marker instead of storing the text.  rc 124
# (the probe's own timeout) and the failure text only — rc >= 125 (e.g. usage + exit 255) is valid.
CAPTURE_FAILURE_RE='^(timeout: the monitored command dumped core|Segmentation fault|Aborted|Killed|Illegal instruction|Floating point exception)'
capture_failed() {
  # $1 rc, $2 out file, $3 err file
  [ "${1:-0}" -eq 124 ] && return 0
  grep -Eq "$CAPTURE_FAILURE_RE|dumped core" "$2" "$3" 2>/dev/null
}

run_task() {
  name=$1; path=$2; sub=$3; sub2=$4; fid=$5
  # deny check on program and on subcommand tokens
  case " $DENY " in *" $name "*) return 0 ;; esac
  case " $DENY " in *" $sub "*) return 0 ;; esac
  case " $DENY " in *" $sub2 "*) return 0 ;; esac
  [ "$sub2" = "-" ] && sub2=""
  if [ ! -x "$path" ]; then
    # path drift between harvest and this container: resolve the program by name
    path=$(command -v "$name" 2>/dev/null) || return 0
  fi
  [ -x "$path" ] || return 0
  d="$OUT/sub/$name/$sub"
  [ -n "$sub2" ] && d="$d/$sub2"
  mkdir -p "$d" 2>/dev/null || return 0
  if [ -z "$sub2" ]; then
    case "$fid" in
      1) argv="$sub --help" ;;
      2) argv="$sub -h" ;;
      3) argv="help $sub" ;;
      4) argv="$sub help" ;;
      *) return 0 ;;
    esac
  else
    case "$fid" in
      1) argv="$sub $sub2 --help" ;;
      2) argv="$sub $sub2 -h" ;;
      3) argv="$sub help $sub2" ;;
      4) argv="$sub $sub2 help" ;;
      *) return 0 ;;
    esac
  fi
  # 256 KiB output cap, 1 s timeout, closed stdin
  [ "${TRACE:-0}" = "1" ] && echo "$name $sub${sub2:+ $sub2} fid=$fid $(date -u +%FT%TZ)" >>"$OUT/probe_trace.log"
  ( ulimit -f 512; timeout 1 "$path" $argv </dev/null >"$d/$fid.out" 2>"$d/$fid.err" ) 2>/dev/null
  rc=$?
  echo "$rc $argv" >"$d/$fid.rc"
  if capture_failed "$rc" "$d/$fid.out" "$d/$fid.err"; then
    : >"$d/$fid.out"
    : >"$d/$fid.err"
    echo "capture-failed rc=$rc (signal/timeout or failure text; 2-R76)" >"$d/$fid.failed"
  fi
}

if [ "${1:-}" = "--one" ]; then
  # xargs worker: one task line per invocation
  IFS="$(printf '\t')" read -r name path sub sub2 fid <<EOF
$2
EOF
  run_task "$name" "$path" "$sub" "$sub2" "$fid"
  exit 0
fi

TASKS=$1
OUT=${2:-$OUT}
export OUT
[ -f "$TASKS" ] || { echo "no tasks file: $TASKS" >&2; exit 1; }
mkdir -p "$OUT/sub"
printf '%s\n' '1 --help' '2 -h' '3 help <sub>' '4 <sub> help' >"$OUT/sub/forms.txt"
echo "tasks: $(wc -l < "$TASKS")  out: $OUT  par: $PAR  start: $(date -u +%FT%TZ)"
xargs -P "$PAR" -I{} sh "$SELF" --one {} <"$TASKS"
echo "done: $(date -u +%FT%TZ)  dirs: $(find "$OUT/sub" -type d | wc -l)  files: $(find "$OUT/sub" -type f | wc -l)"
