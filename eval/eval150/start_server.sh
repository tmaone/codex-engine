#!/bin/bash
# usage: start_server.sh <model-tag 0.8B|2B|4B> <port> [ctx] [threads] [parallel]
M="$1"; PORT="$2"; CTX="${3:-8192}"; T="${4:-4}"; NP="${5:-1}"
MODEL="/Users/mds/.hermes/cache/scratch/codex-research-R1/models/Qwen3.5-${M}-Q4_K_M.gguf"
LOG="/Users/mds/.hermes/cache/scratch/codex-research-R1/eval150/server-${M}-${PORT}.log"
exec llama-server -m "$MODEL" --host 127.0.0.1 --port "$PORT" -c "$CTX" -ngl 99 -t "$T" -np "$NP" --no-warmup $EXTRA > "$LOG" 2>&1
