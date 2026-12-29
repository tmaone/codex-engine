#!/usr/bin/env bash
# ADAPT-E eval driver: start llama-server (base or --lora), wait for health, run one condition, stop.
# usage: ADAPT-eval.sh <tag> <set> <prompt> <lora: none|FILE> <port> [max_docs]
set -euo pipefail
HERE=/Users/mds/codex-engine/docs/2-research/data/program-surface/ADAPT-src
MODEL=/Users/mds/.hermes/cache/scratch/codex-research-R1/models/Qwen3.5-2B-Q4_K_M.gguf
LOG=/Users/mds/.hermes/cache/scratch/adapt-E/eval
mkdir -p "$LOG"
TAG=$1; SET=$2; PROMPT=$3; LORA=$4; PORT=$5; MAXDOCS=${6:-1000}
OUT="$HERE/data/run-$TAG.jsonl"
SL="$LOG/server-$TAG.log"
EXTRA=""
if [ "$LORA" != "none" ]; then EXTRA="--lora $LORA"; fi
llama-server -m "$MODEL" $EXTRA -ngl 99 -c 8192 -t 4 -np 1 --no-warmup --port "$PORT" > "$SL" 2>&1 &
SPID=$!
trap 'kill $SPID 2>/dev/null || true' EXIT
for i in $(seq 1 120); do
  if curl -s --max-time 2 "http://127.0.0.1:$PORT/health" | grep -q ok; then break; fi
  if ! kill -0 $SPID 2>/dev/null; then echo "server died"; tail -20 "$SL"; exit 1; fi
  sleep 2
done
curl -s --max-time 3 "http://127.0.0.1:$PORT/health"; echo
/Users/mds/.hermes/cache/scratch/adapt-E/.venv/bin/python "$HERE/ADAPT-run.py" --set "$SET" --prompt "$PROMPT" --tag "$TAG" --port "$PORT" --out "$OUT" --max-docs "$MAXDOCS"
kill $SPID 2>/dev/null || true
sleep 2
echo "DONE $TAG"
