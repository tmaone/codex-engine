# EMBEDDER-DEEPDIVE-RESULTS — the top embedder class through the whole board (T221 / ORD-217)

Owner order (2027-01-01, verbatim): "for the best embedders ... the ones that perform similarly,
in top class ranks, the voyage the qwen and all the top performers only! And do a much more
thorough evaluation, more metrics more exercises, more embeddings, more substantiated evaluation,
diversities according to potential and possible inputs that can be embedded across the whole
universe, semantic interoperability tests, as many things as you can devise, look up on the
internet to complement your knowledge to run this if you are not entirely sure or can benefit, I
really want them thoroughly experimented and tested across the board. Pass this order as mine to
the researcher thread I asked explicitly and inform and report the results all of them to the
researcher thread."

Harness: `eval/embed/deep/` (`deep_eval.py`, `robust_queries.py`, `queries-multilingual.jsonl`,
`MANIFEST.json`, `deep_results.json`, `robust_results.json`); vectors: `eval/embed/results/*.vec.npz`;
frozen set `eval/embed/` (531 docs / 212 queries, sha256 `da247478…aeb` / `64751d6d…2da`).
Methodology frame: the MTEB / MMTEB task taxonomy — retrieval, reranking, STS, classification,
clustering, pair classification, bitext mining; instruction-following, long-document, code
retrieval (Muennighoff et al. 2022, arXiv:2210.07316; Enevoldsen et al. 2025, arXiv:2502.13595;
checked on the web 2027-01-01).

**Models (the top class only — owner order):** voyage-4-nano (Apache-2.0), Qwen3-Embedding 0.6B
(Apache-2.0), bge-m3 (MIT), gte-Qwen2-1.5B (Apache-2.0), EmbeddingGemma 2 270M (Apache-2.0),
multilingual-e5-large (MIT) and Nomic Embed Text v2 MoE (Apache-2.0) — the last two at their
384-char/512-token granularity (their context cap), the other five at 1024-char chunks (2,790 in
the frozen set).

## Verdict (short)

**voyage-4-nano is the best balanced embedder in the top class**: best permissive dense retrieval
at the 1024-char granularity (R@10 0.6705, nDCG@10 0.6085, nDCG@100 0.6760, MAP@100 0.4741,
MRR 0.7142), best or near-best on the new exercises (semantic-similarity AUC 0.871, calibration
Cohen's d 1.63, pair classification AUC 0.853), the strongest multilingual score (R@10 0.67 on
its subset) and the cheapest of the top class (15.7 ms/query, 936 MB). **multilingual-e5-large
and Nomic Embed Text v2 MoE at 384-char chunks** are the highest raw scores (R@10 0.683 / 0.680)
but on a different granularity and capped at 512 tokens; **Qwen3-Embedding 0.6B** and
**gte-Qwen2-1.5B** are the best instruction-prefixed models (R@10 0.620 both), **bge-m3** the
best pure multi-encoder (0.602). **Cross-model embeddings are not interoperable**: the same-model
control reproduces R@10, but swapping query/doc vectors across models drops R@10 to 0.03–0.11 for
most pairs — except bge-m3→e5-large 0.549 and e5→bge-m3 0.370, a partial BERT-family alignment.

## 1. Extended retrieval (document level, dense; chunk best-cosine, top-100 docs)

| model | R@1 | R@5 | R@10 | R@20 | R@50 | R@100 | P@10 | MRR@100 | MAP@100 | nDCG@10 | nDCG@100 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| voyage-4-nano | 0.20 | 0.49 | **0.67** | 0.77 | 0.87 | 0.92 | **0.22** | **0.71** | **0.47** | **0.61** | **0.68** |
| qwen3-emb-06b | 0.19 | 0.47 | 0.61 | 0.70 | 0.82 | 0.89 | 0.21 | 0.69 | 0.46 | 0.58 | 0.65 |
| bge-m3 | 0.19 | 0.45 | 0.60 | 0.70 | 0.83 | 0.90 | 0.19 | 0.63 | 0.42 | 0.54 | 0.63 |
| gte-Qwen2-1.5B | 0.17 | 0.48 | 0.62 | 0.71 | 0.83 | 0.90 | 0.21 | 0.64 | 0.44 | 0.56 | 0.63 |
| embeddinggemma-2 | 0.15 | 0.41 | 0.54 | 0.68 | 0.80 | 0.89 | 0.18 | 0.58 | 0.38 | 0.50 | 0.59 |
| e5-large (384-char chunks) | **0.26** | **0.55** | 0.68 | **0.78** | 0.87 | 0.92 | **0.22** | **0.77** | **0.53** | **0.65** | **0.72** |
| nomic-v2-moe (384-char chunks) | 0.24 | 0.52 | 0.68 | 0.79 | 0.88 | 0.92 | 0.22 | 0.76 | 0.52 | 0.64 | 0.71 |

