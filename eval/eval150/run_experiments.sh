#!/bin/bash
# 2B grammar/schema experiments (2B server on 8092, P2 preamble).
cd /Users/mds/.hermes/cache/scratch/codex-research-R1/eval150
S=/Users/mds/codex-engine/docs/2-research/data/program-surface
python3 exp_a_enum.py 8092          >> run-exp.log 2>&1
python3 exp_b_twopass.py 8092       >> run-exp.log 2>&1
python3 exp_c_schema.py 8092 kind   >> run-exp.log 2>&1
python3 exp_c_schema.py 8092 tight  >> run-exp.log 2>&1
python3 exp_d_chunk.py 8092         >> run-exp.log 2>&1
python3 run150.py --model 2B --level P1 --port 8092 --grammar "$S/EVAL-schema-150-bws.gbnf" \
  --ids "$(cat trunc_ids.txt)" --out "$S/EVAL150-2B-bwsP1.jsonl" >> run-exp.log 2>&1
echo "ALL EXPERIMENTS DONE" >> run-exp.log
