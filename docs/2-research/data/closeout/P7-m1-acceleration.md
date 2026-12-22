# P7 — M1 acceleration paths: llama.cpp Metal vs CPU, MLX, PyTorch MPS, ORT CoreML (quoted)

| Field | Value |
|---|---|
| Probe | `P7` (close-out pass after the implementation-research round) |
| Answers | the runtime choice in §30/§30.5 ("optional CoreML/MPS where they win") and the §31.6 training path: what each M1 accelerator path actually delivers on this host |
| Date | 2026-12-22 |
| Host | macOS 27.3.1 (26C91) arm64, Apple M1, 8 cores, 16 GB; GPU Apple M1 8-core, Metal 4, `MTLGPUFamilyApple7`, unified memory, `simdgroup_matrix` on, tensor API off (pre-M5); `recommendedMaxWorkingSetSize` 12,713,115,648 B (11.8 GiB); Accelerate, Metal, CoreML frameworks present; 224 GB free |
| Runtimes | llama.cpp Homebrew **1.2.0 / b13368 / `7b923e60a`** (`llama-completion`, `llama-embedding`, `llama-bench`); static crate build **`llama-cpp-2 =0.1.161`** (vendored llama.cpp `0.6.0-dev`, P1 build reused, prompt aligned, source `P7-src/rsbin/`, release binary 10,730,704 B); MLX: R9 venv `mlx-lm 0.32.2` / `mlx 0.33.0` (CPython 3.12.16); PyTorch **2.16.0** (uv venv, CPython 3.12); ORT figures from **P3** (pip 1.32.0) quoted, not rerun |
| Status | complete; 1 model path unusable (0.8B via `llama-embedding`), 1 micro-bench dropped (torch fp16 CPU), Homebrew CLI cold-cache cost inherited from P1 |
| Evidence grade | **strong / measured** for all latencies, RSS, compile costs and device-engagement checks; **moderate** for Metal-vs-CPU ratios (host never idle, GPU shared — see §5); **quoted** for all ORT/CoreML numbers (P3) |
| Conditioning | shared host throughout: 1-min load average **3.74–16.79 (median 5.8)**, swap 2.8–3.1 GB of 4 GB in use. Siblings all window: **P8 `llama-server` 0.8B (`-ngl 99`, port 8090, 15–30 % CPU, 1.06 GB RSS)**; **P6 `mlx_lm.lora` training (R9 venv, ~95 % CPU, 2.5 GB RSS, on the GPU)**; Hermes python ~45 % CPU. `ioreg` "Device Utilization %" read **93–99 %** for the whole window, driven by the siblings → not usable to attribute GPU time to any single path |
| Artifacts | `P7-probe.json` (all runs + summaries), `P7-gguf-results.jsonl`, `P7-mlx-results.jsonl`, `P7-embed-results.jsonl` (+`-pilot`), `P7-torch-results.json`, `P7-embed-cosine.json`, `P7-llamabench.md`, source/logs/vectors in `P7-src/`; scratch `/Users/mds/.hermes/cache/scratch/closeout-P7/` |

## 1. Verdict

