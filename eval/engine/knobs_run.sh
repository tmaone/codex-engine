#!/usr/bin/env bash
# Step K (2-R37): runtime-knob sweep on the 2B. Each run appends one JSON record to
# data/knobs/raw/<run>.jsonl. Run from the repo root, one run at a time (NFR81).
#   eval/engine/knobs_run.sh turn <run-name> [ENV=VAL ...]     turnbench cold, 6 real turn cases
#   eval/engine/knobs_run.sh quality <run-name> [ENV=VAL ...]  20-doc EVAL-set-150 quality slice
#   eval/engine/knobs_run.sh turn1 <run-name> [ENV=VAL ...]    turnbench cold, 1 case, 8 tokens (CPU)
set -uo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
SURF="$ROOT/docs/2-research/data/program-surface"
RAW="$ROOT/data/knobs/raw"
BIN="${EM_BIN:-$ROOT/probes/engine-matrix/target/release/engine-matrix}"
CASES="$ROOT/data/knobs/turn-cases.jsonl"
mkdir -p "$RAW"
mode="$1"; name="$2"; shift 2
envs=("$@")

# 20-doc quality slice of the pinned 40-doc parity subset (2-R33): man-00..09, help-00..05, sub-00..03
QIDS="man-00,man-01,man-02,man-03,man-04,man-05,man-06,man-07,man-08,man-09,help-00,help-01,help-02,help-03,help-04,help-05,sub-00,sub-01,sub-02,sub-03"

case "$mode" in
  turn)
    rm -f "$RAW/$name.jsonl"
    env ${envs[@]+"${envs[@]}"} "$BIN" turnbench - "$CASES" "$RAW/$name.jsonl" >/dev/null 2>"$RAW/$name.err"
    ;;
  turn1)
    one="$ROOT/data/knobs/turn-case1.jsonl"
    rm -f "$RAW/$name.jsonl"
    env "${envs[@]}" EM_TB_MODE=cold "$BIN" turnbench - "$one" "$RAW/$name.jsonl" >/dev/null 2>"$RAW/$name.err"
    ;;
  quality)
    rm -f "$RAW/$name.jsonl"
    env ${envs[@]+"${envs[@]}"} "$BIN" eval - llg "$SURF/EVAL150-texts-snapshot.jsonl" "$SURF/EVAL-set-150.jsonl" \
      "$SURF/ENGINE-preamble-P2.txt" "$SURF/EVAL-schema-150.json" - "$RAW/$name.jsonl" 20 "$QIDS" \
      >"$RAW/$name.meta" 2>"$RAW/$name.err"
    ;;
  *) echo "unknown mode $mode"; exit 2 ;;
esac
rc=$?
echo "$name rc=$rc $(wc -c < "$RAW/$name.jsonl" 2>/dev/null) bytes"
