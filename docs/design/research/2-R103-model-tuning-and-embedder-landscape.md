# 2-R103 — Process model tuning, and the embedder / reranker landscape (licences included)

**Date:** 2027-01-01 · **Status:** draft (owner review) · **Related:** 2-R102 (landscape), §30.3–§30.4
(model dir), §30.16–§30.17 (tuner, serving), M3.5 DoR (part 2 measured runs), `crates/codex-models`
(`bench.rs`, `domain.rs`), ORD-209 (T213 — the tuning feature), ORD-210–213 (the evaluations)

**Research question.** (a) Which runtime knobs exist in 2026 for the engines we run (llama.cpp,
MLX, ONNX Runtime) and what do the 2026 auto-tuners do — so that codex can ship **process model
tuning**: host attributes in → the best knob set out, with fallbacks and failsafes, on *any*
machine; (b) which embedders and rerankers are credible in 2026 and which licences allow
adoption (Jina's CC-BY-NC is a hard stop for shipping — we still want to measure).

Fan-out 2027-01-01: four research-mode queries (llama.cpp tuning knobs; embedding models 2026 +
licences; reranker models 2026 + licences; auto-tuning LLM inference) across exa/tavily/brave,
20 results each. Published evidence only.

## 1. llama.cpp in 2026 — the defaults moved, so the tuner's job moved

Several 2026 sources (openclawdc, Tokios, howquant, a YouTube walkthrough) agree on the same
change: since late 2025 llama.cpp **auto-tunes the big two** —

| knob | 2026 default | what it means for tuning |
|---|---|---|
| `-ngl` / `--gpu-layers` | `auto` (was 0; the "`-ngl 99`" advice is obsolete) | the tuner only sets it when `--fit` cannot decide |
| `--fit` | `on`, `--fit-target 1024` MiB margin, `--fit-ctx 4096` | auto-sizes GPU offload and context to free VRAM; `llama-fit-params` prints what it would pick |
| `-fa` / `--flash-attn` | `auto` (on where supported) | the single highest-impact speed flag; the tuner A/Bs it where a backend is picky |
| `-c` / `--ctx-size` | `0` = the model's own context | context is a *performance parameter*: a bigger window costs KV memory and long-context OOMs |
| `-np` | `auto` | concurrent slots |
| `--jinja`, continuous batching | on | — |

**What still needs a decision (the tuner's dimensions)**: context size (`-c`) and the **KV cache
quantisation** (`-ctk`/`-ctv` `f16|q8_0|q4_0`; quantised V requires flash-attention — a hard
compatibility the tuner must encode as a constraint); micro-batch `-ub` and batch `-b`; CPU
threads `-t`/`-tb` (physical cores, not hyperthreads; memory-bound work); `--load-mode`
(`mmap|mlock|dio` — `--no-mmap`/`--mlock` were folded into it); MoE placement (`--n-cpu-moe`,
`-ot` per-tensor overrides — the 35B-A3B case); split mode `-sm`/`-ts` (multi-GPU, not us);
speculative decoding (`--spec-type ngram-simple`, draft model); `--prio`, `--cpu-strict`.
Hardware notes from the guides: Apple Silicon = full offload, flash attention, threads =
physical cores; CPU-only = `--no-mmap`/`--load-mode`, Q4_K_M or lower; memory-bandwidth bound
for decode, compute-bound for prefill (`pp` vs `tg` in `llama-bench`).

## 2. What the 2026 auto-tuners do (the design lessons to steal)

Eight projects and one paper, all doing a version of the same loop: **nextscript/Auto-Tuner**
(hardware detect, GGUF scan, auto-picks ctx/KV/offload/threads/batch to fit free RAM/VRAM,
multi-GPU waterfall), **bigattichouse/llama-optimize** (statistically designed experiments —
Taguchi + Morris — instead of brute force; outputs fastest-usable / balanced / max-context +
the speed-vs-context Pareto frontier; crash-safe), **barebonescyber/llamatune** (measures
defaults first, discovers placement boundaries, confirms gains **against measured noise**,
writes reproducible evidence), **troehrig/llama-cpp-autotune** (bounded combinations, survives
candidate failures, explicit limitations, adaptive pipeline from cheap to expensive checks),
**ianzepp/llama-gguf-tune** (scan → bench → server-eval → drill → profile → promote wrapper),
**SleezyBear/InferenceOS** (GQA-aware KV estimator checked against actual allocation within 5 %,
placement search, keeps the old setup unless an improvement is demonstrated),
**tonbistudio/llamacpp-autotune** (one knob → measure → keep if gain > noise; the noise problem:
power/thermal clocking), **SID-Devu/isat-tuner** (Bayesian optimisation, Pareto, thermal-aware;
ONNX), **tanavc1/local-llm-autotune** (MLX routing), and **LaTune** (WWW 2026): parameter
sensitivity + **knowledge transfer from historical data** + two-stage optimisation — i.e. reuse
profiles across similar machines.

**The consensus contract** (what "process model tuning" must be, per these lessons):
1. **Host facts in** — CPU model/cores, RAM, GPU + free VRAM/unified memory, OS, disk, memory
   bandwidth; **model facts** — GGUF layers, KV heads, quant, file size (read the GGUF header,
   not a guess); **engine facts** — binary, version, `--help` capabilities (flags move between
   builds).
2. **Feasibility first** — probe whether the model loads at all (free-memory estimate from the
   KV formula, checked against the real allocation), then measure.
3. **Defaults measured, not assumed**; then **one knob at a time**, gains only when above the
   measured noise (repetitions, warmup, spread); failures of a candidate are expected and
   survived (crash-safe).
4. **A Pareto set, not one answer** — fastest usable, balanced, max-context — with the speed-vs-
   context frontier recorded.
5. **Knob set + fallbacks + failsafes**: each profile carries the next-best candidate for each
   knob (e.g. ctx halved, KV `q8_0` → `f16`, ngl −4 layers) so a failed start at run time falls
   back automatically instead of failing the job.
6. **Profile cache keyed by (host fingerprint, model hash, engine version)** — transferable
   (LaTune's knowledge transfer), re-validated when any part of the key changes.
7. **Evidence**: every measurement written (JSON + markdown), the chosen flags reproducible.

## 3. The other engines

- **MLX** (Apple Silicon): graph-fused, ~3× fewer Metal dispatches than llama.cpp at batch 1;
  knobs are fewer (dtype/quant, wired-memory limit via `sysctl iogpu.wired_limit_mb`, KV cache,
  prompt cache). Our host: M1, 16 GB, `iogpu.wired_limit_mb = 13824` (13.5 GB) — a 13.4 GB
  35B-IQ2_S model fits only at the edge; the tuner must treat "does not fit" as a first-class
  outcome (fallback: smaller model / CPU MoE offload via `--n-cpu-moe`).
- **ONNX Runtime** (the embedder side, `ort` in `codex-models`): intra/inter-op threads, graph
  optimisation level, execution providers (CoreML on macOS, CPU); small search space, tunable.

## 4. Embedders and rerankers in 2026 — and the licence line

**Embedders** (open weights; licences as reported by the 2026 round-ups — *verify on the model
card before adopting*):

| model | size | MTEB-ish | licence | note |
|---|---|---|---|---|
| Qwen3-Embedding 0.6B / 4B / 8B | 0.6–8B | 64.3 / 68.1 / 68.8 (eng v2 avg) | **Apache 2.0** (one source says "Tongyi custom commercial" — check the card) | 32K context, MRL, 100+ languages; the default private-RAG pick |
| Microsoft Harrier-OSS-v1 (27B) | 27B | 74.3 MMTEB v2 | **MIT** | Mar 2026; big |
| EmbeddingGemma 2 | 270M | strong small | Apache 2.0 (moved) | on-device |
| BGE-M3 | 568M | 63.2 | **MIT** | multilingual, hybrid (dense+sparse), 8K |
| Nomic Embed Text v2 | 137M | 61.4 | Apache 2.0 | auditable, MRL |
| multilingual-e5-large | 0.6B | 60.3 | MIT | baseline |
| gte-Qwen2-1.5B / KaLM-Embedding-Gemma3-12B | 1.5B / 12B | 61.6 / 72.3 | Apache 2.0 / KaLM | alternatives |
| **Jina v3 / v4 / v5 (text, omni)** | 0.6B–1.6B | v5-text-small 71.7 MTEB v2 | **CC-BY-NC-4.0** | free for non-commercial only; commercial needs an Elastic licence — **hard stop for adoption, measurable** |

**Rerankers**:

| model | size | licence | note |
|---|---|---|---|
| Qwen3-Reranker 0.6B/4B/8B | 0.6–8B | **Apache 2.0** | top open reranker 2026; 32K ctx, 100+ languages |
| bge-reranker-v2-m3 | 568M | **Apache 2.0** (some sources say MIT) | the CPU-friendly baseline, most downloaded |
| mxbai-rerank v2 (base/large) | 0.5–1.5B | Apache 2.0 | RL-tuned, multilingual |
| gte-multilingual-reranker-base | 306M | Apache 2.0 | small multilingual |
| hs-rerank-1 | 114M | MIT | int8 ONNX CPU option |
| ColBERTv2 | — | MIT | late interaction; more storage |
| **Jina Reranker v2 / v3 / v3.5** | 0.6B | **CC-BY-NC-4.0** | listwise, long context; non-commercial weights — **hard stop, measurable** |

**Reading the numbers**: vendor tables are not comparable (different datasets, candidate pools,
metrics); MTEB v1 is English-heavy; the 2026 guidance is unanimous — shortlist on licence and
size, then **measure recall@k / MRR on our own labelled queries** with our own corpus.

## 5. What this means for codex

1. **`codex models tune` (process model tuning, ORD-209)** — the feature: host + model + engine
   facts → `profile` (knobs) with Pareto alternatives and per-knob fallbacks, cached and
   transferable; `models serve|run` read the profile for the current fingerprint; a failed start
   falls back along the chain, never crashes the job.
2. **The evaluation programme** (ORD-210–213): M3.5 part 2 measured runs; the Qwen4-35B
   assessment from `/Volumes/ext/models/qwen4-35b` (with the wired-memory limit in mind — ask
   the owner to raise `iogpu.wired_limit_mb` if the probe needs it); embedders and rerankers
   measured on our corpus — the licence-clear candidates (Qwen3, BGE-M3, EmbeddingGemma 2,
   Nomic, bge-reranker-v2-m3, Qwen3-Reranker, mxbai) **for adoption**, the CC-BY-NC ones (Jina
   v3/v4/v5, Jina Reranker v2/v3.5) **for measurement only**, clearly labelled; `MODEL_CAPS`
   probes (tools, grammar, context, throughput).
3. **The stance**: a model that fails to run for a resolvable reason is retried with the tuner
   (feasibility → fallback chain) before it is called a failure; the record says which knob and
   which fallback were tried.

## 6. Gaps
- Several licence facts disagree across round-ups (Qwen3-Embedding Apache vs "custom"; BGE
  reranker Apache vs MIT) — the model card wins; the eval orders check the card and record it.
- No host measurement here (published evidence only); the numbers (MTEB, star counts, default
  flags) are the sources' own.
- The 2026 flag names (`--load-mode`, `--fit`, `-fa auto`) were reported by several secondary
  sources; `llama-server --help` of the installed build is the authority the tuner reads.

## 7. Sources (accessed 2027-01-01)
- BSWEN, "How to Optimize llama.cpp for Maximum Inference Speed in 2026" (2026-03-15);
  codeloopback.dev "Tuning llama.cpp"; bigiron.cc CPU-only guide (2026-05-24); Tokios
  "Optimize llama.cpp" (2026-12-18); howquant.dev llama.cpp options (2026-08-10); openclawdc
  "llama.cpp Flags (2026)" (flag defaults moved); llama.cpp tools/cli + tools/llama-bench READMEs.
- Auto-tuners: github.com/nextscript/Auto-Tuner; bigattichouse/llama-optimize;
  barebonescyber/llamatune; troehrig/llama-cpp-autotune; ianzepp/llama-gguf-tune;
  SleezyBear/InferenceOS; tonbistudio/llamacpp-autotune; SID-Devu/isat-tuner; LaTune, WWW 2026
  (doi 10.1145/3774904.3792382).
- Engines: macgpu.com MetalRT vs MLX vs llama.cpp (2026-04-02); macstripe MLX vs llama.cpp;
  edgeaistack.ai runtime stack 2026; tensorfoundry LLM inference servers compared 2026.
- Embedders: presenc.ai open-weight embeddings 2026-05; surrealdb.com comparison (2026-12-07);
  ailog.fr (2026-04-21 + Jul 2026 update); premai.io (2026-03-17); theaiengineering.com
  (2026-11-19); embeddingstack.com licence table; ayautomate (2026-09-19).
- Rerankers: reranker.uk compare-rerankers (2026-11-29) + /models/ (2026-12); recal.so
  (2026-08-01); presenc.ai rerankers 2026-05; vaquill.ai licence traps (2026-12-10);
  balazscsorba.com cross-encoders (2026-09-30); xerj.org comparisons (2026-12-11).

## 8. Measured results (2027-01-01) — answers to this report's §4

The orders this report fed ran on our frozen set (`eval/embed/`: 531 docs, 212 queries, sha256
`MANIFEST.json`) and our coding gate (`eval/coding/GATE.md`, 16 tasks). Full tables:
`docs/implementation/plans/M3.5-PART2-RESULTS.md`, `EMBEDDERS-RESULTS.md`,
`RERANKERS-RESULTS.md`, `QWEN4-35B-RESULTS.md`, `EVAL-LANDSCAPE-2027.md`.

**LLMs** (Apple M1, 16 GB unified; llama.cpp; tuner = llama-bench quick):

| model | quant | tok/s @4K / 8K ctx | coding gate (16 tasks) |
|---|---|---|---:|
| Qwen3.5-2B | Q4_K_M | 180.5 / 179.2 | FAIL 0.375 |
| Qwen3.5-4B | Q4_K_M | 87.3 / 85.9 | subset T01/T08/T12 → 0.0875 over the 16-task set |
| Qwen4-35B-A3B (ISTA-DASLab GSQ-RCO IQ2_S + n-gram Q8_0) | IQ2_S | 52.2 / 51.7 | FAIL 0.65 (tool_call_validity 0.4375 weakest) |

**Embedders** (dense R@10 / nDCG@10 | hybrid R@10 / nDCG@10): incumbent bge-small-en-v1.5
0.4739/0.4450 | 0.7661/0.7708; **Qwen3-Embedding 0.6B 0.6199/0.5801 | 0.8051/0.8141 — pick
(Apache-2.0)**; EmbeddingGemma 2 270M 0.5499/0.4973 | 0.8051/0.8085 — fallback (Apache-2.0);
EmbeddingGemma 300M 0.5127/0.4644 | 0.7939/0.8115; Jina v5 nano 0.2804/0.2639 | 0.7220/0.5847
(CC-BY-NC, measure-only). Second wave (Qwen3-Embedding 4B, Harrier-OSS-v1-0.6b, BGE-M3,
e5-large, gte-Qwen2-1.5B, KaLM mini, Nomic v2 MoE, voyage-4-nano, mxbai-large, Granite 97m-r2,
Arctic-L v2, plus a pooling-mode test): table in `EMBEDDERS-RESULTS.md` §wave-2.
Levers: query-prefix off −15.4 pp (qwen3); MRL 512/256 dims 0.5759/0.5287; c2048 chunk hybrid
0.8043/0.8226; hybrid hurts multilingual (qwen3 0.7072 → 0.5156).

**Rerankers** (top-50 docs, 512-char best-chunk passages, qwen3-reranker-0.6b Q8_0):
on the Qwen3-Embedding 0.6B list nDCG@10 0.5801 → **0.6235** (+4.3 pp), MRR 0.6883 → 0.7767
(+8.8 pp); on the incumbent bge-small list nDCG@10 0.4451 → 0.5697 (+12.5 pp) — the reranked
cheap list is still below the Qwen3 two-stage. ms-marco-MiniLM-L6-v2 through the llama.cpp
rank-pooling rerank endpoint **degraded** every list (hybrid nDCG 0.8148 → 0.2858): BERT
classifier-head cross-encoders need a different serving path.

**Licence line confirmed on the cards**: adoption-eligible = Apache-2.0 (Qwen3-Embedding 0.6B,
EmbeddingGemma 2 270M, Qwen3-Reranker 0.6B, gte-reranker-modernbert-base as next fallback
candidate); CC-BY-NC models measured and never shipped. **Enlistment ledger** of candidates that
should work but were not run: `EVAL-LANDSCAPE-2027.md` §5 (gemma-4-E2B/E4B, Qwen3.5-9B,
Qwen3.6-35B-A3B, pplx-embed-v2-late-9b, gte-reranker-modernbert-base, zerank-2, ...).

## 9. Embedder deep dive — owner order (2027-01-01, ORD-217 / T221)

**Owner order, verbatim:** "for the best embedders, let's say the ones that perform similarly, in
top class ranks, the voyage the qwen and all the top performers only! And do a much more thorough
evaluation, more metrics more exercises, more embeddings, more substantiated evaluation,
diversities according to potential and possible inputs that can be embedded across the whole
universe, semantic interoperability tests, as many things as you can devise, look up on the
internet to complement your knowledge to run this if you are not entirely sure or can benefit, I
really want them thoroughly experimented and tested across the board. Pass this order as mine to
the researcher thread I asked explicitly and inform and report the results all of them to the
researcher thread."

Done under that order (harness `eval/embed/deep/`, full tables in
`docs/implementation/plans/EMBEDDER-DEEPDIVE-RESULTS.md`, record D0368):

- **Top class only**: voyage-4-nano, Qwen3-Embedding 0.6B, bge-m3, gte-Qwen2-1.5B,
  EmbeddingGemma 2 270M, multilingual-e5-large, Nomic Embed Text v2 MoE (last two at 384-char /
  512-token granularity).
- **MTEB/MMTEB-inspired battery** (taxonomy web-checked: retrieval, reranking, STS, classification,
  clustering, pair classification, bitext mining; long-document, instruction-following, code):
  * extended retrieval (R@1/5/10/20/50/100, P@10, MRR@100, MAP@100, nDCG@10/100) — best at
    1024-char chunks: **voyage-4-nano** (R@10 0.6705, nDCG@10 0.6085, nDCG@100 0.6760, MAP@100
    0.4741, MRR 0.7142); Qwen3-Embedding 0.6B 0.6199/0.5799; gte-Qwen2-1.5B 0.6204/0.5584; bge-m3
    0.6021/0.5448; EmbeddingGemma 2 0.5499/0.4973; at 384-char chunks e5-large 0.6832/0.6541 and
    nomic-v2-moe 0.6796/0.6421 (not directly comparable — finer granularity);
  * semantic similarity (STS-like): AUC rel-vs-non 0.871 (voyage), 0.867 (qwen3), 0.852 (nomic),
    0.828 (bge-m3), 0.796 (gte), 0.768 (e5), 0.754 (embeddinggemma); Spearman ρ of cosine vs grade
    0.09–0.52;
  * classification (k-NN 5-fold over doc categories): gte 0.60, embeddinggemma 0.55, voyage 0.55,
    nomic 0.52, qwen3 0.39, bge-m3 0.35, e5 0.31;
  * clustering (k-means purity/NMI): e5 0.56/0.21, embeddinggemma 0.55/0.21, gte 0.54/0.19,
    nomic 0.51/0.20, voyage 0.49/0.18, bge-m3 0.46/0.19, qwen3 0.43/0.08;
  * pair classification (same-doc vs cross-doc chunk pairs, AUC): qwen3 0.909, voyage 0.853,
    gte 0.806, e5 0.805, bge-m3 0.797, embeddinggemma 0.760, nomic 0.730;
  * reranking (BM25 top-50 re-ranked by cosine): BM25 baseline nDCG@10 0.807; only e5 (0.809) and
    nomic (0.792) hold; the rest hurt — RRF fusion beats bi-encoder re-ranking of BM25;
  * long-document pooling: best-chunk ("max") beats document mean by 6–18 pp for every model;
  * dimension truncation: at 256 dims voyage still 0.616/0.569; nomic 0.657/0.626; e5 0.603/0.579;
  * calibration: Cohen's d (rel vs non-rel cosine) voyage 1.63, qwen3 1.53, nomic 1.49, bge-m3
    1.35, gte 1.21, e5 1.10, embeddinggemma 1.01;
  * input-diversity slices: code-fence docs 0.84–0.92, tables 0.66–0.82, long docs 0.51–0.65
    (hardest), short docs 0.73–0.75;
  * **semantic interoperability**: same-model control = R@10; cross-model query→doc dot products
    0.03–0.11 for most pairs; the only partial alignment is bge-m3→e5-large 0.549 (e5→bge-m3
    0.370) — embeddings are per-model artifacts and an index must be queried by its own model.
    Dimension mismatch (voyage 2048, gte 1536 vs 1024/768) makes cross-use impossible outright;
  * robustness + multilingual probes (`robust_queries.py`, 32 new multilingual queries FR/DE/ES/IT/
    PT/NL/RU/ZH, `eval/embed/deep/MANIFEST.json`): results appended in EMBEDDER-DEEPDIVE-RESULTS.md
    §12–§13.

## 10. Engines alongside the model — Strata and Splash (owner request, 2027-01-02; web checked)

The owner asked for the LLM evaluation to include the **engine** with the model on Qwen4-35B-A3B
and Inkling-2-Mini, with knob tuning and thinking modes. Two 2026 engines target the same
problem llama.cpp solves with `-ot` (MoE experts larger than VRAM); both were read on the web
before listing them (sources below).

- **Strata LLM** (`github.com/Niko1221/Strata`, `stratallm.org`; MIT). Published per-model packs
  (Qwen4-35B-A3B Compact 11.49 GB / Balanced 22.64 GB / Ultra 28.08 GB; Inkling-2-Mini packs),
  NVIDIA / AMD / Intel Arc / Apple Silicon, automatic `TP=2`, MTP / DFlash-2 drafter on by
  default, Vision, optional Loop (2 steps) adapter, Desktop app. v0.2.49 published 2027-01-01.
  Third-party measurements: on an RTX 3060 12 GB Strata ~36 tok/s vs llama.cpp ~32 with expert
  offload (Qwen3.6-35B-A3B), but llama.cpp faster when the model fits VRAM (148 vs 100 tok/s on an
  RTX 3090) and ahead at ~35K context (27 vs 12 tok/s); on a MacBook Pro on the same
  Inkling-2-Mini file Strata 1.5× faster than llama.cpp; heavy host RAM (62 GB while running a
  Qwen3.8 IQ3_S).
- **Splash** (`github.com/incoai/splash`, Apple silicon-first, open source; Homebrew CLI,
  `brew install incoai/tap/splash`; releases to 1.8.0, 2026-12-29). "Built around the model":
  per-model tuning, thinking budgets / `reasoning_effort` (Inkling-2-Mini reasons unless
  budgeted; a 1.8.0 fix brought 9 of 13 hard prompts that had hit the 8192-token output limit
  within budget), automatic DFlash2 draft, 4-bit KV. Vendor figures: 210 tok/s on Qwen3.6-35B-A3B
  on a 48 GB M5 Pro, 32K cached reopen 123 ms, 4 concurrent 357 tok/s combined.
- **Against our host** (M1 16 GB, 15 GB wired limit): both models exceed comfortable VRAM, so the
  value is expert streaming from RAM/SSD; Splash is the Darwin-native path (Apple silicon first,
  same hook as our Metal posture), Strata the cross-platform one.
- **Plan (T220 / ORD-216 §8)**: same models, same way — tuner, speed at 4K/8K, memory, coding
  gate, thinking on/off + budget, headless CLI/server usability — beside llama.cpp v1.3.0 full
  build, adopted on the measured Pareto profile, not on vendor claims. A Desktop-app-only engine
  cannot enter the codex engine slot (recorded).

Sources (accessed 2027-01-02): github.com/Niko1221/Strata and its releases; stratallm.org;
localllmadvisor.com/guides/strata-vs-llamacpp.html; atomic.chat/blog/guides/
strata-llm-inference-engine; fitinram.com Qwen4-35B-A3B engines guide; github.com/incoai/splash
(README, releases 1.8.0, docs/models.md); inco.ai/blog/splash.

