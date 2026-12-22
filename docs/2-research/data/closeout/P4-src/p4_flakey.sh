#!/usr/bin/env bash
# P4 dm-flakey harness: inject write errors / silently dropped writes under the
# §24.5 commit sequence (temp write -> fsync(temp) -> rename -> fsync(dir)).
# Run inside the Linux guest as root:  bash p4_flakey.sh <errw|prepB|prepC>
#   errw  : device in error_writes while the commit runs; report every step's errno.
#   prepB : every write of the commit is silently dropped (drop_writes), then the
#           harness leaves the device mounted for a HARD STOP of the VM.
#   prepC : the temp file is fsynced in pass-through mode, then rename + dir fsync
#           happen while writes are dropped; leaves the device for a hard stop.
# After a hard stop, run p4_flakey_check.sh to mount the image directly and read back.
#
# Table facts (measured, kernel 7.0.0-44): dm-flakey's default feature set when
# num_features is omitted is error_reads+error_writes; down_interval=0 means the
# device is always "up" (pass-through); up_interval=0 with drop_writes means
# always "down" (writes dropped, reads return the old device content).
set -u
MODE=${1:-errw}
IMG=/var/tmp/p4img/flakey.img
DM=p4flakey
MNT=/mnt/p4-flakey
BIN=/tmp/p4/p4_commit
SIZE_MB=512
LOOP=""
KEEP=0

cleanup() {
  [ "$KEEP" = "1" ] && return
  umount -l "$MNT" 2>/dev/null
  dmsetup remove "$DM" 2>/dev/null
  [ -n "$LOOP" ] && losetup -d "$LOOP" 2>/dev/null
}
trap cleanup EXIT

mkdir -p /var/tmp/p4img "$MNT"
rm -f "$IMG"
fallocate -l ${SIZE_MB}M "$IMG" || dd if=/dev/zero of="$IMG" bs=1M count=$SIZE_MB
sync
LOOP=$(losetup --direct-io=on --find --show "$IMG")
SECS=$(blockdev --getsz "$LOOP")
echo "== device loop=$LOOP sectors=$SECS size_mb=$SIZE_MB"
mkfs.ext4 -q -F -L p4flakey "$LOOP"
echo "== loop_fstype=ext4 block_size=$(dumpe2fs -h "$LOOP" 2>/dev/null | awk -F: '/^Block size/{print $2}' | tr -d ' ')"

reload() {  # $1 = up|drop|errw
  dmsetup suspend $DM
  case "$1" in
    up)   echo "0 $SECS flakey $LOOP 0 1000000 0 0" | dmsetup reload $DM ;;
    drop) echo "0 $SECS flakey $LOOP 0 0 1000000 1 drop_writes" | dmsetup reload $DM ;;
    errw) echo "0 $SECS flakey $LOOP 0 0 1000000 1 error_writes" | dmsetup reload $DM ;;
  esac
  dmsetup resume $DM
  echo "reload_to=$1 rc=$? table=$(dmsetup table $DM | tr -s ' ')"
}

dmsetup create $DM --table "0 $SECS flakey $LOOP 0 1000000 0 0"
mount -o noatime /dev/mapper/$DM "$MNT"
echo "== mounted: $(findmnt -no FSTYPE,SOURCE,OPTIONS "$MNT")"

echo "== phase0 baseline commit in pass-through"
$BIN full "$MNT" "$MNT/target.txt" "V1"
$BIN full "$MNT" "$MNT/b.txt" "B1"
sync
$BIN read "$MNT/target.txt"
$BIN read "$MNT/b.txt"

case "$MODE" in
  errw)
    echo "== phaseA device error_writes"
    reload errw
    $BIN full "$MNT" "$MNT/target.txt" "VA"
    echo "== phaseA second commit attempt on the same fs"
    $BIN full "$MNT" "$MNT/b.txt" "BA"
    echo "== phaseA page-cache readback"
    $BIN read "$MNT/target.txt"
    echo "== phaseA dmesg tail"
    dmesg | tail -10
    ;;
  prepB)
    echo "== phaseB drop_writes for the whole commit"
    sync
    reload drop
    $BIN full "$MNT" "$MNT/target.txt" "V2"
    $BIN full "$MNT" "$MNT/b.txt" "B2"
    echo "== phaseB page-cache readback before the crash"
    $BIN read "$MNT/target.txt"
    $BIN read "$MNT/b.txt"
    sync
    KEEP=1
    echo "== READY_FOR_HARD_STOP (image=$IMG loop=$LOOP table drop_writes)"
    ;;
  prepC)
    echo "== phaseC durable temp (pass-through), then dropped rename"
    $BIN prepare "$MNT" "V3"
    sync
    $BIN read "$MNT/.p4.tmp"
    reload drop
    $BIN finish "$MNT" "$MNT/target.txt"
    sync
    echo "== phaseC page-cache readback before the crash"
    $BIN read "$MNT/target.txt"
    $BIN read "$MNT/.p4.tmp"
    KEEP=1
    echo "== READY_FOR_HARD_STOP (image=$IMG loop=$LOOP table drop_writes)"
    ;;
esac
