#!/usr/bin/env bash
# T218 extension — the second-wave embedders (the T216 "not on host" list), measured on the same
# frozen set. Sequential; pooling from the GGUF metadata ("model") where the build declares it.
set -u
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT"
PYTHON="${PYTHON:-/opt/homebrew/bin/python3}"
OUT="$ROOT/eval/embed/results"
D="/Volumes/ext/models/embedder-eval"
INSTR='Instruct: Given a web search query, retrieve relevant passages that answer the query
Query: '

run() {  # name file pooling [extra args...]
  local name="$1" file="$2" pooling="$3"; shift 3
  if [ -f "$OUT/$name.json" ]; then echo "skip $name (exists)"; return; fi
  if [ ! -s "$D/$file" ]; then echo "MISSING $D/$file"; return; fi
  echo "== $name ($file, pooling=$pooling)"
  "$PYTHON" eval/embed/measure.py --model "$name" --gguf "$D/$file" --pooling "$pooling" \
    "$@" --out "$OUT/$name.json" > "/tmp/emb3-$name.log" 2>&1
  echo "rc=$? $name $(tail -c 160 /tmp/emb3-$name.log | tr '\n' ' ')"
}

run granite-97m-r2 granite-r2-97m-q8_0.gguf model
run kalm-mini kalm-mini-q8_0.gguf last
run harrier-0.6b harrier-oss-v1-0.6b-q8_0.gguf model
run mxbai-large-v1 mxbai-large-v1-q8_0.gguf cls --query-prefix 'Represent this sentence for searching relevant passages: '
run nomic-v2-moe nomic-v2-moe-q8_0.gguf model
run voyage-4-nano voyage-4-nano-Q8_0.gguf model
run arctic-l-v2.0 arctic-l-v2.0-q8_0.gguf cls
run bge-m3 bge-m3-q8_0.gguf model
run e5-large e5-large-q8_0.gguf model --query-prefix 'query: ' --passage-prefix 'passage: '
run gte-Qwen2-1.5B gte-Qwen2-1.5B-q8_0.gguf last --query-prefix "$INSTR"
run qwen3-emb-4b qwen3-emb-4b-q8_0.gguf last --query-prefix "$INSTR"
