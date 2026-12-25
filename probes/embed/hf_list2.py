from huggingface_hub import HfApi
api = HfApi()
for r in ["ggml-org/embeddinggemma-300m-qat-q8_0-GGUF", "ggml-org/Qwen3-Reranker-0.6B-Q8_0-GGUF",
          "onnx-community/granite-embedding-97m-multilingual-r2-ONNX",
          "onnx-community/harrier-oss-v1-270m-ONNX", "onnx-community/embeddinggemma-300m-ONNX",
          "digital-creature/embeddinggemma-300m-onnx-int8"]:
    try:
        info = api.model_info(r, files_metadata=True)
    except Exception as e:
        print("##", r, "ERR", e)
        continue
    print("##", r)
    for s in info.siblings:
        print(f"   {s.rfilename}  {(s.size or 0)/1e6:.1f} MB")
