from huggingface_hub import HfApi
api = HfApi()
for r in ["KaLM-Embedding/KaLM-embedding-multilingual-mini-instruct-v2.5",
          "Alibaba-NLP/gte-modernbert-base", "perplexity-ai/pplx-embed-v1-0.6b",
          "tss-deposium/pplx-embed-v1-0.6b-onnx-int8-standard",
          "onnx-community/gte-modernbert-base-ONNX"]:
    try:
        info = api.model_info(r, files_metadata=True)
    except Exception as e:
        print("##", r, "ERR", str(e)[:120]); continue
    print("##", r, "license", getattr(info.card_data, "license", None) if info.card_data else None)
    for s in info.siblings:
        sz = (s.size or 0) / 1e6
        if sz > 20 or s.rfilename.endswith(".json"):
            print(f"   {s.rfilename}  {sz:.1f} MB")
