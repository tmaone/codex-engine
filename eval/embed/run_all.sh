#!/usr/bin/env bash
# T216 / ORD-212 — run every locally runnable embedder over the frozen set, one llama-server at
# a time (sequential, GPU shared). Writes eval/embed/results/<model>.json.
set -u
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT"
PYTHON="${PYTHON:-/opt/homebrew/bin/python3}"
OUT="$ROOT/eval/embed/results"
mkdir -p "$OUT"
INSTR='Instruct: Given a web search query, retrieve relevant passages that answer the query
Query: '

run() {  # name gguf pooling prefix
  local name="$1" gguf="$2" pooling="$3" prefix="${4:-}"
  echo "== $name pooling=$pooling prefix=$([ -n "$prefix" ] && echo yes || echo no)"
  "$PYTHON" eval/embed/measure.py --model "$name" --gguf "$gguf" --pooling "$pooling" \
    ${prefix:+--query-prefix "$prefix"} --out "$OUT/$name.json" > "/tmp/emb-$name.log" 2>&1
  echo "rc=$? $name $(tail -1 /tmp/emb-$name.log | cut -c1-200)"
}

run qwen3-emb-06b data/emb/models/qwen3-emb-06b/Qwen3-Embedding-0.6B-Q8_0.gguf last "$INSTR"
run embeddinggemma-2 /Volumes/ext/models/embedder-eval/embeddinggemma-2-Q8_0.gguf mean
run gemma-300m data/emb/models/gemma-300m/embeddinggemma-300m-qat-Q8_0.gguf mean
run jina-v5-nano data/emb/models/jina-v5-nano/v5-nano-retrieval-Q8_0.gguf last
run bge-small-incumbent /Volumes/ext/models/embedder-eval/bge-small-en-v1.5-f16.gguf cls
