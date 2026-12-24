#!/usr/bin/env bash
# Step K (2-R37): phase 2 — prefix-reuse modes (re-run: the phase-1 driver forced cold mode),
# a second baseline for noise, and the 20-doc quality slice for the quality-affecting knobs.
set -uo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
R="$ROOT/eval/engine/knobs_run.sh"
cd "$ROOT" || exit 1
export EM_BIN="$ROOT/probes/engine-matrix/target/release/engine-matrix"

bash "$R" turn tb-seqrm EM_TB_MODE=seqrm
bash "$R" turn tb-seqrm-rs4 EM_TB_MODE=seqrm EM_RS=4
bash "$R" turn tb-state EM_TB_MODE=state
bash "$R" turn tb-statefile EM_TB_MODE=statefile
bash "$R" turn tb-state1 EM_TB_MODE=state1
bash "$R" turn tb-base2
bash "$R" quality q-base
bash "$R" quality q-flash-off EM_FLASH=off
bash "$R" quality q-kv-q8 EM_TK=q8_0 EM_TV=q8_0
bash "$R" quality q-kv-q4 EM_TK=q4_0 EM_TV=q4_0
echo "PHASE2 DONE"
