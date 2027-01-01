# ORD-212 — T216: E3a — embedders, thorough: reach the ceiling on our own corpus, pick the long-run one

status: queued · milestone: evaluation programme B (owner steer 2027-01-01: thorough, not a shortlist)
· refs: 2-R103 §4, ORD-179 (T145 semantic tier), ORD-214 (T218 rerankers + stack), D0270 (coding gate)

**Owner steer:** the embedders and rerankers are what we will be using in the long run — the
evaluation must **reach the ceiling**: every credible 2026 candidate, measured on **our** corpus,
with the licence read from the model card, so the adoption pick is defensible and the ceiling is
known (how far the incumbent is from the best we can achieve). A model that fails to run for a
resolvable reason is troubleshot (tuner fallbacks), not written off; CC-BY-NC models are measured
and never shipped.

## Phases

**A. Candidate set + licence ledger** (read each model card; record licence, size, dims, max
context, MRL support in `eval/embed/LICENCES.md`):
- *Adoption-eligible (permissive)*: Qwen3-Embedding 0.6B / 4B / 8B (Apache 2.0), Microsoft
  Harrier-OSS-v1-27B (MIT), EmbeddingGemma 2 270M (Apache 2.0), BGE-M3 (MIT), Nomic Embed Text v2
  (Apache 2.0), multilingual-e5-large (MIT), e5-mistral-7b-instruct (MIT), gte-Qwen2-1.5B /
  gte-Qwen3-8B (Apache 2.0), Snowflake Arctic Embed L v2.0 (Apache 2.0), Granite 97M R2
  (Apache 2.0), voyage-4-nano (Apache 2.0 — verify), KaLM-Embedding-Gemma3-12B (KaLM licence —
  verify), mxbai-embed-large, Stella, Linq-Embed (verify), plus the **incumbent**
  `bge-small-en-v1.5` (the baseline every number is compared to).
- *Measure-only (non-commercial weights)*: Jina embeddings v3 / v4 / v5 (CC-BY-NC-4.0), NV-Embed-v2
  (CC-BY-NC-4.0).
- Drop a candidate only with the reason recorded (does not load after the fallback chain, or no
  licence for any use).

**B. The evaluation set — ours, frozen**: build `eval/embed/queries.jsonl` from our corpus (spec
sections, implementation docs, claims ledger, seed docs, graph cells): **≥ 200 queries** with
graded relevance (0/1/2 per document), covering exact-identifier lookups, natural-language
questions, code-ish queries, long documents, and a multilingual slice; a `MANIFEST` with a hash so
the set is frozen for every candidate and for later re-runs.

**C. Measurements, per candidate** (all on this host; the tuner's knobs; quantised builds where a
model does not fit fp32/fp16 — record the build):
- retrieval: **recall@1/5/10/50, MRR, nDCG@10**;
- latency: p50/p95 per query, per-document embed cost, throughput (docs/s);
- cost: index size (dims × docs × dtype), peak memory, model size on disk;
- the levers: chunking (fixed 256/512/1024 vs semantic), context window (8K vs 32K), MRL
  truncation (dims 256/512/1024), quantisation (fp32 vs int8 ONNX), dense-only vs **hybrid**
  (BM25 + dense, the BGE-M3 / Qwen3 mode), query instruction prefixes where the card asks for one.
- A failed run is retried through the fallback chain (quantised, smaller context, CPU) before the
  candidate is recorded as failed — with which fallback was tried.

**D. The ceiling and the pick**: the best score reached on our data and the incumbent's distance
to it; the **top three adoption-eligible** (licence-clear) with the **long-run pick** and its
fallback; the measurement-only set labelled as such (no adoption).

**E. Deliverables**: `eval/embed/` harness (rerunnable, versioned), `eval/embed/LICENCES.md`,
`docs/implementation/plans/EMBEDDERS-RESULTS.md`, record `D0361`, `tests/EMBEDDERS-EXIT.md`,
`benches/M3.5.md` row, NEXT-STEPS.

## Scope

`eval/embed/**`, `eval/**` (shared harness bits), `docs/implementation/plans/EMBEDDERS-RESULTS.md`,
`docs/implementation/records/dec/D0361-*.md`, `tests/EMBEDDERS-EXIT.md`, `benches/M3.5.md`,
`docs/implementation/plans/NEXT-STEPS.md`, `docs/implementation/index/**`; model files fetched into
the configured models root (`/Volumes/ext/models`).

## Acceptance

1. `eval/embed/LICENCES.md` with a licence per candidate read from the card (CC-BY-NC marked
   measure-only).
2. The frozen query set + manifest; every candidate measured (or a recorded reason it was not).
3. The results table with the metrics of §C and the ceiling statement of §D.
4. The long-run pick (adoption-eligible), its fallback, and the measurement-only ledger.
5. fmt/clippy/tests green; exit doc; record D0361; `## ACK` / `## RESULT`; commit + push `main`.

Executor: **development** session (sprint 3); persona per `AGENTS.md`.

## ACK

## RESULT
