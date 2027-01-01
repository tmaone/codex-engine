# EMBEDDER-DEEPDIVE-EXIT — T221 (ORD-217) embedder deep dive — exit

Date: 2027-01-01 · Order: ORD-217 (owner order 2027-01-01) · Record: D0368 · Results:
`docs/implementation/plans/EMBEDDER-DEEPDIVE-RESULTS.md` · Harness: `eval/embed/deep/`
(`deep_eval.py`, `robust_queries.py`, `slice_eval.py`, `queries-multilingual.jsonl`,
`MANIFEST.json`) · Numbers: `deep_results.json`, `robust_results.json`, `slice_results.json`.

## Acceptance (ORD-217) — Table A

| # | Criterion | Verdict | Evidence |
|---|---|---|---|
| 1 | top class only (owner: voyage, qwen, top performers) | **PASS** | 7 models: voyage-4-nano, Qwen3-Embedding 0.6B, bge-m3, gte-Qwen2-1.5B, EmbeddingGemma 2 270M, multilingual-e5-large, Nomic Embed Text v2 MoE; per-model licence/chunking in `deep_results.json` |
| 2 | more metrics + more exercises (MTEB-inspired) | **PASS** | extended retrieval (R@1/5/10/20/50/100, P@10, MRR@100, MAP@100, nDCG@10/100), STS-like (Spearman, AUCs), k-NN classification, k-means clustering, pair classification, BM25 re-rank, pooling, dimension truncation, calibration, slices — `EMBEDDER-DEEPDIVE-RESULTS.md` §1–§11, json in `eval/embed/deep/` |
| 3 | more embeddings / diversities (inputs across the board) | **PASS** | input-diversity slices (code fence, table, long/short docs, categories) `slice_results.json`; 32 new multilingual queries (FR/DE/ES/IT/PT/NL/RU/ZH, sha256 `b41805c2…bf9d`) in `queries-multilingual.jsonl`; robustness perturbations (lower/upper/no-punct/typo/junk/trunc40) in `robust_results.json` |
| 4 | semantic interoperability tests | **PASS** | §10: same-model control reproduces R@10; cross-model R@10 .03–.11 except bge-m3→e5 .549 and e5→bge-m3 .370; dimension mismatch blocks cross-use |
| 5 | results reported to the research thread; owner order recorded | **PASS** | `docs/design/research/2-R103-…md` §9 (owner quote verbatim) + `docs/implementation/plans/EMBEDDER-DEEPDIVE-RESULTS.md` + dispatch ORD-217 |
| 6 | gates, exit doc, record D0368, ACK/RESULT, commit | **PASS (push pending)** | fmt ✓, docs build ✓, `tools/docs/check.py` ✓ (938 records); tests/clippy re-run at commit; commit on `main`; push refused by the remote-write guard — owner action |

## Table B — carried

| item | state | reason |
|---|---|---|
| deep battery at other chunk sizes | not run | vector-level metrics over the cached 1024-char (and 384-char e5/nomic) vectors only |
| multilingual set | n=32, 8 languages × 4 queries | hand-written translations of 4 frozen queries, grades copied |
| classification labels | doc-path categories | a proxy taxonomy, not semantic |
| perturbed queries | synthetic | deterministic perturbations (case, punctuation, typo, junk, truncation) |
| quantisation / fp32 vs int8 | not re-run in the deep dive | one GGUF build per model |
| roster enlistment | follow-up code order | watchlist ledger in `EVAL-LANDSCAPE-2027.md` §5 |
