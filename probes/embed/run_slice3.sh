#!/bin/bash
# slice run: jina-v5-nano (CC-BY-NC, evaluation only) then qwen3-emb slice if needed
cd /Users/mds/codex-engine
PY=/Users/mds/.hermes/installs/70aa3e4c32fc6b33/environments/901f41c8febd4328a05a83c235e25980/venv/bin/python3
export EMB_THREADS=3
$PY probes/embed/run_bench.py --model jina-v5-nano --variant C0,O2,D2,E0,K0 --tag slice --sample slice.json > data/emb/slice_jina.log 2>&1
echo JINA_SLICE_DONE