- **Decoders: Metal wins when the GPU is free, and only then.** Same 0.8B Q4_K_M GGUF, same 6-token prompt, n=200, 4 threads: best paired runs put Metal at **16.5–19.3 ms/token** against CPU's **29.1–31.7 ms/token** (1.6–1.9×), at the same or lower RSS (746–764 MiB vs 1,243–1,259 MiB). Across the whole contended window, however, the medians invert: Metal **36.3 (CLI) / 44.6 (crate) ms/token** vs CPU **35.3 / 34.7** — the sibling LoRA training and `llama-server` hold the one GPU, and `llama-bench -r 5` in the same minutes reads **21.3 tok/s Metal vs 28.3 tok/s CPU**. So: default `-ngl 999`/Metal, but the single-active-model rule of §30.5 has to mean *single GPU tenant* — a concurrent trainer (or a second Metal server) makes CPU the faster decoder.
- **MLX is the fastest decoder measured on this host and cannot be the runtime.** `mlx-community/Qwen3.5-0.8B-4bit` (a 4-bit MLX model, 596 MB — a *different format* from the 508 MB GGUF Q4_K_M, outputs differ): **24.4–28.4 ms/token**, ttft 59–66 ms warm (212 ms first call), 1.5–2.0 s load, **844 MiB RSS**, MLX GPU peak **0.467 GB**. That is ~1.3–1.5× faster than llama.cpp Metal in the same contended window and ~1.2× faster than llama.cpp CPU's best, at similar RSS. Python is forbidden at runtime (§30.1), so this is a ceiling, not a candidate: the gap to llama.cpp Metal is kernel/serving overhead, not a hardware limit.
- **Embedders: ORT CPU EP stays (P3); the M1 GPU path does not help encoders.** A CoreML EP exists only inside ORT (no MPS EP in ORT, P3 §4.5) and P3 measured it 1.4–3× slower on bge-small, 28–56× slower on the reranker, 4.7–6.0 GB peaks, and **failing at run on EmbeddingGemma-2 Q8** and Qwen3-Embedding-0.6B. Directly measured alternative: `llama-embedding` Metal on the R-1 `embeddinggemma-2-Q8_0.gguf` encodes **794 tokens in 1.06 s** vs **2.55 s CPU** (2.4×), at **787 MiB** vs **1,026 MiB** peak and 768-d output identical to CPU to cosine 0.9999 — i.e. **~1.3–1.7× faster per token than ORT CPU's 0.90–1.19 s/512 tokens** and half its 1.48 GB peak. That makes llama.cpp-Metal the best *measured* embedder on this M1, but adopting it splits the embedder from the reranker and contradicts §30.5's one-engine-for-encoders choice; it is the alternative to revisit, CoreML is not.
- **Rerankers: ORT CPU EP is the only viable path.** No accelerator path measured or available (CoreML 28–56× slower on bge-reranker-v2-m3 per P3; llama.cpp exposes no cross-encoder rerank entry point).
- **Training: MLX on the GPU is the trainer (R9: 6.4 min / 100 steps, 2.37 GB RSS, 3.80 GB footprint).** PyTorch MPS is available (`torch.backends.mps.is_available()` True; 50.3 MB allocated on the MPS device) but delivers **0.5–2× CPU** on a 2048³ fp32/fp16 matmul (347–1,171 GFLOPS MPS vs 589–750 GFLOPS CPU via Accelerate/AMX) — no reason to add torch. The measured cost of training on this host is paid by *inference*: while P6's LoRA job ran, llama.cpp Metal decode fell from its 16.5–19.3 ms/token floor to 36–54 ms/token, slower than CPU. Schedule training against the §31.6 idle/max rule, or run the decoder CPU-only while training.
- **Fixed costs.** One-off Metal pipeline compile for a **new** static `llama-cpp-2` binary: **9.02 s `backend_ms`** here (35 embedded libraries, sum of individual compiles 169.8 s, compiled in parallel; wall 14.07 s first run vs 3.96 s steady min; P1 saw 10.04 s once). Warm: 57–65 ms. MLX: no compile, 1.5–2.0 s load. PyTorch MPS: 0.21–0.27 s first matmul call. ORT CoreML: per-shape recompiles (P3: 615 MiB → 4,217 MiB after one warm-up).

### 1.1 Master table (0.8B decode, prompt "Reply with a JSON object." = 6 tok, n=200, greedy, temp 0, seed 42, t=4, c=4096)

| Path | Model | n_gpu | ttft ms | ms/tok | Peak RSS | Notes |
|---|---|---|---:|---|---:|---|
| llama.cpp CLI 1.2.0 | Qwen3.5-0.8B Q4_K_M GGUF | 999 (24/24 layers → MTL0) | **87** (53–96) | **36.3** (19.3–51.4), 7 reps | **764 MiB** | llama-bench `tg200` 46.9 ms/tok in same window; best run 19.3 = 1.6× CPU's best |
| llama.cpp CLI 1.2.0 | same | 0 | 73 (66–80) | **35.3** (31.7–38.6), 7 reps | **1,259 MiB** | llama-bench 35.3 ms/tok; variance half of Metal's |
| `llama-cpp-2` 0.1.161 static | same | 999 (24/24 → MTL0) | **103.5** (39–135, incl. first-token sample) | **44.6** (16.5–54.4), 7 reps | **746 MiB** | first run of rebuilt binary 14.07 s wall / 9.02 s compile; steady 3.96 s min |
| `llama-cpp-2` 0.1.161 static | same | 0 | 63.6 (54–99) | **34.7** (29.1–40.8), 7 reps | **1,242 MiB** | Metal backend still initialises (57–65 ms) |
| MLX `stream_generate` | `Qwen3.5-0.8B-4bit` (MLX 4-bit, 596 MB) | MLX GPU (`Device(gpu,0)`) | 212 first, **59–66** warm | **24.4–28.4**, 4 runs | **844 MiB** (MLX GPU peak 0.467 GB) | load 1.5–2.0 s; different model format, outputs differ from GGUF |
| `mlx_lm generate` CLI | same | MLX GPU | 157 ms (6 tok @ 38 t/s; 2nd run 314 ms @ 19 t/s) | **25.3 / 29.0** (2 runs) | 807–1,040 MiB | wall 7.77–9.93 s incl. load + Python |
| PyTorch 2.16 MPS (matmul 2048³) | — | MPS | — | fp32 347–1,171 GFLOPS; fp16 564–775 GFLOPS | 50.3 MB MPS alloc | CPU baseline 589–750 GFLOPS; availability only, no win |
| ORT CPU EP (**P3**, quoted) | bge-small int8 / EmbeddingGemma-2 Q8 / bge-reranker int8 | 0 | — | 88 ms/512 tok; 1,186 ms/512 tok; 933 ms/10-cand | 442 / 1,484 / 1,696 MiB | 2-R3/§30.5 production path |
| ORT CoreML EP (**P3**, quoted) | bge-small / reranker | CoreML | — | 1.4–3× slower; 28–56× slower | 4.7–6.0 GB | EmbeddingGemma-2 + Qwen3-Emb fail at run |

