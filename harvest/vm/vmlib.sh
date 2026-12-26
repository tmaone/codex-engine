#!/bin/sh
# harvest/vm/vmlib.sh — host-side helpers shared by the VM pipeline stages (POSIX sh).
# Requires: $FAM set; uses limactl against the instance codex-<family>.

vm_init() {
  REPO=$(cd "$(dirname "$0")/../.." && pwd)
  V="$REPO/harvest/vm"
  NAME="codex-$FAM"
  LIMA_STATE="$HOME/.lima/$NAME"
  VM_WORK=/tmp/codex-harvest        # scratch inside the guest (no host mounts; protocol 32 §3)
  VM_OUT=/var/tmp/codex-out         # capture output inside the guest
}

vm_status() { limactl list --json 2>/dev/null | python3 -c 'import sys,json;[print(x.get("status","")) for x in map(json.loads,sys.stdin) if x.get("name")=="'"$NAME"'"]' | head -1; }

vm_ensure() {
  [ -d "$LIMA_STATE" ] || { echo "no instance $NAME — run harvest/vm/create.sh $FAM first" >&2; exit 2; }
  st=$(vm_status)
  case "$st" in
    Running) : ;;
    *) echo "-- starting $NAME (was: ${st:-unknown})"; limactl start --tty=false "$NAME" >/dev/null ;;
  esac
}

# vm_sh <cmd...>: run a command in the guest as the lima user
vm_sh() { limactl shell --tty=false "$NAME" "$@"; }
# vm_sudo <cmd...>: run a command in the guest as root (passwordless sudo)
vm_sudo() { limactl shell --tty=false "$NAME" sudo "$@"; }

vm_put() {   # vm_put <local-file> [remote-basename]
  _rb=${2:-$(basename "$1")}
  limactl copy --backend=scp "$1" "$NAME:$VM_WORK/$_rb" >/dev/null
}

vm_pull() {  # vm_pull <remote-path> <local-path>  (files created by root are world-readable)
  limactl copy --backend=scp "$NAME:$1" "$2" >/dev/null
}

# vm_tar_pull <remote-dir> <local-dir>: tar the guest dir as root, pull, extract on the host
vm_tar_pull() {
  _rd=$1; _ld=$2
  vm_sudo tar -C "$_rd" -czf /tmp/codex-pull.tgz .
  mkdir -p "$_ld"
  rm -f "$_ld/.pull.tgz"
  vm_pull /tmp/codex-pull.tgz "$_ld/.pull.tgz"
  tar -C "$_ld" -xzf "$_ld/.pull.tgz"
  rm -f "$_ld/.pull.tgz"
  vm_sudo rm -f /tmp/codex-pull.tgz
}
