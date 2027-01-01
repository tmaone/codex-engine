#!/usr/bin/env bash
# T216 / ORD-212 — rerun of the models that hit the physical-batch 512 limit (fixed: -ub 2048),
# plus the qwen3 rerun that writes the vectors sidecar + MRL levers. Sequential, one server.
set -u
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT"
PYTHON="${PYTHON:-/opt/homebrew/bin/python3}"
OUT="$ROOT/eval/embed/results"
INSTR='Instruct: Given a web search query, retrieve relevant passages that answer the query
Query: '

run() {
  local name="$1" gguf="$2" pooling="$3" prefix="${4:-}"
  echo "== $name pooling=$pooling"
  "$PYTHON" eval/embed/measure.py --model "$name" --gguf "$gguf" --pooling "$pooling" \
    ${prefix:+--query-prefix "$prefix"} --out "$OUT/$name.json" > "/tmp/emb2-$name.log" 2>&1
  echo "rc=$? $name $(tail -c 200 /tmp/emb2-$name.log | tr '\n' ' ')"
}

run qwen3-emb-06b data/emb/models/qwen3-emb-06b/Qwen3-Embedding-0.6B-Q8_0.gguf last "$INSTR"
run embeddinggemma-2 /Volumes/ext/models/embedder-eval/embeddinggemma-2-Q8_0.gguf mean
run gemma-300m data/emb/models/gemma-300m/embeddinggemma-300m-qat-Q8_0.gguf mean
run bge-small-incumbent /Volumes/ext/models/embedder-eval/bge-small-en-v1.5-f16.gguf cls
