set -e
mkdir -p /Users/mds/.hermes/cache/scratch/closeout-P3/models/eg2 /Users/mds/.hermes/cache/scratch/closeout-P3/models/qwen3emb
curl -sSL -C - -o /Users/mds/.hermes/cache/scratch/closeout-P3/models/rerank/model.onnx https://huggingface.co/onnx-community/bge-reranker-v2-m3-ONNX/resolve/main/onnx/model.onnx
curl -sSL -C - -o /Users/mds/.hermes/cache/scratch/closeout-P3/models/rerank/model.onnx_data https://huggingface.co/onnx-community/bge-reranker-v2-m3-ONNX/resolve/main/onnx/model.onnx_data
curl -sSL -C - -o /Users/mds/.hermes/cache/scratch/closeout-P3/models/rerank/tokenizer.json https://huggingface.co/onnx-community/bge-reranker-v2-m3-ONNX/resolve/main/tokenizer.json
curl -sSL -C - -o /Users/mds/.hermes/cache/scratch/closeout-P3/models/rerank/config.json https://huggingface.co/onnx-community/bge-reranker-v2-m3-ONNX/resolve/main/config.json
curl -sSL -C - -o /Users/mds/.hermes/cache/scratch/closeout-P3/models/rerank/tokenizer_config.json https://huggingface.co/onnx-community/bge-reranker-v2-m3-ONNX/resolve/main/tokenizer_config.json
curl -sSL -C - -o /Users/mds/.hermes/cache/scratch/closeout-P3/models/eg2/model_quantized.onnx https://huggingface.co/onnx-community/embeddinggemma-2-ONNX/resolve/main/onnx/model_quantized.onnx
curl -sSL -C - -o /Users/mds/.hermes/cache/scratch/closeout-P3/models/eg2/model_quantized.onnx_data https://huggingface.co/onnx-community/embeddinggemma-2-ONNX/resolve/main/onnx/model_quantized.onnx_data
curl -sSL -C - -o /Users/mds/.hermes/cache/scratch/closeout-P3/models/eg2/tokenizer.json https://huggingface.co/onnx-community/embeddinggemma-2-ONNX/resolve/main/tokenizer.json
curl -sSL -C - -o /Users/mds/.hermes/cache/scratch/closeout-P3/models/eg2/config.json https://huggingface.co/onnx-community/embeddinggemma-2-ONNX/resolve/main/config.json
curl -sSL -C - -o /Users/mds/.hermes/cache/scratch/closeout-P3/models/eg2/tokenizer_config.json https://huggingface.co/onnx-community/embeddinggemma-2-ONNX/resolve/main/tokenizer_config.json
curl -sSL -C - -o /Users/mds/.hermes/cache/scratch/closeout-P3/models/qwen3emb/model_int8.onnx https://huggingface.co/onnx-community/Qwen3-Embedding-0.6B-ONNX/resolve/main/onnx/model_int8.onnx
curl -sSL -C - -o /Users/mds/.hermes/cache/scratch/closeout-P3/models/qwen3emb/tokenizer.json https://huggingface.co/onnx-community/Qwen3-Embedding-0.6B-ONNX/resolve/main/tokenizer.json
curl -sSL -C - -o /Users/mds/.hermes/cache/scratch/closeout-P3/models/qwen3emb/config.json https://huggingface.co/onnx-community/Qwen3-Embedding-0.6B-ONNX/resolve/main/config.json
curl -sSL -C - -o /Users/mds/.hermes/cache/scratch/closeout-P3/models/qwen3emb/tokenizer_config.json https://huggingface.co/onnx-community/Qwen3-Embedding-0.6B-ONNX/resolve/main/tokenizer_config.json
echo DONE; ls -la /Users/mds/.hermes/cache/scratch/closeout-P3/models/rerank /Users/mds/.hermes/cache/scratch/closeout-P3/models/eg2 /Users/mds/.hermes/cache/scratch/closeout-P3/models/qwen3emb