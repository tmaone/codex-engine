from huggingface_hub import HfApi
api = HfApi()
for r in ["jinaai/jina-embeddings-v5-text-nano-retrieval-GGUF", "jinaai/jina-embeddings-v5-text-nano-retrieval",
          "mixedbread-ai/mxbai-embed-2d-large-v1", "jinaai/jina-reranker-v3-GGUF"]:
    try:
        info = api.model_info(r, files_metadata=True)
    except Exception as e:
        print("##", r, "ERR", str(e)[:100]); continue
    print("##", r, "license", getattr(info.card_data, "license", None) if info.card_data else None)
    for s in info.siblings:
        sz = (s.size or 0) / 1e6
        if sz > 5 or s.rfilename.endswith(".json"):
            print(f"   {s.rfilename}  {sz:.1f} MB")
