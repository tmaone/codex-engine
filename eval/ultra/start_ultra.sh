#!/bin/bash
# 2-R42: llama-server for the ultra tier (Qwen4-35B-A3B GSQ-RCO IQ2_S + ngram Q8_0, Qwen4 recipe).
# usage: start_ultra.sh [port] [ctx] [threads] [parallel] [ncmoe]
#
# Recipe flags kept: -ngl 99 -np 1 -ctk q4_0 -ctv q4_0 --cache-ram 0 -fa on --jinja
# --reasoning-effort low --no-warmup.  The n-gram table is passed with --ple (the card's
# alternative to the 00002-of-00002 symlink); it stays mmap'd on the SSD.
# Adaptations for a 16 GB M1 without raising iogpu.wired_limit_mb (which needs sudo):
#   -c 16384 (32768 failed: Metal "Insufficient Memory" on the first compute, even at -b 512)
#   -b 512 -ub 256 (default 2048 batch failed even at -c 16384 on the default wired limit)
#   -ncmoe 8 (experts of the first 8 layers on CPU: frees ~2.2 GB of GPU memory; measured
#             14.2 gen tok/s at ctx 16384 vs 3.7 tok/s with everything on GPU and the OS
#             paging; -ncmoe 6 14.0, -ncmoe 12 11.2 tok/s)
M=/Users/mds/codex-engine/data/models/qwen4-35b
PORT="${1:-8092}"; CTX="${2:-16384}"; T="${3:-6}"; NP="${4:-1}"; NCMOE="${5:-8}"
LOG="/Users/mds/.hermes/cache/scratch/qwen4-server-${PORT}.log"
exec llama-server \
  -m "$M/Qwen4-35B-A3B-GSQ-RCO-IQ2_S-00001-of-00002.gguf" \
  --ple "$M/ngram/Qwen4-35B-A3B-ngram-Q8_0.gguf" \
  --host 127.0.0.1 --port "$PORT" \
  -ngl 99 -np "$NP" -c "$CTX" -ctk q4_0 -ctv q4_0 \
  --cache-ram 0 -fa on --jinja --reasoning-effort low --no-warmup \
  -t "$T" -b 512 -ub 256 -ncmoe "$NCMOE" \
  > "$LOG" 2>&1