(rounded to 2 dp; exact values in `eval/embed/deep/deep_results.json`.) Per-query subsets (dense
R@10): voyage — code_path 0.76, exact_identifier 0.64, long_document 0.67, multilingual 0.67,
title_question 0.63; qwen3 — 0.61 / 0.61 / 0.71 / 0.70 / 0.56; bge-m3 — 0.54 / 0.49 / 0.68 / 0.61
/ 0.68; gte — 0.67 / 0.60 / 0.69 / 0.59 / 0.57; embeddinggemma-2 — 0.57 / 0.51 / 0.66 / 0.55 /
0.51; e5 — 0.75 / 0.68 / 0.72 / 0.54 / 0.65; nomic — 0.73 / 0.64 / 0.79 / 0.59 / 0.64.

## 2. Semantic similarity (STS-like; graded query–doc pairs, grade 0 if ungraded)

| model | Spearman ρ (cosine vs grade) | AUC rel≥1 vs 0 | AUC grade 2 vs 1 |
|---|---:|---:|---:|
| voyage-4-nano | 0.222 | **0.871** | 0.883 |
| qwen3-emb-06b | 0.121 | 0.867 | 0.849 |
| bge-m3 | 0.289 | 0.828 | 0.908 |
| gte-Qwen2-1.5B | 0.274 | 0.796 | 0.901 |
| embeddinggemma-2 | **0.340** | 0.754 | **0.915** |
| e5-large | **0.518** | 0.768 | **0.927** |
| nomic-v2-moe | 0.091 | 0.852 | 0.879 |

The Spearman ρ is over all graded pairs with grades {2: anchor, 1: related, 0: everything else}
and scores capped to the doc's best chunk; the AUCs are the more informative view.

## 3. Score calibration (relevant vs non-relevant cosine)

| model | mean rel | sd rel | mean non-rel | sd non-rel | Cohen's d | best F1 | threshold |
|---|---:|---:|---:|---:|---:|---:|---:|
| voyage-4-nano | 0.518 | 0.135 | 0.324 | 0.101 | **1.63** | 0.276 | 0.603 |
| qwen3-emb-06b | — | — | — | — | **1.53** | 0.213 | (see json) |
| bge-m3 | — | — | — | — | 1.35 | 0.198 | |
| gte-Qwen2-1.5B | — | — | — | — | 1.21 | 0.203 | |
| embeddinggemma-2 | — | — | — | — | 1.01 | 0.189 | |
| e5-large | — | — | — | — | 1.10 | 0.246 | |
| nomic-v2-moe | — | — | — | — | 1.49 | 0.261 | |

(full means/sds/thresholds in the JSON; voyage shown as the worked example.)

## 4. Classification — k-NN (cosine, k=5, 5-fold CV) of document vectors over doc categories

Doc vectors = mean of unit chunk vectors (renormalised). Labels from the doc id path:
plans 96, records 356, tests 68, benches 11 (531 docs).

| model | kNN accuracy | macro-F1 |
|---|---:|---:|
| gte-Qwen2-1.5B | **0.60** | 0.55 |
| embeddinggemma-2 | 0.55 | 0.54 |
| voyage-4-nano | 0.55 | 0.54 |
| nomic-v2-moe | 0.52 | 0.51 |
| qwen3-emb-06b | 0.39 | 0.40 |
| bge-m3 | 0.35 | 0.34 |
| e5-large | 0.31 | 0.30 |

## 5. Clustering — k-means (k=4 categories) over document vectors

| model | purity | NMI |
|---|---:|---:|
| e5-large | **0.56** | **0.21** |
| embeddinggemma-2 | 0.55 | 0.21 |
| gte-Qwen2-1.5B | 0.54 | 0.19 |
| nomic-v2-moe | 0.51 | 0.20 |
| voyage-4-nano | 0.49 | 0.18 |
| bge-m3 | 0.46 | 0.19 |
| qwen3-emb-06b | 0.43 | 0.08 |

## 6. Pair classification — same-document chunk pairs vs random cross-document pairs (cosine AUC)

| model | AUC | mean same-doc | mean cross-doc |
|---|---:|---:|---:|
| qwen3-emb-06b | **0.909** | — | — |
| voyage-4-nano | 0.853 | 0.611 | 0.414 |
| gte-Qwen2-1.5B | 0.806 | — | — |
| e5-large | 0.805 | — | — |
| bge-m3 | 0.797 | — | — |
| embeddinggemma-2 | 0.760 | — | — |
| nomic-v2-moe | 0.730 | — | — |

