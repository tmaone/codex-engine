#!/bin/bash
# 2B preamble ablation: P2, P3, P1, P0 over the 150-doc set, sequential, resumable.
cd /Users/mds/.hermes/cache/scratch/codex-research-R1/eval150
S=/Users/mds/codex-engine/docs/2-research/data/program-surface
for LV in P2 P3 P1 P0; do
  OUT="$S/EVAL150-2B-$LV.jsonl"
  python3 run150.py --model 2B --level "$LV" --port 8092 --out "$OUT" >> "run-2B.log" 2>&1
done
echo "ALL 2B LEVELS DONE" >> run-2B.log
