# P3 — ORT/ONNX embedder and reranker: RSS, latency, CPU vs CoreML (close-out of `R-IMPL-1` blocked probes)

| Field | Value |
|---|---|
| Probe | `P3` (close-out pass after the implementation-research round) |
| Closes | `2-R1` §6.1 blocked probes **"`ort` embedder"** and **"Reranker"**; answers `2-R3` §5.2 open question "CoreML's speed on a real encoder is UNVERIFIED" |
| Date | 2026-12-22 |
| Host | macOS 27.3.1 arm64, Apple M1, 16 GB, 4 threads per session, `uv` 0.14.0, Python 3.14.9, 220 GB free after the probe (14 GB used incl. 4.0 GB of models) |
| Runtime | `onnxruntime` pip wheel **1.32.0** (`git-commit-id=fab30a4`), numpy 2.5.5, tokenizers 0.23.3. Note: `2-R3` pins `ort` 2.0.0-rc.15, which bundles ORT **1.31.0** — the wheel here is one minor newer |
| Status | complete; 2 of 6 CoreML runs fail at runtime (recorded), CPU EP runs all succeed |
| Evidence grade | **strong / measured** for every RSS and latency figure (artifacts on disk, repeats agree within 2 %); **modelled** only for the tier sums (they add measured components to R1's index/daemon/tokenizer charges) |
| Conditioning | shared host with sibling probes: 1-min load average 2.2–9.6 during the runs, swap 2.8 GB of 4 GB in use at the start; latencies are load-sensitive (see repeats), RSS is not |
| Artifacts | `data/closeout/P3-probe.json` (all runs + tier arithmetic), `data/closeout/P3-src/` (harness, logs, raw JSON, HF metadata, CoreML EP doc snapshot) |

## 1. Verdict

On this M1 with ONNX Runtime 1.32.0, **the ORT CPU execution provider is the right choice and the CoreML EP is not**: CoreML is 1.4–3× slower on the small embedder, **28–56× slower on the reranker** (52.5 s vs 0.93 s for 10 candidates), resident 2.7–13× larger (4.7–6.0 GB peaks), and two of the four models fail at runtime on it (`coreml_execution_provider.cc:226` rejects zero-element dynamic-shape inputs). CPU EP measured points: **bge-small-en-v1.5 int8 34 MB file → 137 MiB after load / 442 MiB peak, 88 ms per 512-token embed, 5.4 ms per short doc**; **EmbeddingGemma-2 Q8 314 MB → 1.06 GB after warm-up / 1.48 GB peak, 0.90–1.19 s per 512-token embed**; **bge-reranker-v2-m3 int8 570 MB → 1.68 GB after load / 1.70 GB peak, 0.84–0.93 s per 10-candidate rerank** (fp32 2.27 GB: 1.59–1.79 GB, 2.52 s). The spec's component charges are too low: the embedder costs **2.1×** its 0.22 GB charge (bge-small int8) or **1.9×** EmbeddingGemma-2's 0.774 GB peak, and the reranker costs **2.8×** its 0.60 GB charge. Consequence for the tiers, modelled on those measured numbers: **`standard` holds only at the very top of its band (2.19 GB idle / 2.51 GB peak against 2.0–2.5, i.e. peak 0.01 GB over) with the small int8 embedder, and fails with any larger embedder (3.60 GB)**; **`max` at 8K no longer holds in any configuration that keeps both EmbeddingGemma-2 Q8 and the reranker (7.07 GB vs 4–5 GB)** — it holds only with the small embedder and the reranker dropped (4.20 GB) or the LLM down-shifted to 2B (4.28 GB with the reranker). Confidence high on the measurements, moderate on the tier sums (additive across processes, R1's LLM numbers, unmeasured 80 MB standard reranker).

## 2. What this closes

`2-R1` §6.1 left two probes blocked: the **`ort` embedder** (the production path per §30.5 — "the 0.77 GB peak above is llama.cpp's CLI, not ort's") and **a reranker point** ("bge-reranker-v2-m3 int8 570 MB: not downloaded; its 0.60 GB term is the spec's figure"). `2-R3` §5.2 left CoreML's speed on a real encoder unverified. This probe measures: four ONNX encoders on the CPU EP, two of them also on the CoreML EP; process RSS before load, after load, during ≥22 s of repeated inference (2 Hz sampler), peak (`ru_maxrss` second read); single-call latency; the execution provider registered and the node split from the ORT profiler; session-only RSS without a tokenizer; tokenizer RSS on its own; and whether the M1 GPU is involved.

## 3. Method

- **Models** (downloaded from the Hugging Face hub, 4.0 GB total, checksums in `P3-probe.json`):

| Role | Repo (sha) | Licence (card) | Quant / file | Size |
|---|---|---|---|---|
| Embedder (small, `standard` class) | `Xenova/bge-small-en-v1.5` (`ea104dacec62`) | **MIT** (upstream `BAAI/bge-small-en-v1.5` `licence=mit`) | fp32 `model.onnx` / int8 `model_int8.onnx` | 133.1 MB / 33.8 MB |
| Embedder (`max` class, spec's model) | `onnx-community/embeddinggemma-2-ONNX` (`daa72c512439`) | **Apache-2.0** (repo + upstream `google/embeddinggemma-2` card `licence=apache-2.0`) | Q8 `model_quantized.onnx` (+`.onnx_data`) | 314.2 MB |
| Embedder (alternative 0.6B) | `onnx-community/Qwen3-Embedding-0.6B-ONNX` (`c25a394dd583`) | **Apache-2.0** (upstream `Qwen/Qwen3-Embedding-0.6B`) | int8 `model_int8.onnx` | 613.5 MB |
| Reranker | `onnx-community/bge-reranker-v2-m3-ONNX` (`6f5ff6529851`) | **Apache-2.0** (upstream `BAAI/bge-reranker-v2-m3` card `licence=apache-2.0`) | int8 `model_int8.onnx` (570.7 MB) / fp32 `model.onnx` + 2 271 MB `.onnx_data` | 570.7 MB / 2.27 GB |

  No download was gated (all four repos `gated=False`). `Xenova/bge-reranker-v2-m3` does not exist (401 = invalid repo id); the onnx-community conversion was used instead.
- **Graph quirks**: `embeddinggemma-2-ONNX` is the multimodal graph — it *requires* `image_features`, `video_features`, `audio_features`, passed here as zero-length `(0,512)` arrays so only the text tower runs. `Qwen3-Embedding-0.6B-ONNX` is exported as a decoder with KV cache — 59 inputs (`position_ids` + 28× `past_key_values`), fed with a zero-length past `(batch,8,0,128)`. Both quirks are the reason the CoreML EP fails on them (§4.4).
- **Workloads**: embed — short doc 32 tokens, 512-token doc padded to 512; steady loop = batch of 4×512 tokens for ≥22 s. Rerank — 1 query × 10 candidates (mean 58, max 108 tokens per pair), padded to the longest; steady loop = the same 10-pair batch for ≥22 s. Forward pass only (pooling/normalisation not included, sub-ms).
- **Harness** (`P3-src/measure.py`): ORT 1.32.0, `intra_op=4`, `inter_op=1`, `ORT_ENABLE_ALL`, CPU memory arena on, default prepacking; RSS via `ps -o rss` at 2 Hz in a thread plus `resource.getrusage` `ru_maxrss`; provider node split via `enable_profiling` on a separate pass (after the timings). `sessonly.py` repeats the load/inference with **no tokenizer** (base 49 MiB) to separate ORT cost from tokenizer cost. Repeats (`-rep2`) were run at load average 2–4: RSS agrees within 2 %, latency improves 10–30 % (`2-R1` also found the peak stable and throughput load-sensitive).

## 4. Findings (measured)

### 4.1 Embedder, CPU EP — full process (RSS MiB)

| Model (file) | Preload | After load | Steady median | Peak | 32-tok doc | 512-tok doc | Steady inf/s |
|---|---|---|---|---|---|---|---|
| bge-small-en-v1.5 fp32 (133 MB) | 65.8 | 251.3 | 484.2 | **484.3** (rep2 483.5) | 12.1 ms (7.9) | 180.7 ms (129.9) | 0.60 |
| bge-small-en-v1.5 int8 (34 MB) | 66.5 | 136.5 | 442.2 | **442.3** (rep2 432.4) | **5.4 ms** (3.5) | **88.2 ms** (73.6) | 2.56 |
| EmbeddingGemma-2 Q8 (314 MB) | 451.0 | 466.9 | 1483.5 | **1483.6** (rep2 1482.9) | 250.2 ms (120.7) | 1186.1 ms (897.9) | 0.18 |
| Qwen3-Embedding-0.6B int8 (614 MB) | 183.2 | 1090.8 | 1912.5 | **1912.5** | 54.0 ms | 1575.4 ms | 0.15 |

**Beside R1's llama.cpp point.** `2-R1` measured `llama-embedding` on EmbeddingGemma-2 Q8 (280 MB file, 262k vocab) at **774 MiB peak / ~200 MiB steady**, the peak being a 256.75 MiB output-buffer artifact. On ORT the same model class (314 MB Q8 file) costs **1.06 GB after warm-up / 1.48 GB peak** and 0.90–1.19 s per 512-token embed, while the much smaller bge-small int8 costs 442 MiB peak and 74–88 ms. So R1 §7.4 is right that the CLI's output buffer disappears on `ort`, but the total is **not** smaller: the ORT CPU embedder for EmbeddingGemma-2 is ~1.9× llama.cpp's peak and ~5× its steady figure, because the Q8 export (`MatMulNBits`/`GatherBlockQuantized`) runs dequantising kernels on the CPU EP and faults its external-data weights only after first use.

Readings: (a) every embedder's resident is **2–13× its file** — the int8 bge-small is 34 MB on disk and 442 MiB resident; (b) `preload` already contains the tokenizer, and for the 250k-vocab models that is 0.35–0.38 GB (§4.3); (c) EmbeddingGemma-2 Q8 is not only the largest embedder point (1.48 GB peak) but the **slowest per token** — 0.86–1.19 s for 512 tokens because the `MatMulNBits` Q8 export dequantises on the fly on the CPU EP, where bge-small int8 does the same job in 74–88 ms; (d) "after load" for embeddinggemma-2 (467 MiB) is not the resident cost: its weights are lazily faulted from the external `.onnx_data` and RSS reaches 1.06 GB only after the first inference.

### 4.2 Reranker, CPU EP

| Model (file) | Preload | After load | Steady median | Peak | One rerank (10 cands) | Steady inf/s |
|---|---|---|---|---|---|---|
| bge-reranker-v2-m3 int8 (570 MB) | 437.5 | 1678.5 | 1688.5 | **1695.6** (rep2 1696.6) | **932.9 ms** (rep2 838.9) | 1.02 |
| bge-reranker-v2-m3 fp32 (2.27 GB) | 437.9 | 1592.3 | 1785.3 | **1785.4** | 2520.6 ms | 0.37 |

The int8 reranker is the surprise: **1.25 GiB of extra RSS appears at session creation** for a 570 MB file, before any inference (`sessonly`: 1 299.5 MiB after load, base 49 MiB), and it is not the CPU arena or weight prepacking (`enable_cpu_mem_arena=false` + `session.disable_prepacking=1`: 1 206.9 after load, 1 298.6 after two runs). The export uses `MatMulInteger` + `DynamicQuantizeLinear` (72/6 matches, 146 for the reranker in `strings`), so ORT is materialising a second representation of the weights for the CPU kernels. The **fp32** export is *smaller* resident (1.42 GiB after two runs session-only; 1.79 GB with tokenizer) because it is externally mmap-able, but it is 2.7× slower and brings a 2.27 GB file. Net: the int8 reranker costs **~1.7 GB**, not 0.57 GB, and is the single largest non-LLM term in the stack.

### 4.3 Where the RSS goes — session-only and tokenizer

Base process without a tokenizer (Python + numpy + ORT libs): **49.2 MiB**. Session-only, RSS after load → after two runs at batch 1×512 (batch 10×108 for rerank):

| Model | After load | After 2 runs | Peak (ru_maxrss) | Run 2 |
|---|---|---|---|---|
| bge-small fp32 | 239.1 (+190) | 272.8 | 272.8 | 0.125 s |
| bge-small int8 | 112.4 (+63) | 190.8 | 190.8 | 0.068 s |
| bge-small int8, arena+prepack off | 112.2 | 185.0 | 185.0 | 0.072 s |
| bge-reranker-v2-m3 int8 | 1299.5 (+1250) | 1329.2 | 1329.2 | 0.784 s |
| bge-reranker-v2-m3 int8, arena+prepack off | 1206.9 | 1298.6 | 1298.6 | 0.951 s |
| bge-reranker-v2-m3 fp32 | 1224.8 (+1176) | 1421.3 | 1421.3 | 2.539 s |
| embeddinggemma-2 Q8 | 65.9 (lazy) | 486.5 | 486.5 | 0.770 s |
| embeddinggemma-2 Q8, arena+prepack off | 65.8 | 511.1 | 511.1 | 0.789 s |
| Qwen3-Embedding-0.6B int8 | 967.1 (+918) | 1031.9 | 1031.9 | 0.784 s |

Tokensier alone, fresh process (bare Python 17.7 MiB; this is the Python `tokenizers` binding of the same Rust core the `ort` path would use):

| tokenizer.json | Vocab | RSS (MiB) | Increment (GB) |
|---|---|---|---|
| bge-small-en-v1.5 (0.7 MB) | 30,522 | 34.6 | 0.018 |
| bge-reranker-v2-m3 (17.1 MB) | 250,002 | **353.4** | 0.352 |
| embeddinggemma-2 (32.2 MB) | 262,144 | **381.6** | 0.382 |
| Qwen3-Embedding-0.6B (11.4 MB) | 151,669 | 149.7 | 0.138 |

So the spec's `tokenizer 0.05 GB` term is right for a 30k-vocab model and **~7× low for the 250k/262k-vocab models** (0.35–0.38 GB each). If both the EmbeddingGemma-2 tokenizer and the reranker tokenizer are loaded in one process that is +0.73 GB that the tier table does not carry. Caveat: measured in Python; the Rust `tokenizers` crate was not built here, though it is the same library core.

### 4.4 CoreML EP — slower, larger, and two models fail

`CoreMLExecutionProvider` is **available** in this build (`get_available_providers()` → `['CoreMLExecutionProvider', 'AzureExecutionProvider', 'CPUExecutionProvider']`; `get_ep_devices()` lists CPU EP + two CoreML devices; `get_device()` → `'CPU'`). Sessions register it and commit (`get_providers()` → `['CoreMLExecutionProvider','CPUExecutionProvider']`), but the profiler shows a **partial partition** on the bge-small models: 74 CoreML node events vs 222 CPU (fp32) and 347 CPU (int8) — most nodes still execute on the CPU EP.

| Model | Result on CoreML EP | Peak RSS | Steady median | 512-tok embed / 10-cand rerank | vs CPU EP |
|---|---|---|---|---|---|
| bge-small fp32 | runs | 5915.4 MiB | 5466.6 | 253.1 ms | 12× RSS, 1.4× slower (180.7 → 253.1) |
| bge-small int8 | runs | 6029.0 MiB | 3199.2 | 266.1 ms | 13.6× RSS, 3.0× slower (88.2 → 266.1) |
| embeddinggemma-2 Q8 | **fails at run** | – | – | – | `coreml_execution_provider.cc:226 … Input (video_features) has a dynamic shape ({-1,512}) but the runtime shape ({0,512}) has zero elements` |
| Qwen3-Embedding-0.6B int8 | **fails at run** | – | – | – | same error on `past_key_values.0.key` `({-1,8,-1,128})` runtime `{4,8,0,128}` |
| bge-reranker-v2-m3 int8 | runs | 5121.1 MiB | 3319.9 | **52 513.5 ms** | 56× slower (932.9 ms); 3× RSS; 1 inference per 25.5 s |
| bge-reranker-v2-m3 fp32 | runs | 4662.8 MiB | 1553.5 | **70 921.5 ms** | 28× slower (2520.6 ms); 2.6× RSS |

The RSS blow-up is a per-shape compilation effect: with dynamic axes (the default; `RequireStaticInputShapes=0`), CoreML compiles a model for every distinct `(batch, seq)` it sees. On bge-small fp32 RSS went 615.6 MiB after load → 4217 MiB after one 4×512 warm-up → 5915 MiB peak after the (1,32) and (1,512) latency shapes were added. This makes CoreML EP unusable for a runtime that embeds documents of varying length.

**Compute units.** `coreml_units.py` (bge-small fp32, 512 tokens, 3 reps, MLProgram): `ALL` 334.7 ms, `CPUOnly` 253.8 ms, `CPUAndGPU` 270.1 ms (session load 5.43 / 2.99 / 3.51 s). The default `ALL` is slower than CPU-only, i.e. the CoreML compute path (GPU/ANE-eligible) does not help these encoders.

### 4.5 Is the M1 GPU engaged at all?

- ORT has **no MPS execution provider** (the EP catalogue lists CPU, CUDA, TensorRT, DML, OpenVINO, QNN, ROCm, MIGraphX, VitisAI, NNAPI, XNNPACK, ACL, ArmNN, CANN, RKNPU, TVM, oneDNN, WebGPU, CoreML, Azure — no MPS). In this pip wheel even WebGPU is absent, so **`CoreMLExecutionProvider` is the only Apple-GPU path present**, and it is opt-in (the Rust `ort` rc.15 default is `MaxEfficiency` → CoreML auto-registers; the CPU EP must be requested with `PreferCPU` as `2-R3` recommends, or explicitly as done here).
- Under the CoreML EP the default `MLComputeUnits` is `ALL` (GPU + ANE + CPU eligible, ORT docs). The `ALL` vs `CPUOnly` timing gap above shows the compute path is **not** CPU-only, so the GPU/ANE route is taken for some nodes; it is just slower.
- Direct attribution of GPU time was **not measurable**: `ioreg` `PerformanceStatistics` read `Device Utilization %` 87–96 % throughout, from sibling probes sharing the host, so an ORT contribution cannot be separated. ANE vs GPU is not separable here either (`powermetrics` not used — needs root).
- Bottom line: the GPU is reachable only through CoreML, CoreML is slower and 12–56× larger, and the recommendation stands: **CPU EP by default** (`AutoDevicePolicy::PreferCPU`), no CoreML feature in `codex-models`.

## 5. Tier table impact (modelled sums on measured components)

LLM terms are `2-R1`'s measured peaks (llama.cpp 1.2.0: 2B@8K 1.55 GB, 2B@16K 1.73, 4B@8K 3.33, 4B@16K 3.59, 0.8B@16K 0.98). `index` 0.20/0.30, `daemon` 0.06, `tokenizer` 0.05 and the `standard` reranker (jina-turbo 80 MB, 0.11) are carried over from R1 unchanged, so the only deltas are the two measured ORT components. GB = decimal (MiB × 1.048576 / 1000), same convention as R1.

| Tier | Configuration | Sum GB | Target | Holds? |
|---|---|---|---|---|
| standard | R1 basis: 2B@8K + 0.22 + 0.11 + 0.20 + 0.11 | 2.27 | 2.0–2.5 | yes |
| standard | 2B@8K + **bge-small int8 after-load** (0.143) + 0.42 | **2.19** | 2.0–2.5 | yes |
| standard | 2B@8K + **bge-small int8 peak** (0.464) + 0.42 | **2.51** | 2.0–2.5 | **no, +0.01** |
| standard | 2B@8K + bge-small fp32 after-load (0.264) + 0.42 | 2.31 | 2.0–2.5 | yes |
| standard | 2B@8K + bge-small fp32 peak (0.508) + 0.42 | 2.55 | 2.0–2.5 | no, +0.05 |
| standard | 2B@16K + bge-small int8 peak + 0.42 | 2.61 | 2.0–2.5 | no, +0.11 |
| standard | 2B@8K + **EmbeddingGemma-2 Q8 peak** (1.556) + 0.42 | 3.60 | 2.0–2.5 | no, +1.10 |
| max | R1 basis: 4B@8K + eg2 0.774 peak + rer 0.60 + 0.41 | 5.10 | 4–5 | no (held on 0.20 steady) |
| max | 4B@8K + **eg2 Q8 peak 1.556** + **reranker int8 peak 1.779** + 0.41 | **7.07** | 4–5 | **no, +2.07** |
| max | 4B@8K + eg2 Q8 (after warm-up 1.113) + reranker int8 peak + 0.41 | 6.63 | 4–5 | no, +1.63 |
| max | 4B@8K + eg2 Q8 peak + **reranker off** + 0.41 | 5.29 | 4–5 | no, +0.29 |
| max | 4B@8K + **bge-small int8 peak 0.464** + reranker int8 peak + 0.41 | 5.98 | 4–5 | no, +0.98 |
| max | 4B@8K + bge-small int8 peak + **reranker off** + 0.41 | **4.20** | 4–5 | **yes** |
| max | 2B@8K + eg2 Q8 peak + reranker int8 peak + 0.41 | 5.37 | 4–5 | no, +0.37 |
| max | 2B@8K + bge-small int8 peak + reranker int8 peak + 0.41 | **4.28** | 4–5 | **yes** |
| max | 4B@8K + eg2 Q8 + **reranker fp32 1.872** + 0.41 | 7.16 | 4–5 | no |
| max | 4B@16K + eg2 Q8 + reranker int8 + 0.41 | 7.34 | 4–5 | no |
| max | 4B@16K + bge-small int8 + reranker off + 0.41 | 4.47 | 4–5 | yes |
| slim | bge-small int8 peak + index 0.10 + 0.11 | 0.67 | 0.4–0.7 | yes (at ceiling; R1's 0.43 modelled becomes 0.67 with the ORT embedder) |

Interpretation. The `standard` band survives with the small int8 embedder only because the other terms had slack; the ORT embedder itself is **2.1× the 0.22 charge** and the encode-peak tips the row 0.01 GB over, so `standard` is effectively at its ceiling and should be quoted as 2.2–2.5 GB, not 2.0–2.5. **`max` does not hold as specified**: EmbeddingGemma-2 Q8 on ORT (1.48 GB peak, 2× its 0.774 charge and 7× its 0.20 "steady" charge) plus bge-reranker-v2-m3 int8 (1.70 GB, 2.8× the 0.60 charge) are 3.48 GB between them, so 4B@8K + both = 7.07 GB. Even with the reranker dropped, eg2 Q8 + 4B@8K is 5.29 GB; `max` holds only when the embedder is the small one and the reranker is off (4.20 at 8K, 4.47 at 16K) or the LLM is 2B with the reranker (4.28). Adding the measured tokenizer costs (0.35 + 0.38 for two 250k-vocab tokenizers) pushes every `max` row a further 0.7 GB down. Caveat on additivity: these sums add peaks measured in **separate processes**; in one process the ORT library, Python/Rust baseline and arena are paid once (~0.05–0.2 GB), so treat the sums as an upper bound — the shortfall (2.07 GB) is far larger than that saving.

## 6. What failed, what was not measured

- **CoreML EP failures (2/4 models)**: embeddinggemma-2 and Qwen3-Embedding-0.6B cannot run under CoreML because the graph requires zero-element inputs (empty vision/audio features; zero-length KV past) and `coreml_execution_provider.cc:226` rejects them. Not a licence or a download failure — model and session load fine on CPU EP.
- **`CoreMLExecutionProvider` on the reranker**: first attempt exceeded 420 s before finishing its latency reps (log kept as `logs/rerank-int8-coreml-timedout-attempt.log`); re-run with one rep and no profiling pass. Node-split profile was therefore not taken for the reranker on CoreML.
- **Not measured**: the 80 MB `standard` reranker (jina-turbo / bge-reranker-base class) — not in this probe's scope, its 0.11 GB charge is still the spec's figure; the Rust `ort` 2.0.0-rc.15 / ORT 1.31.0 runtime and the Rust `tokenizers` crate (Python wheel 1.32.0 measured here; version delta is one minor); static-shape CoreML exports (a fixed-shape export might avoid the per-shape recompiles — untested); embedding quality or the pooling/instruction prefix (forward pass only); x86_64 (still blocked from R1).
- **Conditioning**: latencies were taken while sibling probes kept the load average at 2.2–9.6 and swap at 2.8 GB; the repeat runs at load 2–4 are 10–30 % faster on latency and within 2 % on RSS, so quote latency ranges, not single numbers.

## 7. Recommendations (for the change list)

1. **S-P3-1 — Replace the spec's component charges with measured ORT figures** (effort <1 h) → §26.8, Annex I.6: embedder bge-small int8 **0.44 GB peak / 0.14 GB after-load** (fp32 0.48/0.26); EmbeddingGemma-2 Q8 **1.48 GB peak / 1.06 GB after warm-up**; bge-reranker-v2-m3 int8 **1.70 GB** (fp32 1.79, slower); tokenizer **0.35–0.38 GB per 250k-vocab tokenizer**, 0.02 for 30k.
2. **S-P3-2 — `max` needs restructuring before it is quoted** (effort days) → §26.8/§30.9: at 8K `max` is 7.07 GB with the spec's own models; either `max` = bge-small-class embedder + 4B@8K + reranker off (4.20), or `max` = 2B + bge-small + reranker (4.28), or the band widens to ~7.5 GB. State which.
3. **S-P3-3 — Keep CPU EP as the only shipped provider** (effort <1 h) → §30.5: `AutoDevicePolicy::PreferCPU` (already `2-R3`'s recommendation) and no `coreml` feature; record "CoreML EP measured 1.4–56× slower, 2.7–13× larger, fails on zero-element inputs" as the evidence, and add "ONNX exports with dynamic shapes recompile per shape under CoreML" as a pitfall.
4. **S-P3-4 — Re-examine the int8 reranker's resident cost** (effort days) → §30.6/§30.5: the MatMulInteger export costs 1.25 GiB above base at session init; try `onnxruntime` quantised variants (MatMulNBits/QLinear) or a smaller reranker, and record `rss_warm_mb` including the after-load jump; `enable_cpu_mem_arena=false` + `disable_prepacking` saved only 0.09 GB and cost 20 % latency.
5. **S-P3-5 — Charge the tokenizer per model, not as a single 0.05** (effort <1 h) → §30.6 estimator: `+ tokenizer(vocab)`; a 262k-vocab tokenizer is 0.38 GB, and two of them in one process is 0.73 GB.
6. **S-P3-6 — Close R1's embedder ambiguity in the report** (effort <1 h) → `2-R1` §5.6/§7 note: the 774 MiB llama-embedding peak was a CLI output-buffer artifact; the ORT path has no such buffer, its cost is 0.44 GB (bge-small int8) to 1.48 GB (EmbeddingGemma-2 Q8).

## 8. Artifacts and sources

- This probe: `data/closeout/P3-probe.json` — every run (rss preload/after-load/warmup/steady/peak, latency runs, providers, profiler node counts, host load), session-only table, tokenizer table, CoreML compute-units table, tier arithmetic (19 rows with inputs and verdicts). `data/closeout/P3-src/` — `measure.py`, `sessonly.py`, `coreml_units.py`, `probe_io.py`, `baseline.py`, `build_probe_json.py`, `agg.py`, runner scripts, all logs, all raw `out/*.json`, HF model metadata JSON, and a snapshot of the ORT CoreML EP docs (`coreml-ep-docs.html`).
- Models (card + licence read 2026-12-22): `Xenova/bge-small-en-v1.5` (base `BAAI/bge-small-en-v1.5`, MIT); `onnx-community/bge-reranker-v2-m3-ONNX` (base `BAAI/bge-reranker-v2-m3`, Apache-2.0); `onnx-community/embeddinggemma-2-ONNX` (Apache-2.0 on both the repo and `google/embeddinggemma-2`); `onnx-community/Qwen3-Embedding-0.6B-ONNX` (base `Qwen/Qwen3-Embedding-0.6B`, Apache-2.0). SHA-256 of every downloaded file in `P3-probe.json`.
- ONNX Runtime docs, Execution Providers catalogue (no MPS EP; WebGPU, CoreML present) and CoreML EP page (`MLComputeUnits` default `ALL`, `RequireStaticInputShapes` default 0, `ModelFormat` default MLProgram), accessed 2026-12-22.
- `2-R1` §5.5–§6.1 (LLM measured peaks, modelled component charges, blocked probes), `2-R3` §5.2 (ort pin, CoreML default policy, CoreML speed unverified), `docs/2-research/README.md` §3–§4 (evidence classes, probe rules).
