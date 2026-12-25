#!/bin/bash
# 2-R44 ablation driver part 2 (R arm run+score, builds already done)
set -e
cd /Users/mds/codex-engine
PY=/Users/mds/.hermes/installs/70aa3e4c32fc6b33/environments/901f41c8febd4328a05a83c235e25980/venv/bin/python3
M2=/Users/mds/codex-engine/data/models/Qwen3.5-2B-Q4_K_M.gguf
LOG=/Users/mds/.hermes/cache/scratch/ablation2.log
for c in "$@"; do
  echo "=== run+score R $c (2B) $(date +%H:%M:%S)" >> $LOG
  $PY probes/lingual/ablate.py run R $c --model $M2 >> $LOG 2>&1
  $PY probes/lingual/ablate.py score R $c >> $LOG 2>&1
done
echo "=== done $(date +%H:%M:%S)" >> $LOG
