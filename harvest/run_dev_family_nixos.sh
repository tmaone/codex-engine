#!/bin/sh
# Development landscape (2-R48) — NixOS family driver.  Same flow as run_dev_family.sh but the
# snapshot is organized with harvest/organize-nixos.py (no /etc/os-release, no FHS, owner/version
# from the /nix/store path, family "nixos-system").
#
# usage: run_dev_family_nixos.sh nix <image> nix <snapshot-dir> [docker run opts...]
set -eu
FAM=$1; IMG=$2; OWNER=$3; SNAP=$4; shift 4
DOCKER_OPTS=${*:-}
H=$(cd "$(dirname "$0")" && pwd)
NAME=devharv-nix
LOG=$SNAP/devlog
mkdir -p "$LOG"
echo "== dev harvest $FAM ($IMG) -> $SNAP"
docker rm -f "$NAME" >/dev/null 2>&1 || true
# shellcheck disable=SC2086
docker run -d --name "$NAME" $DOCKER_OPTS "$IMG" sleep 14400 >/dev/null
docker exec "$NAME" mkdir -p /harvest /out
docker cp "$H/in_container.sh" "$NAME:/harvest/in_container.sh"
docker cp "$H/prep-dev-nixos.sh" "$NAME:/harvest/prep.sh"
echo "-- phase 1: frame + census + docs + help sweep"
docker exec -e FAM="$FAM" -e OWNER="$OWNER" -e OUT=/out "$NAME" \
  sh /harvest/in_container.sh >"$LOG/harvest.log" 2>&1 || echo "harvest rc=$? (see $LOG/harvest.log)"
rm -rf "$SNAP/raw"
docker cp "$NAME:/out/raw" "$SNAP/raw"
echo "-- organize (nixos)"
python3 "$H/organize-nixos.py" "$SNAP" --family nixos-system >"$LOG/organize.log" 2>&1 || echo "organize rc=$?"
python3 "$H/organize_dev.py" "$SNAP" --image "$IMG" >"$LOG/organize_dev.log" 2>&1 || echo "organize_dev rc=$?"

echo "-- phase 2: subcommand pass (same container)"
python3 "$H/extract_subcommands.py" "$SNAP" >"$LOG/extract.log" 2>&1 || echo "extract rc=$?"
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
