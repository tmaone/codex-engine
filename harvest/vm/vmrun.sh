#!/bin/sh
# harvest/vm/vmrun.sh <family> <stage> [...] — the VM snapshot pipeline driver (protocol 32 §4).
#   stages: pin | update-pin | create | provision | capture | organize | verify | trim | retire | all
#   all = pin -> create -> provision -> capture -> organize -> verify -> trim   (VM left stopped)
set -eu
FAM=${1:?usage: vmrun.sh <family> <stage>}
STAGE=${2:?usage: vmrun.sh <family> <stage>}
V=$(cd "$(dirname "$0")" && pwd)
case "$STAGE" in
  pin)        sh "$V/pin.sh" "$FAM" ;;
  update-pin) sh "$V/update_pin.sh" "$FAM" ;;
  create)     sh "$V/create.sh" "$FAM" ;;
  provision)  sh "$V/provision.sh" "$FAM" ;;
  capture)    sh "$V/capture.sh" "$FAM" ;;
  organize)   sh "$V/organize.sh" "$FAM" ;;
  verify)     sh "$V/verify.sh" "$FAM" ;;
  trim)       sh "$V/trim.sh" "$FAM" ;;
  retire)     shift 2; sh "$V/retire.sh" "$FAM" "$@" ;;
  all)
    sh "$V/pin.sh" "$FAM"
    sh "$V/create.sh" "$FAM"
    sh "$V/provision.sh" "$FAM"
    sh "$V/capture.sh" "$FAM"
    sh "$V/organize.sh" "$FAM"
    sh "$V/verify.sh" "$FAM"
    sh "$V/trim.sh" "$FAM"
    ;;
  *) echo "unknown stage: $STAGE" >&2; exit 2 ;;
esac
