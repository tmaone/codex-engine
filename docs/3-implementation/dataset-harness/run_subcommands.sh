#!/bin/sh
# Host driver: subcommand help pass for one family (protocol §4 step 4, phase 2).
# Fresh container from the same image, same prep-<family>.sh, then the subcommand probe.
#
# usage: run_subcommands.sh <family> <image> <owner> <snapshot-dir> [skip_prep]
#   step 1  fresh container, prep-<family>.sh
#   step 2  probe every depth-1 candidate (4 forms)
#   step 3  host: organize + extract depth-2 candidates -> tasks_depth2.tsv
#   step 4  probe depth 2 (if any), organize again
# The container is kept up between rounds and removed at the end.
set -eu
FAM=$1; IMG=$2; OWNER=${3:-none}; SNAP=$4; SKIP_PREP=${5:-}
H=$(cd "$(dirname "$0")" && pwd)
NAME=sub-$FAM
LOG=$SNAP/subcommands
mkdir -p "$LOG"

echo "== subcommand pass $FAM ($IMG) -> $SNAP"
python3 "$H/extract_subcommands.py" "$SNAP" >/dev/null
python3 "$H/organize_subcommands.py" --tasks "$SNAP" --depth 1
N1=$(wc -l < "$SNAP/subcommands/tasks_depth1.tsv")
echo "depth-1 tasks: $N1"

docker rm -f "$NAME" >/dev/null 2>&1 || true
docker run -d --name "$NAME" "$IMG" sleep 7200 >/dev/null
docker exec "$NAME" mkdir -p /harvest /out /out/sub

if [ "$SKIP_PREP" != "skip_prep" ]; then
  echo "-- prep-$FAM.sh"
  PREP="$H/prep-$FAM.sh"
  [ -f "$PREP" ] || PREP="$H/prep-${FAM%%-*}.sh"     # e.g. opensuse-tumbleweed -> prep-opensuse.sh
  docker cp "$PREP" "$NAME:/harvest/prep.sh"
  docker exec "$NAME" sh -c '. /harvest/prep.sh' >"$LOG/prep.log" 2>&1 || echo "PREP FAILED (see $LOG/prep.log)"
fi

docker cp "$H/probe_subcommands.sh" "$NAME:/harvest/probe.sh"
docker cp "$SNAP/subcommands/tasks_depth1.tsv" "$NAME:/harvest/tasks_depth1.tsv"
echo "-- round 1: depth-1 probes"
docker exec "$NAME" sh /harvest/probe.sh /harvest/tasks_depth1.tsv /out >"$LOG/probe_depth1.log" 2>&1 || true
tail -2 "$LOG/probe_depth1.log"

rm -rf "$SNAP/raw/sub"
docker cp "$NAME:/out/sub" "$SNAP/raw/sub"
python3 "$H/organize_subcommands.py" "$SNAP" >"$LOG/organize1.log"

N2=$(wc -l < "$SNAP/subcommands/tasks_depth2.tsv")
echo "depth-2 tasks: $N2"
if [ "$N2" -gt 0 ]; then
  docker cp "$SNAP/subcommands/tasks_depth2.tsv" "$NAME:/harvest/tasks_depth2.tsv"
  echo "-- round 2: depth-2 probes"
  docker exec "$NAME" sh /harvest/probe.sh /harvest/tasks_depth2.tsv /out >"$LOG/probe_depth2.log" 2>&1 || true
  tail -2 "$LOG/probe_depth2.log"
  rm -rf "$SNAP/raw/sub2"
  docker cp "$NAME:/out/sub" "$SNAP/raw/sub2"
  # merge: depth-1 raw stays, depth-2 raw overlays it
  cp -R "$SNAP/raw/sub2/." "$SNAP/raw/sub/"
  rm -rf "$SNAP/raw/sub2"
  python3 "$H/organize_subcommands.py" "$SNAP" >"$LOG/organize2.log"
fi

docker rm -f "$NAME" >/dev/null
IMAGE="$IMG" python3 "$H/subcommands_report.py" "$SNAP"
echo "== subcommand pass $FAM done"
