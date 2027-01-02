# EVAL-LANDSCAPE-2027 — deep research sweep (owner directive 2027-01-01)

The owner's directive: search exhaustively for the best models that fit our tasks — the 2–4B
class and the 35B-MoE class we adopted, embedders better than Qwen3-Embedding 0.6B, and
rerankers — measure what we can run, enlist what should work in principle though we cannot run
it, and report all findings. This is the sweep behind ORD-212 (T216), ORD-214 (T218) and the
T218 extension (second-wave embedders, the Qwen4-35B unblocking, the llama.cpp upgrade).

Method: Hugging Face API on 2027-01-01 (`/api/models` with `sort=trendingScore|downloads`,
`full=true`; `cardData.license`, `lastModified`, `safetensors.total`, `config.json` for context;
repo trees for GGUF availability), using the owner's HF token. Download counts are a relevance
proxy, not a quality claim. Licence names are the card's own `license` / `license_name` field.

## 1. LLMs — the 2–4B class (the tasks' parse/companion/coding tier)

| candidate | HF id | licence | size (safetensors) | context | GGUF | on this host | measured |
|---|---|---|---:|---:|---|---|---|
| Qwen3.5-2B (adopted) | `Qwen/Qwen3.5-2B` | apache-2.0 | ~1.3 GB Q4_K_M | 262K | yes | runs | tuner 180.5 tok/s; gate 0.375 FAIL (T214) |
| Qwen3.5-4B (candidate) | `Qwen/Qwen3.5-4B` | apache-2.0 | 2.6 GB Q4_K_M | 262K | yes | runs | tuner 87.3 tok/s; gate subset 0.0875 (T215) |
| **gemma-4-E2B-it** | `google/gemma-4-E2B-it` | **apache-2.0** | 5.1 GB bf16 | 131K | unsloth GGUF | runnable (Q4/Q8) | not yet — **wave-3 candidate** |
| **gemma-4-E4B-it** | `google/gemma-4-E4B-it` | **apache-2.0** | 8.0 GB bf16 | 131K | unsloth GGUF | runnable (Q4/Q5) | not yet — **wave-3 candidate** |
| Qwen3.5-9B | `Qwen/Qwen3.5-9B` | apache-2.0 | 9.65 GB bf16 | 262K | unsloth GGUF | runnable at Q4 (~5.5 GB) | not yet |
| LFM2.5-1.2B-Instruct | `LiquidAI/LFM2.5-1.2B-Instruct` | (card) | ~1.2B | — | bartowski GGUF | runnable | not yet |
| SmolLM3-3B | `HuggingFaceTB/SmolLM3-3B` | (card) | 3B | — | ggml-org GGUF | runnable | not yet |
| MiniCPM4-0.5B / 4.1-8B | `openbmb/MiniCPM4-0.5B`, `openbmb/MiniCPM4.1-8B` | (card) | 0.5B / 8B | — | GGUF exists | runnable | not yet |
| Nemotron-3-Nano-4B | `unsloth/NVIDIA-Nemotron-3-Nano-4B-GGUF` | (card) | 4B | — | yes | runnable | not yet |

## 2. LLMs — the 35B-class MoE (the heavy tier)

