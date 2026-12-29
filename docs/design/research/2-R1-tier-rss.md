# 2-R1 — Tier RSS, measured: 0.8B/2B/4B Q4 and the embedder on an M1 (`R-IMPL-1`)

| Field | Value |
|---|---|
| Item | `R-IMPL-1` → `2-R1` |
| Roadmap § | `docs/3-implementation/20-codex-engine-implementation-research.md` §6 row R-IMPL-1, §4 (memory arithmetic), §5 round 20-17 |
| Feeds | round 20-17 exit criterion ("the three soft tiers measured on one M-series … resident report vs target"; `model.degraded` on a forced load); freezes the `slim/standard/max` numbers and the default; tests the `max`-as-default question (D134) |
| Date | 2026-12-22 |
| Status | partial — M-series host measured completely; the x86_64 host of the exit criterion, the `ort` embedder path and a reranker RSS point are not measured (see §6.1) |
| Evidence grade | strong for the M1 numbers (33 probe executions, two independent RSS reads agreeing within 1 MiB, repeat runs, artifacts on disk) · moderate for the tier totals (the non-LLM components are modelled from §26.8/Annex I.6 figures, not measured here) |
| Fan-out | providers used: brave, exa, parallel, keenable, tavily, firecrawl, donsetch (7) · queries: 6 angles · results: 789 · unique URLs: 187 recorded (of 789 returned; per-provider calls record top-5) · pages read: 25 |
| Host probes | 33 runs executed (17 sampler runs, 1 footprint run, 3 embedder sampler runs, 9 `time -l` reads, 3 bench), 3 blocked (§6.1) · artifacts `data/R1-probe.json`, `R1-rss-*.log.gz` (22), `R1-bench-*.log` (3), `models.json` |

## 1. Verdict

On this M1/16 GB host (llama.cpp 1.2.0) a Qwen3.5 **0.8B / 2B / 4B Q4_K_M** decoder costs **0.83 / 1.56 / 3.15 GB resident at 4K** (793 / 1,485 / 3,000 MiB), **0.88 / 1.63 / 3.32 GB at 8K** and **0.98 / 1.73 / 3.59 GB at 16K** — 1.2–1.9× the GGUF file, because llama.cpp keeps `token_embd` in a *host* buffer beside the Metal mapping (+0.20 / +0.40 / +0.50 GB mapped, 0.12–0.18 GiB actually resident) on top of a 48–512 MiB KV buffer and a 41–95 MiB compute buffer. KV in these hybrid Gated-DeltaNet models is **12 KiB/token (0.8B, 2B) and 32 KiB/token (4B)** — 192/192/512 MiB at 16K, *inside* the spec's 0.2–0.5 GB band. With the spec's embedder, reranker and index figures added, **`standard` holds with 2B at 8K–16K (2.27 / 2.37 GB)**, **`max` holds with 4B at 8K only on the embedder's steady 0.20 GiB (4.53 GB; 5.10 GB at its measured 0.77 GiB peak) and overruns at 16K (4.80 / 5.37 GB) unless the reranker is dropped first (4.77 GB)**, and **`slim` holds only as embedder-only (0.43 GB modelled): with the 0.8B LLM it is 1.26 GB**. The tier table therefore needs a host-buffer term and an 8K default context, and **`max`-as-default is memory-feasible on ≥16 GB at 8K (≈28–32 % of RAM) but must degrade on 8 GB** — so that decision belongs to NL fidelity (R-IMPL-2/4/5), not to memory. The governor must sample **resident size**, not footprint: `footprint(1)` read **260 MiB** against **1,532 MiB** RSS on the 2B@8K process (17 %), because the weights are clean file-backed mappings that footprint excludes. Confidence high on M1; x86_64 and the `ort` embedder are unmeasured.

## 2. The research question

### 2.1 As posed by the roadmap

> **Tier RSS, measured**: 0.8B/2B/4B Q4 and the embedders on M-series + x86_64 (p90 across 5 min), weights+arenas+KV at 4K/8K/16K ctx; `smaps_rollup` vs `task_info` | freezes the `slim/standard/max` numbers and the default; tests the `max`-as-default question

### 2.2 What the question involves

| Sub-question | What answers it | Decision it moves |
|---|---|---|
| `Q1.a` What does each tier's LLM cost resident at 4K/8K/16K, peak and p90, on the M1? | llama-cli runs per model × ctx, `ps -o rss` at 2 Hz + `/usr/bin/time -l` `ru_maxrss` | freezes `slim/standard/max` LLM figures, §26.8 table, Annex I.6 |
| `Q1.b` Which component did the §4 arithmetic miss — is RSS = weights + arenas + KV? | compare measured RSS with llama.cpp's own `load_tensors` / `llama_kv_cache` / `sched_reserve` / device-memory lines | Annex I.6 composition, §30.6 estimator `weights_bytes + arena + kv + tokenizer` |
| `Q1.c` What is the KV per token of the Qwen3.5 hybrids and does "0.2–0.5 GB at 16K" hold? | KV buffer size in the log across ctx + the closed formula + published `ctxBytes/1k` | confirms §26.8 / Annex I.6 KV term; `-ctk/-ctv` knob in §30.7 |
| `Q1.d` Which resident metric can the governor sample on macOS (`smaps_rollup` does not exist; `task_info` resident_size vs `phys_footprint`)? | simultaneous `ps` RSS and `footprint -j` on one run | §30.6 sampling API, `rss_warm_mb` in manifests |
| `Q1.e` Does `max` hold with a 4B, and can `max` be the default? | measured LLM + modelled spec components at 8K/16K | D134, "max may become the default", degrade order in Annex I.6 |
| `Q1.f` What is the throughput / CPU cost beside each RSS point, and what does the embedder cost? | `llama-bench` pp512/tg32; `llama-embedding` `ru_maxrss` | §26.8 timing claims, load/unload trade-off in §30.6 |

