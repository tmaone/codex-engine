from huggingface_hub import HfApi
api = HfApi()
for q in ["embeddinggemma-300m GGUF", "harrier-oss-v1-270m GGUF", "Qwen3-Reranker-0.6B GGUF",
          "bge-reranker-v2-m3 GGUF", "granite-embedding-97m-multilingual-r2"]:
    print("###", q)
    for m in api.list_models(search=q, limit=12, sort="downloads"):
        print("  ", m.id, m.downloads, getattr(m, "library_name", None))
