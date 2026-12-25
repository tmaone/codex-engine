#!/bin/bash
# 2-R44: llama-server for the ultra tier with the 2-R42 §4.4 recipe AS WRITTEN.
# Requires `sudo sysctl -w iogpu.wired_limit_mb=13824` on a 16 GB host (set at the time of writing).
# usage: start_ultra_recipe.sh [port] [ctx] [threads] [parallel]
M=/Users/mds/codex-engine/data/models/qwen4-35b
PORT="${1:-8092}"; CTX="${2:-32768}"; T="${3:-6}"; NP="${4:-1}"
LOG="/Users/mds/.hermes/cache/scratch/qwen4-server-${PORT}.log"
exec llama-server \
  -m "$M/Qwen4-35B-A3B-GSQ-RCO-IQ2_S-00001-of-00002.gguf" \
  --ple "$M/ngram/Qwen4-35B-A3B-ngram-Q8_0.gguf" \
  --host 127.0.0.1 --port "$PORT" \
  -ngl 99 -np "$NP" -c "$CTX" -ctk q4_0 -ctv q4_0 \
  --cache-ram 0 -fa on --jinja --reasoning-effort low --no-warmup \
  -t "$T" \
  > "$LOG" 2>&1
