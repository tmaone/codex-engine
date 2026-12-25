#!/bin/bash
cd /Users/mds/codex-engine
PY=/Users/mds/.hermes/installs/70aa3e4c32fc6b33/environments/901f41c8febd4328a05a83c235e25980/venv/bin/python3
for m in bge-small granite-97m embeddinggemma; do
  $PY probes/embed/latency.py --model $m --tag main
done
for m in gte-modernbert harrier-270m jina-v5-nano qwen3-emb; do
  $PY probes/embed/latency.py --model $m --tag slice
done
echo LATENCY_DONE