### 2.3 Scope

In scope: GGUF decoders in llama.cpp on Apple Silicon; one embedder GGUF in `llama-embedding`; resident accounting on macOS; throughput. Out of scope: ONNX Runtime (the production embedder/reranker path per §30.5), grammar-constrained decoding, x86_64, quality/NL fidelity.

## 3. Background

### 3.1 What the specification commits to

`§26.8` fixes three tiers as *soft* working-set targets — `slim` 400–700 MB (embedder + optional 0.35–0.5 GB LLM), `standard` default 2.0–2.5 GB (code embedder 162 MB + lazy reranker 80 MB + 0.8B/2B Q4 "≈0.5–1.3 GB"), `max` 4–5 GB (EmbeddingGemma-2 Q8 + bge-reranker-v2-m3 int8 0.57 GB + 2B/4B Q4 "≈1.3–2.7 GB" or 0.8B + LoRA) — with the governor sampling the resident set, degrading in a fixed order (reranker, LLM, embedder last) and emitting `model.degraded`. `§30.6` makes the estimate `weights_bytes + runtime_arena + kv_cache(ctx, layers, heads, bytes_per_elem) + tokenizer`, requires measured `rss_warm_mb` per manifest, and names `smaps_rollup`/`task_info` as the `resident_mb` source; Annex I.6 repeats the targets and orders (`max`: LLM 4B → 2B → 0.8B → off; reranker last); D134/`§30.9` allow `max` as default on NL fidelity. Roadmap §4 converts these into arithmetic (0.8B ≈ 0.45–0.55 GB; 4B at 8K ≈ 3.4–4.3 GB total) and calls them "hypotheses, not measurements".

### 3.2 State of the field (primary first)

