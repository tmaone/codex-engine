#!/bin/bash
# licence-gated evaluation-only candidates (2-R47c steer): jina v5 nano (CC-BY-NC), jina-reranker-v3 (CC-BY-NC)
set -e
cd /Users/mds/codex-engine/data/emb/models
hf download jinaai/jina-embeddings-v5-text-nano-retrieval-GGUF v5-nano-retrieval-Q8_0.gguf --local-dir jina-v5-nano
hf download jinaai/jina-embeddings-v5-text-nano-retrieval tokenizer.json config.json tokenizer_config.json 1_Pooling/config.json onnx/model_quantized.onnx onnx/model_quantized.onnx_data --local-dir jina-v5-nano-onnx
hf download jinaai/jina-reranker-v3-GGUF jina-reranker-v3-Q4_K_M.gguf --local-dir jina-reranker-v3
echo EXTRA2_DOWNLOADS_DONE
