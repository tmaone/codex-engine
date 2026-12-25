#!/bin/bash
# 2-R47 part 2 — download the evaluation models (git-ignored under data/emb/models)
set -e
cd /Users/mds/codex-engine
mkdir -p data/emb/models
cd data/emb/models
hf download onnx-community/granite-embedding-97m-multilingual-r2-ONNX onnx/model_int8.onnx tokenizer.json config.json tokenizer_config.json special_tokens_map.json --local-dir granite-97m
hf download ibm-granite/granite-embedding-97m-multilingual-r2 modules.json 1_Pooling/config.json sentence_bert_config.json --local-dir granite-97m-official
hf download ggml-org/embeddinggemma-300m-qat-q8_0-GGUF embeddinggemma-300m-qat-Q8_0.gguf --local-dir gemma-300m
hf download onnx-community/harrier-oss-v1-270m-ONNX onnx/model_quantized.onnx onnx/model_quantized.onnx_data tokenizer.json config.json tokenizer_config.json --local-dir harrier-270m
hf download Qwen/Qwen3-Embedding-0.6B-GGUF Qwen3-Embedding-0.6B-Q8_0.gguf tokenizer.json tokenizer_config.json --local-dir qwen3-emb-06b
hf download ggml-org/Qwen3-Reranker-0.6B-Q8_0-GGUF qwen3-reranker-0.6b-q8_0.gguf --local-dir qwen3-rerank-06b
hf download onnx-community/bge-reranker-v2-m3-ONNX onnx/model_int8.onnx tokenizer.json config.json tokenizer_config.json special_tokens_map.json --local-dir bge-reranker
echo ALL_DOWNLOADS_DONE
