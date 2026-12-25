# 2-R47 — Embedding layer for retrieval over everything (part 1: models, tiers, benchmark design)

| Field | Value |
|---|---|
| **Item** | 2-R47 part 1 of 2 — web research on embedding and reranker models, tier shortlists, benchmark design; **no model downloads, no inference** (part 2) |
| **Status** | complete — 48 search queries, 57 sources registered in `EMB-web.json`, 22 embedders + 6 rerankers + 10 API models profiled; **part 1c appended (§13): 73 more calls across 6 providers, 32 sources (W58–W89), per-task MTEB-results numbers for 59 model dirs, 17 new rows, 6 corrections** |
| **Basis** | `2-R34` (F1 graph, bge-small int8, 6,231 units), `2-R35` (87 % program hit@5, top-14 labels), `2-R40` (122,474 units, TF-IDF fallback), `2-R41` (config/env), `2-R43` (lingual study, 82 knobs), `2-R45` (46,548 docs, 106,501 options), `2-R46`; `probes/graph/embed.py`; `data/cards`, `data/docs`, `data/graph` |
| **Artifacts** | `docs/2-research/data/program-surface/EMB-web.json`, `EMB-candidates.json`, `EMB-bmark.json`; part 1c: `EMB-web2.json` |
| **Host** | macOS 27.3.1, Apple M1, 16 GB (all latency claims are for this class of machine unless marked measured/modeled) |
| **Feeds** | part 2 (the measurement), protocol 28 claims, the retrieval layer design |

## 1. Verdict

**Keep bge-small int8 as the control and test two cheap challengers for the query-time tier, one
mid-tier model for the standard tier, and treat "ultra" as an API or offline-once decision rather
than a local model decision.** The 2026 field has moved past the 2024/25 small encoders on quality
(Harrier-OSS-v1 270M/0.6B, granite-embedding-97m-multilingual-r2, EmbeddingGemma-300m, Qwen3-Embedding-0.6B),
but at 200k units our binding constraint is **index build time on one M1**: bge-small takes 1.0 h
(measured 17.9 ms/unit), granite-97m and EmbeddingGemma are modeled at 2.9 h and 9.0 h, Qwen3-0.6B
at 17.8 h, and the "ultra" 4B/8B models are 120–226 h — not runnable locally, while **a full API
index pass costs $7–12** (60M tokens at $0.12–0.20/M). Licences divide the field cleanly: everything
BAAI/Qwen/IBM/Microsoft/mixedbread/nomic is MIT or Apache-2.0; the whole Jina v3/v4/v5 and
jina-reranker-v3 line is non-commercial, so it is out of the product shortlist. **What part 2 must
measure is not "which model ranks highest on MMTEB" (they all beat bge-small there) but · if a 3–9×
index-build cost buys enough recall on our own six jobs · whether the cheaper 97M/270M/300M models
close the gap on short CLI texts · and what the rerank lift is on top-50 pools at a latency the
light tier can afford** — the only measured reranker (bge-reranker-v2-m3, 933 ms / 10 candidates)
is too slow for query time. Confidence: high on licences, dimensions, context and availability;
medium on cross-model MMTEB comparability (self-reported, different boards); low on the modeled
build times (±40 %, to be replaced by measurement in part 2).

## 2. The research question

### 2.1 As posed by the roadmap

> the EMBEDDING layer for our retrieval over everything we now have: cards (9,503 programs,
> 106,501 options), graph nodes/edges (174k/389k), docs corpus (man pages ~45k, protocol 27),
> config/env/knobs (2-R41/2-R43), claims (protocol 28), across 8 host families + alpine, 3 levels
> (program/system/development), and runtime tiers (light: small local model; standard: 2B-class
> host; ultra: offline/index-time).

### 2.2 Sub-questions and what answers them

| Sub-question | Answer in this round | Decision it moves |
|---|---|---|
| `Q47.a` What exists in 2026 that is smaller, faster or better than bge-small int8? | §5.1, table §5.2 | LIGHT/STANDARD shortlist |
| `Q47.b` Which models run on a 16 GB M1 alongside a 2B model, at what speed? | §5.3 (measured + modeled), §5.5 | tier assignment |
| `Q47.c` What does each licence allow? | §5.2 licence column, §5.7 | product shortlist |
| `Q47.d` What should we actually embed per unit kind? | §7.3 unit variants | measurement spec |
| `Q47.e` What queries, gold sets and metrics make the part-2 measurement decisive? | §7.1–7.5 | part-2 build |
| `Q47.f` Do rerankers help at our pool sizes and at what latency? | §5.6 | rerank on/off |

### 2.3 Scope

In scope: text embedders and rerankers only (no multimodal, no LLM-as-embedder training recipes);
MTEB-family evidence; local runtimes ONNX/GGUF/sentence-transformers; our own corpus as the
evaluation surface. Out of scope: training/fine-tuning (a possible 2-R48), vector DB choice,
claim schema, the part-2 numbers.

## 3. Background — what the current layer is and what it will have to index

- **Incumbent** (`probes/graph/embed.py`): bge-small-en-v1.5, ONNX int8, 33.4M params, 384 dims,
  512 tokens, CLS pooling, file 33.8 MB (sha `bf64d054…`), 442 MiB peak RSS, **17.9 ms/unit** at 4
  threads (batch 16, ≤256 tokens), **2.0–3.6 ms/query** over its 6,231-unit index [2-R34 §3.3].
- **F1 quality**: 87 % program hit@5 on 54 answerable RUNTIME intents with a host filter and label
  overlap boost; the gold label is always in top-14 when the program is in the set [2-R35 §2.2].
  It misses on vocabulary gaps ("count the number of lines" never surfaces `wc`) [2-R34 §3.4].
- **Scale**: at 9,502 cards the index is 122,474 units (28,232 program chunks + 94,242 options;
  the card build has since moved to 106,501 options) and was left TF-IDF because bge-small would
  take ~39 min single-process [2-R40 §6.2]. The current corpus adds **46,548 doc records**
  (program 6,382 / system 9,214 / development 30,952), **17,148 operations**, **2,018 config
  records** (764 distinct paths), **3,019 env records** (560 distinct names), 82 knobs → **≈203.5k
  units** at present (nominal 200k used for all tables). Claim units are not built yet.
- **Docs are short**: doc `summary` median 36 words (manifest cap ~40); full `description` carries
  the content. That matters: a 256-token truncation is not the binding constraint for docs, a
  512-token cap is not a liability for the doc summary variant but is for the description variant.
- **Locale pages exist but are not parsed**: 5,884 translated man pages in 169 locale dirs
  (ubuntu 919, debian 963, arch 1,832, gentoo 1,043, nixos 890, opensuse 237) are counted in the
  inventory only [2-R45 §5]. The multilingual job therefore needs a parse step first.

## 4. Fan-out method and yield

| Provider | Calls | Unique results kept | Notes |
|---|---|---|---|
| brave (auto) | 33 | ~150 | default router; model cards, benchmark pages, 2026 rankings |
| exa (auto) | 8 | ~50 | academic/docs routes (papers, CLI docs) |
| **total queries** | **48** | 57 sources registered | 7 batches of 4–8 parallel queries |

Primary-source reads (curl, parsed locally): 38 Hugging Face model cards (raw `README.md`), the
arXiv API for 7 abstracts, the GitHub API for the MTEB results repository (850 model dirs) and
two measurement PRs, vendor price pages (OpenAI, Google, Voyage, Cohere), MTEB v2 blog and RTEB
blog, the HF embedding-quantisation blog. Fallbacks: one Medium article blocked (403) — its claim
is not used; the MTEB leaderboard is a JS SvelteKit app, so leaderboard numbers were taken from
model cards and dated third-party snapshots (flagged `secondary` in `EMB-web.json`).

Field thinness: **Apple-Silicon latency is only published for three of our candidates**
(bge-small measured here, EmbeddingGemma int8 measured by a third party, Qwen3-0.6B measured on
x86). All other speed numbers are modeled from parameter counts and labelled so.

## 5. Findings

### 5.1 State of the field (dated, as of 2026-12-25)

- **The 2025 wave is still the reference**: Qwen3-Embedding (Jun 2025, 0.6B/4B/8B, Apache-2.0, 32k,
  MRL 32–1024/2560/4096, instruction-aware) was #1 on MTEB multilingual at release (8B 70.58) and
  is still **1st on RTEB (retrieval-only, held-out) as of 2026-11-23** [W05, W37]. EmbeddingGemma
  (Sep 2025, 300M, Gemma licence, 2k ctx, MTEB Eng v2 68.36 / Code v1 68.76) is the strongest
  sub-500M model of its year [W09, W10].
- **The 2026 wave changes the small-model tier, not the leader**: Harrier-OSS-v1 (Microsoft, 30 Mar
  2026, MIT, 270M/0.6B/27B, 32k ctx) claims MMTEB v2 66.5 / 69.0 / 74.3 [W12, W13]; jina-embeddings-v5-text
  (Feb 2026, nano 239M MMTEB 65.5 / Eng v2 71.0) is CC-BY-NC [W14]; granite-embedding-*-multilingual-r2
  (IBM, Apr 2026, 97M/384d and 311M/768d, 32k ctx, Apache-2.0, **official ONNX + OpenVINO + GGUF**)
  is the cheapest credible multilingual upgrade [W28]; EmbeddingGemma-2 (Sep 2026, 740M, Apache-2.0)
  gains multimodality but **text quality is unchanged (61.36 vs 61.15 MMTEB v2)** [W57]. API side:
  Gemini Embedding 2 (8k tokens, $0.20/M), Cohere Embed 5 (Sep 2026, 128k ctx, $0.12/$0.08/M),
  Voyage 4 (Jan 2026, shared embedding space, $0.12/$0.06/$0.02/M) [W33–W35].
