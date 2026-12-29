#!/usr/bin/env bash
# P6 — serve the base GGUF (optionally + LoRA adapter) with llama-server and score the 200
# frozen prompts with the grammar off and on.  Server is started by the caller.
#   usage: P6-gguf-eval.sh <port> <tag>
set -u
PORT=$1; TAG=$2
SRC=/Users/mds/codex-engine/docs/2-research/data/closeout/P6-src
SCR=/Users/mds/.hermes/cache/scratch/closeout-P6
PY=$SCR/gguf-venv/bin/python
cd "$SCR"
for i in $(seq 1 120); do
  curl -sf "http://127.0.0.1:$PORT/health" >/dev/null && break
  sleep 1
done
date -u +"start %T"
$PY "$SRC/P6-llama-eval.py" --port "$PORT" --dataset data/eval.json --train data/train.jsonl \
    --out "P6-gguf-$TAG-nogrammar.json" --tag "$TAG-nogrammar" --n-predict 160
$PY "$SRC/P6-llama-eval.py" --port "$PORT" --dataset data/eval.json --train data/train.jsonl \
    --grammar "$SRC/P6-flat.gbnf" --out "P6-gguf-$TAG-grammar.json" --tag "$TAG-grammar" --n-predict 128
date -u +"end %T"
