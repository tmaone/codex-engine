# ORD-214 — T218: E3b — rerankers + the two-stage stack, thorough: the ceiling and the long-run pick

status: queued · milestone: evaluation programme B (owner steer 2027-01-01: thorough) · refs: 2-R103 §4,
ORD-212 (T216 embedders — the frozen query set and the best embedder), ORD-179 (T145)

**Owner steer:** rerankers and embedders are the long-run choice — measure to the ceiling on our
own corpus; licence-clear for adoption, CC-BY-NC measured only; a failed run is troubleshot through
the fallback chain before it is called a failure.

## Phases

**A. Candidate set + licence ledger** (`eval/rerank/LICENCES.md`, licence read from each card):
- *Adoption-eligible*: Qwen3-Reranker 0.6B / 4B / 8B (Apache 2.0), bge-reranker-v2-m3 (Apache 2.0),
  mxbai-rerank-base-v2 / large-v2 (Apache 2.0), gte-multilingual-reranker-base (Apache 2.0),
  hs-rerank-1 (MIT, 114M int8 ONNX), ColBERTv2 (MIT, late interaction), ms-marco-MiniLM-L6-v2
  (Apache 2.0), zerank-2 (verify licence on the card).
- *Measure-only*: Jina Reranker v2 / v3 / v3.5 (CC-BY-NC-4.0).

**B. Reranking on the frozen set** (same queries, same corpus as ORD-212): for each candidate,
rerank the top-50 candidates from the best embedder **and** from the incumbent
`bge-small-en-v1.5` → nDCG@10, MRR, recall@1/5; latency p50/p95 for 50 docs; listwise vs
cross-encoder vs late interaction; long-context behaviour; memory and size; quantised builds
recorded.

**C. The two-stage stack end-to-end**: best embedder (ORD-212) → top-k → best reranker → the
retrieval metrics and the end-to-end latency; the lift over embedding-only; the same with the
incumbent as stage 1 (the cheap baseline); hybrid BM25+dense where it applies.

**D. The ceiling and the pick**: the best stack measured on our data; the **long-run pick**
(adoption-eligible) with its fallback; the measurement-only ledger; the cost statement (latency,
memory) so the tiering choice (fast tier vs quality tier) is explicit.

**E. Deliverables**: `eval/rerank/` harness (rerunnable), `eval/rerank/LICENCES.md`,
`docs/implementation/plans/RERANKERS-RESULTS.md`, record `D0363`, `tests/RERANKERS-EXIT.md`,
`benches/M3.5.md` rows, NEXT-STEPS.

## Scope

`eval/rerank/**`, `eval/**` (shared bits), `docs/implementation/plans/RERANKERS-RESULTS.md`,
`docs/implementation/records/dec/D0363-*.md`, `tests/RERANKERS-EXIT.md`, `benches/M3.5.md`,
`docs/implementation/plans/NEXT-STEPS.md`, `docs/implementation/index/**`; model files in the
configured models root (`/Volumes/ext/models`).

## Acceptance

1. Licence ledger per candidate (card-read; CC-BY-NC marked measure-only).
2. Rerank table (metrics + latency) on the frozen set; the two-stage stack table; the lift numbers.
3. Ceiling statement, the long-run pick + fallback, the measurement-only ledger.
4. fmt/clippy/tests green; exit doc; record D0363; `## ACK` / `## RESULT`; commit + push `main`.

Executor: **development** session (sprint 3); persona per `AGENTS.md`.

## ACK

## RESULT
