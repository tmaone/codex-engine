---
id: "D370"
type: "dec"
title: "ORD-216 continuation A (T220 vector half) — the eight unmeasured embedders measured (6 run, 2 recorded not runnable: pplx no GGUF/arch, Param2 no GGUF); voyage ceiling stands; rerankers: gte-reranker-modernbert-base measured and replaces Qwen3-Reranker 0.6B as the pick (qwen3 0.6371 vs 0.6235, bge 0.6042 vs 0.5697, 4.3× faster), mxbai-base-v2 degraded in harness (0.0663/0.0639, prompt-template class), five rerankers queued, hs-rerank-1 ONNX-only recorded; rerank_eval fixed (os import, empty-chunk index remap)"
status: "agreed"
defined_in: "ORD-216 (T220) continuation A 2027-01-02; D0366 (evaluation protocol); D0367 (partial T220); EVAL-LANDSCAPE-2027 §§3–4; EMBEDDERS-RESULTS.md §The unmeasured eight; RERANKERS-RESULTS.md §8"
reason: "continuation A closed the vector half: six embedders measured on the frozen set, two recorded with reasons; reranker pick changed by measurement (gte-reranker-modernbert-base); remaining rerankers queued in eval/rerank/run_unmeasured.sh"
refs: ["D366", "D367", "D368", "D369"]
---

## Embedders (8) — measured 6, recorded 2

On the frozen 531-doc / 212-query set (`eval/embed/MANIFEST.json`), harness `eval/embed/measure.py`,
llama-server v1.3.0-dev (f1abd29) full build, sequential (`eval/embed/run_unmeasured.sh`):

| model | GGUF | dims | chunks | dense nDCG@10 | hybrid nDCG@10 | q p50 | chunks/s | RSS |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| granite-embedding-small-english-r2 (Apache-2.0) | Q8_0 | 384 | 2790 | 0.5631 | 0.8077 | 10.19 ms | 64.15 | 201.5 MB |
| EmbeddingGemma-biomed (health-ai-developer-foundations) | Q8_0 | 768 | 2790 | 0.4705 | 0.7952 | 21.85 ms | 14.29 | 536.2 MB |
| Bilge-embedding-1B (bilge-community-1.0) | Q8_0 | 2048 | 6528 (384-char) | 0.3534 | 0.6870 | 37.26 ms | 9.84 | 1470.6 MB |
| WeMM-Embedding-Omni-0.9B (Apache-2.0, text path) | Q4_K_M | 1024 | 2790 | 0.5135 | 0.8052 | 37.22 ms | 5.17 | 1474.0 MB |
| Qwen3-Embedding-8B (Apache-2.0) | Q4_K_M | 4096 | 2790 | 0.5750 | 0.8331 | 288.6 ms | 0.55 | 5784.5 MB |
| Qwen3-VL-Embedding-8B (Apache-2.0, text path) | Q4_K_M | 4096 | 2790 | 0.5607 | 0.8092 | 295.6 ms | 0.55 | 5773.0 MB |

- Not measured: `pplx-embed-v2-late-9b` (MIT) — no GGUF for late-9b (only
  ariurez/pplx-embed-v2-context-9b-GGUF Q8_0 exists, sibling variant), and llama.cpp master has no
  `pplx` architecture. `Param2-Embedding-1.4B` (Apache-2.0, gated) — no GGUF found; custom
  modeling code, no converter path.
- **Verdict: none beats voyage-4-nano** (dense 0.6085 / hybrid 0.8362). Nearest is
  Qwen3-Embedding-8B (hybrid 0.8331 just below, dense 0.5750 below, 18× the query latency, 6× the
  RSS). granite-small-r2 is the tiny fast-tier winner (0.5631/0.8077 at 10.19 ms, 64 chunks/s,
  201.5 MB; beats granite-97m-r2). Picks unchanged; ceiling unchanged.
- Licence ledger extended (`eval/embed/LICENCES.md`); EmbeddingGemma-biomed (Google Health AI
  Developer Foundations terms) and Bilge (bilge-community-1.0, base card gated — terms not
  readable with this token) are terms-conditioned.

## Rerankers (8) — 2 measured, 5 queued, 1 recorded

Harness `eval/rerank/rerank_eval.py`, top-50 docs of the qwen3 and bge stage-1 lists, v1.3.0-dev
full build `--reranking`, ctx 8192/32768. Fixes: missing `import os`; chunk-index remap for the
saved vec files (one empty chunk, doc D0296, old index 1710 → current 2790-chunk list). Stage-1
reproduces the baseline exactly (qwen3 0.5801 / bge 0.4451).

| reranker | source | stage-1 nDCG@10 | reranked nDCG@10 | p50 / 50-doc query | docs/s |
|---|---|---:|---:|---:|---:|
| **gte-reranker-modernbert-base** (Apache-2.0, Q8_0 161 MB) | qwen3 | 0.5801 | **0.6371** | 5.96 s | 7.6 |
| | bge | 0.4451 | **0.6042** | 6.44 s | 7.0 |
| Qwen3-Reranker 0.6B (previous pick) | qwen3 | 0.5801 | 0.6235 | 25.5 s | 1.9 |
| | bge | 0.4451 | 0.5697 | 26.9 s | 1.8 |
| mxbai-rerank-base-v2 (Apache-2.0, Q8_0 531 MB) | qwen3 | 0.5801 | 0.0663 degraded | 13.8 s | 3.6 |
| | bge | 0.4451 | 0.0639 degraded | 15.1 s | — |

- **Pick changed: gte-reranker-modernbert-base (Apache-2.0)** — beats Qwen3-Reranker 0.6B on both
  sources and is ~4.3× faster; fallback Qwen3-Reranker 0.6B.
- mxbai-rerank-base-v2 degraded in harness: scores returned without server errors, 3-doc probe
  ranks correctly (−0.27/−0.70/−0.70), metrics collapse — card prompt template not applied by
  /v1/rerank; same class as the ms-marco degraded row; not adopted.
- Queued (GGUFs fetched, driver running sequentially): mxbai-rerank-large-v2, Nemotron-3.5-Rerank
  1B (openmdw-1.1), Qwen3-Reranker 4B, zerank-2, Nemotron-3.5-Rerank 8B rank, Qwen3-Reranker 8B.
- hs-rerank-1 (MIT, int8 ONNX only): no GGUF, no python onnxruntime, no ONNX rerank harness —
  recorded, not measured.