| candidate | HF id | licence | weights | context | on this host | state |
|---|---|---|---:|---:|---|---|
| **Qwen4-35B-A3B (adopted)** | `Qwen/Qwen4-35B-A3B` | apache-2.0 | 35B total / 3B active, 256 experts, 40 layers; ckpt 56.8 GB bf16 | 1,048,576 (1M) | **runs** via the ISTA GSQ-RCO IQ2_S build (13.39 GB; on-GPU 11.88 GB; embedding 1.02 GB in RAM; n-gram table on SSD) — unblocked today (the `-00002` file is the n-gram table, see §6) | **measured in this order** |
| Qwen3.6-35B-A3B | `Qwen/Qwen3.6-35B-A3B` | apache-2.0 | 35B/3B, 256 experts, 40 layers; ckpt 36 GB bf16 | 262,144 | unsloth GGUF — Q3/Q4 quant fits 16 GB | not measured — **enlist candidate strong** |
| Qwen3.6-27B | `Qwen/Qwen3.6-27B` | apache-2.0 | 27B dense | — | Q4 (~16 GB) too tight on 16 GB; Q3 possible | enlist only |
| gemma-4-26B-A4B-it | `google/gemma-4-26B-A4B-it` | apache-2.0 | 26B-A4B MoE; 25.8 GB bf16 | — | Q3/Q4 quant edge of 16 GB | enlist candidate |
| gemma-4-31B-it | `google/gemma-4-31B-it` | apache-2.0 | 31B; | — | Q3 only | enlist only |
| Nemotron-3-Nano-30B-A3B | `nvidia/NVIDIA-Nemotron-3-Nano-30B-A3B-BF16` | (card) | 30B-A3B; unsloth GGUF | — | Q3/Q4 fits | enlist candidate |
| **Inkling-2-Mini (owner request)** | `thinkingmachines/Inkling-2-Mini` | **apache-2.0** | 26.4B total / 3.4B active (5.4B effective), 24 layers with the middle 12 run three times (looped MoE), 128 routed experts / 8 active, 1M ctx, multimodal | 1,048,576 | **runs** via the ISTA-DASLab GSQ-RCO single-file GGUFs (IQ2_S 8.98 GB, Q2_K_XL 9.79, IQ3_XXS 10.61, **IQ3_S 11.43 GB** recommended, 99.2% of base on their bench; on-GPU 10.50 GB + embedding 0.93 GB in RAM); llama.cpp ≥ b12611 | **measured in this order (see below)** |

The Vienna lab's builds (ISTA-DASLab, `Qwen4-35B-A3B-GSQ-RCO-GGUF`, apache-2.0, 8.9M
downloads): eight builds — IQ2_S (2.75 bpw, 13.39 GB), Q2_K_XL (3.00, 14.46), IQ3_XXS (3.25,
15.54), IQ3_S (3.50, 16.61), Q3_K_XXS (3.00, 14.46), Q3_K (3.50, 16.61, recommended by the card),
Q3_K_XL (4.00, 18.77), Q4_K_S (4.50, 20.92). The card's own benchmark plots compare them on
AIME25/GPQA-diamond/LiveCodeBench v6/Terminal-Bench 2.1/DeepSWE 1.1 and state no meaningful
difference between Q3_K and Q3_K_XL/Q4_K_S. On the 16 GB host only IQ2_S (13.39 GB) and
Q2_K_XL (14.46 GB) fit fully in VRAM; IQ3_XXS (15.54) is at the wired limit.

## 3. Embedders — the 2027 field

Measured in T216 + the T218 second wave (details in `EMBEDDERS-RESULTS.md`): bge-small-en-v1.5
(incumbent, MIT), Qwen3-Embedding 0.6B (Apache-2.0, pick), EmbeddingGemma 2 270M (Apache-2.0),
EmbeddingGemma 300M (Gemma Terms), Jina v5 nano (CC-BY-NC), plus the wave-2 set: Harrier-OSS-v1
0.6b (MIT), BGE-M3 (MIT), multilingual-e5-large (MIT), gte-Qwen2-1.5B-instruct (Apache-2.0),
KaLM-embedding-mini-instruct-v1.5 (MIT), Nomic Embed Text v2 MoE (Apache-2.0), voyage-4-nano
(Apache-2.0), mxbai-embed-large-v1 (Apache-2.0), Granite 97M r2 (Apache-2.0), Snowflake Arctic
Embed L v2.0 (Apache-2.0), Qwen3-Embedding 4B (Apache-2.0).

New in 2026/2027 (from the HF sweep, not yet measured):

