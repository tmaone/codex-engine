#!/usr/bin/env bash
# Step M (2-R36) model screen: one model x the 150-doc extraction harness (llguidance, P2, greedy).
#
# usage: screen_run.sh <tag> <model.gguf> <tmpl: qwen|auto> <ids-csv|""> <out.jsonl>
#   - runs probes/engine-matrix eval (llama-cpp-2 0.1.161 + llguidance 1.11.0) under /usr/bin/time -l
#     so peak RSS is recorded next to the raw records (scratch/stepM/runlog/<tag>.*.time).
#   - resumable: appends to <out.jsonl>; ids already present are re-run only if you delete them,
#     so pass an explicit ids list per slice.
#   - one heavy job at a time (NFR81): do not call this in parallel.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
S="$ROOT/docs/2-research/data/program-surface"
BIN="$ROOT/probes/engine-matrix/target/release/engine-matrix"
LOGDIR="${SCREEN_LOGDIR:-$HOME/.hermes/cache/scratch/stepM/runlog}"
TAG="$1"; MODEL="$2"; TMPL="$3"; IDS="$4"; OUT="$5"; MODE="${6:-new}"
# Thinking-by-default reasoning models (granite-4.2, nemotron-3-nano): prompt with their own
# template and enable_thinking=false (the JSON mask from token 1 forbids a <think> block).
THINK="${SCREEN_THINK_OFF:-}"
case "$TAG" in Granite42-3B|Nemotron3Nano4B) [ -z "$THINK" ] && THINK=1;; esac
mkdir -p "$LOGDIR"
STAMP="$(date +%H%M%S)"
[ "$MODE" = "append" ] || : > "$OUT"
SCREEN_TAG="$TAG" SCREEN_TMPL="$TMPL" SCREEN_THINK_OFF="$THINK" /usr/bin/time -l "$BIN" eval "$MODEL" llg \
  "$S/EVAL150-texts-snapshot.jsonl" "$S/EVAL-set-150.jsonl" "$S/ENGINE-preamble-P2.txt" \
  "$S/EVAL-schema-150.json" - "$OUT" 200 "$IDS" \
  > "$LOGDIR/$TAG.$STAMP.stdout" 2> "$LOGDIR/$TAG.$STAMP.stderr"
# /usr/bin/time -l writes the resource summary to the same stderr as the probe log; extract it
python3 - "$LOGDIR/$TAG.$STAMP.stderr" "$LOGDIR/$TAG.meta.json" "$TAG" "$THINK" <<'PY'
import json, re, sys
err, meta, tag, think = sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4]
txt = open(err, errors="replace").read()
m = re.search(r"(\d+)\s+maximum resident set size", txt)
rss_mb = round(int(m.group(1)) / 1048576, 1) if m else None
t = re.search(r"([\d.]+)\s+real", txt)
wall = float(t.group(1)) if t else None
rec = {"tag": tag, "peak_rss_mb": rss_mb, "wall_s": wall, "think_off": think == "1"}
json.dump(rec, open(meta, "w"))
print(json.dumps(rec))
PY