### 1.2 Embeddings (llama-embedding, `embeddinggemma-2-Q8_0.gguf` 310 MB, 768-d, 3 reps, interleaved)

| Doc | Placement | wall median | encode = wall − load overhead | Peak RSS | Notes |
|---|---|---:|---:|---:|---|
| 21 tok | Metal `-ngl 999` | 1.264 s | ≈0.07 s | 775 MiB | wall is dominated by 1.19 s process+load |
| 21 tok | CPU `-ngl 0` | 1.236 s | ≈0.00 s | 906 MiB | encode is inside noise |
| 794 tok | Metal | **2.258 s** | **1.06 s** (0.57–1.16) | **787 MiB** | 750 tok/s |
| 794 tok | CPU | **3.828 s** | **2.55 s** (2.32–2.85) | 1,026 MiB | 2.4× slower than Metal |

Overhead = median wall of a 1-token prompt with the same flags (Metal 1.194 s, CPU 1.277 s — process start + 310 MB model load, page cache warm). Metal and CPU vectors agree: cosine **0.999914** (short, max abs diff 0.0016) / **0.999924** (long, 0.0017).

## 2. Commands

```sh
# CLI (7 paired reps, alternating metal/cpu), 0.8B Q4_K_M
/usr/bin/time -l llama-completion -m Qwen3.5-0.8B-Q4_K_M.gguf -c 4096 -t 4 -ngl {999|0} \
  --temp 0 --seed 42 -n 200 --no-warmup -no-cnv --no-display-prompt -p "Reply with a JSON object."
# static crate build (P1 rsbin copied, prompt aligned), same workload
P1_NGL={999|0} P1_THREADS=4 target/release/p1probe gen Qwen3.5-0.8B-Q4_K_M.gguf - 200
# independent check
llama-bench -m Qwen3.5-0.8B-Q4_K_M.gguf -ngl 999,0 -t 4 -p 6 -n 200 -r 5 -o md
# MLX (R9 venv), direct stream_generate (raw prompt, greedy) and CLI
.venv/bin/python mlx_bench.py 3 raw          # P7-src/mlx_bench.py; also labels nothink/default template
.venv/bin/python -m mlx_lm generate --model <snapshot da28692b> --prompt "Reply with a JSON object." \
  --max-tokens 200 --temp 0 --ignore-chat-template --seed 42
# embeddings
/usr/bin/time -l llama-embedding -m embeddinggemma-2-Q8_0.gguf -ngl {999|0} -t 4 -c 2048 -p "<doc>"
# PyTorch MPS
torchenv/bin/python torch_bench.py            # 2048x2048x2048 matmul, 5 reps, cpu vs mps
```

Prompt tokens identical across paths (6; crate `n_vocab` 248,320, `n_ctx_train` 262,144). `llama-embedding` prints no timings in 1.2.0 (`--perf` included), so embedding encode is wall clock minus the measured 1-token overhead. `llama-completion`'s `prompt eval time` includes first-token sampling over the 248k vocabulary; the crate's `prompt_ms` does not, so its ttft adds `first_token_ms` (27 ms on the first run, 30–130 ms under load).

## 3. GPU-engaged checks