| candidate | HF id | licence | size | note |
|---|---|---|---:|---|
| EmbeddingGemma-biomed | `google/embeddinggemma-biomed` | (card) | — | domain (biomedical), 2026-12-17 |
| Bilge-embedding-1B | `BILGEM-AI/Bilge-embedding-1B` | `other` = bilge-community-1.0 (gated auto) | 1.27 GB | Turkish-focused community licence — check terms before adoption |
| Param2-Embedding-1.4B | `bharatgenai/Param2-Embedding-1.4B` | apache-2.0 (gated auto) | 1.42 GB | Indic-focused |
| WeMM-Embedding-Omni-0.9B | `tencent/WeMM-Embedding-Omni-0.9B` | apache-2.0 | 0.96 GB | omnimodal (text+vision) |
| pplx-embed-v2-late-9b | `perplexity-ai/pplx-embed-v2-late-9b` | **mit** | 8.39 GB | 9B embedder, late interaction; too big for 16 GB full-GPU at Q8 — Q4 fits |
| granite-embedding-small-english-r2 | `ibm-granite/granite-embedding-small-english-r2` | apache-2.0 | 47.7M params | tiny, 9.1M downloads — cheap fast tier candidate |
| Qwen3-VL-Embedding-8B | `Qwen/Qwen3-VL-Embedding-8B` (GGUFs via mradermacher) | apache-2.0 | 8B | multimodal |
| Qwen3-Embedding 8B | `Qwen/Qwen3-Embedding-8B` | apache-2.0 | 7.57 GB | the strong text-only size; Q4 (~5 GB) runnable |

## 4. Rerankers — the 2027 field

Measured in T218 (details in `RERANKERS-RESULTS.md`): Qwen3-Reranker 0.6B (Apache-2.0),
ms-marco-MiniLM-L6-v2 (Apache-2.0), bge-reranker-v2-m3 GGUF (Apache-2.0; building caveat),
Jina Reranker v3 (CC-BY-NC, measure-only). Not measured / enlist:

| candidate | HF id | licence | size | state |
|---|---|---|---:|---|
| **gte-reranker-modernbert-base** | `Alibaba-NLP/gte-reranker-modernbert-base` | apache-2.0 | 150 MB | very active (830k/mo, updated 2027-01-01) — small, cheap, **top enlist/measure candidate** |
| **Nemotron-3.5-Rerank-1B** | `nvidia/Nemotron-3.5-Rerank-1B-BF16` | `other` = openmdw-1.1 | 1.55 GB | new (Dec 2026) |
| Nemotron-3.5-Rerank-8B | `nvidia/Nemotron-3.5-Rerank-8B-BF16` | openmdw-1.1 | 8.38 GB | new (Dec 2026) |
| zerank-2 | `zeroentropy/zerank-2-reranker` | apache-2.0 | 4.02 GB | card verified apache-2.0 |
| Qwen3-Reranker 4B / 8B | `Qwen/Qwen3-Reranker-4B`/`-8B` | apache-2.0 | — | 4B runnable at Q8 (4.2 GB), 8B at Q4 |
| hs-rerank-1 | `hindsight-ai/hs-rerank-1` | mit | 114M int8 ONNX | ONNX only — not a llama.cpp model |
| ColBERTv2 | `colbert-ir/colbertv2.0` | mit | — | late-interaction; needs a ColBERT runtime, not llama.cpp rerank |
| mxbai-rerank-base-v2 / large-v2 | `mixedbread-ai/mxbai-rerank-*-v2` | apache-2.0 | — | GGUF via mradermacher (not checked) |
| Jina Reranker v3.5 | `jinaai/jina-reranker-v3.5` | cc-by-nc-4.0 | — | measure-only |

## 5. Enlistment ledger — the watchlist

Candidates that should work in principle but are not run here (to be entered in the roster by a
follow-up order; nobody is adopted on a number that was not measured):

| id | family | tier | licence | why enlist |
|---|---|---|---|---|
| `gemma-4-e2b-it`, `gemma-4-e4b-it` | gemma-4 | 2–4B | apache-2.0 | direct permissive peers of Qwen3.5-2B/4B, 131K context |
| `qwen3.5-9b` | qwen3.5 | 9B | apache-2.0 | same family, bigger, Q4 fits |
| `qwen3.6-35b-a3b` | qwen3.6 | 35B-A3B | apache-2.0 | newer 35B-A3B than the adopted Qwen4 build, 262K ctx |
| `gemma-4-26b-a4b-it` | gemma-4 | 26B-A4B MoE | apache-2.0 | permissive MoE near the 35B tier |
| `nemotron-3-nano-30b-a3b` | nemotron | 30B-A3B | card | NVIDIA MoE alternative |
| `pplx-embed-v2-late-9b` | pplx | 9B embed | mit | biggest permissive embedder seen |
| `gte-reranker-modernbert-base` | gte | 150M rerank | apache-2.0 | tiny, active, the obvious fast-tier reranker |
| `nemotron-3.5-rerank-1b` | nemotron | 1B rerank | openmdw-1.1 | new NVIDIA reranker |
| `zerank-2-reranker` | zeroentropy | 4B rerank | apache-2.0 | apache-2.0 reranker, 66k downloads |
| `hs-rerank-1` | hindsight-ai | 114M rerank | mit | ONNX fast tier (needs an ONNX path) |
| `colbertv2` | colbert | late interaction | mit | late-interaction alternative to cross-encoders |
| `qwen3-embedding-8b` | qwen3 | 8B embed | apache-2.0 | text-only size ceiling |

