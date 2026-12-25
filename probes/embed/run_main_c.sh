#!/bin/bash
# group C: llama.cpp (Metal) models — embeddinggemma-300m full sample, Qwen3-Embedding-0.6B on the 16k slice
cd /Users/mds/codex-engine
PY=/Users/mds/.hermes/installs/70aa3e4c32fc6b33/environments/901f41c8febd4328a05a83c235e25980/venv/bin/python3
export EMB_THREADS=3
$PY probes/embed/run_bench.py --model embeddinggemma --variant C0,O2,D2,E0,K0 --tag main
$PY probes/embed/run_bench.py --model qwen3-emb --variant C0,O2,D2,E0,K0 --tag slice --sample slice.json
echo GROUP_C_DONE