- **Benchmarks have moved to v2 boards and RTEB**: MTEB(eng, v2) = 41 tasks, MMTEB v2, MTEB(Code, v1)
  = 12 tasks (CoIR's 10 datasets), and RTEB evaluates retrieval only on datasets held out from
  training. v1 and v2 numbers are not comparable; model cards mix them (Qwen3's table mixes old
  bge-m3 59.56 with its own MMTEB-style numbers) [W01–W04, W36, W53]. The standing critique —
  leaderboard scores are contaminated by training-set overlap, and rankings shift on in-domain data —
  is the reason this round designs a measurement on our own queries [W43].
- **Quantisation and Matryoshka**: int8 storage is orthogonal to MRL and near-free in quality
  (~1 %), binary is ~10 % loss and needs rescoring; retrieval degrades *fastest* as MRL dims are
  cut (0.06 at 8d in one 2026 study) [W41, W42]. For us: int8 vectors at native dims, MRL only to
  512/256 if storage demands it — and **int8 compute, not weight-only int8, is what makes CPU
  inference fast** (EmbeddingGemma's weight-only ONNX build is slower than fp32 on CPU) [W11].
- **Execution-level model choice beats leaderboard rank for CPU**: a third-party BEIR SciFact run
  put EmbeddingGemma-300M (0.7861 nDCG@10) above Qwen3-Embedding-0.6B (0.7011) and BGE-M3 (0.6510),
  and found EmbeddingGemma *slower to index* than BGE-M3 despite fewer parameters [W50]. Speed is
  not a function of parameter count alone (decoder vs encoder, pooling, padding).

### 5.2 Candidate table (embedders)

Scores are self-reported unless marked; **columns are different boards and must not be compared
across rows** — the "MMTEB v2" column is the one to read for our multilingual question, and
"other" is the source's own board. `build 200k` is modeled from parameter count against the
measured bge-small baseline unless marked *(m)*.

| Model (year) | Params | Dims (MRL) | Ctx | Licence | ONNX/GGUF | MMTEB v2 | Other reported | Build 200k | int8 idx |
|---|---|---|---|---|---|---|---|---|---|
| **bge-small-en-v1.5** (2023) — control | 33.4M | 384 | 512 | MIT | ONNX int8 (in repo) | 43.8 | MTEB v1 avg 62.17 / retr 51.68; Eng v2 61.8 | **1.0 h (m)** | 77 MB |
| bge-base-en-v1.5 (2023) | 109.5M | 768 | 512 | MIT | ONNX | – | MTEB v1 avg 63.55; Eng v2 retr 54.8 | 3.3 h | 154 MB |
| **granite-embedding-97m-multilingual-r2** (2026-04) | 97.4M | 384 | 32k | Apache-2.0 | ONNX+OV official, GGUF | – | ML retrieval 59.6, Eng v2 retr 50.1, Code 60.5, LongEmbed 65.5 | 2.9 h | 77 MB |
| **EmbeddingGemma-300m** (2025-09) | 302.9M | 768 (512/256/128) | 2k | Gemma Terms | ONNX int8 (measured), GGUF | 61.15 (Q8 60.93) | Eng v2 68.36, Code v1 68.76 | **9.0 h** (query 9.6 ms, doc 81 ms *(m)*) | 154 MB |
| **harrier-oss-v1-270m** (2026-03) | 268.1M | 640 | 32k | MIT | ONNX (community), GGUF | 66.5 | – | 8.0 h | 128 MB |
| nomic-embed-text-v1.5 (2024) | 136.7M | 768 (64–768) | 8k | Apache-2.0 | ONNX, GGUF | – | MTEB v1 avg 62.28 | 4.1 h | 154 MB |
| jina-embeddings-v5-text-nano (2026-02) | 239M | 768 (32–768) | 8k | **CC-BY-NC** | ST only | 65.5 | Eng v2 71.0 | 7.1 h | 154 MB |
| **Qwen3-Embedding-0.6B** (2025-06) | 595.8M | 1024 (32–1024) | 32k | Apache-2.0 | official GGUF, ONNX q8 (1.12 GB) | 64.33 | Code retrieval 64.6 | **17.8 h** | 205 MB |
| bge-m3 (2024) | 568M | 1024 | 8k | MIT | ONNX, GGUF | 59.56 | dense+sparse+colbert | 17.2 h | 205 MB |
| mxbai-embed-large-v1 (2024) | 335.1M | 1024 | 512 | Apache-2.0 | ONNX, GGUF | – | MTEB v1 avg 64.68 | 10.1 h | 205 MB |
| snowflake-arctic-embed-l-v2.0 (2024) | 567.8M | 1024 | 8k | Apache-2.0 | ONNX, GGUF | – | MTEB v2 retr 55.6 | 17.1 h | 205 MB |
| granite-embedding-311m-multilingual-r2 (2026-04) | 311.7M | 768 | 32k | Apache-2.0 | ONNX+OV official | – | ML retr 64.0, Eng v2 retr 52.6, Code 63.9, LongEmbed 71.7 | 9.4 h | 154 MB |
| harrier-oss-v1-0.6b (2026-03) | 596.0M | 1024 | 32k | MIT | ST | 69.0 | – | 17.8 h | 205 MB |
| EmbeddingGemma-2 (2026-09) | 744.4M | 768 (128–768) | 8k | Apache-2.0 | ST, llama.cpp | 61.36 (text) | Code v1 78.68 | 22.4 h | 154 MB |
| Qwen3-Embedding-4B (2025-06) | 4.0B | 2560 (32–2560) | 32k | Apache-2.0 | GGUF, API | 69.45 | – | 120 h | 512 MB |
| Qwen3-Embedding-8B (2025-06) | 7.6B | 4096 (32–4096) | 32k | Apache-2.0 | GGUF, API | 70.58 | RTEB #1 (2026-11) | 226 h | 819 MB |
| gte-Qwen2-7B-instruct (2024) | 7.6B | 3584 | 32k | Apache-2.0 | ST | 62.51 (old board) | – | 227 h | 717 MB |
| e5-mistral-7b-instruct (2024) | 7.1B | 4096 | 4k | MIT | ST | – | superseded | 212 h | 819 MB |
| stella_en_1.5B_v5 (2024) | 1.5B | 10240 | 512 | MIT | ST | – | largest vectors here | 46 h | 2.0 GB |
| multilingual-e5-large-instruct (2024) | 560M | 1024 | 512 | MIT | ST, ONNX | 63.22 | query prefix required | 16.7 h | 205 MB |
| jina-embeddings-v3 / v4 | 572M / 3.8B | 1024 / 2048 | 8k / 32k | **CC-BY-NC / Qwen Research** | ST | – | task LoRA / multimodal | 17 h / 112 h | 205 MB / 410 MB |

API models (per 200k units at ~300 tokens = 60M tokens): text-embedding-3-large $0.13/M → **$7.8**
(3072d, 8k ctx, MMTEB 58.93 in Qwen3's own table — the weakest of the API set); gemini-embedding-001
$0.15/M → **$9.0** (3072d, 2048 ctx, 68.37); gemini-embedding-2 $0.20/M → $12.0 (8k, multimodal);
voyage-4-large $0.12/M → $7.2 (32k, MRL 256–2048); cohere-embed-v5.0-pro $0.12/M → $7.2 (128k, 2048d);
cohere-embed-v5.0-fast $0.08/M → $4.8; voyage-4-lite $0.02/M → **$1.2**; text-embedding-3-small
$0.02/M → $1.2 [W32–W35].

Two availability facts that decide feasibility: Qwen3-Embedding-0.6B's **naive dynamic int8
quantisation degrades badly** (mean cosine 0.77; graded D) — use the q8 block-wise build (1.12 GB,
within 1.1 points of fp32) [W39]; and ONNX/GGUF builds exist officially or in `onnx-community` for
every shortlisted model except jina v5 [W52].

### 5.3 Speed on the M1 — what is measured and what is modeled

| Quantity | Value | Kind |
|---|---|---|
| bge-small int8 ONNX, 256-token unit, 4 threads | 17.9 ms/unit | measured (2-R34) |
| bge-small query, 6,231-unit index | 2.0–3.6 ms | measured (2-R34) |
| EmbeddingGemma int8, 14-token query / 171-token doc, 4 threads | 9.6 ms / 81 ms, RSS 330–370 MB | measured, Apple M-series [W11] |
| Qwen3-Embedding-0.6B ONNX, 512 tokens | 0.87–0.96 s per input; 15–17 s at 4,096 | measured, non-idle machine [W40] |
| Qwen3-Embedding-0.6B ST on CPU | ~1.1 s/item, RSS 1.5–1.7 GB | measured, x86 [W51] |
| bge-reranker-v2-m3 int8, 10 candidates | 933 ms (1.70 GB) | measured (P3 / 2-R34) |
| 200k-unit dot product at 384d fp32 / int8 | ~307 MB / 77 MB read per query → 5–10 ms / ~1.5 ms | modeled |
| Thread scaling | 4–8 performance threads is the plateau; 10 threads (E-cores) ~2× slower than 8 on M1 | measured [ironblock PR 72] |

Consequences for the tier assignment: **any ≤300M encoder is comfortably a query-time embedder
(10–100 ms/query); 0.6B decoders (Qwen3, Harrier-0.6B) are 30–150 ms/query — usable but visible
next to a 2B generation turn; 4B+ is index-time only.** Index build time is the real cost: at
one M1, 200k units is 1 h (bge-small), 3–9 h (granite-97m / EmbeddingGemma / harrier-270m),
~18 h (Qwen3-0.6B / bge-m3 / harrier-0.6B), 120–226 h (4B/8B — not practical).

### 5.4 Shortlist by runtime tier

| Tier | Pick to measure first | Second | Notes and why |
|---|---|---|---|
| **LIGHT** (query-time beside the 2B, ≤~300M) | **granite-embedding-97m-multilingual-r2** | **EmbeddingGemma-300m**; **harrier-oss-v1-270m** as the quality stretch; bge-small as control | granite-97m is the only candidate that is Apache-2.0, official ONNX, 384d (same index size as today), 32k ctx and multilingual at 97M; EmbeddingGemma has the only *measured* M1 latency (9.6 ms query / 81 ms doc) and the best documented small-model scores — at Gemma Terms and a 2k context; harrier-270m has the best MMTEB v2 (66.5) but no published Apple-Silicon latency. Qwen3-Embedding-0.6B stays in LIGHT as an upper bound on quality, not as the default: modeled 17.8 h per index rebuild. |
| **STANDARD** (0.6B–1B, host has the 2B anyway) | **Qwen3-Embedding-0.6B** | harrier-oss-v1-0.6b; granite-311m-multilingual-r2; bge-m3 (no-prefix fallback) | Qwen3-0.6B has the best documented (MMTEB 64.33), 32k ctx, MRL, official GGUF/ONNX, Apache-2.0; the cost is 18× the index time of today. bge-m3 is the safe fallback (no instruction prefix, hybrid dense+sparse) at the same cost. Skip mxbai-large (512 ctx, English, prefix) and arctic-l (no MRL, older). |
| **ULTRA** (index-time / offline) | **API pass: gemini-embedding-001 or text-embedding-3-large** (one-off, $8–9) | Qwen3-Embedding-4B on a GPU host; Qwen3-Embedding-8B via API | Locally 4B/8B is 120–226 h — out. An API pass over 200k units is under $12 and gives a quality ceiling to compare against; if the ceiling is worth it, re-indexing incrementally is cheap. |
| **RERANKER** | **Qwen3-Reranker-0.6B** (GGUF Q4_K_M, 0.37 GB, Apache-2.0) | bge-reranker-v2-m3 as control (measured 933 ms/10); mxbai-rerank-large-v2 (Apache-2.0) | jina-reranker-v3 is the best documented on CoIR (70.64) and listwise (one pass per pool) but is CC-BY-NC → out. Qwen3-Reranker-0.6B needs the official convert (community GGUFs score ~0) and loses 0.3 % nDCG at Q4_K_M, 28.7 % at Q2_K. At 933 ms/10 the incumbent is batch-only; the question for part 2 is whether the 0.6B reranker is fast enough for top-20 at query time. |

### 5.5 Index size and the 200k-unit budget

| Dim | fp32 | int8 | binary 1-bit |
|---|---|---|---|
| 384 (bge-small, granite-97m) | 307 MB | 77 MB | 9.6 MB |
| 640 (harrier-270m) | 512 MB | 128 MB | 16 MB |
| 768 (EmbeddingGemma, granite-311m, nomic) | 614 MB | 154 MB | 19 MB |
| 1024 (Qwen3-0.6B, bge-m3, mxbai, arctic) | 819 MB | 205 MB | 26 MB |
| 2560 (Qwen3-4B) | 2.0 GB | 512 MB | 64 MB |
| 4096 (Qwen3-8B) | 3.3 GB | 819 MB | 102 MB |

The current 2.3 GB SQLite store [2-R40] is dominated by card text and edges, not vectors; at 384d
int8 the vector payload for the whole corpus is **77 MB** — the index size argument for smaller
dims is weak, the *build time* argument is the strong one.

### 5.6 Rerankers

| Model (year) | Params | Ctx | Licence | BEIR / MIRACL / CoIR (jina's table) | Runtime | Latency |
|---|---|---|---|---|---|---|
| bge-reranker-v2-m3 (2024) | 568M | 512 | Apache-2.0 | 56.51 / 69.32 / 36.28 | ONNX int8 (1.36 GB), layerwise cutoff | **933 ms / 10 cand.** (measured, P3) |
| Qwen3-Reranker-0.6B (2025) | 596M | 32k | Apache-2.0 | 56.28 / 57.70 / 65.18 | GGUF Q4_K_M 0.37 GB, llama.cpp `/v1/rerank` | not measured (part 2) |
| jina-reranker-v3 (2025) | 597M | 32k | **CC-BY-NC** | 61.94 / 66.83 / 70.64 | listwise, GGUF/MLX | out (licence) |
| mxbai-rerank-large-v2 (2025) | 1.54B | 32k | Apache-2.0 | 61.44 / 57.94 / 70.87 | ST | ~3× bge-reranker modeled |
| Qwen3-Reranker-4B / 8B (2025) | 4.0B / 7.6B | 32k | Apache-2.0 | 4B: 61.16 / 67.52 / 73.91 | batch / API | ultra only |

Reading: **bge-reranker-v2-m3 is the best of these on MIRACL but the worst on CoIR** (code-shaped
text), and it is slow; the 0.6B Qwen3 reranker is the one that could fit a query turn. A reranker
is still the documented fix for the F1 vocabulary failures (2-R34 §6.4). Part 2 measures nDCG@10
lift on top-50 pools for J1–J3 only.

### 5.7 Licences and availability (summary)

- **Permissive (MIT/Apache-2.0)**: bge-* (MIT), Qwen3-Embedding/Reranker (Apache-2.0), granite-*
  (Apache-2.0), harrier-* (MIT), nomic-* (Apache-2.0), mxbai-* (Apache-2.0), arctic-embed
  (Apache-2.0), EmbeddingGemma-2 (Apache-2.0), e5/multilingual-e5 (MIT), stella (MIT).
- **Use-restricted**: embeddinggemma-300m under Gemma Terms of Use (no OSI licence; acceptable for
  internal use with terms attached).
- **Non-commercial — excluded**: jina-embeddings-v3, v5-text-nano/small (CC-BY-NC-4.0),
  jina-embeddings-v4 (Qwen Research), jina-reranker-v3 (CC-BY-NC-4.0).
- **Availability**: official GGUF for Qwen3-Embedding and Qwen3-Reranker; official ONNX+OpenVINO
  for granite r2; `onnx-community` ONNX for embeddinggemma, bge-m3, bge-reranker-v2-m3, harrier-270m,
  granite-english-r2; bge-small's int8 ONNX is already in the pipeline.

## 6. Try-outs and evaluation

None in this round (design only). The part-2 plan is in `EMB-bmark.json → part2_run_plan`: build
the six query sets deterministically, embed the 200k units with 4–6 shortlisted models at 256
tokens (≈39 h CPU if all run — run on a 256-unit sample first, then the full corpus overnight),
score, rerank J1–J3 top-50 pools, write results.

## 7. Benchmark design (the measurement to run in part 2)

Full machine-readable spec: `EMB-bmark.json`. Nominal corpus 200k units (§5.5).

### 7.1 Query sets — six retrieval jobs

| Job | What is asked | Gold | Sources (n) |
|---|---|---|---|
| **J1 program selection** | intent → program | program name (families collapsed; per-family also recorded) | RUNTIME-set 71 (54 answerable scored separately) · LINGUAL-cases 44 · **G1 200 generated** · G1h 40 hand-authored vocabulary-gap intents ⇒ **355** |
| **J2 label/option** | text → (family, program, label) | option id, label must match the label map | G2a 120 (option description → option) · G2b 80 (label words → option) · G2c 50 (form → label) · 2-R39 24-query battery as smoke set ⇒ **274** |
| **J3 docs** | question → man/doc page | doc_id (family/section/name); page level also reported | G3a 200 (title_line → page, stratified development 50 / system 25 / program 25) · G3b 120 (summary sentence → page) · G3c 60 hand-authored system/development questions · LINGUAL-system 82 knobs → page (74 documented) ⇒ **462** |
| **J4 config/env** | query → path or variable | distinct path (764) or env name (560) | G4a 150 (record description → path) · G4b 150 (description → var) · G4c 40 reverse "which program reads X" ⇒ **340** |
| **J5 host split** | same intent + host family → per-host operation | (program, label, form) or `unavailable` | G5a 100 operations with cross-class form differences · G5b 40 operations that resolve on some hosts and error on others (tar zstd on alpine, grep -P on macOS/alpine) ⇒ **140** |
| **J6 multilingual** (optional) | locale query → page | doc_id in the locale (and English page for cross-lingual) | G6a 60 after parsing the 5,884 translated pages (fr/de/es/ja/pt); blocked until parsed ⇒ 90 planned |

Total 1,661 in-scope queries with gold; J6 deferred. Every generated set is checked for **name
leakage** (query must not contain the gold name, alias or any option form; the leak rate is
reported and must be 0 %) and held out: the unit-variant choice is made on RUNTIME/LINGUAL only,
then frozen.

### 7.2 Generators (deterministic, no model in the loop)

- **G1 (synopsis → program, n=200)**: take `synopsis.value.text`; drop sentences containing the
  program name, aliases or any option form; keep 6–30 words; reject if any token matches the name
  or aliases; sample stratified by family (9) × synopsis length (≤12 / >12 words); gold = program
  name, acceptable = program + aliases. This is the classic title→passage task on our own cards.
- **G1h (n=40, authored)**: intents that share no vocabulary with the gold programme's synopsis —
  the 2-R34 failures plus variants ("count the number of lines in a file" → wc, "show what a
  process has open" → lsof, "see which ports are listening" → ss/netstat). These are the only J1
  queries expected to separate models.
- **G2a**: first clause of an option description (≤14 words) with the label and forms stripped;
  reject descriptions that contain the label; sample 120 across families.
- **G2b**: expand kebab labels by six fixed rewriters ("general-numeric-sort" → "general numeric
  sort"; prefix "option to "); query must not contain the program name.
- **G3a**: `title_line` is "name - description" (with roff noise like `nr *groff_addftinfo_1_man_C`);
  split on " - ", take the tail, strip the name and the "(section)" suffix, require ≥5 words,
  stratify by level and family.
- **G3b**: first sentence of `summary` when 8–40 words and name-free (the hardest set: summaries
  are capped at ~40 words).
- **G4a/G4b**: `description` of config/env records; mask the path basename or variable name when it
  appears ("the X file"); gold deduped to distinct paths/names.
- **G5a/G5b**: from the operation overlay: label L resolved on ≥2 hosts with different forms; query
  = "how do I <L words> on <family>"; gold = that host's form or the error. Exclude
  `short-<letter>` labels (not human-readable).
- **Control**: every set scored with host filter on and off; J1/J5 with the 2-R34 host prefilter as
  a variant (does filtering still help at 200k units?).

### 7.3 What we embed — unit text variants (the decision)

| Unit | Variants (v0 = incumbent behaviour) | Why |
|---|---|---|
| program card | **C0** `name — synopsis` · **C1** C0 + description[:240] · **C2** C0 + up to 2 description chunks of ≤256 tokens, program score = max over chunks (= 2-R34) · **C3** synopsis only, no name (does the name token do the work?) | C1 is cheap and likely enough; C2 is what F1 did; C3 measures leakage of the program name |
| option | **O0** label · **O1** `label (forms)` · **O2** O1 + ": " + description · **O3** description only | O2 is the incumbent; O0 alone is the label-map test |
| doc | **D0** title_line · **D1** summary · **D2** title + summary · **D3** title + summary + description[:450] · **D4** description only | summaries are 36 words median; D3 is the long variant (512+ tokens) |
| operation | label words + description (same as option O2) | 17,148 units |
| config/env | **E0** `name: description` · **E1** name only (reverse lookup) | 2,018 + 3,019 records |
| knob | **K0** `knob (kind): name_desc` | 82 units |
| claim | text + subject line (fields fixed by protocol 28; slot left in the spec) | not built |
| prefix | **H0**: the model's own query prefix/instruction only (`query: `, `Instruct: {task}\nQuery:`, `task: search result | query: `, bge's "Represent this sentence…"); documents bare unless the card says otherwise. Also **P0** host-family prefix to test host conditioning | instruction following is unreliable under distractors [W38]; measured with and without for the top 3 |

### 7.4 Metrics

Recall@1/5/10, MRR@10, nDCG@10 at the program / option / doc level (micro and macro by family);
latency (query embed p50/p95, search at 200k units, end-to-end; index build s and ms/unit, index
bytes, peak RSS); rerankers: nDCG@10 after reranking top-50 pools, Δ vs no rerank, ms/pair, top-1
change rate. Confidence intervals by bootstrap (1,000 resamples); two models differ only when CIs
do not overlap. n=200 per job gives ±5.5 pp on recall@5 near 0.85. The incumbent row (bge-small
int8: 17.9 ms/unit, 2.0–3.6 ms query) appears in every table.

### 7.5 What part 2 should measure first

1. **LIGHT, cheap**: bge-small (control) vs granite-97m-r2 vs EmbeddingGemma-300m on **J1 and J2
   only** — decides the query-time embedder in hours, not days.
2. **STANDARD**: Qwen3-0.6B vs harrier-270m/0.6b — index-build time is the deciding risk, not
   quality.
3. **ULTRA**: one API pass (gemini-embedding-001 or text-embedding-3-large, < $10) on J1–J4 to see
   whether an offline quality ceiling exists; do not attempt Qwen3-4B locally (modeled 120 h).

## 8. Suggestions

1. **S1 — adopt "control + 3 challengers" for LIGHT** (S) — bge-small, granite-97m-r2,
   EmbeddingGemma-300m, harrier-270m; the tier table is the shortlist, not a ranking.
2. **S2 — define the unit text now** (S) — C1/O2/D3/E0/K0 as the default variants, with the C3 and
   P0 ablations; this is the "what we embed" decision and it is cheaper to fix before the 200k
   build than after.
3. **S3 — treat index build time as a first-class metric** (S) — every candidate table gets
   ms/unit and 200k-hour columns; the light tier's budget is one overnight run.
4. **S4 — one API pass as the ultra ceiling** (S) — under $12; record price, dims and scores in
   `EMB-results.json`; decide on re-index cost, not on leaderboard rank.
5. **S5 — keep the reranker question to top-50 pools on J1–J3** (S) — Qwen3-Reranker-0.6B
   (GGUF Q4_K_M) vs bge-reranker-v2-m3 control; measure ms/pair, because 933 ms/10 rules the
   control out of query time.
6. **S6 — parse the 5,884 translated pages only if a multilingual model survives the shortlist**
   (M) — granite-97m, bge-m3 and Qwen3 are multilingual; J6 is optional until then.

## 9. Summary

- 48 queries, 57 sources; 22 embedders, 6 rerankers, 10 API models profiled with params, dims
  (MRL), context, licence, availability, reported scores and modeled speed on the M1.
- The 2026 field: Qwen3-Embedding still #1 on held-out RTEB; Harrier-OSS-v1 (MIT), granite
  multilingual r2 (Apache, official ONNX), EmbeddingGemma-300m/2 fill the small tier; Jina's
  current line is non-commercial.
- At 200k units the constraint is index build time: 1 h (bge-small) → 3–9 h (97M–300M) → ~18 h
  (0.6B) → 120–226 h (4B/8B); index size at 384d int8 is 77 MB; an API pass is $7–12.
- Benchmark: 6 jobs, 1,661 queries with gold (J1 355, J2 274, J3 462, J4 340, J5 140, J6 90
  planned), deterministic generators, name-leakage check, unit-variant table, metrics and CI rules.
- Incumbent facts: 17.9 ms/unit, 2.0–3.6 ms query, 87 % program hit@5, 442 MiB RSS; bge-reranker
  int8 933 ms/10 candidates.

## 10. Conclusion

The embedding layer should be chosen by **an index-build budget and a licence filter first, then by
recall on our own six jobs** — not by MMTEB rank. On the evidence available, the shortlist is:
LIGHT bge-small (control), granite-embedding-97m-multilingual-r2, EmbeddingGemma-300m, harrier-oss-v1-270m;
STANDARD Qwen3-Embedding-0.6B (harrier-0.6b, granite-311m-r2 as alternates); ULTRA an API pass
(gemini-embedding-001 / text-embedding-3-large, < $12) rather than a local 4B/8B; RERANKER
Qwen3-Reranker-0.6B vs the bge-reranker-v2-m3 control. Confidence: high on the licence and
availability facts; medium on quality ordering (self-reported, mixed boards); the build-time
column is modeled and would change the tier assignment if a 300M model measured at <5 ms/unit
(the EmbeddingGemma third-party measurement suggests 81 ms/doc, i.e. 9× bge-small — consistent
with the model). What would change the conclusion: a measured recall@5 gap of >10 pp for a
0.6B model over the 97M/300M tier on J1/J2, or an API model failing our offline requirement.

## 11. Sources

| Id | Source | Year |
|---|---|---|
| W01 | MTEB leaderboard — https://leaderboard.mteb.org/ | 2026 |
| W02 | Introducing MTEB v2 — https://github.com/embeddings-benchmark/mteb/blob/main/docs/blog/posts/mteb-v2.md | 2025 |
| W03 | MMTEB: Massive Multilingual Text Embedding Benchmark — https://arxiv.org/abs/2502.13595 | 2025 |
| W04 | CoIR: A Comprehensive Benchmark for Code Information Retrieval — https://arxiv.org/abs/2407.02883 | 2025 |
| W05 | Qwen3 Embedding: Advancing Text Embedding and Reranking Through Foundation Models — https://arxiv.org/abs/2506.05176 | 2025 |
| W06 | Qwen3-Embedding-0.6B model card — https://huggingface.co/Qwen/Qwen3-Embedding-0.6B | 2025 |
| W07 | Qwen3-Embedding-0.6B-GGUF — https://huggingface.co/Qwen/Qwen3-Embedding-0.6B-GGUF | 2025 |
| W08 | Qwen3-Reranker-0.6B model card — https://huggingface.co/Qwen/Qwen3-Reranker-0.6B | 2025 |
| W09 | EmbeddingGemma: Powerful and Lightweight Text Representations — https://arxiv.org/abs/2509.20354 | 2025 |
| W10 | onnx-community/embeddinggemma-300m-ONNX model card — https://huggingface.co/onnx-community/embeddinggemma-300m-ONNX | 2025 |
| W11 | EmbeddingGemma 300M ONNX dynamic int8 — https://huggingface.co/digital-creature/embeddinggemma-300m-onnx-int8 | 2026 |
| W12 | microsoft/harrier-oss-v1-270m model card — https://huggingface.co/microsoft/harrier-oss-v1-270m | 2026 |
| W13 | Microsoft open-sources Harrier — https://awesomeagents.ai/news/microsoft-harrier-oss-v1-multilingual-embeddings/ | 2026 |
| W14 | jina-embeddings-v5-text-nano model card — https://huggingface.co/jinaai/jina-embeddings-v5-text-nano | 2026 |
| W15 | jina-embeddings-v5-text: Task-Targeted Embedding Distillation — https://arxiv.org/abs/2602.15547 | 2026 |
| W16 | jina-embeddings-v3 model card — https://huggingface.co/jinaai/jina-embeddings-v3 | 2024 |
| W17 | jina-embeddings-v4 model card — https://huggingface.co/jinaai/jina-embeddings-v4 | 2025 |
| W18 | jina-reranker-v3 model card — https://huggingface.co/jinaai/jina-reranker-v3 | 2025 |
| W19 | BAAI/bge-m3 model card — https://huggingface.co/BAAI/bge-m3 | 2024 |
| W20 | BAAI/bge-small-en-v1.5 card + BGE docs — https://huggingface.co/BAAI/bge-small-en-v1.5 | 2023 |
| W21 | BAAI/bge-reranker-v2-m3 model card — https://huggingface.co/BAAI/bge-reranker-v2-m3 | 2024 |
| W22 | mixedbread-ai/mxbai-embed-large-v1 card — https://huggingface.co/mixedbread-ai/mxbai-embed-large-v1 | 2024 |
| W23 | mxbai-rerank-large-v2 / ProRank-1.5B card — https://huggingface.co/mixedbread-ai/mxbai-rerank-large-v2 | 2025 |
| W24 | nomic-embed-text-v1.5 card — https://huggingface.co/nomic-ai/nomic-embed-text-v1.5 | 2024 |
| W25 | nomic-embed-text-v2-moe card — https://huggingface.co/nomic-ai/nomic-embed-text-v2-moe | 2025 |
| W26 | snowflake-arctic-embed-l-v2.0 card — https://huggingface.co/Snowflake/snowflake-arctic-embed-l-v2.0 | 2024 |
| W27 | granite-embedding-english-r2 card — https://huggingface.co/ibm-granite/granite-embedding-english-r2 | 2025 |
| W28 | granite-embedding-97m-multilingual-r2 card — https://huggingface.co/ibm-granite/granite-embedding-97m-multilingual-r2 | 2026 |
| W29 | gte-Qwen2-7B-instruct card — https://huggingface.co/Alibaba-NLP/gte-Qwen2-7B-instruct | 2024 |
| W30 | e5-mistral-7b-instruct card + paper arXiv 2401.00368 — https://huggingface.co/intfloat/e5-mistral-7b-instruct | 2024 |
| W31 | LLM2Vec — https://arxiv.org/abs/2404.05961 | 2024 |
| W32 | OpenAI text-embedding-3-large — https://openai.com/index/new-embedding-models-and-api-updates/ | 2024 |
| W33 | Gemini Embedding GA — https://developers.googleblog.com/gemini-embedding-available-gemini-api/ | 2025 |
| W34 | Voyage 4 family — https://blog.voyageai.com/2026/01/15/voyage-4/ | 2026 |
| W35 | Cohere Embed 5 — https://cohere.com/blog/embed-5 | 2026 |
| W36 | Introducing RTEB: Retrieval Embedding Benchmark — https://huggingface.co/blog/rteb | 2025 |
| W37 | Qwen3-Embedding-8B #1 on RTEB — https://www.maximem.ai/blog/best-embedding-models-2026 | 2026 |
| W38 | Your Prompt Should Do More: Effects of Retrieval Instructions in Embedding Models — https://arxiv.org/abs/2610.10508 | 2026 |
| W39 | Qwen3-Embedding-0.6B ONNX — https://huggingface.co/aaatmy/Qwen3-Embedding-0.6B-ONNX | 2025 |
| W40 | Qwen3-Embedding-0.6B ONNX at 4,096 tokens — https://github.com/ironblock/sidekick/pull/115 | 2026 |
| W41 | Binary and scalar embedding quantization — https://huggingface.co/blog/embedding-quantization | 2024 |
| W42 | Balancing hierarchical representation and quantization — https://arxiv.org/abs/2611.06859 | 2026 |
| W43 | Maintaining MTEB: towards long-term usability and reproducibility — https://arxiv.org/abs/2506.21182 | 2025 |
| W44 | Qwen3-Reranker-0.6B GGUF for llama.cpp — https://huggingface.co/Voodisss/Qwen3-Reranker-0.6B-GGUF-llama_cpp | 2026 |
| W45 | MTEB leaderboard and scores — https://www.benchmarkalmanac.com/benchmarks/mteb/ | 2026 |
| W46 | CodeSOTA MTEB evidence snapshot — https://www.codesota.com/benchmark/mteb | 2026 |
| W47 | Baked-in Brilliance: mxbai-rerank-v2 — https://www.mixedbread.com/blog/mxbai-rerank-v2 | 2025 |
| W48 | Elasticsearch Labs: jina-embeddings-v5-text — https://www.elastic.co/search-labs/blog/jina-embeddings-v5-text | 2026 |
| W49 | Best embedding models — https://getaight.ai/blog/best-embedding-models/ | 2026 |
| W50 | Local embedding models in 2026 — https://www.maximem.ai/blog/local-embedding-models | 2026 |
| W51 | Qwen3-Embedding + Qdrant on CPU — https://lilting.ch/en/articles/qwen3-embedding-qdrant-cpu-benchmark | 2026 |
| W52 | ONNX/GGUF availability per candidate — https://huggingface.co/onnx-community/harrier-oss-v1-270m-ONNX | 2026 |
| W53 | MTEB(eng, v2) reference: Mean(Task) over 41 tasks — https://www.llmreference.com/benchmark/mteb-eng-v2 | 2026 |
| W54 | papr-embed code-1 — https://www.papr.ai/blog/introducing-papr-embed-schema-native | 2026 |
| W55 | Qwen3-VL-Embedding and Qwen3-VL-Reranker — https://arxiv.org/abs/2601.04720 | 2026 |
| W56 | stella_en_1.5B_v5 model card — https://huggingface.co/NovaSearch/stella_en_1.5B_v5 | 2024 |
| W57 | google/embeddinggemma-2 model card — https://huggingface.co/google/embeddinggemma-2 | 2026 |

## 12. Proposed change list

| Target | Change |
|---|---|
| roadmap 2-R47 | part 1 done (models + shortlist + benchmark spec); part 2 = run `EMB-bmark.json` |
| protocol 28 knowledge root | add the claim-unit embedding variant (text + subject) to the retrieval unit table; claim units are not yet in the 200k budget |
| protocol 27 documentation corpus | record that 5,884 translated pages (169 locale dirs) are unparsed and gate J6 on that parse |
| (new) protocol 30 embedding layer | pin: unit variants C1/O2/D3/E0/K0, tier shortlists, index build time as a first-class metric, licence filter (no CC-BY-NC) |
| probe layout | `probes/embed/{bmark_sets.py,run_bench.py,score.py}` in part 2; outputs `EMB-results.json`, `EMB-qsents.jsonl` |


## 13. Part 1c — deep fan-out verification (2-R47c)

*Second, deeper pass over the same question: multi-provider fan-out (not brave+exa), the MTEB results
repository read directly for per-task numbers, an HF catalogue sweep, availability/quantisation and
Apple-Silicon speed checks, and the retrieval-design evidence (hybrid, late interaction, prefixes,
MRL). No model downloads, no inference, no API spend. Machine-readable: `EMB-web2.json` (37
research queries + 36 per-provider sweep calls, 32 new sources W58–W89, 20 claims C1c-1..C1c-20,
the recomputed board tables) and 17 new rows + 6 corrections in `EMB-candidates.json → part1c`.
Part 1's sections and tables are not rewritten; where a part-1 fact is superseded it is listed in
§13.9.*

### 13.1 Method and yield

| Provider route | Calls | Results kept | Notes |
|---|---|---|---|
| `web_search_plus(mode=research, count=20)` | 37 | 740 | fused tavily+exa on 35/37 queries, brave on 2; 20 results/query, 4–20 unique domains (mean 13) |
| explicit per-provider sweep (`provider=brave, exa, parallel, keenable, tavily, firecrawl`, count=20) | 36 (6 queries × 6) | 656 | **all six answered**; 108–110 results and 38–74 unique domains per query; keenable capped at 10 |
| **total** | **73** | **1,396** | part 1: 48 calls, brave+exa only |

Primary reads this pass: sparse clone of `embeddings-benchmark/results` (HEAD 2026-12-25, 850 model
dirs, 60 checked out, per-task JSON parsed locally) and the `mteb` benchmark definition files for
the task lists; HF API for 309 catalogue repos plus `config.json`, `README.md`, safetensors totals
and sibling file lists for 40 repos; arXiv API for 2 abstracts; 12 pages parsed for numbers.
The MTEB leaderboard is still a JS app — the repository is the primary source and replaces the
model-card/secondary-snapshot numbers part 1 had to use.

### 13.2 Objective scores from the MTEB results repository

Computed locally: per task, mean of `main_score` on the eval split, hf-subset-filtered where the
benchmark names subsets (AmazonCounterfactual `en`, STS17 `en-en`, STS22.v2 `en`); benchmark =
unweighted mean over the tasks present; **coverage (n/of) is printed with every number** because
most 2026 submissions are partial. Not the leaderboard's own aggregation. Task counts in the current
definition: MTEB(eng, v2) 41, MTEB(Code, v1) 12, MTEB(Multilingual, v2) 131, RTEB(v1) 34.

**LIGHT candidates on a common 33-of-41 eng-v2 grid** (11 models, tasks present for all):

| Model | eng v2 (33-task grid) | eng v2 all 41 | Code v1 (12) | MMTEB v2 (131) | RTEB v1 (34) |
|---|---|---|---|---|---|
| KaLM-embedding-multilingual-mini-instruct-v2.5 | **71.32** | 71.29 (41/41) | 62.47 | 63.46 (33/131) | 55.21 (15/34) |
| jina-embeddings-v5-text-nano *(CC-BY-NC)* | 71.09 | 70.96 (41/41) | 71.09 | 65.23 (125/131) | 64.84 (15/34) |
| embeddinggemma-300m | 68.28 | 68.56 (41/41) | 68.76 | 61.00 (125/131) | 61.15 (16/34) |
| harrier-oss-v1-270m | 66.94 | 67.15 (41/41) | 63.44 | 66.07 (125/131) | 59.17 (29/34) |
| multilingual-e5-large-instruct | 64.38 | 65.11 (41/41) | 60.55 (11/12) | 63.39 (125/131) | 61.62 (28/34) |
| granite-embedding-english-r2 | 63.18 | 62.84 (41/41) | 57.22 | 64.19 (24/131) | 51.88 (28/34) |
| snowflake-arctic-embed-l-v2.0 | 63.01 | 63.12 (41/41) | 53.24 (11/12) | 57.03 (125/131) | 61.74 (28/34) |
| mxbai-embed-large-v1 | 62.39 | 63.54 (41/41) | 47.90 (11/12) | 45.88 (125/131) | 47.03 (28/34) |
| granite-embedding-small-english-r2 | 61.49 | 61.07 (41/41) | 55.84 | 62.21 (24/131) | 49.35 (28/34) |
| **bge-small-en-v1.5** (control) | 60.38 | 61.48 (41/41) | 47.33 (11/12) | 43.68 (125/131) | 43.77 (28/34) |
| nomic-embed-text-v1.5 | 58.22 | 59.51 (41/41) | 40.39 (11/12) | 44.27 (125/131) | 19.69 (6/34) |

New rows on the same boards: **pplx-embed-v1-0.6b** code v1 75.85 (12/12), MMTEB 64.37 (17/131),
eng v2 58.22 (3/41 only); **gte-modernbert-base** eng v2 73.43 (27/41), code 71.10 (10/12), vendor
MTEB-en v1 64.38 / BEIR 46.47 / CoIR 59.24; **KaLM-v2.5** as above; **blink-8M** eng v2 55.35 (41/41);
**blink-code-16M** CoIR 46.82 (10/12); **Nemotron-3-Embed-1B** RTEB 77.12 (28/34); **Nemotron-3-Embed-8B**
RTEB 80.06 (29/34); **voyage-4-nano** RTEB 71.78 on **one** task (1/34) — no comparable number.

Readings:

- **The LIGHT ordering is stable and the spread is ~11 points**: 71.3 (KaLM-v2.5) → 60.4 (bge-small)
  on 33 common tasks. EmbeddingGemma-300m (68.28) and harrier-270m (66.94) are where part 1 put them;
  **granite-97m-r2 cannot be placed on this grid** (29/41 tasks), its 60.35 all-task mean is depressed
  by the 12 missing tasks and must not be compared with the 41/41 rows.
- **The ordering inverts on retrieval-only and on code.** On the 10 eng-v2 retrieval tasks (41/41
  models): Qwen3-8B 69.44 > Qwen3-4B 68.46 > gemini-001 64.35 > **Qwen3-0.6B 61.83** > jina-v5-nano
  58.80 > arctic-l-v2 58.56 = KaLM-v2.5 58.45 = harrier-0.6b 58.45 > granite-english-r2 56.43 >
  EmbeddingGemma-300m 55.69 > bge-small 55.36 > harrier-270m 53.90 > embeddinggemma-2 51.33. On
  MTEB(Code, v1) (12/12 models): Qwen3-8B 80.69, Qwen3-4B 80.07, pplx-embed-v1-4b 78.73,
  embeddinggemma-2 77.88, gemini-001 76.00, **pplx-embed-v1-0.6b 75.85**, **Qwen3-0.6B 75.42**,
  jina-v5-small 73.34, harrier-0.6b 72.17, jina-v5-nano 71.09, EmbeddingGemma-300m 68.76,
  harrier-270m 63.44, granite-97m-r2 60.43, granite-english-r2 57.22, **bge-small 47.33**,
  nomic-v1.5 40.39, mxbai-large 47.90.
- **Per-task code numbers say where the gap is** (nDCG@10): `AppsRetrieval` — bge-small 5.64,
  nomic-v1.5 3.21, mxbai 6.05, granite-english-r2 13.96, harrier-270m 18.16, granite-97m 50.24,
  Qwen3-0.6B 75.34, EmbeddingGemma-300m 84.39, embeddinggemma-2 89.29, Nemotron-3-1B 85.57;
  `SyntheticText2SQL` (synthetic text → SQL, the closest board analogue to our structured records) —
  bge-small 45.12, nomic-v1.5 48.12, granite-97m 52.31, EmbeddingGemma-300m 58.42, harrier-270m 59.65,
  Qwen3-0.6B 76.74, Qwen3-8B 78.75; `CodeSearchNetRetrieval` is flat (77–93 for every 2024+ model).
  A query→command retrieval task resembles AppsRetrieval/SyntheticText2SQL far more than
  CodeSearchNet — which is the mechanism behind the F1 misses part 1 recorded, and argues for
  measuring `AppsRetrieval`-class ability in part 2.
- **RTEB(v1) (held-out retrieval) with ≥28 of 34 tasks**: Nemotron-3-Embed-8B 80.06 (29), Nemotron-3-Embed-1B
  77.12 (28), gemini-embedding-001 76.61 (28), voyage-4 76.08 (29), Qwen3-8B 73.70 (29), Qwen3-4B
  71.92 (29), text-embedding-3-large 65.95 (28), arctic-l-v2 61.74 (28), e5-large-instruct 61.62 (28),
  bge-m3 59.18 (28), harrier-270m 59.17 (29), text-embedding-3-small 59.17 (28), nomic-v2-moe 55.04
  (29), granite-english-r2 51.88 (28), bge-large 48.90 (28), bge-base 47.40 (28), mxbai-large 47.03
  (28), bge-small 43.77 (28). RTEB(eng, v1) and RTEB(Code, v1) are thinner still (19–20/21 and 8–9/13).
- **Two score discrepancies worth measuring rather than trusting.** (a) The repository submission for
  **embeddinggemma-2 is 66.31 on eng v2 (41/41), 2.15 below its card's 68.46** and below
  embeddinggemma-300m 68.56; the biggest per-task gaps are ArguAna 59.83 vs 71.54, FiQA2018 32.33 vs
  47.74, Touche2020 43.43 vs 58.90, StackExchangeClustering 64.08 vs 90.94 — prompt/task-prefix setup
  is the likely cause and is not verified here. Part 1's "text quality unchanged" holds on the card
  (61.36 vs 61.15 MMTEB v2; code 78.68 vs 68.76) but not in the repository. (b) **Part 1's "Qwen3-Embedding-8B
  still 1st on RTEB in Nov 2026" is stale**: NVIDIA announced Nemotron-3-Embed-8B as RTEB #1 in July
  2026 (78.5 %) and the repository agrees (80.06 vs 73.70).

### 13.3 HF catalogue sweep — what was missing, what does not exist

HF API, `pipeline_tag=feature-extraction`, top 100 by downloads, likes and trending + 18 vendor
searches = 309 distinct repos screened (2025–2026 `createdAt`). 17 rows added to
`EMB-candidates.json` (marked `NEW`), all with params from safetensors, dims/ctx from `config.json`,
licence and ONNX/GGUF/MLX from the sibling file lists:

| New model (year) | Params | Dims (MRL) | Ctx | Licence | Builds | Note |
|---|---|---|---|---|---|---|
| **pplx-embed-v1-0.6b** (2026-01) | 596M | 1024 (256–1024) | 32k | MIT | official ONNX (int8+binary out), GGUF/MLX community | code 75.85 (12/12); no instruction prefix |
| **voyage-4-nano** (2026-01) | 346M | 2048 (256–2048) | 32k | Apache-2.0 | official GGUF, onnx-community ONNX | Voyage 4 in open weights; 1/34 RTEB tasks only |
| **LFM2.5-Embedding-350M** (2026-05) | 354M | 1024 | **512 doc** | LFM Open License v1.0 | official GGUF/MLX/ExecuTorch/LiteRT | vendor NanoBEIR-nl 0.577 vs Qwen3-0.6B 0.556; 1.5 ms query |
| **KaLM-…-mini-instruct-v2.5** (2025-09) | 494M | 896 (64–896) | 32k | Apache-2.0 | GGUF community | best sub-0.5B on eng v2 (71.29, 41/41) |
| **gte-modernbert-base** (2025-01) | 149M | 768 | 8k | Apache-2.0 | ONNX/GGUF community, MLX 8-bit | eng v2 73.43 (27/41); vendor BEIR 46.47, CoIR 59.24 |
| **hs-embed-1** (2026-10) | 112M (13M active) | 384 (64–384) | 8k | MIT | int8 ONNX in repo | ModernBERT; no scores |
| **EdgeCoder-Multilingual-61M / 31M** (2026-10) | 61M / 31M | 384 | 8k | Apache-2.0 | GGUF community | code-capable FlashDeBERTa; eng v2 mean(type) 50.4 |
| **blink-code-16M / blink-8M** (2026-11) | 16M / 7.7M | 256 | 512 | MIT | static, 16 MB int8 | no transformer forward; CoIR 46.82; eng v2 55.35 |
| **Nemotron-3-Embed-1B / 8B** (2026-07) | 1.14B / 8B | 2048 / 4096 | 262k | OpenMDW-1.1 | NVFP4 variant, NIM | RTEB 77.12 / 80.06 |
| **zembed-1** (2026-03) | 4.02B | 2560 | 40k | Apache-2.0 | GGUF/MLX community | partial boards |
| **mxbai-embed-2d-large-v1** (2024-03) | 335M | 1024 (2-D MRL) | 512 | Apache-2.0 | ONNX in repo | mixedbread's newest embedder on the hub |
| jina-embeddings-v5-text-small (2026-01) | 596M | 1024 (32–1024) | 32k | **CC-BY-NC** | official GGUF + MLX | excluded; eng v2 71.16 (40/41) |
| bge-en-icl (2024-07) | 7.1B | 4096 | 32k | Apache-2.0 | GGUF/GPTQ community | in-context learning, needs example passages; not indexable |
| nomic-embed-text-v2-moe (2025-02) | 475M | 768 (64–768) | 512 | Apache-2.0 | official GGUF | was excluded without a score; repo 63.38 eng v2, 40.48 code — exclusion still holds on the 512 cap |

**Verified absences** (searched 2026-12-25): no Qwen4-Embedding, no jina v6, no bge v3, no
snowflake-arctic-embed v3 (the newest Snowflake embedders remain arctic-embed-l/m-v2.0 from 2024-11),
no new mixedbread embedder after mxbai-embed-large-v1/2d-large-v1, no new stella, e5, LLM2Vec or
MiniLM line (all still 2023–2024 controls). Seen and not added: `google/embeddinggemma-biomed`
(biomedical, Gemma licence), `mistralai/Mistral-Multimodal-Embed-1B`, WeMM/Qwen3-VL/jina-omni
(multimodal), KaLM-Gemma3-12B (12B), Nemotron-3.5-Embed-1B/8B (newer NVIDIA line, 22 result files,
no board rows yet), `allenai/specter3-base` (science), Linkup racine-late/sparse (2026-12, too new).

### 13.4 ONNX / GGUF / MLX availability and quantisation

| Model | Official ONNX | GGUF | MLX | Notes |
|---|---|---|---|---|
| bge-small-en-v1.5 (control) | ONNX in repo (int8 in pipeline) | yes — ggml-org Q8_0, CompendiumLabs 1.1M dl | mlx-community 4/6/8/bf16 | the only model with a published 5-backend measurement (§13.5) |
| embeddinggemma-300m | onnx-community (+ q8_0 QAT GGUF) | ggml-org, unsloth | mlx-community | weight-only int8 is slower than fp32 on CPU (part 1) |
| embeddinggemma-2 | onnx-community (incl. q4/quantized) | ggml-org, unsloth | mlx-community bf16/8bit/mxfp8 | 744M |
| granite-97m-r2 | **official repo**: onnx quint8_avx2 + OpenVINO int8 | community (mykor, cstr) | none | ModernBERT → see int8 caveat |
| granite-311m-r2 | official (same pattern) | community | none | |
| harrier-270m / 0.6b | onnx-community + int8 community | community (mradermacher, SuperPauly) | majentik 4/8-bit | |
| Qwen3-Embedding-0.6B | onnx-community (q8/q4/int8) | **official** | mlx-community 4bit-DWQ (20k dl) | |
| gte-modernbert-base | community int8/f16 | community | caslca 8-bit | ModernBERT → see caveat |
| pplx-embed-v1-0.6b | **official** (int8 + binary outputs) | community | community | int8/binary *native*, no quantisation step |
| voyage-4-nano | community (onnx-community) | **official** | community | |
| LFM2.5-Embedding-350M | community int8/fp16 | **official** | mlx-community 4/8-bit/bf16 | also ExecuTorch, LiteRT |
| hs-embed-1 | onnx/model.onnx (int8) in repo | none | none | 13M active params |
| jina v5-text-nano/small | community | **official** | **official** | part 1 said "ST only" — corrected (§13.9) |

Quantisation evidence: **naive dynamic int8 is not safe on ModernBERT** — the class that supplies
granite-97m/311m-r2, gte-modernbert-base and hs-embed-1. A 2026 write-up on a ModernBERT embedder
measured worst-case cosine **0.9656** and STS Spearman 0.979 against FP32 with naive dynamic QUInt8;
keeping 84 nodes (56 dynamic attention MatMuls + 28 `mlp.Wo`) in FP32 restores min cosine 0.9988 and
still runs **104.68 ms vs 302.79 ms** for PyTorch FP32 at 39 tokens (2.89x) and 507.12 vs 667.91 ms
ONNX FP32 at 225 tokens [W79]. Arm64 per-channel dynamic int8 on MiniLM: **2.45x, −0.0096 STS**
[W80]. Practical rule for part 2: export int8 per architecture and check cosine parity on 200 of our
own units before adopting; for ModernBERT rows, quantise with the two W-avoidance exclusions or use
the official OpenVINO/int8 build as shipped.

### 13.5 Apple Silicon speed — what is measured now

| Measurement | Value | Kind |
|---|---|---|
| bge-small-en-v1.5, short bucket, sentences/s, **M5 Max / M4 Pro** | llama.cpp Metal 1,176 / 933 · MLX batch=100 3,099 / 869 · MLX batch=1 562 / 384 · CoreML GPU 572 / 173 · **CoreML ANE 89 / 80** · CoreML CPU 59 / 73 | measured 5 backends [W77] |
| Qwen3-Embedding-0.6B, MLX, M2 Max 32 GB | single embedding 1–3 ms; batch 32 **44,000 tokens/s** | measured [W78] |
| LFM2.5-Embedding-350M | query embedding 1.5 ms (vendor) | measured [W64] |
| EmbeddingGemma-300m int8, Apple M-series, 4 threads | 9.6 ms query (14 tok) / 81 ms doc (171 tok) | measured [W11], part 1 |
| bge-small int8 ONNX, 256-token unit, 4 threads | 17.9 ms/unit | measured (2-R34) |
| CPU spread across machines | 6.85x between fastest and slowest of 8 CPUs (847 vs 124 sentences/s) | measured [W89] |
| Apple Silicon vs 1–2 vCPU cloud VM | order-of-magnitude throughput gap; runtime choice can dominate on small VMs | measured [W88] |

Consequences: (a) **ANE is the wrong backend for this workload** — CoreML on the Neural Engine is
slower than llama.cpp Metal by ~13x on bge-small (89 vs 1,176 sentences/s), and even CoreML GPU is
only half of Metal; MLX batched is the fast path. (b) **The build-time column in part 1 is ONNX-CPU
only and it distorts the STANDARD tier**: 44,000 tokens/s at batch 32 implies ~20 min for 51.2M
tokens (200k units × 256), against the 17.8 h modeled for Qwen3-0.6B — a 50x gap. That number is one
third-party repo on an M2 Max with short texts, not our corpus; part 2 must measure it, and until
then the "0.6B is 18× the LIGHT build cost" claim should be treated as path-dependent, not a
property of the model. (c) Still **no published Apple-Silicon measurement for granite-97m-r2,
harrier-270m/0.6b, gte-modernbert-base, hs-embed-1, pplx-embed or voyage-4-nano** — the field is
thin where our shortlist is.

### 13.6 Retrieval-design evidence

**Hybrid dense + BM25 — worth it, and nearly free for us.** The only measured head-to-head on short
technical text: blink-code-16M alone scores 46.82 CoIR / 34.67 RTEB(Code); **BM25 alone** 42.31 /
29.90; adding BM25 to the dense model gives **+2.54 CoIR, +1.33 RTEB(Code), +5.13 CodeEditSearch**
(min-max score fusion, top-100 each) [W68]. BM25's BEIR-18 mean is 43.4 nDCG@10 and the two families
fail orthogonally: exact terms, rare vocabulary and structured constraints for BM25, paraphrase for
dense [W82]. Our graph already carries a TF-IDF index (2-R40) — that is the lexical arm at zero
model cost. Expect most of the gain on J1h (vocabulary-gap intents), J2 (option-label words) and
J4 (path/variable names), i.e. exactly the sets where F1's dense misses sat.

**Late interaction (ColBERT/ColPals) — not for us.** Same-backbone gain is real but small at our
size: LFM2.5-350M ColBERT 0.605 vs dense 0.577 (NanoBEIR multilingual avg), 0.694 vs 0.691 (English);
pplx-embed-v2-late (128-d per token, MaxSim) and Microsoft Embedding 1 (32×128-d vectors) push the
same trade. Cost: one vector per token ≈ **42x a MiniLM index**, 62 KiB/passage; PLAID compression
brings 608k vectors to 92 MB, "comparable to a 4,096-d dense index" [W83]. For 200k short units the
dense index is 77–205 MB; multi-vector would be 3–8 GB before compression and needs MaxSim per query.

**Instruction prefixes — follow the card, expect ≤3 % except for E5.** Measured on three small
models [W81]: E5 prefixes are load-bearing (dropping both costs 1.6 nDCG@10 on FiQA, CI −2.7..−0.6,
within noise on SciFact/NFCorpus); **putting `passage: ` on E5 queries costs 22.1 points on FiQA**
(0.373→0.151) and halves recall@10 (0.447→0.196); bge-v1.5's instruction is optional (+1.7 FiQA,
−1.7 SciFact); adding E5 prefixes to all-MiniLM **hurts** 1.2–1.5 points. pplx-embed drops
instruction prefixes by design and prices instruction tuning at "2 %–3 % lift" with prompt-selection
risk [W61]; EmbeddingGemma-2 requires task prefixes and `title: none | text: …` formatting [W74];
Qwen3/E5 keep `Instruct: … Query:` / `query: `. So: H0 (the model's own prefix) stays the default,
one ablated arm without prefixes for the top-2 models only, never prefix a model trained without one.

**Matryoshka — a search-speed option, not a storage need.** EmbeddingGemma-2 at fixed prompts [W74]:
768→512 costs 0.05 eng v2 / 1.44 code; 768→**256 costs 0.68 / 2.50**; 768→128 costs 2.78 / 7.27.
With a 77–205 MB int8 index, storage does not force truncation; if search latency on 200k×1024 becomes
visible, truncate to 256 (re-normalise) and accept under 1 point on eng v2. The 2026 hierarchical/quantisation
study part 1 cited [W42] (0.06 at 8d) matches the "cliff at ≤128d" shape.

**Why our queries are lexical** — nothing new: FreshStack (below) shows unsupervised retrieval
models underperform on technical documentation; the DocsQA and hybrid results above both point at
keeping exact-term matching as a first-class path.

### 13.7 2026 benchmarks for English technical / documentation / structured text

| Benchmark | What it is | Relevant result |
|---|---|---|
| **DocsQA** (arXiv 2612.23599, 2026-12) | 467 real GitHub-Discussion questions → 4,860 documentation pages across four software products; 601 question-page labels; 5 static retrievers, 2 search settings, 3 agents over 1,401 episodes | indexed search agents used 59.0–60.5 % fewer runtime tokens than a filesystem agent; mean weighted answer coverage 71.1–72.2 % with all paired CIs spanning zero; page recovery, coverage and token use are separate metrics |
| **FreshStack** (NeurIPS 2025 D&B, arXiv 2504.13128) | five niche technical-documentation domains from community Q&A; nugget-level support; hybrid/fusion retrieval | out-of-the-box retrievers significantly underperform the oracle on all five domains; **rerankers failed to improve first-stage retrieval on 2 of 5 topics** |
| **MTEB(Code, v1)** (CoIR 10 + 2) | code retrieval incl. text→SQL | per-task table in §13.2; AppsRetrieval/SyntheticText2SQL separate models, CodeSearchNet does not |
| **RTEB(v1)** | held-out retrieval incl. `FreshStackRetrieval`, `SWEbenchCodeRetrieval`, `DS1000Retrieval`, `WikiSQLRetrieval`, `AppsRetrieval` | RTEB(Code, v1) rows exist for 8–9/13 tasks per model: bge-small 47.06, EmbeddingGemma-300m 65.36, Qwen3-0.6B 79.48, granite-97m 66.76, granite-311m 70.73, harrier-270m 52.85 |
| **CodeEditSearch** (blink-code card) | retrieves a code change (diff) from its commit message; 7 of 13 languages held out, **incl. Shell** | blink-code-16M 49.58 vs BM25 44.39; hybrid +5.13 — the only Shell-inclusive retrieval result found |
| **thehclab CPU shootout** (2026-04) | technical Q&A accuracy vs latency on CPU | a 384-d 2022 model beats a 1536-d 2024 model at one-third the latency |

No 2026 benchmark evaluates embedders specifically on **CLI command lines, option strings or man-page
text**; FreshStack's Shell/CLI-adjacent coverage (CodeEditSearch) and RTEB(Code) are the closest, and
our own J1–J5 sets remain the only measurement that fits the corpus. This supports S2/S3 of part 1
and adds one metric: **report tokens-per-answered-query** as DocsQA does, since that is where index
search pays off for an agent.

### 13.8 Does the shortlist survive?

Yes, with two additions and four corrections:

| Tier | Part 1 shortlist | Part 1c verdict |
|---|---|---|
| LIGHT | bge-small (control), granite-97m-r2, EmbeddingGemma-300m, harrier-270m | **Holds.** Repo numbers put EmbeddingGemma-300m (68.28 grid) above harrier-270m (66.94) above bge-small (60.38); granite-97m-r2 still has no comparable board row. **Add gte-modernbert-base** (149M, Apache-2.0, 8k, ONNX/GGUF community, vendor BEIR 46.47 / CoIR 59.24) and **KaLM-v2.5** (494M, Apache-2.0, best sub-0.5B at 71.29) as extra challengers; **voyage-4-nano** as a watch item (no comparable public numbers). |
| STANDARD | Qwen3-Embedding-0.6B (harrier-0.6b, granite-311m-r2, bge-m3 alternates) | **Holds** on quality (eng v2 69.37, eng-retrieval 61.83, code 75.42, RTEB 67.90 @19/34). Its build-time penalty is **path-dependent** (MLX 44k tok/s), to be measured. **Add pplx-embed-v1-0.6b** as alternate: MIT, official int8-native ONNX, code 75.85 (12/12). |
| ULTRA | API pass (gemini-embedding-001 / text-embedding-3-large) | **Holds**; add **Microsoft Embedding 1** (Azure preview, dense + late interaction) as a third API arm and record that the RTEB ceiling is now **Nemotron-3-Embed-8B (80.06 / 77.12 for the 1B)** rather than Qwen3-8B. |
| RERANKER | Qwen3-Reranker-0.6B vs bge-reranker-v2-m3 control | **Holds**; FreshStack's 2/5 null result on technical docs is the reason part 2 measures rerank as an ablation, not a default. |

### 13.9 What changed versus part 1

1. **RTEB #1 is NVIDIA, not Qwen** (since 2026-07): Nemotron-3-Embed-8B 80.06 (29/34) vs Qwen3-8B
   73.70; Nemotron-3-Embed-1B 77.12. Part 1's §5.1/§5.4 should read "Qwen3-Embedding-8B was RTEB #1
   until July 2026".
2. **jina v5 does have official GGUF and MLX builds** (part 1: "ST only"); licence still excludes it.
3. **EmbeddingGemma-2's repository submission is 2.15 points below its card** on eng v2 (66.31 vs
   68.46, below embeddinggemma-300m in the same run) with four tasks far apart; "text quality unchanged"
   is card-only until re-measured.
4. **Build times: the modeled column is ONNX-CPU only.** MLX batching makes Qwen3-0.6B ~20 min per
   200k×256-token pass on an M2 Max (44k tok/s), not 17.8 h; ANE/CoreML is the slow backend for this
   workload (89 sentences/s on bge-small vs 1,176 llama.cpp Metal). Re-measure before tiering.
5. **Naive dynamic int8 is unsafe for the ModernBERT shortlist rows** (granite r2, gte-modernbert,
   hs-embed-1): min cosine 0.966 → 0.9988 only with 84 nodes kept FP32, still 2.89x faster than FP32.
6. **nomic-embed-text-v2-moe now has board numbers** (eng v2 63.38, code 40.48): exclusion still holds
   on the 512-token cap and absent code ability, but it is mid-LIGHT on English, not a marginal model.
7. **17 new rows** (`EMB-candidates.json`, `new_in: 2-R47c`), 32 new sources, 20 claims; **no part-1
   value was edited in place** — the six superseded facts are listed as `corrections X-1..X-6` in the
   JSON and here.

### 13.10 Sources added in this pass

| Id | Source | Year |
|---|---|---|
| W58 | MTEB results repository — https://github.com/embeddings-benchmark/results | 2026 |
| W59 | MTEB benchmark definitions (benchmarks.py, rteb_benchmarks.py) — https://github.com/embeddings-benchmark/mteb | 2026 |
| W60 | HF API catalogue sweep (feature-extraction top-100 ×3 + 18 vendor searches) — https://huggingface.co/api/models | 2026 |
| W61 | perplexity-ai/pplx-embed-v1-0.6b model card | 2026 |
| W62 | perplexity-ai/pplx-embed-v2-late-0.6b model card | 2026 |
| W63 | MongoDB/voyage-4-nano model card | 2026 |
| W64 | LiquidAI/LFM2.5-Embedding-350M model card (+ GGUF/MLX/ExecuTorch/LiteRT) | 2026 |
| W65 | KaLM-Embedding/KaLM-embedding-multilingual-mini-instruct-v2.5 model card | 2025 |
| W66 | knowledgator/EdgeCoder-Multilingual-61M and EdgeCoder-31M model cards | 2026 |
| W67 | hindsight-ai/hs-embed-1 model card | 2026 |
| W68 | minishlab/blink-code-16M-int8 and blink-8M model cards | 2026 |
| W69 | Alibaba-NLP/gte-modernbert-base model card | 2025 |
| W70 | nvidia/Nemotron-3-Embed-1B-BF16 model card | 2026 |
| W71 | NVIDIA: Nemotron 3 Embed ranks #1 overall on RTEB — https://huggingface.co/blog/nvidia/nemotron-3-embed-wins-rteb | 2026 |
| W72 | zeroentropy/zembed-1-embedding model card | 2026 |
| W73 | mixedbread-ai/mxbai-embed-2d-large-v1 model card | 2024 |
| W74 | google/embeddinggemma-2 model card (MRL and text-quality tables) | 2026 |
| W75 | google/embeddinggemma-biomed model card | 2026 |
| W76 | BAAI/bge-en-icl model card | 2024 |
| W77 | Apple Silicon embedding benchmark, five backends on bge-small — https://pmcdade.org/blog/apple-silicon-embed-bench/ | 2026 |
| W78 | jakedahn/qwen3-embeddings-mlx (MLX Qwen3-Embedding server) | 2026 |
| W79 | Avoiding ModernBERT GeGLU collapse in dynamic INT8 ONNX — https://huggingface.co/blog/ridloabelian/avoiding-modernbert-geglu-collapse-in-dynamic-int8 | 2026 |
| W80 | armbench-minilm: FP32→INT8 MiniLM on native Arm64 | 2026 |
| W81 | Do E5 and BGE embeddings need query and passage prefixes? (measured) — https://mixpeek.com/guides/do-e5-and-bge-embeddings-need-query-and-passage-prefixes | 2026 |
| W82 | When embeddings aren't enough: hybrid retrieval decision framework — https://tianpan.co/blog/2026/04/17/hybrid-retrieval-architecture-beyond-embeddings | 2026 |
| W83 | Multi-vector (late interaction) embedding models with Sentence Transformers — https://huggingface.co/blog/multi-vector-encoder | 2026 |
| W84 | DocsQA (arXiv 2612.23599) | 2026 |
| W85 | FreshStack (arXiv 2504.13128, NeurIPS 2025 D&B) | 2025 |
| W86 | Microsoft Embedding 1 (Azure Cosmos DB preview) — https://devblogs.microsoft.com/cosmosdb/microsoft-embedding-one/ | 2026 |
| W87 | Embedding model shootout: accuracy vs speed on CPU — https://www.thehclab.com/articles/embedding-model-shootout | 2026 |
| W88 | Embedding models on affordable cloud VMs and Apple Silicon — https://nullmirror.com | 2026 |
| W89 | CPU embedding benchmark: 8 CPUs tested — https://treeru.com/en/blog/cpu-embedding-benchmark-tool | 2026 |