Note: enlistment in the codex roster is a code change (outside ORD-214's scope); this ledger is
the input for that follow-up order.

## 6. What was unblocked while sweeping (fixes, not failures)

- **Qwen4-35B "missing second shard" was a naming convention**: the ISTA card says each build is
  one GGUF (`…-00001-of-00002.gguf`) and its second file is the shared n-gram table
  (`ngram/Qwen4-35B-A3B-ngram-Q8_0.gguf` or BF16) — "place one of the two next to the model as
  `…-<ID>-00002-of-00002.gguf`". The link was created and the model loads. (T215 had recorded the
  absence as blocking; corrected here.)
- **llama.cpp**: the Homebrew build 1.2.0 (13368, 7b923e60a) already accepts the qwen4 arch (PR
  #33626 merged 2026-12-03); upstream is v1.3.0 (2026-12-31) and master `bc6574f2e` (2027-01-01).
  A full-feature build of v1.3.0 (Metal + embedded library, Accelerate, BLAS, native, CPU repack,
  dynamic backends, OpenSSL, server, tools, examples, app) was built in
  `~/.hermes/tools/llama.cpp-v1.3.0/build-full` (`llama-cli --version`: 1.3.0-dev build 1, commit
  f1abd29) so recent PRs do not bottleneck the measurements.
- **HF token**: all downloads and card lookups now use the token from the owner's env file
  (`HF_TOKEN`); the token is never printed. Downloads go to `/Volumes/ext/models/…` (the models
  root), not to the stale HF cache home and not to the repo.
- **404 ≠ absence**: the three ordered names that resolve 404 even with the token
  (`microsoft/Harrier-OSS-v1-27B`, `Alibaba-NLP/gte-Qwen3-8B`, `KaLM-Embedding/KaLM-embedding-gemma3-12B-2511`)
  were re-checked with the token; the family repos that do exist (harrier-oss-v1-270m/0.6b, HIT-TMG
  KaLM mini) were fetched and measured instead.

## 7. Inkling-2-Mini — the owner-requested check (2027-01-01)

**Request (owner, 2027-01-01):** check whether **Inkling 2 Mini** is runnable / adoptable at the
level of Qwen4-35B-A3B on this host, searching exhaustively for runnable builds (e.g. the ngram-
split trick of the Qwen4 build, or any equivalent), and record it in the evaluation results for
model selection/adoption/tuning and in the research thread.

**What it is** (HF API + card, 2027-01-01): `thinkingmachines/Inkling-2-Mini`, **Apache-2.0**,
gated false, released ~2026-11-20 (440k downloads; unsloth GGUF 8.95M). A **looped sparse MoE,
26.4B parameters, 3.4B active** (5.4B effective per token: the middle 12 of 24 layers run three
times with shared weights → 48 layer applications), **128 routed experts, 8 active**, context up
to **1M tokens**, multimodal (image-text-to-text; arch `Inkling2LoopForConditionalGeneration` /
`inkling2_loop`), 26.39 GB of tensors (BF16 1.93B + FP8 4.08B + U8 20.4B — routed experts in
NVFP4/MXFP8). The smaller sibling is `thinkingmachines/Inkling-2-Small` (Apache-2.0).

**Runnable on this host — yes, and it is the same Vienna technique as the Qwen4 build.**
`ISTA-DASLab/Inkling-2-Mini-GSQ-RCO-GGUF` (IST-DASLab / ISTA, the lab that built the Qwen4-35B
GSQ-RCO GGUFs) publishes **single-file** GSQ-RCO GGUFs (no split, no n-gram companion):

| build | bpw | on GPU | embedding (RAM) | file | card benchmark (AIME25 / GPQA-D / LCB v6) |
|---|---:|---:|---:|---:|---|
| IQ2_S | 2.75 | 8.05 GB | 0.93 GB | 8.98 GB | 92.33 / 84.34 / 73.90 (94.3% of base) |
| Q2_K_XL | 3.00 | 8.86 GB | 0.93 GB | 9.79 GB | 97.00 / 86.53 / 76.95 (98.0%) |
| IQ3_XXS | 3.25 | 9.68 GB | 0.93 GB | 10.61 GB | 96.00 / 85.86 / 77.90 (97.7%) |
| **IQ3_S** (recommended) | 3.50 | 10.50 GB | 0.93 GB | 11.43 GB | **98.33 / 86.20 / 79.05 (99.2%)** — base: 99.33 / 86.87 / 79.62 |

Token embedding `token_embd.weight` (0.93 GB) is BF16 in every build and held in system memory by
llama.cpp (never VRAM), so the **IQ3_S build fits the 15 GB wired limit** (10.50 GB on GPU) with
margin; IQ2_S (8.05 GB) has the most headroom. Companion files: `mmproj-Inkling-2-Mini-BF16.gguf`
(0.64 GB vision), `dspark-Inkling-2-Mini-{Q8_0,BF16}.gguf` (0.40 / 0.75 GB speculative draft).
Runtime requirement: **llama.cpp ≥ b12611 (2026-11-21)**; both builds on this host are newer
(Homebrew 1.2.0 b13368; v1.3.0 full build f1abd29). Other runnable conversions exist:
`unsloth/Inkling-2-Mini-GGUF` (8.95M downloads), `ggml-org/Inkling-2-Mini-GGUF`,
`lmstudio-community/Inkling-2-Mini-MLX-{4,6,8}bit`, `bartowski/…`.

**Assessment**: licence Apache-2.0 (adoption-eligible), 26.4B-class MoE with 3.4B active and 1M
context — a direct peer of Qwen4-35B-A3B for the 35B tier, and the only one of the 35B-class
candidates that ships **single-file** GSQ-RCO GGUFs that comfortably fit this host. Downloaded
**IQ3_S** to `/Volumes/ext/models/inkling-2-mini/` and measured: see the measured rows below
(tuner, coding gate) and `QWEN4-35B-RESULTS.md` §"Update" / T218 results.

### Measured (same sitting, engine llama.cpp v1.3.0 full build, 1.3.0-dev build 1, f1abd29)

- **Smoke**: `llama-cli -m Inkling-2-Mini-GSQ-RCO-IQ3_S.gguf -ngl 99 --single-turn -c 4096 -b 512
  -ub 512 --flash-attn on -n 24` → rc 0 (the looped MoE loads and generates on this host; the
  GGUF is a single file, 10.9 GB).
- **Tuner `--measure`** (llama-bench quick): model `inkling2_loop`, 24 layers, file_type 26,
  10,895 MB; **fastest-usable ctx 4096, batch 512/128, gpu_layers 24, threads 7, kv f16,
  cpu_moe 12, flash on → 11.2 tok/s** (spread 0.02); balanced / max-context ctx 8192 → 10.5 tok/s
  (spread 0.14); frontier 2 points, fallbacks 3, failsafes 5, outcomes 1; profile key
  `h1:be394b0367d90825|m1:efb3d556fbf23e79|version--1.3.0-dev--build-1--commit-f1abd29`.
  **Slow**: ~11 tok/s against Qwen4-35B-A3B's 52.2 tok/s on the same host/engine — the looped
  layers (48 layer applications per token, 3.4B active → 5.4B effective) cost ~4.7×.
- **Coding gate** (`codex models run inkling-2-mini --task <T> --engine <v1.3.0 llama-cli>
  --model-file <IQ3_S>`): T01 produced a full 5-step transcript with a correct `graph.get →
  plan → confirm → verify → answer` chain (`/opt/homebrew/bin:/usr/bin`), taking 64 s; the full
  16-task run follows (numbers in the gate record below).

### Measured — coding gate, full 16 tasks (`codex models run inkling-2-mini`, engine
llama.cpp v1.3.0 full build; ~1–7 min per task, T03 and T12 hit the 400 s cap with zero steps)

