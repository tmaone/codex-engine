#!/bin/sh
# Host driver for a DEVELOPMENT-landscape snapshot (2-R48): phase 1 harvest + phase 2 subcommand
# pass run in ONE container (the dev frame is installed once), then the host organizes.
#
# usage: run_dev_family.sh <family> <image> <owner> <snapshot-dir> [docker run opts...]
#   e.g. run_dev_family.sh ubuntu ubuntu:26.04 dpkg data/development/ubuntu-26.04-arm64-2026-12-25
#        run_dev_family.sh nixos  nixos/nix     nix  data/development/nixos-system-26.11-arm64-2026-12-25 --memory 8g
# Uses harvest/in_container.sh + harvest/prep-dev-<family>.sh (sourced as prep.sh),
# harvest/extract_subcommands.py, harvest/organize_subcommands.py, harvest/probe_subcommands.sh.
set -eu
FAM=$1; IMG=$2; OWNER=$3; SNAP=$4; shift 4
DOCKER_OPTS=${*:-}
H=$(cd "$(dirname "$0")" && pwd)
REPO=$(cd "$H/.." && pwd)
NAME=devharv-$FAM
LOG=$SNAP/devlog
mkdir -p "$LOG"

echo "== dev harvest $FAM ($IMG) -> $SNAP"
docker rm -f "$NAME" >/dev/null 2>&1 || true
# shellcheck disable=SC2086
docker run -d --name "$NAME" $DOCKER_OPTS "$IMG" sleep 14400 >/dev/null
docker exec "$NAME" mkdir -p /harvest /out
docker cp "$H/in_container.sh" "$NAME:/harvest/in_container.sh"
docker cp "$H/prep-dev-$FAM.sh" "$NAME:/harvest/prep.sh"

echo "-- phase 1: frame + census + docs + help sweep"
docker exec -e FAM="$FAM" -e OWNER="$OWNER" -e OUT=/out "$NAME" \
  sh /harvest/in_container.sh >"$LOG/harvest.log" 2>&1 || echo "harvest rc=$? (see $LOG/harvest.log)"
[ -f "$SNAP/raw/harvest.log" ] && docker cp "$NAME:/out/raw/harvest.log" "$LOG/container-harvest.log" 2>/dev/null || true
rm -rf "$SNAP/raw"
docker cp "$NAME:/out/raw" "$SNAP/raw"
echo "-- organize (phase 1)"
python3 "$H/organize.py" "$SNAP" >"$LOG/organize.log" 2>&1 || echo "organize rc=$?"
python3 "$H/organize_dev.py" "$SNAP" >"$LOG/organize_dev.log" 2>&1 || echo "organize_dev rc=$?"

echo "-- phase 2: subcommand pass (same container)"
python3 "$H/extract_subcommands.py" "$SNAP" >"$LOG/extract.log" 2>&1 || echo "extract rc=$?"
# git: the full builtin/standalone list is not printed by `git --help`; enumerate it with git itself
# (2-R48: the stress case) and append the candidates.  General form: <owner command> <list argv>.
if docker exec "$NAME" sh -c 'command -v git >/dev/null 2>&1' 2>/dev/null; then
  docker exec "$NAME" git --list-cmds=builtins,main,others 2>/dev/null | tr -d '\r' | sort -u >"$LOG/git_list_cmds.txt" || true
  awk -F'\t' 'NF>=1 && $1!="" {print "git\t" $1 "\tdev-seed"}' "$LOG/git_list_cmds.txt" >>"$SNAP/subcommands/candidates.tsv"
  echo "git --list-cmds: $(wc -l <"$LOG/git_list_cmds.txt") candidates"
fi
python3 "$H/organize_subcommands.py" --tasks "$SNAP" --depth 1 >"$LOG/tasks1.log" 2>&1 || echo "tasks1 rc=$?"
N1=$(wc -l <"$SNAP/subcommands/tasks_depth1.tsv")
echo "depth-1 tasks: $N1"
docker cp "$H/probe_subcommands.sh" "$NAME:/harvest/probe.sh"
docker cp "$SNAP/subcommands/tasks_depth1.tsv" "$NAME:/harvest/tasks_depth1.tsv"
docker exec "$NAME" sh /harvest/probe.sh /harvest/tasks_depth1.tsv /out >"$LOG/probe_depth1.log" 2>&1 || true
tail -1 "$LOG/probe_depth1.log" || true
rm -rf "$SNAP/raw/sub"
docker cp "$NAME:/out/sub" "$SNAP/raw/sub"
python3 "$H/organize_subcommands.py" "$SNAP" >"$LOG/organize1.log" 2>&1 || echo "org1 rc=$?"
N2=$(wc -l <"$SNAP/subcommands/tasks_depth2.tsv" 2>/dev/null || echo 0)
echo "depth-2 tasks: $N2"
if [ "${N2:-0}" -gt 0 ]; then
  docker cp "$SNAP/subcommands/tasks_depth2.tsv" "$NAME:/harvest/tasks_depth2.tsv"
  docker exec "$NAME" sh /harvest/probe.sh /harvest/tasks_depth2.tsv /out >"$LOG/probe_depth2.log" 2>&1 || true
  rm -rf "$SNAP/raw/sub2"
  docker cp "$NAME:/out/sub" "$SNAP/raw/sub2"
  cp -R "$SNAP/raw/sub2/." "$SNAP/raw/sub/"
  rm -rf "$SNAP/raw/sub2"
  python3 "$H/organize_subcommands.py" "$SNAP" >"$LOG/organize2.log" 2>&1 || echo "org2 rc=$?"
fi
docker rm -f "$NAME" >/dev/null
IMAGE="$IMG" python3 "$H/subcommands_report.py" "$SNAP" --no-doc >"$LOG/report.log" 2>&1 || echo "report rc=$?"
echo "== dev harvest $FAM done"
