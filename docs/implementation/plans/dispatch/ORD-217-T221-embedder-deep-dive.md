# ORD-217 — T221: embedder deep-dive — the top embedders through the whole board (owner order, 2027-01-01)

status: queued · milestone: evaluation programme B (owner steer 2027-01-01: thorough) · refs:
2-R103 §4, ORD-212 (T216), ORD-214 (T218)

**Owner order (verbatim, 2027-01-01):** "for the best embedders, let's say the ones that perform
similarly, in top class ranks, the voyage the qwen and all the top performers only! And do a much
more thorough evaluation, more metrics more exercises, more embeddings, more substantiated
evaluation, diversities according to potential and possible inputs that can be embedded across the
whole universe, semantic interoperability tests, as many things as you can devise, look up on the
internet to complement your knowledge to run this if you are not entirely sure or can benefit, I
really want them thoroughly experimented and tested across the board. Pass this order as mine to
the researcher thread I asked explicitly and inform and report the results all of them to the
researcher thread."

**Goal.** Through evaluation of the top embedder class only — **voyage-4-nano (Apache-2.0),
Qwen3-Embedding 0.6B (Apache-2.0), bge-m3 (MIT), gte-Qwen2-1.5B (Apache-2.0), EmbeddingGemma 2
270M (Apache-2.0)**, plus **multilingual-e5-large (MIT)** and **Nomic Embed Text v2 MoE
(Apache-2.0)** (the programme's best on their 384-char/512-token granularity) — across a much
wider battery of exercises, metrics, input diversities and interoperability tests, all on our own
frozen corpus and queries plus new probe sets, with the methodology grounded in the MTEB/MMTEB
task taxonomy (retrieval, reranking, STS, classification, clustering, pair classification, bitext
mining; instruction-following, long-document, code retrieval — MTEB/MMTEB, arXiv 2210.07316 /
2502.13595).

**Phases.**
(A) **Extended retrieval metrics** over the frozen 531-doc / 212-query set (`eval/embed/`):
recall@1/5/10/20/50/100, MRR, MAP@10, nDCG@10/100, precision@10 — chunk-level and document-level,
dense and hybrid, per query subset, plus a per-query win/loss matrix across models.
(B) **MTEB-inspired exercises** on the same vectors (`eval/embed/deep/`):
1. *Semantic similarity (STS-like)* — Spearman ρ between cosine and graded relevance; AUC for
   grade ≥ 1 vs 0 and for grade 2 vs 1.
2. *Classification* — k-NN (cosine, k=5, 5-fold CV) of document vectors over the doc category
   derived from the doc id (plans / records / tests / benches / dispatch / research / other).
3. *Clustering* — k-means (k = categories) over document vectors; purity, NMI, ARI.
4. *Pair classification* — same-document chunk pairs vs random cross-document pairs; AUC.
5. *Reranking* — BM25 top-50 candidates re-ranked by bi-encoder cosine; nDCG@10 vs BM25 order.
6. *Long-document retrieval* — document vectors by pooling (mean of chunks, max chunk, first
   chunk) vs chunk-level.
7. *Dimension truncation* — renormalised vectors at 128/256/512/1024/2048 dims where the model
   supports it; retrieval metrics at each cut.
8. *Score calibration* — cosine mean±sd for relevant vs non-relevant pairs, Cohen's d, best-F1
   threshold.
9. *Robustness* — perturbed queries (lowercase, uppercase, punctuation-stripped, deterministic
   typo, junk suffix, 40-char truncation); retrieval degradation per model.
10. *Semantic interoperability* — cross-model similarity (query vectors of model A against
    document vectors of model B; same-dim group) to test and document that embeddings are not
    interchangeable across models; same-model quant/float index vs query as a control.
11. *Multilingual* — a new hand-written multilingual query set (`eval/embed/deep/queries-multilingual.jsonl`,
    FR/DE/ES/IT/PT/NL/RU/ZH, targets addressed by identifier so grades are by construction) with
    its own sha256 manifest, evaluated separately from the frozen set.
12. *Input diversity* — retrieval sliced by document features (contains code fence, contains a
    table, long document, dispatch vs record vs tests) across the whole corpus.
(C) **Cost** — query latency p50/p95, chunks/s, RSS, index bytes (already measured; summarised in
   the deep-dive tables).
(D) **Deliverables** — `eval/embed/deep/` harness (rerunnable), `eval/embed/deep/MANIFEST.json`,
`docs/implementation/plans/EMBEDDER-DEEPDIVE-RESULTS.md`, record `D0368`, `tests/EMBEDDER-DEEPDIVE-EXIT.md`,
`benches/M3.5.md` rows, NEXT-STEPS, and the owner-ordered report back to the research thread
(`docs/design/research/2-R103-…md` §9).
(E) **Gates** — fmt, clippy, tests, docs build; commit on `main` (push pending to the owner).

**Scope.** `eval/embed/**`, `docs/implementation/plans/EMBEDDER-DEEPDIVE-RESULTS.md`,
`docs/implementation/records/dec/D0368-*.md`, `tests/EMBEDDER-DEEPDIVE-EXIT.md`, `benches/M3.5.md`,
`docs/implementation/plans/NEXT-STEPS.md`, `docs/implementation/index/**`,
`docs/design/research/2-R103-…md`; model files in `/Volumes/ext/models`; never `data/`, secrets or
other orders' files.

## ACK

- **ORD-217 received (T221, embedder deep-dive, owner order 2027-01-01).** Top embedder class only
  (voyage-4-nano, Qwen3-Embedding 0.6B, bge-m3, gte-Qwen2-1.5B, EmbeddingGemma 2 270M,
  multilingual-e5-large, Nomic Embed Text v2 MoE); frozen set + new probe sets; MTEB/MMTEB
  taxonomy as the frame (web-checked).
- Plan: (A) extended retrieval metrics; (B) the MTEB-inspired exercise battery above; (C) cost
  already measured; (D) results doc + D0368 + exit + bench rows + 2-R103 §9; (E) gates + commit.

## RESULT
