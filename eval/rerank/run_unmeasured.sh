#!/usr/bin/env bash
# ORD-216 continuation A — the unmeasured rerankers. Waits for the embedder driver to free the
# GPU, then reranks the top-50 of the qwen3 and bge stage-1 lists (default --sources qwen3,bge)
# with llama.cpp v1.3.0 full build --reranking. Sequential; downloads with HF_TOKEN.
# hs-rerank-1 (ONNX int8, no GGUF) is handled separately (ONNX path) and is not in this queue.
set -u
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT"
PYTHON="${PYTHON:-/opt/homebrew/bin/python3}"
OUT="$ROOT/eval/rerank/results"
D="/Volumes/ext/models/reranker-eval"
LLAMA_SERVER="${LLAMA_SERVER:-/Users/mds/.hermes/tools/llama.cpp-v1.3.0/build-full/bin/llama-server}"
HF_TOKEN="$(sed -n 's/^HF_TOKEN=//p' /Users/mds/.hermes/.env)"
mkdir -p "$D"

fetch() {  # dest repo file
  local dest="$1" repo="$2" file="$3"
  if [ -s "$D/$dest" ]; then echo "have $dest"; return 0; fi
  echo "fetch $dest <- $repo/$file"
  curl -fsSL --retry 3 --retry-delay 3 -H "Authorization: Bearer $HF_TOKEN" \
    "https://huggingface.co/$repo/resolve/main/$file" -o "$D/$dest"
  echo "fetch rc=$? $(stat -f%z "$D/$dest" 2>/dev/null || echo 0) $dest"
}

run() {  # name file ctx [extra args...]
  local name="$1" file="$2" ctx="$3"; shift 3
  if [ -f "$OUT/$name.json" ]; then echo "skip $name (exists)"; return; fi
  if [ ! -s "$D/$file" ]; then echo "MISSING $D/$file"; return; fi
  echo "== $name ($file, ctx=$ctx)"
  LLAMA_SERVER="$LLAMA_SERVER" "$PYTHON" eval/rerank/rerank_eval.py --name "$name" \
    --gguf "$D/$file" --ctx "$ctx" "$@" --out "$OUT/$name.json" > "/tmp/rr2-$name.log" 2>&1
  echo "rc=$? $name $(tail -c 200 /tmp/rr2-$name.log | tr '\n' ' ')"
}

echo "waiting for embedders $(date +%H:%M:%S)"
while pgrep -f "eval/embed/run_unmeasured.sh" >/dev/null 2>&1; do sleep 30; done
echo "start $(date +%H:%M:%S)"

fetch gte-modernbert-q8_0.gguf jolleyboy/gte-reranker-modernbert-base-GGUF gte-reranker-modernbert-base-Q8_0.gguf
run gte-modernbert gte-modernbert-q8_0.gguf 8192

fetch mxbai-base-v2-q8_0.gguf DevQuasar-11/mixedbread-ai.mxbai-rerank-base-v2-GGUF mixedbread-ai.mxbai-rerank-base-v2.Q8_0.gguf
run mxbai-base-v2 mxbai-base-v2-q8_0.gguf 8192

fetch mxbai-large-v2-q8_0.gguf mradermacher/mxbai-rerank-large-v2-GGUF mxbai-rerank-large-v2.Q8_0.gguf
run mxbai-large-v2 mxbai-large-v2-q8_0.gguf 8192

fetch nemotron-rerank-1b-f16.gguf vitalyff/Nemotron-3.5-Rerank-1B-GGUF Nemotron-3.5-Rerank-1B-f16.gguf
run nemotron-3.5-rerank-1b nemotron-rerank-1b-f16.gguf 8192

fetch qwen3-reranker-4b-q4_k_m.gguf mradermacher/Qwen3-Reranker-4B-GGUF Qwen3-Reranker-4B.Q4_K_M.gguf
run qwen3-reranker-4b qwen3-reranker-4b-q4_k_m.gguf 32768

fetch zerank-2-q4_k_m.gguf mradermacher/zerank-2-GGUF zerank-2.Q4_K_M.gguf
run zerank-2 zerank-2-q4_k_m.gguf 32768

fetch nemotron-rerank-8b-rank-q4_k_m.gguf netprojects/Nemotron-3.5-Rerank-8B-GGUF Nemotron-3.5-Rerank-8B-rank-Q4_K_M.gguf
run nemotron-3.5-rerank-8b nemotron-rerank-8b-rank-q4_k_m.gguf 32768

fetch qwen3-reranker-8b-q4_k_m.gguf mradermacher/Qwen3-Reranker-8B-GGUF Qwen3-Reranker-8B.Q4_K_M.gguf
run qwen3-reranker-8b qwen3-reranker-8b-q4_k_m.gguf 32768

echo "done $(date +%H:%M:%S)"
