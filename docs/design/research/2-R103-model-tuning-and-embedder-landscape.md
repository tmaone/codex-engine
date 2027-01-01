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