| Path | Evidence that the GPU executed |
|---|---|
| llama.cpp CLI / crate | verbose logs: `ggml_metal_device_init: GPU name: MTL0 (Apple M1)`, `MTLGPUFamilyApple7 (1007)`, `MTLGPUFamilyMetal4 (5002)`, `simdgroup matrix mul. = true`, `load_tensors: layer 0..23 assigned to device MTL0`, `system_info … MTL : EMBED_LIBRARY = 1`, `ggml_metal_library_init: using embedded metal library`; CPU runs show the same init but no `MTL0` layer assignment. `P7-src/cli-metal-verbose.log`, `crate-metal-verbose.log`, `crate-cpu-verbose.log` |
| MLX | `mx.metal.is_available()` true; `mx.metal.device_info()` → `device_name Apple M1`, `architecture applegpu_g13g`, `memory_size 17179869184`, `max_recommended_working_set_size 12713115648`; `mx.default_device()` → `Device(gpu, 0)`; `mx.get_peak_memory()` 0.467 GB during the 200-token decode |
| PyTorch | `torch.backends.mps.is_built()` / `is_available()` → True/True; `torch.mps.current_allocated_memory()` 50.3 MB (fp32) / 25.2 MB (fp16) after the matmul; `torch.mps.synchronize()` returns |
| ORT CoreML (P3) | CoreML node events in the profiler (74 CoreML vs 222 CPU nodes on bge-small fp32); not GPU-time attribution |
| `ioreg` Device Utilization | **Not usable**: 93–99 % for the whole window while sibling probes held the GPU; an ORT/llama.cpp contribution cannot be separated (same finding as P3 §4.5) |

## 4. Fixed costs (first-run and per-process)

| Cost | Measured | Basis |
|---|---:|---|
| Static crate, first run of a new binary: Metal pipeline compile | **9.02 s** `backend_ms` (P1: 10.04 s once; sum of 35 library compiles 169.8 s, max single 8.97 s, parallel; wall 14.07 s vs 3.96 s steady min) | measured, this probe + P1 §2.2 |
| Static crate, warm: backend init | 57–65 ms (P1 75–125 ms) | measured |
| Homebrew CLI: per-library compile times | 0.002–0.031 s per lib (already warm — OS Metal shader cache from the earlier round); cold cost not re-measurable here | measured, log |
| llama.cpp cold load, `-c 4096` | 0.64–0.81 s Metal / 1.37–1.45 s CPU (P1 crate); CLI 0.54–0.58 s (2-R3) | quoted (P1, 2-R3) |
| MLX load (warm page cache) | 1.5–2.0 s (R9: 1.09–1.15 s; +40 ms for a 28.9 MB adapter) | measured / R9 |
| PyTorch MPS kernel first call | 0.21–0.27 s (setup 0.2–0.8 s) | measured |
| ORT CPU session / CoreML per-shape | commit 2.3 ms CPU (2-R3); CoreML 5.4 s commit + per-shape RSS growth (P3) | quoted |

## 5. Conditioning — why Metal's median loses to CPU here

The host was **never idle** and the GPU was the contended resource, not the CPU: P6's `mlx_lm.lora` run (≈95 % CPU, 2.5 GB RSS, Metal GPU) and P8's `llama-server` 0.8B (`-ngl 99`, 1.06 GB RSS) overlapped the entire probe. Metal decode variance is 3× CPU's (16.5–54.4 vs 29.1–40.8 ms/token) because a Metal step waits behind the other GPU client; CPU decode stayed flat at 32–38 ms/token. `llama-bench -r 5` (21.31 ± 0.41 vs 28.33 ± 0.78 tok/s in the interleaved run; repeated one placement at a time: ngl 999 21.21 ± 0.91, ngl 0 28.68 ± 0.51 tok/s — attribution confirmed) agrees, and its prefill row is also CPU-favoured under load (pp6 56.1 ± 31.9 t/s Metal vs 116.2 ± 16.7 t/s CPU), and MLX — alone among GPU paths — still reached 24–28 ms/token, so the GPU was delivering work, just not to llama.cpp at full rate. **Read the pairing, not the median**: in the least-contended minutes (loadavg 3.7–4.5) Metal ran 16.5–19.3 ms/token and CPU 29–32; in the most-contended (loadavg 6–17) Metal 36–54. This probe did not get an idle window and cannot quote an idle absolute; the sign of the Metal advantage on a free GPU is the reliable result, its magnitude is a floor.

## 6. What failed / not measured