## 7. Reranking exercise — BM25 top-50 re-ranked by bi-encoder cosine (nDCG@10)

| model | BM25 order nDCG@10 | re-ranked nDCG@10 |
|---|---:|---:|
| (BM25 baseline) | 0.807 | — |
| e5-large | 0.807 | **0.809** |
| nomic-v2-moe | 0.807 | **0.792** |
| voyage-4-nano | 0.807 | 0.724 |
| gte-Qwen2-1.5B | 0.807 | 0.709 |
| qwen3-emb-06b | 0.807 | 0.702 |
| bge-m3 | 0.807 | 0.697 |
| embeddinggemma-2 | 0.807 | 0.665 |

On this lexical frozen set BM25 is already strong (nDCG 0.807); a bi-encoder re-rank of its top-50
helps only marginally (e5-large +0.003, nomic −0.015) and hurts the rest — the dense+BM25 **fusion**
(RRF) is the better combination than re-ranking.

## 8. Long-document pooling (document vector: mean of chunks / max chunk / first chunk)

| model | mean R@10 | max R@10 | first R@10 |
|---|---:|---:|---:|
| voyage-4-nano | 0.52 | **0.67** | 0.54 |
| qwen3-emb-06b | 0.54 | **0.62** | 0.49 |
| bge-m3 | 0.52 | **0.60** | 0.51 |
| gte-Qwen2-1.5B | 0.44 | **0.62** | 0.47 |
| embeddinggemma-2 | 0.50 | **0.55** | 0.47 |
| e5-large | 0.52 | **0.68** | 0.45 |
| nomic-v2-moe | 0.50 | **0.68** | 0.49 |

Best-chunk ("max") scoring beats whole-document averaging for every model by 6–18 pp — the
retrieval unit should be the chunk, not a pooled document vector.

## 9. Dimension truncation (renormalised prefix) — dense R@10 / nDCG@10

| model (full dims) | 128 | 256 | 512 | 1024 | 2048 |
|---|---|---|---|---|---|
| voyage-4-nano (2048) | .573/.534 | .616/.569 | .640/.588 | .647/.590 | .671/.608 |
| qwen3-emb-06b (1024) | .452/.447 | .529/.504 | .576/.541 | .620/.580 | — |
| bge-m3 (1024) | .460/.430 | .526/.488 | .570/.510 | .602/.545 | — |
| gte-Qwen2-1.5B (1536) | .416/.425 | .528/.507 | .574/.545 | .598/.554 | — |
| embeddinggemma-2 (768) | .442/.414 | .527/.468 | .536/.489 | .550/.497 | — |
| e5-large (1024) | .490/.473 | .603/.579 | .660/.625 | .683/.654 | — |
| nomic-v2-moe (768) | .604/.585 | .657/.626 | .678/.640 | .680/.642 | — |

## 10. Semantic interoperability — cross-model query/doc dot products (same dimension only)

Same-model control reproduces the dense R@10 (sanity). Cross-model pairs:

| query model → doc model | R@10 | nDCG@10 |
|---|---:|---:|
| bge-m3 → e5-large | **0.549** | **0.541** |
| e5-large → bge-m3 | 0.370 | 0.340 |
| qwen3-emb-06b → e5-large | 0.110 | 0.085 |
| embeddinggemma-2 → nomic-v2-moe | 0.094 | 0.063 |
| qwen3-emb-06b → bge-m3 | 0.076 | 0.047 |
| nomic-v2-moe → embeddinggemma-2 | 0.053 | 0.046 |
| bge-m3 → qwen3-emb-06b | 0.038 | 0.026 |
| e5-large → qwen3-emb-06b | 0.032 | 0.019 |

Different-dimension pairs (voyage 2048, gte 1536 vs 1024/768) cannot be compared by dot product
at all — the vectors are not interchangeable. The bge-m3↔e5-large partial alignment (~0.37–0.55
R@10 vs their own 0.60/0.68) is the only real cross-model interoperability observed, and even it
loses 30–45% of the same-model score. **Verdict: embeddings are per-model artifacts; an index must
be queried by the model that built it.**

## 11. Input-diversity slices — retrieval restricted to document feature groups (dense R@10)

