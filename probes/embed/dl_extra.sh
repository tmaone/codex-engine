#!/bin/bash
# extra challengers from 2-R47c: gte-modernbert-base (LIGHT), pplx-embed-v1-0.6b (STANDARD)
set -e
cd /Users/mds/codex-engine/data/emb/models
hf download Alibaba-NLP/gte-modernbert-base onnx/model_int8.onnx tokenizer.json config.json tokenizer_config.json special_tokens_map.json 1_Pooling/config.json --local-dir gte-modernbert
hf download perplexity-ai/pplx-embed-v1-0.6b onnx/model_quantized.onnx onnx/model_quantized.onnx_data tokenizer.json config.json tokenizer_config.json 1_Pooling/config.json --local-dir pplx-embed-06b
echo EXTRA_DOWNLOADS_DONE
