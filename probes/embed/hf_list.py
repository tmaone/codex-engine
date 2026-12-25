#!/usr/bin/env python3
"""List candidate HF repos' files (sizes) to pick ONNX/GGUF quantisations."""
from huggingface_hub import HfApi

api = HfApi()
REPOS = [
    "ibm-granite/granite-embedding-97m-multilingual-r2",
    "onnx-community/embeddinggemma-300m-ONNX",
    "onnx-community/harrier-oss-v1-270m-ONNX",
    "Qwen/Qwen3-Embedding-0.6B-GGUF",
    "onnx-community/bge-reranker-v2-m3-ONNX",
    "BAAI/bge-reranker-v2-m3",
    "Qwen/Qwen3-Reranker-0.6B-GGUF",
    "Qwen/Qwen3-Reranker-0.6B",
]
for r in REPOS:
    try:
        info = api.model_info(r, files_metadata=True)
    except Exception as e:
        print(f"## {r}: ERROR {type(e).__name__}: {e}")
        continue
    print(f"## {r} (license={getattr(info.card_data, 'license', None) if info.card_data else None})")
    for s in info.siblings:
        sz = s.size or 0
        if sz > 50_000_000 or s.rfilename.endswith((".json", ".txt", ".md")) and sz < 200_000:
            if s.rfilename.endswith((".json", ".txt", ".md")) and sz > 50_000_000:
                continue
            print(f"   {s.rfilename}  {sz/1e6:.1f} MB")
