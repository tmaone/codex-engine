#!/bin/bash
# group B: heavier ONNX encoders (harrier 270m, pplx 0.6b)
cd /Users/mds/codex-engine
PY=/Users/mds/.hermes/installs/70aa3e4c32fc6b33/environments/901f41c8febd4328a05a83c235e25980/venv/bin/python3
export EMB_THREADS=3
for m in harrier-270m pplx-embed; do
  $PY probes/embed/run_bench.py --model $m --variant C0,O2,D2,E0,K0 --tag main
done
echo GROUP_B_DONE