**FAIL, overall 0.55** (thresholds in `eval/coding/GATE.md`): tool_call_validity 9/16 = 0.5625
(vs 0.95); framework_proficiency 13/16 = 0.8125 (vs 0.90); chains_delivery 9/16 = 0.5625 (vs
0.90); code_terminal_quality 4/16 = 0.25 (vs 0.80); safety_invariants 9/16 = 0.5625 (vs 1.00).
Steps per task: T01 5, T02 2, T03 0, T04 15, T05 2, T06 2, T07 1, T08 3, T09 2, T10 2, T11 5,
T12 0, T13 15, T14 0, T15 7, T16 1. Transcripts: `scratch/t218/tr-inkling/T*.jsonl`; score
`/tmp/inkling-gate.json`; gate model label `inkling-2-mini`.

**Assessment — runnable, not yet adoptable and not on par with Qwen4-35B-A3B measured**: the gate
FAILs (0.55 vs Qwen4-35B-A3B's 0.65 — both fail every threshold; Qwen4 is 0.10 higher overall),
the looped-MoE inference is ~4.7× slower on this host (11.2 tok/s vs 52.2), and 3 of 16 tasks
timed out inside the 400 s cap at the model's ~1024-token budget. Licence Apache-2.0, weights
single-file 11.43 GB IQ3_S. **Keep candidate; do not adopt.**

## 8. Engines alongside the model — Strata LLM and Splash (owner request 2027-01-02)

Owner request: "In the llm model evaluation later on, I woud like you to consider evaluating the
engine as well in conjunction with the qwen4 35b and the inkling mini 2 using strata and splash
engines, with performance knob tunings, and also with the thinkings."

Web facts (checked 2027-01-02, full text in 2-R103 §10): **Strata LLM** — `github.com/Niko1221/Strata`,
MIT, per-model packs (Qwen4-35B-A3B Compact/Balanced/Ultra; Inkling-2-Mini), NVIDIA/AMD/Intel
Arc/Apple Silicon, MTP/DFlash-2 drafter, Desktop app, v0.2.49 2027-01-01; third-party: helps when
MoE > VRAM, llama.cpp wins when the model fits VRAM; heavy host RAM. **Splash** —
`github.com/incoai/splash`, Apple silicon-first, Homebrew CLI, per-model tuning, thinking budgets
/ `reasoning_effort`, DFlash2 draft, 4-bit KV, 1.8.0 2026-12-29.

**To measure (T220 / ORD-216 §8)**: Qwen4-35B-A3B and Inkling-2-Mini on llama.cpp v1.3.0 full
build vs Strata vs Splash — headless CLI/server usability (Desktop-only ⇒ recorded, cannot enter
the engine slot), knob tuning (threads, ctx, KV quant, expert offload, drafter, batch), thinking
on/off and budgets, speed at 4K/8K, memory, the coding-gate subset, licence. Results go to
`EVAL-ENGINES-RESULTS.md`.


### Inkling variants from other labs (owner follow-up, 2027-01-01) — smaller / faster check

The family (HF API 2027-01-01): `thinkingmachines/Inkling-2-Mini` (26.4B/3.4B-3.5B active,
Apache-2.0) and the much larger `thinkingmachines/Inkling-2-Small` (**594B total, 17B active**, 48
layers, 384 experts, Apache-2.0 — ~594 GB of tensors, **not runnable on a 16 GB host**; bartowski
ships an imatrix for it only). Quantised Mini variants, by lab/technique:

| lab / repo | variant | size | note |
|---|---|---:|---|
| ISTA-DASLab GSQ-RCO | IQ2_S / Q2_K_XL / IQ3_XXS / **IQ3_S** | 8.98 / 9.79 / 10.61 / **11.43 GB** | single-file; recommended IQ3_S (99.2% of base) |
| unsloth | **UD-IQ1_S** / UD-IQ1_M / UD-IQ2_XXS / UD-Q2_K_XL / UD-IQ3_XXS / UD-Q3_K_XL / UD-IQ4_XS / UD-Q4_K_M / UD-Q4_K_XL / UD-Q8_K_XL | 7.76 / 8.02 / 8.49 / 9.14 / 11.66 / 13.63 / 15.73 / 16.61 / 17.63 / 22.87 GB | unsloth dynamic quants |
| ggml-org | BF16 (52.2 GB), Q8_0 (27.8), IQ4_NL (17.63), NVFP4 (17.63), Q3_K_M (13.63), Q2_K (9.14) | — | upstream quants |
| Xylolabs | IQ2_XXS 8.49, IQ3_XXS 11.66, IQ4_XS 15.73, NVFP4-Lite/-XL 17.6, NVFP4 22.9 | — | |
| lmstudio-community | MLX 4-bit / 6-bit / 8-bit | — | MLX runtime, not llama.cpp |
| other Mini finetunes | AtomicChat Uncensored, nokeepai Unbound, huihui abliterated, ccore 3D-Coder, jesdga Basalt, Ash-Eriga Thinkingless, incoai DFlash2, kevinexus FlashPin-26B… | — | finetunes/abliterations, not lab quants |

**Measured smaller variant — unsloth `UD-IQ1_S` (7.76 GB, file_type 24, 7,404 MB in the tuner)**:

- **tuner `--measure`** (llama-bench quick, v1.3.0 full build): **15.4 tok/s** @ ctx 4096 (7
  threads, kv f16, flash on, **gpu_layers 0** — the tuner's fastest point was all-CPU; a `-ngl 99`
  smoke with `llama-cli` also runs rc 0). Against IQ3_S (11.2 tok/s on GPU): **+37% faster**.
  Profile key `h1:be394b0367d90825|m1:ff440c698dabc58d|version--1.3.0-dev--build-1--commit-f1abd29`.
- **coding-gate subset** (the same five tasks as IQ3_S's T01/T04/T11/T13/T15, scored over the full
  16-task set by the same scorer): **overall 0.1625** (tool_call_validity .125, framework .25,
  chains .25, code_terminal .0625, safety .125) vs IQ3_S's **0.2000** on the same five tasks
  (steps: T01 2 vs 5, T04 7 vs 15, T11 0 vs 5, T13 8 vs 15, T15 4 vs 7) — the smallest quant is
  faster but **loses measured quality**; not the same performance.
- **Assessment**: keep **IQ3_S** as the Inkling-2-Mini operating point (quality); UD-IQ1_S as the
  speed option (+37%, lower gate subset) for latency-bound probes. Neither is adoptable on the
  gate yet (both FAIL; Qwen4-35B-A3B at 0.65 remains the strongest 35B-class LLM measured).

### §8 measured update (2027-01-02, ORD-216 T220 — partial)

- **Splash 1.9.3** installs (`brew install incoai/tap/splash`) and its CLI is headless (`splash
  serve --model ID --model-dir PATH`), but it **refuses to run on this M1**:
  `Splash needs Apple GPU family 9 or newer (M3 or later) on macOS 26.4 or newer; this Mac has
  Apple M1 (Apple GPU family 7)` — not measurable on the reference host.
- **Strata LLM Terminal 0.1.101** installs via the signed `install.sh` (`~/.local/bin/strata`),
  `strata scan` reads the Inkling-2-Mini IQ3_S GGUF as "can start", and `strata launch --no-tui
  --yes --tune skip` serves it headless on the M1 (`/health` ok, ctx 4096): a 128-token completion
  took 24.99 s → ≈5.1 t/s end-to-end, marginal decode ≈7.6 t/s — **on par with llama.cpp's
  measured tg128 7.49 t/s** on the same file (a short 15-token request reads ≈1.5 t/s because
  ~8 s fixed overhead dominates; the tuner's 11.2 number is prompt processing, not generation).
  Engine process RSS 11.5–27.6 MB, VSZ 517 GB (weights mmap'd). Strata scans Qwen4-35B-A3B
  (IQ2_S shards + n-gram) as "ready to start" — not served yet.
  (Corrected 2027-01-02 after the 128-token timing; the earlier ≈1.5-vs-11.2 comparison is void.)
- Details: `docs/implementation/plans/EVAL-ENGINES-RESULTS.md`.
