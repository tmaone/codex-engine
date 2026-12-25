#!/bin/bash
set -e
cd /Users/mds/codex-engine/data/emb/models
hf download tss-deposium/pplx-embed-v1-0.6b-onnx-int8-standard onnx/model_quantized.onnx tokenizer.json tokenizer_config.json config.json --local-dir pplx-embed-06b-alt
echo PPLX_ALT_DONE
