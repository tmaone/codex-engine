# ORD-212 — T216: E3 — embedders and rerankers measured on our corpus

status: queued · milestone: evaluation programme B · refs: 2-R103 §4, ORD-179 (T145 semantic tier), D0270 (coding gate)

**Goal** — measure the credible 2026 embedders and rerankers on our own labelled queries (recall@k,
MRR, latency, size): **licence-clear for adoption** — Qwen3-Embedding 0.6B/4B/8B, BGE-M3,
EmbeddingGemma 2, Nomic v2, multilingual-e5-large; rerankers Qwen3-Reranker (0.6B/4B), bge-reranker-v2-m3,
mxbai-rerank v2, gte-multilingual-reranker-base, hs-rerank-1; **measurement only, licence CC-BY-NC-4.0,
never shipped** — Jina embeddings v3/v4/v5, Jina Reranker v2/v3.5 (record the licence from the model
card; a model that fails to run is troubleshot, not written off). Compare against the incumbent
`bge-small-en-v1.5`. Docs: `docs/implementation/plans/EMBEDDERS-RESULTS.md`, record `D0361`,
`tests/EMBEDDERS-EXIT.md`, `benches/M3.5.md` row.

**Scope**: `eval/**`, `docs/implementation/plans/EMBEDDERS-RESULTS.md`, record `D0361`,
`tests/EMBEDDERS-EXIT.md`, NEXT-STEPS.

**Acceptance**: a table per model (licence from the card, size, recall@k/MRR, latency); the
adoption recommendation (licence-clear only); the measurement-only set labelled; fmt/clippy/tests
green; exit doc; record D0361; ACK/RESULT; commit + push `main`.

## ACK

## RESULT
