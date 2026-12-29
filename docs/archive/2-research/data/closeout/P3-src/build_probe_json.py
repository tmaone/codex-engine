
import json, glob, os, hashlib, platform, subprocess, time
B = "/Users/mds/.hermes/cache/scratch/closeout-P3"
def gb(mib): return round(mib * 1.048576 / 1000.0, 3)

runs = {}
for f in sorted(glob.glob(B + "/out/*.json")):
    name = os.path.basename(f)[:-5]
    if name.startswith("sess-"):
        continue
    runs[name] = json.load(open(f))

sess = {os.path.basename(f)[5:-5]: json.load(open(f)) for f in sorted(glob.glob(B + "/out/sess-*.json"))}

files = {}
for rel in ["embed/model.onnx","embed/model_int8.onnx","embed/tokenizer.json","rerank/model_int8.onnx","rerank/model.onnx","rerank/model.onnx_data","rerank/tokenizer.json","eg2/model_quantized.onnx","eg2/model_quantized.onnx_data","eg2/tokenizer.json","qwen3emb/model_int8.onnx","qwen3emb/tokenizer.json"]:
    p = os.path.join(B, "models", rel)
    files[rel] = {"bytes": os.path.getsize(p)}

def g(tag): return runs[tag]

# measured component peaks (MiB)
peak = {
 "emb_bge_int8_peak": g("embed-int8-cpu")["rss_peak_mib"],
 "emb_bge_int8_idle": g("embed-int8-cpu")["rss_afterload_mib"],
 "emb_bge_fp32_peak": g("embed-fp32-cpu")["rss_peak_mib"],
 "emb_bge_fp32_idle": g("embed-fp32-cpu")["rss_afterload_mib"],
 "emb_eg2_q8_peak": g("embed-q8-cpu")["rss_peak_mib"],
 "emb_eg2_q8_warmup": g("embed-q8-cpu")["rss_after_warmup_mib"],
 "emb_qwen3_int8_peak": g("embed-int8qwen-cpu")["rss_peak_mib"],
 "rerank_int8_peak": g("rerank-int8-cpu")["rss_peak_mib"],
 "rerank_int8_idle": g("rerank-int8-cpu")["rss_afterload_mib"],
 "rerank_fp32_peak": g("rerank-fp32-cpu")["rss_peak_mib"],
 "rerank_fp32_idle": g("rerank-fp32-cpu")["rss_afterload_mib"],
 "tokenizer_bge_small_inc": 17.0, "tokenizer_bge_rerank_inc": 336.0,
 "tokenizer_eg2_inc": 364.0, "tokenizer_qwen3_inc": 132.0,
}
LLM = {"0.8B@4K": 793, "0.8B@16K": 938, "2B@8K": 1551, "2B@16K": 1648, "4B@8K": 3171, "4B@16K": 3428, "4B@4K": 3000}
extras = {"index_slim": 0.10, "index_standard": 0.20, "index_max": 0.30, "daemon": 0.06, "tokenizer_r1": 0.05,
          "reranker_standard_spec": 0.11}

def total(llm, emb, rer, idx, daemon=0.06, tok=0.05):
    return round(gb(LLM[llm]) + emb + rer + idx + daemon + tok, 2)

P = {k: gb(v) for k, v in peak.items()}
tier = {
 "basis": "LLM figures from R1 (measured, llama.cpp 1.2.0); embedder/reranker from this probe (measured, ORT 1.32.0 CPU EP, peak over >=20 s of repeated inference); index/daemon/tokenizer carried over from R1 (modelled). Sums are modelled.",
 "r1_reference": {
   "standard_2B@8K": 2.27, "max_4B@8K_emb_peak": 5.10, "max_4B@8K_emb_steady": 4.53,
 },
 "rows": [],
}
def row(tier_name, config, llm, emb_key, rer_key, idx, note, r1=None):
    emb = P[emb_key] if isinstance(emb_key, str) else emb_key
    rer = P[rer_key] if isinstance(rer_key, str) else rer_key
    s = total(llm, emb, rer, idx)
    lo, hi = {"slim": (0.40, 0.70), "standard": (2.0, 2.5), "max": (4.0, 5.0)}[tier_name]
    tier["rows"].append({"tier": tier_name, "config": config, "llm_mib": LLM[llm], "llm_gb": gb(LLM[llm]),
                         "embedder_gb": emb, "reranker_gb": rer, "index_gb": idx, "daemon_gb": 0.06, "tokenizer_gb": 0.05,
                         "sum_gb": s, "target_gb": [lo, hi], "holds": lo <= s <= hi, "note": note,
                         "r1_sum_gb": r1})

