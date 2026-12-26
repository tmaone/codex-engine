#!/bin/sh
# harvest/vm/vm_common.sh — POSIX helpers shared by the in-VM capture/provision scripts.
# Sourced, not executed.  Mirrors harvest/in_container.sh (the container census) so the VM
# snapshot is a drop-in superset of the container snapshot.

# census <out.tsv>: path <TAB> name <TAB> real <TAB> dev:ino <TAB> size <TAB> mode
vm_census() {
  _out=$1
  : >"$_out"
  _dirs="/bin /usr/bin /sbin /usr/sbin /usr/libexec /usr/lib64 /usr/lib /opt/bin /run/current-system/sw/bin"
  for _d in $_dirs; do
    [ -d "$_d" ] || continue
    for _f in "$_d"/*; do
      [ -e "$_f" ] || continue
      [ -d "$_f" ] && continue
      [ -x "$_f" ] || continue
      _name=${_f##*/}
      _real=$(readlink -f "$_f" 2>/dev/null) || _real=$_f
      _st=$(stat -c '%d:%i %s %a' "$_f" 2>/dev/null) || continue
      _ino=${_st%% *}; _rest=${_st#* }; _size=${_rest%% *}; _mode=${_rest#* }
      printf '%s\t%s\t%s\t%s\t%s\t%s\n' "$_f" "$_name" "$_real" "$_ino" "$_size" "$_mode" >>"$_out"
    done
  done
  echo "census $(wc -l <"$_out") entries -> $_out"
}

# vm_owner_of <realpath> <owner-db>: dpkg|rpm|pacman|apk|emerge|nix
vm_owner_of() {
  _p=$1; _db=${2:-none}
  case "$_db" in
    dpkg) dpkg -S "$_p" 2>/dev/null | head -1 | sed 's/:.*//' ;;
    rpm) rpm -qf --qf '%{NAME}\t%{VERSION}\t%{VENDOR}\n' "$_p" 2>/dev/null | head -1 ;;
    pacman) pacman -Qoq "$_p" 2>/dev/null | head -1 ;;
    apk) apk info --who-owns "$_p" 2>/dev/null | head -1 | awk '{print $1}' ;;
    emerge) qfile -v "$_p" 2>/dev/null | head -1 | awk '{print $1}' ;;
    *) echo "" ;;
  esac
}

# vm_docs_counts <out.tsv>: pages per /usr/share/man/man* section directory
vm_docs_counts() {
  for _s in /usr/share/man/man*; do
    [ -d "$_s" ] && printf '%s\t%s\n' "${_s##*/}" "$(ls "$_s" 2>/dev/null | wc -l)"
  done >"$1"
  find /usr/share/man -type f 2>/dev/null | wc -l
}
