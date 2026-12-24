#!/bin/bash
# 2B characterisation driver: restart llama-server per config, run char_sweep.py, log load time + RSS.
cd /Users/mds/.hermes/cache/scratch/codex-research-R1/eval150
LOG=char-loadtimes.txt; : > $LOG
run() {  # tag port ctx threads np chars npredict extra
  TAG=$1; PORT=$2; CTX=$3; T=$4; NP=$5; CH=$6; NPred=$7; EXTRA=$8
  pkill -f llama-server; sleep 2
  T0=$(date +%s.%N)
  EXTRA="$EXTRA" ./start_server.sh 2B $PORT $CTX $T $NP >/dev/null 2>&1 &
  for i in $(seq 1 60); do
    sleep 1
    if curl -s -m 1 http://127.0.0.1:$PORT/health | grep -q ok; then break; fi
  done
  T1=$(date +%s.%N)
  echo "$TAG load_s=$(echo "$T1 - $T0" | bc)" >> $LOG
  python3 char_sweep.py "$TAG" $PORT "$CH" $NPred >> $LOG 2>&1
  echo "$TAG ps_rss_kb=$(ps -A -o rss,command | grep 'llama-server' | grep -v grep | awk '{s+=$1} END {print s}')" >> $LOG
}

# A: default flags, prompt-length sweep 0.5k..12k, short generation
run main 8092 8192 4 1 500,2000,4000,8000,12000 64 ""
# B: ctx 2048 (500/2000 fit; 8000 does not)
run ctx2k 8092 2048 4 1 500,2000,8000 64 ""
# C: ctx 4096
run ctx4k 8092 4096 4 1 500,2000,4000,8000 64 ""
# D: threads 6 and 8 at 12k chars
run t6 8092 8192 6 1 12000 64 ""
run t8 8092 8192 8 1 12000 64 ""
# E: 4 slots for batching, then the concurrent probe (np=4, -c 32768 -> 8192 per slot)
run np4 8092 32768 4 4 2000 64 ""
echo "np4 batch1:" >> $LOG
python3 bench_batch.py 8092 1 200 >> $LOG 2>&1
echo "np4 batch4:" >> $LOG
python3 bench_batch.py 8092 4 200 >> $LOG 2>&1
# F: back to default for the determinism check
run det 8092 8192 4 1 2000 64 ""
python3 char_sweep.py det2 8092 2000 64 >> $LOG 2>&1
# G: cap-doubling check at 16k ctx (n_predict 7000) on two looping docs
pkill -f llama-server; sleep 2
EXTRA="" ./start_server.sh 2B 8092 16384 4 1 >/dev/null 2>&1 &
for i in $(seq 1 60); do sleep 1; curl -s -m 1 http://127.0.0.1:8092/health | grep -q ok && break; done
python3 cap_check.py 8092 >> $LOG 2>&1
echo "CHAR ALL DONE" >> $LOG
