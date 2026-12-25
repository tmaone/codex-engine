#!/bin/bash
# slice run: gte-modernbert then pplx-embed (ONNX, 3 threads)
cd /Users/mds/codex-engine
PY=/Users/mds/.hermes/installs/70aa3e4c32fc6b33/environments/901f41c8febd4328a05a83c235e25980/venv/bin/python3
export EMB_THREADS=3
$PY probes/embed/run_bench.py --model gte-modernbert --variant C0,O2,D2,E0,K0 --tag slice --sample slice.json > data/emb/slice_gte.log 2>&1
echo GTE_SLICE_DONE
$PY probes/embed/run_bench.py --model pplx-embed --variant C0,O2,D2,E0,K0 --tag slice --sample slice.json > data/emb/slice_pplx.log 2>&1
echo PPLX_SLICE_DONE
