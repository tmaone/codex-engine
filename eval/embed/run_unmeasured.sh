#!/usr/bin/env bash
# ORD-216 continuation A (T220 part A) — the 8 unmeasured embedders, frozen 531-doc / 212-query
# set, same harness as wave-2 (eval/embed/measure.py). Sequential; downloads with HF_TOKEN.
# Protocol D0366: a load error is a troubleshooting problem — record the fallback tried.
set -u
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT"
PYTHON="${PYTHON:-/opt/homebrew/bin/python3}"
OUT="$ROOT/eval/embed/results"
D="/Volumes/ext/models/embedder-eval"
INSTR='Instruct: Given a web search query, retrieve relevant passages that answer the query
Query: '
HF_TOKEN="$(sed -n 's/^HF_TOKEN=//p' /Users/mds/.hermes/.env)"

fetch() {  # dest repo file
  local dest="$1" repo="$2" file="$3"
  if [ -s "$D/$dest" ]; then echo "have $dest"; return 0; fi
  echo "fetch $dest <- $repo/$file"
  curl -fsSL --retry 3 --retry-delay 3 -H "Authorization: Bearer $HF_TOKEN" \
    "https://huggingface.co/$repo/resolve/main/$file" -o "$D/$dest"
  local rc=$?; echo "fetch rc=$rc $(stat -f%z "$D/$dest" 2>/dev/null || echo 0) $dest"
  return $rc
}

run() {  # name pooling file [extra args...]
  local name="$1" pooling="$2" file="$3"; shift 3
  if [ -f "$OUT/$name.json" ]; then echo "skip $name (exists)"; return; fi
  if [ ! -s "$D/$file" ]; then echo "MISSING $D/$file"; return; fi
  echo "== $name ($file, pooling=$pooling)"
  "$PYTHON" eval/embed/measure.py --model "$name" --gguf "$D/$file" --pooling "$pooling" \
    "$@" --out "$OUT/$name.json" > "/tmp/emb4-$name.log" 2>&1
  echo "rc=$? $name $(tail -c 200 /tmp/emb4-$name.log | tr '\n' ' ')"
}

echo "start $(date +%H:%M:%S)"

fetch granite-small-r2-q8_0.gguf generalinference/granite-embedding-small-english-r2-GGUF granite-embedding-small-english-r2.Q8_0.gguf
run granite-small-r2 model granite-small-r2-q8_0.gguf

fetch embeddinggemma-biomed-q8_0.gguf ggml-org/embeddinggemma-biomed-GGUF embeddinggemma-biomed-Q8_0.gguf
run embeddinggemma-biomed mean embeddinggemma-biomed-q8_0.gguf

fetch bilge-1b-q8_0.gguf risorc/risorc-Bilge-embedding-1B-GGUF risorc-Bilge-embedding-1B-Q8_0.gguf
run bilge-1b model bilge-1b-q8_0.gguf --chunk-chars 384 --ctx 512

fetch wemm-omni-0.9b-language-q4_k_m.gguf tencent/WeMM-Embedding-Omni-0.9B-GGUF language-Q4_K_M.gguf
run wemm-omni-0.9b model wemm-omni-0.9b-language-q4_k_m.gguf

fetch qwen3-emb-8b-q4_k_m.gguf Qwen/Qwen3-Embedding-8B-GGUF Qwen3-Embedding-8B-Q4_K_M.gguf
run qwen3-emb-8b last qwen3-emb-8b-q4_k_m.gguf --query-prefix "$INSTR"

fetch qwen3-vl-emb-8b-q4_k_m.gguf mradermacher/Qwen3-VL-Embedding-8B-GGUF Qwen3-VL-Embedding-8B.Q4_K_M.gguf
run qwen3-vl-emb-8b last qwen3-vl-emb-8b-q4_k_m.gguf --query-prefix "$INSTR"

echo "done $(date +%H:%M:%S)"
