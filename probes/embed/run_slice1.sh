#!/bin/bash
# slice runs (16.3k units, same slice.json) for the remaining shortlist + licence-gated candidates
cd /Users/mds/codex-engine
PY=/Users/mds/.hermes/installs/70aa3e4c32fc6b33/environments/901f41c8febd4328a05a83c235e25980/venv/bin/python3
export EMB_THREADS=4
$PY probes/embed/run_bench.py --model harrier-270m --variant C0,O2,D2,E0,K0 --tag slice --sample slice.json > data/emb/slice_harrier.log 2>&1
echo HARRIER_SLICE_DONE