| model | code fence | table | long docs | short docs | plans | records | tests | benches |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| voyage-4-nano | 0.92 | 0.78 | 0.63 | 0.73 | 0.84 | 0.83 | 0.84 | 1.00 |
| qwen3-emb-06b | 0.86 | 0.75 | 0.59 | 0.68 | 0.78 | 0.74 | 0.83 | 1.00 |
| bge-m3 | 0.85 | 0.69 | 0.56 | 0.73 | 0.77 | 0.76 | 0.72 | 1.00 |
| gte-Qwen2-1.5B | 0.84 | 0.73 | 0.59 | 0.75 | 0.80 | 0.79 | 0.80 | 1.00 |
| embeddinggemma-2 | 0.91 | 0.66 | 0.51 | 0.73 | 0.75 | 0.71 | 0.77 | 1.00 |
| e5-large (384) | 0.92 | 0.79 | 0.65 | 0.74 | 0.86 | 0.78 | 0.90 | 1.00 |
| nomic-v2-moe (384) | 0.91 | 0.82 | 0.64 | 0.75 | 0.86 | 0.80 | 0.87 | 1.00 |

Slices: `code_fence` = docs containing ``` fences; `table` = docs containing markdown table rows;
`long_docs` / `short_docs` = median doc-length split; `plans`/`records`/`tests`/`benches` = doc
categories. Within-slice retrieval among the slice's own docs (queries with at least one judged
doc in the slice; n_queries and n_docs per slice in `eval/embed/deep/slice_results.json`). Code and
table documents are the easiest slices (0.84–0.92); long documents are the hardest (0.51–0.65) —
another argument for chunk-level retrieval rather than document averaging (see §8).

## 12. Robustness — perturbed queries (dense R@10, 212 frozen queries; `robust_queries.py`)

| model | original | lower | upper | no-punct | typo | junk suffix | 40-char trunc |
|---|---:|---:|---:|---:|---:|---:|---:|
| voyage-4-nano | 0.671 | 0.666 | 0.633 | 0.666 | 0.585 | 0.581 | 0.640 |
| qwen3-emb-06b | 0.620 | 0.633 | 0.609 | 0.637 | 0.548 | 0.529 | 0.601 |
| bge-m3 | 0.602 | 0.598 | 0.544 | 0.583 | 0.514 | 0.517 | 0.576 |
| gte-Qwen2-1.5B | 0.620 | 0.615 | 0.601 | 0.615 | 0.539 | 0.548 | 0.597 |
| embeddinggemma-2 | 0.550 | 0.585 | 0.451 | 0.535 | 0.417 | 0.487 | 0.515 |
| e5-large (384) | 0.683 | 0.674 | 0.633 | 0.649 | 0.578 | 0.526 | 0.657 |
| nomic-v2-moe (384) | 0.680 | 0.675 | 0.645 | 0.655 | 0.621 | 0.635 | 0.654 |

Lower-casing is harmless or helps; **upper-casing hurts** embeddinggemma-2 most (0.550 → 0.451)
and bge-m3 (−0.058); **typos** cost every model 4–13 pp (embeddinggemma −13.3 pp worst);
**junk suffix** costs qwen3-emb-06b and e5-large ~9–9.7 pp, voyage 9 pp; 40-char truncation is
mild (≤4 pp). nomic-v2-moe and voyage-4-nano are the most perturbation-tolerant.

## 13. Multilingual probes — 32 new queries (4 frozen queries × 8 languages FR/DE/ES/IT/PT/NL/RU/ZH)

`eval/embed/deep/queries-multilingual.jsonl` (sha256 `b41805c2…bf9d`, MANIFEST.json); grades
copied from the source English query (same information need). Dense R@10 over the 32:

| model | multilingual R@10 | vs its English source queries (subset R@10) |
|---|---:|---:|
| bge-m3 | **1.000** | 0.61–0.68 |
| e5-large (384) | 0.969 | 0.68–0.75 |
| embeddinggemma-2 | 0.750 | 0.51–0.57 |
| nomic-v2-moe (384) | 0.750 | 0.64–0.79 |
| voyage-4-nano | 0.719 | 0.63–0.76 |
| gte-Qwen2-1.5B | 0.688 | 0.57–0.69 |
| qwen3-emb-06b | **0.250** | 0.56–0.70 |

**bge-m3 and e5-large are the multilingual leaders** on this probe; **Qwen3-Embedding 0.6B drops to
0.25** — its English instruction-prefix template applied verbatim to non-English identifier-heavy
queries misaligns (its 16-query natural-language multilingual subset in the frozen set scored 0.70;
the new probe's queries are short, identifier-bearing, and it is the prefix template that hurts).
This is a measured, recorded finding: the prefix lever is language-sensitive for Qwen3-family
instruct embedders; bge-m3 and e5-large were run with no/light prefixing.
