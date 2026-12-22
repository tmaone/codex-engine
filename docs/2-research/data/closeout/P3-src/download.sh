set -e
curl -sSL -C - -o /Users/mds/.hermes/cache/scratch/closeout-P3/models/embed/model.onnx https://huggingface.co/Xenova/bge-small-en-v1.5/resolve/main/onnx/model.onnx
curl -sSL -C - -o /Users/mds/.hermes/cache/scratch/closeout-P3/models/embed/model_int8.onnx https://huggingface.co/Xenova/bge-small-en-v1.5/resolve/main/onnx/model_int8.onnx
curl -sSL -C - -o /Users/mds/.hermes/cache/scratch/closeout-P3/models/embed/tokenizer.json https://huggingface.co/Xenova/bge-small-en-v1.5/resolve/main/tokenizer.json
curl -sSL -C - -o /Users/mds/.hermes/cache/scratch/closeout-P3/models/embed/config.json https://huggingface.co/Xenova/bge-small-en-v1.5/resolve/main/config.json
curl -sSL -C - -o /Users/mds/.hermes/cache/scratch/closeout-P3/models/embed/tokenizer_config.json https://huggingface.co/Xenova/bge-small-en-v1.5/resolve/main/tokenizer_config.json
curl -sSL -C - -o /Users/mds/.hermes/cache/scratch/closeout-P3/models/rerank/model_int8.onnx https://huggingface.co/onnx-community/bge-reranker-v2-m3-ONNX/resolve/main/onnx/model_int8.onnx
curl -sSL -C - -o /Users/mds/.hermes/cache/scratch/closeout-P3/models/rerank/tokenizer.json https://huggingface.co/onnx-community/bge-reranker-v2-m3-ONNX/resolve/main/tokenizer.json
curl -sSL -C - -o /Users/mds/.hermes/cache/scratch/closeout-P3/models/rerank/config.json https://huggingface.co/onnx-community/bge-reranker-v2-m3-ONNX/resolve/main/config.json
curl -sSL -C - -o /Users/mds/.hermes/cache/scratch/closeout-P3/models/rerank/tokenizer_config.json https://huggingface.co/onnx-community/bge-reranker-v2-m3-ONNX/resolve/main/tokenizer_config.json
ls -la /Users/mds/.hermes/cache/scratch/closeout-P3/models/embed /Users/mds/.hermes/cache/scratch/closeout-P3/models/rerank