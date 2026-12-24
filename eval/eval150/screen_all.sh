#!/usr/bin/env bash
# Step M (2-R36) driver: every surviving candidate, same 50-doc subset (2-R26 matched-50), then the
# extra 50 docs for the 2B baseline and the two ultra-light (D171) candidates -> 100-doc rows.
# Sequential on purpose (NFR81). Re-run skips nothing: each slice rewrites its own file.
set -u
ROOT=/Users/mds/codex-engine
S=$ROOT/docs/2-research/data/program-surface
D=$ROOT/data/models
R1=/Users/mds/.hermes/cache/scratch/codex-research-R1/models
RUN="$ROOT/eval/eval150/screen_run.sh"

IDS50="$(for i in $(seq -w 0 16); do printf 'man-%s,' "$i"; done)$(for i in $(seq -w 0 16); do printf 'help-%s,' "$i"; done)$(for i in $(seq -w 0 15); do printf 'sub-%s,' "$i"; done)"
IDS50="${IDS50%,}"
IDS50B="$(for i in $(seq -w 17 33); do printf 'man-%s,' "$i"; done)$(for i in $(seq -w 17 32); do printf 'help-%s,' "$i"; done)$(for i in $(seq -w 16 32); do printf 'sub-%s,' "$i"; done)"
IDS50B="${IDS50B%,}"

run() { # tag model tmpl ids out [mode]
  echo "=== $(date +%H:%M:%S) $1 ${6:-new}"
  bash "$RUN" "$1" "$2" "$3" "$4" "$5" "${6:-new}" || echo "!!! FAILED $1"
  echo "    $(date +%H:%M:%S) done $1: $(wc -l < "$5") records"
}

# --- pass 1: 50 docs, all survivors + incumbents
run 2B              "$R1/Qwen3.5-2B-Q4_K_M.gguf"                       qwen "$IDS50" "$S/SCREEN-2B.jsonl"
run 4B              "$R1/Qwen3.5-4B-Q4_K_M.gguf"                       qwen "$IDS50" "$S/SCREEN-4B.jsonl"
run LFM2.5-1.2B     "$D/LFM2.5-1.2B-Instruct-Q4_K_M.gguf"              auto "$IDS50" "$S/SCREEN-LFM2.5-1.2B.jsonl"
run Qwen3-1.7B      "$D/Qwen3-1.7B-Q4_K_M.gguf"                        qwen "$IDS50" "$S/SCREEN-Qwen3-1.7B.jsonl"
run Ministral3B     "$D/Ministral-3-3B-Instruct-2512-Q4_K_M.gguf"      auto "$IDS50" "$S/SCREEN-Ministral3B.jsonl"
run Granite42-3B    "$D/granite-4.2-3b-Q4_K_M.gguf"                    auto "$IDS50" "$S/SCREEN-Granite42-3B.jsonl"
run Granite40h-micro "$D/granite-4.0-h-micro-Q4_K_M.gguf"              auto "$IDS50" "$S/SCREEN-Granite40h-micro.jsonl"
run Qwen25Coder3B   "$D/qwen2.5-coder-3b-instruct-Q4_K_M.gguf"         auto "$IDS50" "$S/SCREEN-Qwen25Coder3B.jsonl"
run SmolLM3-3B      "$D/SmolLM3-3B-Q4_K_M.gguf"                        auto "$IDS50" "$S/SCREEN-SmolLM3-3B.jsonl"
run Phi4mini        "$D/Phi-4-mini-instruct-Q4_K_M.gguf"               auto "$IDS50" "$S/SCREEN-Phi4mini.jsonl"
run Qwen3-4B-2507   "$D/Qwen3-4B-Instruct-2507-Q4_K_M.gguf"            auto "$IDS50" "$S/SCREEN-Qwen3-4B-2507.jsonl"
run Nemotron3Nano4B "$D/NVIDIA-Nemotron-3-Nano-4B-Q4_K_M.gguf"         auto "$IDS50" "$S/SCREEN-Nemotron3Nano4B.jsonl"

# --- pass 2: the other 50 docs (100-doc rows) for the baseline and the D171 candidates
run 2B              "$R1/Qwen3.5-2B-Q4_K_M.gguf"                       qwen "$IDS50B" "$S/SCREEN-2B.jsonl" append
run LFM2.5-1.2B     "$D/LFM2.5-1.2B-Instruct-Q4_K_M.gguf"              auto "$IDS50B" "$S/SCREEN-LFM2.5-1.2B.jsonl" append
run Qwen3-1.7B      "$D/Qwen3-1.7B-Q4_K_M.gguf"                        qwen "$IDS50B" "$S/SCREEN-Qwen3-1.7B.jsonl" append
echo "=== ALL DONE $(date +%H:%M:%S)"