- **Qwen3.5 geometry is published on the model cards** (accessed 2026-12-22): 0.8B — 24 layers, 6× (3× Gated DeltaNet + 1× Gated Attention), 8 Q / 2 KV heads, head dim 256, hidden 1024; 2B — 24 layers, same 6/2 KV heads, 256, hidden 2048; 4B — 32 layers, 8 attention layers, 16 Q / 4 KV, 256, hidden 2560; 262,144-token context; multimodal with a separate vision encoder; vocab 248,320.
- **llama.cpp's own catalog PR** (ggml-org/Llama-macOS #63, merged 2026-03-04) tabulates `ctxBytes/1k` for the family as **12 MB (0.8B), 12 MB (2B), 32 MB (4B), 32 MB (9B)** — i.e. 12 and 32 KiB per token — and parameters 758 M / 1.89 B / 4.21 B. That is exactly what the KV buffer in our logs shows.
- **Qwen3 4B Q4_K_M on the same M1 16 GB class**, measured by an independent harness (enescingoz/mac-llm-bench, 2026-04-07): file 2.33 GB, **peak RSS 2.45 GB**, pp512 206 t/s, tg128 20.4 t/s. A dense 4B with a 151k vocab: ratio RSS/file 1.05, versus 1.21 for our 4.21B hybrid with a 248k vocab.
- **`llama-embedding`-class RSS is not the LLM's problem**: gemma-embedding2 GGUF is 271 M params / 280 MiB (8.68 BPW) with a 262k vocabulary; our `llama-embedding` run allocates a 256.75 MiB CPU output buffer plus 58.5 MiB Metal compute — a tool artifact, not weights.
- **macOS accounting**: `ps -o rss` reads the `phys_mem` ledger, which credits every resident mapped page (anonymous *or* file-backed); `phys_footprint` excludes clean file-backed pages. Independent notes report footprint "~0.4 GiB for a 4.7 GiB model" (algoryunov/llm-local-inference-sheet, 2026-12; asu-nextlab/slm-benchmark-tool, 2026); the Metal buffer breakdown (`MTL0` model/context/compute) is the primary in-process figure (`llama.cpp` #26129 / PR #26130). A macOS KV-memory study (nam-ruto/local-llm-memory-profiling) finds gains only with large KV — dense 3B.
- **Secondary cross-checks**: M5 16 GB `ollama ps` after Qwen3.5 reports 1.08 GB (0.8B) and 3.43 GB (4B, 4K) (klukyanov, dev.to, 2026-10-28) — same direction, higher numbers; quantized.uk's calculator (2026-12-22) puts 4B Q4_K_M at 3.3 GiB at 4K (2.9 weights + 0.13 KV + 0.3 activation), within 10 % of our 3.00 GiB.

## 4. Fan-out method and yield

| Provider | Calls | Results | Zero-result calls | Errors | Median latency |
|---|---|---|---|---|---|
| brave | 6 | 118 | 0 | 0 | 451 ms |
| exa | 6 | 120 | 0 | 0 | 430 ms |
| parallel | 6 | 120 | 0 | 0 | 550 ms |
| keenable | 6 | 60 | 0 | 0 | 556 ms |
| tavily | 6 | 120 | 0 | 0 | 176 ms |
| firecrawl | 6 | 86 | 1 | 0 | 1847 ms |
| fused (`mode=research`, 6 calls, 2 providers each) | 6 | 120 | 0 | 0 | 4252 ms |
| donsetch (search) | 4 | 45 | 0 | 0 | – |
| **total** | **46** (6 fused + 36 per-provider + 4 donsetch) | **789** | 1 | 0 | – |

Angles (one fused `mode=research` call + one `count=20, detail=links` call per provider + one `donsetch_search` per angle): A1 published RSS/VRAM for 0.8B–4B Q4 on Apple Silicon; A2 Metal/unified-memory accounting vs process RSS; A3 KV-cache size formulas (GQA/hybrid); A4 Qwen3.5 geometry and hybrid KV; A5 ollama/mlx-lm memory reports on 16 GB Macs; A6 APFS/mmap page-cache and RSS accounting. Fallbacks: none needed (`donsetch_fetch` succeeded on all 26 fetches over 25 unique pages; one page needed a second focused read). firecrawl returned 0 results for the A4 formulation and was recorded as such. **Field thinness note**: the field is thin on *measured Qwen3.5 small-tier RSS* — most "VRAM" sites are calculators, not measurements; the primary measured evidence is llama.cpp's per-device memory lines, three community measurement repos, and the model cards. Records: `R1-fanout.jsonl` (46 rows), `R1-fanout-summary.json`. Unique URLs are recorded as 187 because per-provider rows keep the top 5 URLs; the 789 returned include duplicates and low-signal calculators.

## 5. Findings

### 5.1 `Q1.a` — Resident cost per model and context (measured)

Peak RSS (MiB) over the whole process life; `ps` sampler at 2 Hz, max across ≥57 s generation and load; `ru_maxrss` from `/usr/bin/time -l` for a second read. 4 threads, Metal (all layers on `MTL0`), `--temp 0 --no-warmup -st`, 39-token prompt, 1300–4000 generated tokens.

| Model (Q4_K_M) | File | 4K | 8K | 16K | load-only (4K) | RSS/file (4K) |
|---|---|---|---|---|---|---|
| Qwen3.5-0.8B | 508 MiB | **793** (first run 708, steady 672 after reclaim) | **839** | **938** | 788 | 1.56× |
| Qwen3.5-2B | 1222 MiB | **1485** | **1551** (ru_maxrss 1549.6) | **1648** | 1478 | 1.22× |
| Qwen3.5-4B | 2614 MiB | **3000** | **3171** (ru_maxrss 3167.6) | **3428** | 2928 | 1.15–1.31× |

Two reads agree within 1 MiB (2B@8K: 1550.6 vs 1549.6). No run swapped (`Swapouts` unchanged, 0.12 MB used) and free pages never fell below ~1 GB; the host was shared with other research items (other `llama-cli` processes live, 4.6–5.0 GB of compressed pages throughout), which is why the load-only peaks and one 4K run are noisy — the repeated 0.8B@4K gave 793 after a 672 steady state caused by kernel reclaim of clean file-backed pages (a −15 % measurement that is *not* a leak fix). Budget with the peak, not the steady state.

### 5.2 `Q1.b` — Composition: the term the arithmetic missed (measured + log)

llama.cpp's own lines for the 4B at 16K: `MTL0_Mapped model 2603.5 MiB`, `CPU_Mapped model 497.3 MiB`, `KV 512 MiB`, `RS (recurrent state) 50.3 MiB`, `MTL0 compute 95.0 MiB`, `CPU output buffer 0.95 MiB`, tokenizer/process ~20 MiB. Mapped sum 3,769 MiB versus **3,428 MiB resident**: the mapped total is an upper bound because the host buffer is only partly faulted. Residual after file + KV + compute + RS + output buffer = RSS − (file + KV + compute + RS + output) = **165 / 146 / 156 MiB** for 0.8B / 2B / 4B at 16K (at 4K: 176 / 139 / 124 MiB) — the faulted part of the host `token_embd` buffer plus process pages, i.e. 25–88 % of its 199/398/497 MiB mapping.

| Buffer (MiB) | 0.8B | 2B | 4B |
|---|---|---|---|
| `CPU_Mapped` model (token_embd, host) | 198.9 | 397.9 | 497.3 |
| `MTL0_Mapped` model | 497.4 | 1211.1 | 2603.5 |
| KV at 4K / 8K / 16K (f16) | 48 / 96 / 192 | 48 / 96 / 192 | 128 / 256 / 512 |
| RS recurrent state (fixed) | 19.3 | 19.3 | 50.3 |
| `MTL0` compute at 4K / 8K / 16K | 41 / 45 / 53 | 56 / 60 / 68 | 83 / 87 / 95 |
| input file | 507.9 | 1221.5 | 2613.9 |

Cause, from the log: `tensor 'token_embd.weight' (q6_K) … cannot be used with preferred buffer type CPU_REPACK, using CPU instead` — the 248,320-token embedding matrix stays on the host. `--no-host` did not change it (788.4 vs 793.1 MiB at 4K). The §30.6 estimator as written (`weights + arena + kv + tokenizer`) therefore **under-counts by the host buffer**, 0.12–0.18 GB resident (0.2–0.5 GB mapped) per loaded LLM.

### 5.3 `Q1.c` — KV per token and the 16K term (measured + published)

KV buffer grows exactly linearly: 48→96→192 MiB (0.8B, 2B) and 128→256→512 MiB (4B) at 4K/8K/16K. Formula `2 (K,V) × full_attention_layers × kv_heads × 256 × 2 B`: 6 layers × 2 heads = **12,288 B/token** (0.8B, 2B); 8 layers × 4 heads = **32,768 B/token** (4B). This matches ggml-org/Llama-macOS #63's `ctxBytes/1k` of 12/12/32 MB and the model cards' layer/KV-head counts. At 16K the KV is **0.19 / 0.19 / 0.51 GB** — the spec's "0.2–0.5 GB at 16K" (Annex I.6, roadmap §4) is correct to the top edge, and the SSM/recurrent state adds a fixed 19–50 MiB that does not grow with ctx. q8_0 KV (`-ctk q8_0 -ctv q8_0`) on the 4B at 16K: 3,191 vs 3,428 MiB (**−237 MiB**, not −256, because the Metal compute buffer grew 95 → 156 MiB) and decode **14.0 vs 18.2 t/s (−23 %)** — a bad trade on these hybrids.

### 5.4 `Q1.d` — Which metric the governor can trust (measured)

Same 2B@8K process, sampled together: `ps -o rss` **1531.8 MiB** peak, `footprint -j <pid>` total footprint **260.0 MiB** (17 % of RSS; stable 259–260 MiB across six samples through prefill and decode). This is the macOS mirror of the `smaps_rollup` vs `task_info` question: on macOS the governor must use `task_info`'s `resident_size` (or `proc_pid_rusage` `ri_resident_size` / `ri_lifetime_max_phys_footprint` only if it accepts the ~6× undercount), and must not use `phys_footprint`, which drops clean file-backed weight pages. The consequence for §30.6 is concrete: a footprint-based sampler would show 0.26 GB for a 1.55 GB stack and never degrade. `resident_size` overstates by counting reclaimable clean pages (the 672 vs 793 MiB observation), which is the safe direction.

### 5.5 `Q1.e` — Tier checks and `max` as default (measured LLM + modelled rest)

Modeled totals use the measured peak LLM for one tier-relevant configuration plus the spec's own components, charged at the top of their stated ranges to stay conservative: slim embedder 0.22 GB (modelled: 162 MB int8 file + arena), slim index 0.10; standard embedder 0.22 + reranker 0.11 + index 0.20; max EmbeddingGemma-2 Q8 as measured in `llama-embedding` (**0.774 GB peak** or **0.20 GB steady**), bge-reranker-v2-m3 int8 0.57 (charged 0.60), index 0.30; daemon 0.06, tokenizer 0.05.

| Tier | Configuration | Measured LLM | Modelled total | Target | Holds? |
|---|---|---|---|---|---|
| slim | embedder only | – | 0.43 GB (modelled) | 0.40–0.70 | **yes** |
| slim | + 0.8B@4K | 0.83 GB | 1.26 GB | 0.40–0.70 | **no, 1.8×** |
| standard | 2B@8K | 1.63 GB | 2.27 GB | 2.0–2.5 | **yes** |
| standard | 2B@16K | 1.73 GB | 2.37 GB | 2.0–2.5 | **yes** |
| standard | 0.8B@16K | 0.98 GB | 1.62 GB | 2.0–2.5 | under target (fine) |
| standard | 4B@4K | 3.15 GB | 3.79 GB | 2.0–2.5 | **no → degrade to 2B** (as specified) |
| max | 4B@8K, emb steady | 3.32 GB | 4.53 GB | 4–5 | **yes** |
| max | 4B@8K, emb peak | 3.32 GB | 5.10 GB | 4–5 | **no, +0.10** |
| max | 4B@16K, emb steady | 3.59 GB | 4.80 GB | 4–5 | yes |
| max | 4B@16K, emb peak | 3.59 GB | 5.37 GB | 4–5 | **no, +0.37** |
| max | 4B@16K, emb peak, reranker off | 3.59 GB | 4.77 GB | 4–5 | yes |
| max | 2B@16K, emb peak | 1.73 GB | 3.51 GB | 4–5 | under target |

`max` at 8K is 28–32 % of 16 GB (4.5–5.1 GB), leaving ≥11 GB for the OS and the user; on an 8 GB machine the same stack leaves ~3 GB, which the spec's own risk row ("soft tiers exceeded on 8 GB machines") already anticipates. Memory therefore does not veto `max`-as-default on ≥16 GB at 8K; it does veto it at 16K with the reranker loaded, and on 8 GB it must be a degrade path. Whether the NL path carries is R-IMPL-2/4/5's question.

### 5.6 `Q1.f` — Throughput beside RSS, and the embedder (measured)

`llama-bench -p 512 -n 32 -r 3` (4 threads, BLAS+MTL): pp512 **1244 / 544 / 210 t/s**, tg32 **77.9 / 38.6 / 19.1 t/s** for 0.8B / 2B / 4B. Timed `llama-cli` (temp 0, with `-v` logging) gave 56–71 / 27–34 / 18.2–18.6 t/s — consistent with the independent M1 measurement of Qwen3-4B (20.4 t/s tg128). CPU-only 0.8B (`-ngl 0`): 55.7 t/s (no loss at this size) but **1,288 MiB** RSS vs 793 — the CPU path duplicates weights (+0.5 GB), so Metal is both faster and smaller. Embedder: `llama-embedding` on EmbeddingGemma-2 Q8_0 (280 MiB file, 271 M params, 24 layers, 512-dim input / 768-dim output, sliding window 1024) — `ru_maxrss` **773.8 / 774.1 / 775.4 MiB** at 512 ctx and **774.4 MiB** at 8192 ctx, independent of `-ub`; `ps` median only 192–219 MiB because the peak is a 256.75 MiB `CPU output buffer` for the 262k vocabulary held briefly. Steady ≈ 0.20 GB, peak 0.77 GB.

## 6. Try-outs and evaluation

| # | Try-out | Method | Result | Verdict | Artifact |
|---|---|---|---|---|---|
| 1 | 0.8B / 2B / 4B load-only @4K | `llama-cli -n 0`, `ps` at 10 Hz | 788 / 1478 / 2928 MiB | load ≈ generation peak; load-only noisy | `R1-rss-load-*.log.gz` |
| 2 | 3 models × 3 ctx generation, ≥57 s each | `ps` 2 Hz + `ru_maxrss` | table §5.1 | adopted numbers | `R1-rss-gen-*.log.gz`, `R1-probe.json` |
| 3 | Repeat 0.8B@4K | same | 793 MiB (first run 708/672) | variance from reclaim; peak is the budget number | `R1-rss-gen-0.8B-4k-rep.log.gz` |
| 4 | `ru_maxrss` cross-check | `/usr/bin/time -l` | 1549.6 (ru_maxrss) vs 1550.6 (ps) MiB | two reads agree ≤1 MiB; 4B@8K re-read 3167.6 vs 3170.5 MiB | `R1-rss-tl-2B-8k-time.err` |
| 5 | RSS vs footprint, 2B@8K | `footprint -j` every 6 s inside the run | 260 MiB vs 1532 MiB | footprint unusable for weights | `R1-rss-gen-2B-8k-fp.log.gz` |
| 6 | 4B@16K with q8_0 KV | `-ctk q8_0 -ctv q8_0` | 3191 vs 3428 MiB, 14.0 vs 18.2 t/s | not worth it | `R1-rss-gen-4B-16k-kv8.log.gz` |
| 7 | 0.8B CPU-only | `-ngl 0` | 1288 MiB, 55.7 t/s | Metal smaller and faster | `R1-rss-gen-0.8B-4k-ngl0.log.gz` |
| 8 | `--no-host` | flag on 0.8B@4K | 788.4 MiB, buffers unchanged | host embedding buffer is not optional | `R1-rss-gen-0.8B-4k-nohost.log.gz` |
| 9 | Embedder | `llama-embedding`, 512/8192 ctx, 3 repeats, `-ub` sweep | 774 MiB peak, ~200 steady | peak is a tool artifact | `R1-rss-emb-512*.log.gz` |
| 10 | Throughput | `llama-bench pp512 tg32` | 1244/544/210, 77.9/38.6/19.1 t/s | CPU tax visible | `R1-bench-*.log` |

### 6.1 Blocked probes

- **x86_64 host** (exit criterion "M-series and one x86_64 host"): no such host is in this environment. Expected cost: one Linux/amd64 box, same four models (re-download 4.5 GB), `smaps_rollup` for RSS, `llama-bench`. Needed in 20-17 before the numbers are frozen cross-platform.
- **`ort` embedder** (the production path per §30.5): no onnxruntime binary or ONNX weights on the host; adding one would have exceeded the 5 GB download approval. The 0.77 GB peak above is llama.cpp's CLI, not ort's.
- **Reranker** (jina-turbo 80 MB, bge-reranker-v2-m3 int8 570 MB): not downloaded; its 0.11/0.60 GB terms are the spec's figures.

## 7. Observations

1. **The host token-embedding buffer is the whole story of the shortfall.** The 248,320-token vocabulary of Qwen3.5 makes `token_embd` 0.5 GB at q6_K for the 4B; llama.cpp 1.2.0 keeps it in a `CPU_Mapped` host buffer beside the Metal copy and only 25–88 % of it is resident. A model family with a 151k vocab (Qwen3-4B: 2.33 GB file, 2.45 GB peak RSS) does not show this.
2. **These hybrids make the KV term almost a non-issue** (12/32 KiB/token; 0.51 GB at 16K for the 4B) — the spec's guess was right and the roadmap's worry about KV growth is misplaced. The corresponding risk is that a *dense* 4B fallback would need 144 KiB/token (36 layers × 8 KV × 128 × 2), i.e. 2.3 GB at 16K, which would break `max` outright; the tier depends on the hybrid architecture.
3. **Reclaim moves RSS by 15 %** for mmap'd weights; any "p90 across 5 min" figure (roadmap) will read lower than the load peak, and lower numbers should not be read as efficiency.
4. **`llama-embedding`'s 774 MiB peak is a 262k-vocab output buffer**, not the model (280 MiB). If the embedder ships on `ort` this disappears; if it ships on llama.cpp, it does not.
5. **Tool flags are not mitigations**: `--no-host` no-op; `-ub` no-op for the embedder; q8_0 KV costs more in speed than it returns in memory at 16K.

## 8. Suggestions

1. **S1 — Restate the tier table with the host-buffer term** (effort <1 h) — implies §26.8/Annex I.6: LLM bands become 0.8B 0.75–1.0 GB, 2B 1.45–1.75 GB, 4B 2.9–3.6 GB (4K–16K), or add "+0.12–0.18 GB resident (0.2–0.5 GB mapped) host buffer" to the composition.
2. **S2 — Pin the default context at 8K for `max`** (effort <1 h) — implies §26.8/§30.7: at 8K `max` is 4.5–5.1 GB; at 16K 4.8–5.4 GB.
3. **S3 — Change the `max` degrade order** (effort days) — implies Annex I.6/§30.6: drop the reranker before down-shifting the LLM when the crossing is caused by context (16K), since 4B→16K − reranker (4.77 GB) is inside the bound but 4B→2B loses the NL path.
4. **S4 — Fix the sampling API in words** (effort <1 h) — implies §30.6: `resident_size` via `task_info`/`proc_pid_rusage` on macOS (`smaps_rollup` on Linux); never `phys_footprint`; record both in `status` for one release.
5. **S5 — `rss_warm_mb` must carry ctx and backend** (effort days) — implies §30.6/§30.2 manifest: `rss_warm_mb(ctx=8192, backend=metal, kv=f16)` measured; the value is not a single scalar.
6. **S6 — Keep f16 KV by default** (effort <1 h) — implies §30.7: document q8_0 KV as a memory knob with a measured −8 % memory / −23 % decode on the 4B hybrid.
7. **S7 — Charge `slim` honestly** (effort <1 h) — implies §26.8: `slim` 400–700 MB is embedder-only; a "slim + LLM" configuration is 1.1–1.3 GB and should be named as such (or widened) rather than described as inside 700 MB.
8. **S8 — Close the three blocked probes in 20-17** (effort days) — implies round 20-17 exit criterion: x86_64 host, `ort` embedder and one reranker point before the numbers are frozen; the exit criterion currently cannot be met on this machine alone.

## 9. Summary

- Peak RSS, Qwen3.5 Q4_K_M on M1, llama.cpp 1.2.0: **0.8B 793/839/938 MiB, 2B 1485/1551/1648 MiB, 4B 3000/3171/3428 MiB** at 4K/8K/16K.
- The overhead over the file is a **host `token_embd` buffer** (0.20/0.40/0.50 GB mapped, 0.12–0.18 GiB resident) + KV + compute; the §30.6 estimator omits the first.
- **KV is 12/12/32 KiB per token** (192/192/512 MiB at 16K) — the spec's 0.2–0.5 GB holds; q8_0 KV saves 237 MiB and costs 23 % decode.
- **`standard` holds; `max` holds at 8K on the steady embedder number and is marginal at 16K; `slim` holds only without the LLM.**
- **`footprint` reads 17 % of RSS** (260 vs 1532 MiB): the governor must sample `resident_size`.
- **`max`-as-default is memory-feasible on ≥16 GB at 8K**, must degrade on 8 GB; the decision rests on NL fidelity.
- Throughput: pp512 **1244/544/210 t/s**, tg32 **77.9/38.6/19.1 t/s**; CPU-only 0.8B is no faster and 0.5 GB larger.
- Embedder: **774 MiB peak / ~0.20 GB steady** in `llama-embedding` (262k-vocab output buffer), 280 MiB file.

## 10. Conclusion

The soft tiers survive measurement on the M1 with one structural correction (the host token-embedding buffer and its 0.12–0.18 GB resident) and one metric correction (resident size, not footprint). `standard` is right as written; `max` is a 4.5–5.1 GB configuration at 8K and needs either an 8K default or a reranker-first degrade at 16K; `slim` is embedder-only. `max`-as-default is not ruled out by memory on a 16 GB Apple Silicon machine. Confidence high for M1, moderate for the tier totals (three components modelled), low for x86_64 and `ort`. What would change the position: an `ort` embedder point below ~0.45 GB (makes `max`@8K comfortable at ~4.7 GB), an x86_64 run showing per-thread arenas 0.2–0.3 GB higher, or a dense-model fallback replacing the hybrid (KV ×4–8, `max`@16K breaks).

## 11. Sources

**Primary — specification and model documentation**
- `docs/1-specification/codex-engine-spec-v2.6.md` §26.8 (tiers), §30.2–§30.6 (catalogue, runtime, governor), §30.9, Annex I.6 (targets, degrade order) — read 2026-12-22.
- `docs/3-implementation/20-codex-engine-implementation-research.md` §4 (memory arithmetic), §5 round 20-17, §6 R-IMPL-1.
- Qwen/Qwen3.5-0.8B, -2B, -4B model cards, huggingface.co (geometry, layers, KV heads, 262,144 ctx) — accessed 2026-12-22.
- google/embeddinggemma-2 model card (740 M total, 24 layers, 8192 ctx, 78.68 code MTEB), and ggml-org/embeddinggemma-2-GGUF — accessed 2026-12-22.
- ggml-org/Llama-macOS PR #63, "Add Qwen3.5 to model catalog" (table of params and `ctxBytes/1k`) — merged 2026-03-04.
- ggml-org/llama.cpp issue #26129 "server: expose per-device memory usage" (device/model/context/compute breakdown), PR #26130 — 2026-07.
- Llama.cpp logs produced by this item (`MTL0_Mapped`, `CPU_Mapped`, `KV buffer size`, `RS buffer size`, `compute buffer size`) — 2026-12-22, artifacts in `data/`.

**Primary — measurements**
- enescingoz/mac-llm-bench, `results/m1/base/raw/m1_8c-7g_16gb/gguf/qwen3-4b_Q4_K_M_ngl99.json`: peak RSS 2.45 GB, pp512 206.17, tg128 20.4 on M1 16 GB — run dated 2026-04-07.
- algoryunov/llm-local-inference-sheet, `docs/findings.md`: footprint 0.4 GiB vs 4.7 GiB model; llama.cpp self-breakdown authoritative; KV quant halves KV — 2026.
- asu-nextlab/slm-benchmark-tool, `docs/research/macos-child-peak-rss.md`: `phys_mem` credits file-backed pages; `ps rss` = resident; footprint excludes clean file-backed; `ru_maxrss` units — 2026.
- Liquid4All/pipette-clients `docs/methodology/peak-memory-macos.md`: `ri_phys_footprint` includes Metal allocations on unified memory; 20 ms sampling — 2026.
- nam-ruto/local-llm-memory-profiling: KV type sweep on llama.cpp vs Ollama (dense 3B), 32k f16 ~5.8 GB vs q4_0 ~3.2 GB — 2026.
- This item: `data/R1-probe.json` (17 sampler runs, 33 probe executions), `R1-rss-*.log.gz`, `R1-bench-*.log`.

**Secondary**
- klukyanov, "How much RAM does a local LLM need on a Mac? Measurements on 16 GB", dev.to, 2026-10-28: `ollama ps` 1.08 GB (Qwen3.5 0.8B), 3.43 GB (4B, 4K), 4.81 GB (4B, 32K) on M5 16 GB.
- quantized.uk, Qwen3.5 4B page, 2026-12-22: modelled 3.3 GiB at 4K (2.9 weights + 0.13 KV + 0.3 activation).
- alexey-pelykh.com, "The RSS Illusion", 2026-03-18; llmsx.org "per-model memory measurement with footprint and IOAccelerator", 2026-10-05.
- jundot/omlx issue #2725, 2026-08-16: KV estimate 4× over-counted when using total layers on Qwen3.5/3.6/3.8 hybrids.
- docs.ollama.com/api/ps (size vs size_vram fields), accessed 2026-12-22; github.com/ollama/ollama issue #19089 (ps under-reports).

## 12. Proposed change list

| Target | Change |
|---|---|
| spec §26.8 table ("Local LLM" column) | replace 0.5–1.3 GB / 1.3–2.7 GB with measured bands: 0.8B 0.75–1.0 GB, 2B 1.45–1.75 GB, 4B 2.9–3.6 GB (4K–16K, llama.cpp 1.2.0, includes the host token-embedding buffer) |
| spec §30.6 estimator | add the host-buffer term: `weights_bytes + host_buffer + runtime_arena + kv_cache(...) + tokenizer`; record `rss_warm_mb` per (ctx, backend, kv-dtype) |
| spec §30.6 sampling | name `task_info` `resident_size` / `proc_pid_rusage` `ri_resident_size` as the sampling source; forbid `phys_footprint` (reads ~17 % of RSS) |
| spec Annex I.6 `max` degrade order | reranker first when the crossing comes from context (16K), before 4B → 2B |
| spec §26.8 `slim` | state that 400–700 MB is embedder-only; "slim + 0.8B" is a 1.1–1.3 GB configuration |
| roadmap §4 | mark the arithmetic superseded; adopt `data/R1-probe.json` numbers; note KV 12/12/32 KiB per token |
| roadmap rounds 20-17 exit criterion | add the three blocked probes (x86_64 host, `ort` embedder, reranker RSS) as named blockers |
| roadmap risk row "soft tiers exceeded on 8 GB machines" | keep; add that `max`@8K is 4.5–5.1 GB and must degrade on 8 GB, and that `max`-as-default is memory-feasible only on ≥16 GB at 8K |

---

## 13. Close-out probe update — P3 (ORT embedder/reranker RSS, 2026-12-22)

The two blocked RSS points are measured (`data/closeout/P3-ort-embeddings.md`, `P3-probe.json`;
onnxruntime 1.32.0 CPU EP, 4 threads, 4 GiB of weights in scratch).

| Model (file, licence) | after load | steady median | peak | 1 inference |
|---|---|---|---|---|
| bge-small-en-v1.5 fp32 (133 MB, MIT) | 251 | 484 | 484 | 12 ms / 181 ms (32 / 512 tok) |
| bge-small-en-v1.5 int8 (34 MB, MIT) | 136 | 442 | 442 | 5.4 ms / 88 ms |
| EmbeddingGemma-2 Q8 (314 MB, Apache-2.0) | 467 → 1,062 after 1st run | 1,484 | 1,484 | 250 ms / 1,186 ms |
| Qwen3-Embedding-0.6B int8 (614 MB, Apache-2.0) | 1,091 | 1,913 | 1,913 | 54 ms / 1,575 ms |
| bge-reranker-v2-m3 int8 (570 MB, Apache-2.0) | 1,679 | 1,689 | 1,696 | 933 ms per 10 cands |
| bge-reranker-v2-m3 fp32 (2.27 GB, Apache-2.0) | 1,592 | 1,785 | 1,785 | 2,521 ms per 10 cands |

Tokenizer alone: 35 MiB (30k vocab) vs **353 / 382 / 150 MiB** for the 250k / 262k / 152k-vocab
tokenizers the LLMs use — the spec's "tokenizer 0.05 GB" is right only for the small vocabularies.

**Consequences (measured components; sums modeled on §5's LLM numbers).**
- `standard` holds **only at its ceiling** and only with a *small int8* embedder (bge-small int8
  after load 136 MiB): 2B@8K 2.27 → **2.19** (after load) / **2.51** (peak, at the 2.5 bound).
  With EmbeddingGemma-2 Q8 it is **3.60 GB** and fails.
- `max` (4–5 GB) **does not hold** with the 4B@8K plus EmbeddingGemma-2 Q8 plus the int8
  reranker as composed: **7.07 GB** (LLM 3.15 + eg2 1.56 + reranker 1.78 + rest). It holds only
  at **4.20 GB** (4B@8K, small embedder, reranker off), **4.28 GB** (2B@8K, small embedder,
  reranker on), or 4.47 GB (4B@16K, small embedder, no reranker).
- The reranker is charged 0.60 GB in Annex I.6 but measures **1.70 GB** peak (2.8×); the embedder
  0.22 vs 0.46 peak (2.1×); EmbeddingGemma-2 0.77 vs 1.49 (1.9×). The measured ORT embedder is
  also *larger* than the llama.cpp one (eg2 Q8: 1,484 MiB ORT peak vs 774 MiB `llama-embedding`
  peak, 200 steady).
- **CoreML EP** is available and opt-in; for bge-small fp32 it is slower than CPU (253 ms vs 181
  ms per 512-token doc; `ALL` 334.7, `CPUOnly` 253.8, `CPUAndGPU` 270.1), for the int8 reranker it
  is catastrophic (52.5 s per rerank, peak 5.1 GB), and EmbeddingGemma-2 / Qwen3-Embedding
  **fail** under CoreML (`coreml_execution_provider.cc:226` rejects zero-element inputs). ORT has
  no MPS EP in this wheel; CoreML is the only Apple-GPU path and it loses here.
- Node partition under CoreML is partial (bge-small 74 CoreML / 222–347 CPU nodes), and the RSS
  blow-up is per-shape compilation (615 MiB after load → 4.2 GB warm → 5.9 GB peak).

**What this changes**: §30.6's tier compositions need a measured embedder, reranker and tokenizer
term; `standard` requires the small int8 embedder; `max` either raises its bound to ~7 GB or ships
as the 2B composition with a small embedder; the reranker stays lazy; CoreML is not the embedder
default on this host (CPU EP wins on latency and RSS).

---

## 14. Close-out probe update — P7 (M1 acceleration, 2026-12-22)

`data/closeout/P7-m1-acceleration.md` (0.8B, n=200, greedy, 4 threads, ctx 4096; host under load):

| Path | n_gpu | ttft | ms/token (median) | peak RSS | note |
|---|---|---|---|---|---|
| llama.cpp CLI 1.2.0 | Metal (24/24 layers) | 87 ms | 36.3 (best 19.3) | **764 MiB** | best case 1.6× CPU best; `llama-bench` 21.1 tok/s |
| llama.cpp CLI | CPU | 73 ms | 35.3 | 1,259 MiB | stable; `llama-bench` 27.7–28.7 tok/s |
| `llama-cpp-2` 0.1.161 static | Metal | 103.5 ms | 44.6 (best 16.5) | 746 MiB | ~18 % slower than Homebrew (vendor skew: 0.6.0-dev vs 1.2.0) |
| `llama-cpp-2` static | CPU | 63.6 ms | 34.7 | 1,242 MiB | Metal backend still inits (57–65 ms) |
| MLX `stream_generate` (4-bit MLX model) | MLX GPU | 59–66 ms warm | **24.4–28.4** | 844 MiB | fastest measured; load 1.5–2.0 s; different format |
| PyTorch 2.16 MPS (2048³ matmul) | MPS | — | 347–1,171 GFLOPS vs CPU 589–750 | — | MPS present, no win |
| ORT CPU / CoreML (P3) | 0 / CoreML | — | 88 / 1,186 / 933 ms | 442 / 1,484 / 1,696 MiB | CoreML 1.4–3× (embed), 28–56× (rerank) slower |

Embeddings via `llama-embedding` on embeddinggemma-2 Q8 (794 tok): Metal 2.26 s wall / 1.06 s
encode, 787 MiB vs CPU 3.83 s / 2.55 s, 1,026 MiB; cosine 0.9999 Metal vs CPU.
Fixed costs: new static binary pays **9.0–10.0 s** Metal pipeline compile once (warm 57–125 ms);
MLX no compile, 1.5–2.0 s load; MPS first kernel 0.21–0.27 s.

**Verdicts.** Decoders: Metal default, but **one GPU tenant** — under contention Metal loses to
CPU (36–54 vs 35 ms/tok); train on the GPU or decode, not both. Embedders: ORT CPU EP (CoreML is
not a path); llama.cpp-Metal is the faster encoder but splits the engine. Rerankers: ORT CPU EP
only. Training: MLX on the GPU. `llama-embedding` on Qwen3.5-0.8B is unusable (5.7–7.3 GB RSS,
one Metal abort).