- **`llama-embedding` on the 0.8B decoder is not an embedder.** Qwen3.5-0.8B Q4_K_M through `llama-embedding` (1.2.0): peak RSS **5.7–7.3 GB**, wall 2.8–10.8 s, one Metal run aborted (`rc -6`), and the pilot JSON output carried inconsistent vector lengths (parse dims 7 / 169 / 4096). The decoder has no pooled embedding head and the 248k-vocab logits/output buffers dominate the memory. Use `embeddinggemma-2-Q8_0.gguf` (768-d) for the llama.cpp embedder path.
- **PyTorch fp16 on CPU** was dropped: 5 reps of a 2048³ fp16 CPU matmul did not finish inside 3 minutes (emulated); fp32 CPU, fp32 MPS and fp16 MPS completed.
- **No MPS EP in ORT** (P3 §4.5); **CoreML EP fails at run** on EmbeddingGemma-2 Q8 (zero-element `video_features`) and Qwen3-Embedding-0.6B (zero-length KV past); CoreML 1.4–3× slower on bge-small, 28–56× slower on the reranker (P3) — all quoted, not rerun.
- **Homebrew CLI cold Metal compile** could not be measured: its pipeline cache was warm from earlier probes (per-lib 0.002 s). The crate build's 9–10 s is the measured proxy for a cold first launch.
- **MLX vs GGUF comparability**: MLX model is 4-bit affine (596 MB) vs GGUF Q4_K_M (508 MB); greedy outputs differ (GGUF repeats the prompt; MLX produces prose) and tokenisation/template differ. Only speed and memory are comparable, not quality or output identity.
- **GPU attribution** by `ioreg` failed as above; ANE vs GPU not separated (`powermetrics` not used, needs root).
- **Not measured**: 2B/4B decode on Metal (only 0.8B per the task); Metal determinism across runs (P1/P3 left it open); whether the crate's 0.6.0-dev Metal kernels can be brought closer to MLX (the gap is llama.cpp-side, not hardware).

## 7. Consequences for the spec

1. **§30.5 / §30.12 (decoders)** — keep `llama-cpp-2` with `metal`; state that Metal is the default placement and that the one-model-at-a-time rule includes the GPU: a concurrent trainer or second Metal process makes the CPU placement faster (measured inversion 35 vs 36–54 ms/token). The governor can pick `n_gpu_layers = 0` when a §31.6 training job is active.
2. **§30.5 (embed/rerank)** — unchanged: ORT CPU EP (`PreferCPU`), no `coreml` feature. Record that the best measured M1 encoders on this host are llama.cpp-Metal (llama-embedding 1.06 s/794 tok, 787 MiB) and MLX (generation 24–28 ms/tok) — both excluded by the one-engine-for-encoders rule and §30.1 (no Python), not by performance.
3. **§31.6 (training)** — MLX stays; add the contention note: training holds the GPU, so run it with the decoder unloaded or CPU-only; PyTorch/MPS needs no place on the host.
4. **Annex (fixed costs)** — first launch of a statically linked `llama-cpp-2` binary pays a one-off ~9–10 s Metal pipeline compile (35 libraries) on a clean shader cache; warm init 57–125 ms. Budget it as a first-run cost, not per-call.

## 8. Artifacts

- `P7-probe.json` — host facts, per-run summaries (n, median/min/max, load average), first-run records, compile totals, MLX, embedding, torch, siblings and `ioreg` snapshot.
- `P7-gguf-results.jsonl` (32 runs: 4 verbose first-run + 28 timed), `P7-mlx-results.jsonl` (6 runs), `P7-embed-results.jsonl` (24 runs: gemma 3 reps × 3 docs × 2 placements + Qwen 1 rep × 3 docs × 2 placements), `P7-embed-results-pilot.jsonl` (first gemma/Qwen pilot, JSON output), `P7-torch-results.json`, `P7-embed-cosine.json`, `P7-llamabench.md`.
- `P7-src/` — `runner_gguf.py`, `mlx_bench.py`, `embed_bench.py`, `torch_bench.py`, `analyze.py`, `cos.py`, `show.py`, `rsbin/` (Cargo.toml, src/main.rs with the aligned prompt), `cli-metal-verbose.log`, `crate-metal-verbose.log`, `crate-cpu-verbose.log`, and the two 794-token embedding vectors (`emb-embeddinggemma-2-long-ngl999.out` / `ngl0.out`).
- Models reused in place (R-1, sha256 in `docs/2-research/data/models.json`): `Qwen3.5-0.8B-Q4_K_M.gguf` (532,517,120 B), `embeddinggemma-2-Q8_0.gguf` (309,855,456 B); MLX `mlx-community/Qwen3.5-0.8B-4bit` @ `da28692b` (HF cache, R9). No new model downloads; torch 2.16.0 (1.2 GB wheel) installed into a scratch uv venv only.
- Cross-references: `2-R3` §5.2/§5.7 (pins, cold load, CoreML default), `2-R9` §5.1/§5.3 (MLX trainer numbers), `P1-static-llama-cpp-2.md` §2.2 (cold load, 10.04 s first run), `P3-ort-embeddings.md` §4 (ORT CPU/CoreML numbers quoted), `docs/2-research/README.md` §3–§4 (evidence discipline).