row("standard", "2B@8K + bge-small-int8 (peak) + jina 80MB (spec)", "2B@8K", "emb_bge_int8_peak", extras["reranker_standard_spec"], 0.20, "P3: measured ORT embedder peak", 2.27)
row("standard", "2B@8K + bge-small-int8 (after-load) + jina 80MB (spec)", "2B@8K", "emb_bge_int8_idle", extras["reranker_standard_spec"], 0.20, "P3: measured ORT embedder after-load")
row("standard", "2B@8K + bge-small-fp32 (peak) + jina 80MB (spec)", "2B@8K", "emb_bge_fp32_peak", extras["reranker_standard_spec"], 0.20, "P3")
row("standard", "2B@8K + bge-small-fp32 (after-load) + jina 80MB (spec)", "2B@8K", "emb_bge_fp32_idle", extras["reranker_standard_spec"], 0.20, "P3")
row("standard", "2B@16K + bge-small-int8 (peak) + jina 80MB (spec)", "2B@16K", "emb_bge_int8_peak", extras["reranker_standard_spec"], 0.20, "P3")
row("standard", "2B@16K + bge-small-int8 (after-load) + jina 80MB (spec)", "2B@16K", "emb_bge_int8_idle", extras["reranker_standard_spec"], 0.20, "P3")
row("standard", "2B@8K + EmbeddingGemma-2 Q8 (peak) + jina 80MB (spec)", "2B@8K", "emb_eg2_q8_peak", extras["reranker_standard_spec"], 0.20, "P3: embeddinggemma-2 as standard embedder - fails")
row("standard", "0.8B@16K + bge-small-int8 (peak) + jina 80MB (spec)", "0.8B@16K", "emb_bge_int8_peak", extras["reranker_standard_spec"], 0.20, "P3: under target")
row("max", "4B@8K + eg2 Q8 (peak) + bge-reranker-v2-m3 int8 (peak)", "4B@8K", "emb_eg2_q8_peak", "rerank_int8_peak", 0.30, "P3: both components measured", 5.10)
row("max", "4B@8K + eg2 Q8 (after-load/warmup) + reranker int8 (peak)", "4B@8K", "emb_eg2_q8_warmup", "rerank_int8_peak", 0.30, "P3")
row("max", "4B@8K + eg2 Q8 (peak) + reranker OFF", "4B@8K", "emb_eg2_q8_peak", 0.0, 0.30, "P3: reranker dropped first")
row("max", "4B@8K + bge-small-int8 (peak) + reranker int8 (peak)", "4B@8K", "emb_bge_int8_peak", "rerank_int8_peak", 0.30, "P3: small embedder substituted")
row("max", "4B@8K + bge-small-int8 (peak) + reranker OFF", "4B@8K", "emb_bge_int8_peak", 0.0, 0.30, "P3: small embedder + reranker dropped")
row("max", "4B@8K + eg2 Q8 (peak) + reranker fp32 (peak)", "4B@8K", "emb_eg2_q8_peak", "rerank_fp32_peak", 0.30, "P3: fp32 reranker variant")
row("max", "2B@8K + eg2 Q8 (peak) + reranker int8 (peak)", "2B@8K", "emb_eg2_q8_peak", "rerank_int8_peak", 0.30, "P3: LLM down-shifted to 2B")
row("max", "2B@8K + bge-small-int8 (peak) + reranker int8 (peak)", "2B@8K", "emb_bge_int8_peak", "rerank_int8_peak", 0.30, "P3: 2B + small embedder + reranker")
row("max", "4B@16K + eg2 Q8 (peak) + reranker int8 (peak)", "4B@16K", "emb_eg2_q8_peak", "rerank_int8_peak", 0.30, "P3")
row("max", "4B@16K + bge-small-int8 (peak) + reranker OFF", "4B@16K", "emb_bge_int8_peak", 0.0, 0.30, "P3")
row("slim", "embedder only: bge-small-int8 (peak) + index 0.10", "0.8B@4K", 0.0, 0.0, 0.10, "P3 reference row (LLM term not charged: see note)")

# remove LLM charge for the slim reference row
tier["rows"][-1]["sum_gb"] = round(P["emb_bge_int8_peak"] + 0.10 + 0.06 + 0.05, 2)
tier["rows"][-1]["holds"] = False if tier["rows"][-1]["sum_gb"] > 0.70 else True
tier["rows"][-1]["note"] = "P3: embedder-only slim = bge-small-int8 peak + index + daemon + tokenizer"

