#!/usr/bin/env bash
# Step K (2-R37): phase 1 sweep — turnbench (Metal) knob runs, reuse modes, CPU thread runs.
set -uo pipefail
R="$(cd "$(dirname "$0")/../.." && pwd)/eval/engine/knobs_run.sh"
cd "$(cd "$(dirname "$0")/../.." && pwd)" || exit 1
export EM_BIN="$PWD/probes/engine-matrix/target/release/engine-matrix"

bash "$R" turn tb-base
bash "$R" turn tb-flash-on EM_FLASH=on
bash "$R" turn tb-flash-off EM_FLASH=off
bash "$R" turn tb-kv-q8 EM_TK=q8_0 EM_TV=q8_0
bash "$R" turn tb-kv-q4 EM_TK=q4_0 EM_TV=q4_0
bash "$R" turn tb-batch128 EM_BATCH=128 EM_UBATCH=128
bash "$R" turn tb-batch256 EM_BATCH=256 EM_UBATCH=256
bash "$R" turn tb-batch512 EM_BATCH=512 EM_UBATCH=512
bash "$R" turn tb-batch1024 EM_BATCH=1024 EM_UBATCH=1024
bash "$R" turn tb-batch1024u512 EM_BATCH=1024 EM_UBATCH=512
bash "$R" turn tb-batch4096u4096 EM_BATCH=4096 EM_UBATCH=4096
bash "$R" turn tb-threads2 EM_THREADS=2
bash "$R" turn tb-threads6 EM_THREADS=6
bash "$R" turn tb-threads8 EM_THREADS=8
bash "$R" turn tb-ctx4096 EM_CTX=4096
bash "$R" turn tb-nommap EM_MMAP=0
bash "$R" turn tb-mlock EM_MLOCK=1
bash "$R" turn tb-seqrm EM_TB_MODE=seqrm
bash "$R" turn tb-seqrm-rs4 EM_TB_MODE=seqrm EM_RS=4
bash "$R" turn tb-state EM_TB_MODE=state
bash "$R" turn tb-statefile EM_TB_MODE=statefile
bash "$R" turn tb-state1 EM_TB_MODE=state1
bash "$R" turn1 cpu-t2 EM_NGL=0 EM_THREADS=2
bash "$R" turn1 cpu-t4 EM_NGL=0 EM_THREADS=4
bash "$R" turn1 cpu-t6 EM_NGL=0 EM_THREADS=6
bash "$R" turn1 cpu-t8 EM_NGL=0 EM_THREADS=8
echo "PHASE1 DONE"
