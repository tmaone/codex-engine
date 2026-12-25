#!/bin/bash
# 2-R44 ablation driver: engine runs for the two arms, one condition at a time.
set -e
cd /Users/mds/codex-engine
PY=/Users/mds/.hermes/installs/70aa3e4c32fc6b33/environments/901f41c8febd4328a05a83c235e25980/venv/bin/python3
M2=/Users/mds/codex-engine/data/models/Qwen3.5-2B-Q4_K_M.gguf
M4=/Users/mds/codex-engine/data/models/Qwen3.5-4B-Q4_K_M.gguf
LOG=/Users/mds/.hermes/cache/scratch/ablation.log
for cond in "$@"; do
  arm="${cond%%:*}"; c="${cond##*:}"
  echo "=== build $arm $c $(date +%H:%M:%S)" >> $LOG
  $PY probes/lingual/ablate.py build $arm $c >> $LOG 2>&1
done
for cond in "$@"; do
  arm="${cond%%:*}"; c="${cond##*:}"
  echo "=== run+score $arm $c (2B) $(date +%H:%M:%S)" >> $LOG
  $PY probes/lingual/ablate.py run $arm $c --model $M2 >> $LOG 2>&1
  $PY probes/lingual/ablate.py score $arm $c >> $LOG 2>&1
done