out = {
  "probe": "P3", "item": "R-IMPL-1 blocked probe (ort embedder + reranker)", "date": "2026-12-22",
  "host": {"os": "macOS 27.3.1 arm64", "cpu": "Apple M1", "ram_gb": 16, "python": platform.python_version(),
           "uv": subprocess.check_output(["uv","--version"]).decode().strip(), "threads": 4,
           "note": "shared host; siblings running probes; 1-min load average 2.2-9.6 during runs; swap in use 2.8 GB of 4 GB at start"},
  "ort": {"python_package": "onnxruntime 1.32.0", "build": "git-branch=HEAD, git-commit-id=fab30a4, build type=Release",
          "available_providers": ["CoreMLExecutionProvider", "AzureExecutionProvider", "CPUExecutionProvider"],
          "get_device": "CPU", "note": "R3 pinned ort 2.0.0-rc.15 which bundles ORT 1.31.0; this pip wheel is 1.32.0"},
  "models": {
    "bge_small_en_v1_5": {"repo": "Xenova/bge-small-en-v1.5", "repo_sha": "ea104dacec62", "licence": "MIT (upstream BAAI/bge-small-en-v1.5, cardData licence=mit)",
        "files": {"onnx/model.onnx": 133093490, "onnx/model_int8.onnx": 33760831, "tokenizer.json": 711396}, "quant": ["fp32", "int8"], "vocab": 30522, "dim": 384},
    "bge_reranker_v2_m3": {"repo": "onnx-community/bge-reranker-v2-m3-ONNX", "repo_sha": "6f5ff6529851", "licence": "Apache-2.0 (upstream BAAI/bge-reranker-v2-m3, cardData licence=apache-2.0)",
        "files": {"onnx/model_int8.onnx": 570727094, "onnx/model.onnx+onnx_data": 2271745546, "tokenizer.json": 17082900}, "quant": ["int8", "fp32"], "vocab": 250002},
    "embeddinggemma_2": {"repo": "onnx-community/embeddinggemma-2-ONNX", "repo_sha": "daa72c512439", "licence": "Apache-2.0 (repo card tag; upstream google/embeddinggemma-2 cardData apache-2.0)",
        "files": {"onnx/model_quantized.onnx+onnx_data": 314220000, "tokenizer.json": 32170510}, "quant": ["q8"], "vocab": 262144, "dim": 768,
        "note": "multimodal graph: image_features/video_features/audio_features inputs are required; passed as zero-length (0,512) - CoreML EP rejects zero-element inputs"},
    "qwen3_embedding_0.6b": {"repo": "onnx-community/Qwen3-Embedding-0.6B-ONNX", "repo_sha": "c25a394dd583", "licence": "Apache-2.0 (upstream Qwen/Qwen3-Embedding-0.6B)",
        "files": {"onnx/model_int8.onnx": 613527539, "tokenizer.json": 11423705}, "quant": ["int8"], "vocab": 151669,
        "note": "exported as decoder with KV cache: 59 inputs (position_ids + 28x past_key_values) fed as zero-length past (batch,8,0,128)"},
  },
  "sha256": {
    "embed/model.onnx": "828e1496d7fabb79cfa4dcd84fa38625c0d3d21da474a00f08db0f559940cf35",
    "embed/model_int8.onnx": "bf64d05457cb391fa88d045faf5927a15ea36d96228ddf23ea970087afdc1197",
    "rerank/model_int8.onnx": "912fc1215c2dbff6499700534bd8d31253af01573861abbfc43afd1fab6cce5d",
    "rerank/model.onnx": "faae32b124a9d54afb7e89b5e9896e03c18a9552d56d1d6b273a709a83012486",
    "rerank/model.onnx_data": "f009aa6c6cf21986fd7e0021fa66b20ccce27abc6900a57c7109c8496811bcbe",
    "eg2/model_quantized.onnx": "d06edd601f851c633a2519304cbeb8dc6170d7ceb61b436625c17fb9b6e74953",
    "eg2/model_quantized.onnx_data": "278a7ff1248c3618e4bd11a607fc54f7bdc7778854230f3956d3f86bd9db4f3b",
    "qwen3emb/model_int8.onnx": "6d0ea863f78b4a84afa3c7fcba1ec341572b5e28121aef77b7092b1dfdf679c7",
  },
  "download_bytes_total": sum(os.path.getsize(os.path.join(B,"models",rel)) for rel in files),
  "tokenizer_rss_mib": {"note": "fresh python + tokenizers 0.23.3 only, no ORT; bare python 17.7 MiB",
      "bge-small (30,522 vocab)": 34.6, "bge-reranker-v2-m3 (250,002)": 353.4, "embeddinggemma-2 (262,144)": 381.6, "qwen3-embedding (151,669)": 149.7},
  "measurement_notes": {
     "sampler": "ps -o rss -p <pid> at 2 Hz in a thread; second read resource.getrusage ru_maxrss; preload/afterload/warmup single reads",
     "embed_workload": "short doc 32 tokens padded to 32; 512-token doc truncated/padded to 512; steady = batch of 4 x 512 tokens repeated for >=22 s",
     "rerank_workload": "1 query + 10 candidates, mean 58 tokens / max 108 per pair, padded to longest; steady = same 10-pair batch repeated >=22 s",
     "pooling": "forward pass only (no pooling/normalisation) - sub-ms",
     "runtime": "ONNX Runtime 1.32.0 python wheel, intra_op 4 threads, inter_op 1, ORT_ENABLE_ALL, CPU memory arena on, default prepacking, no CoreML options except where stated",
  },
  "runs": runs, "session_only": sess,
  "tier_arithmetic": tier,
}
os.makedirs("/Users/mds/codex-engine/docs/2-research/data/closeout", exist_ok=True)
json.dump(out, open("/Users/mds/codex-engine/docs/2-research/data/closeout/P3-probe.json","w"), indent=1, default=str)
print("rows:")
for r in tier["rows"]:
    print(f'{r["tier"]:8s} {r["sum_gb"]:5.2f} holds={str(r["holds"]):5s} {r["config"]}')
print("total download GB", round(out["download_bytes_total"]/1e9,2))
