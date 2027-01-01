# EMBEDDERS-EXIT — T216 (ORD-212) embedders, thorough — exit

Date: 2027-01-01 · Order: ORD-212 · Record: D361 · Results:
`docs/implementation/plans/EMBEDDERS-RESULTS.md` · Harness: `eval/embed/` · Numbers:
`eval/embed/results/*.json` · Bench row: `benches/M3.5.md`.

## Acceptance (ORD-212) — Table A

| # | Criterion | Verdict | Evidence |
|---|---|---|---|
| 1 | `eval/embed/LICENCES.md` with a licence per candidate read from the card (CC-BY-NC marked measure-only) | **PASS** | `eval/embed/LICENCES.md`: every licence read from the HF model API (`cardData.license`, `gated`) + README override (Jina v4 = Qwen Research License); apache/mit table, measure-only table (Jina v3/v5, NV-Embed-v2, Linq-Embed = cc-by-nc-4.0), terms-conditioned (EmbeddingGemma 300M = Gemma Terms, gated), not-found table (Harrier-OSS-v1-27B, gte-Qwen3-8B, KaLM 12B = 404) |
| 2 | the frozen query set + manifest; every candidate measured (or a recorded reason it was not) | **PASS (5 measured, rest recorded)** | `eval/embed/MANIFEST.json`: 531 docs sha256 `da247478…aeb`, 212 queries sha256 `64751d6d…2da`; five models measured (`results/*.json`); every unmeasured candidate has its reason in `EMBEDDERS-RESULTS.md` §What was not measured (not on host / ONNX-only / 404) |
| 3 | the results table with the metrics of §C and the ceiling statement of §D | **PASS** | `EMBEDDERS-RESULTS.md` §Base results (dense + hybrid recall@1/5/10/50, MRR, nDCG@10 per model), §Cost and latency (p50/p95, chunks/s, ms/chunk, index bytes, RSS), §Levers (hybrid, prefix, MRL, chunk probe, per subset), §The ceiling and the pick |
| 4 | the long-run pick (adoption-eligible), its fallback, and the measurement-only ledger | **PASS** | pick **Qwen3-Embedding 0.6B** (Apache-2.0; dense R@10 0.6199, hybrid nDCG 0.8141); fallback **EmbeddingGemma 2 270M** (Apache-2.0; hybrid R@10 0.8051); measure-only: Jina v5 nano (CC-BY-NC-4.0); EmbeddingGemma 300M Gemma Terms (not permissive) |
| 5 | fmt/clippy/tests green; exit doc; record D0361; ACK/RESULT; commit + push `main` | **PASS** | fmt clean (exit 0); clippy clean (exit 0); suite 251 rows, 1511 passed, 0 failed, 3 ignored; docs 937 records, 1 unknown id (pre-existing Q01); this doc; D361; ACK/RESULT in `dispatch/ORD-212-T216-embedders-rerankers.md`; commit on `main`; push pending to the user |

## Table B — carried

| item | state | reason |
|---|---|---|
| ceiling is of 5 measured models | partial | only models present on this host as llama.cpp-loadable GGUFs were measured: no Qwen3-Embedding 4B/8B, Harrier 270m/0.6b, BGE-M3, Nomic v2, e5, gte, Arctic, Granite, voyage-4-nano, mxbai, Stella, KaLM; ONNX-only locals (granite-97m, gte-modernbert, harrier-270m) not runnable in this harness |
| query distribution | deterministic constructions | no LLM paraphrase; `title_question` / `long_document` lean lexical → BM25/hybrid flattered; multilingual slice n = 16 hand-written |
| quantisation lever | not run | one GGUF build per model (Q8_0, incumbent f16); no fp32 vs int8 comparison |
| context-window lever | not run | chunks ~250–350 tokens; 8K vs 32K context not exercised |
| semantic chunking | not built | fixed 512/1024/2048-char paragraph packing only; chunk probe on one model (EmbeddingGemma 300M) |
| models named in the order but 404 on HF | recorded | Harrier-OSS-v1-27B, gte-Qwen3-8B, KaLM-embedding-gemma3-12B-2511 |
| reranker tier | outside this order | T218 (ORD-214) |
| two GGUF downloads | in `/Volumes/ext/models/embedder-eval/` | bge-small f16 67.6 MB, EmbeddingGemma 2 Q8_0 309.9 MB; never in the repo |
