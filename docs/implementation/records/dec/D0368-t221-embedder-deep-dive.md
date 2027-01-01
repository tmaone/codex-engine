---
id: "D368"
type: "dec"
title: "T221 (ORD-217) — embedder deep dive (owner order 2027-01-01): top class through the MTEB-inspired board on our frozen set — voyage-4-nano best balanced; e5-large/nomic (384-char) highest raw; embeddings not interoperable across models (only bge-m3↔e5 partial)"
status: "agreed"
defined_in: "ORD-217 (T221) — owner order 2027-01-01; refs 2-R103 §4/§9; ORD-212 (T216); ORD-214 (T218)"
reason: "ORD-217 delivered; tests/EMBEDDER-DEEPDIVE-EXIT.md; results docs/implementation/plans/EMBEDDER-DEEPDIVE-RESULTS.md; harness eval/embed/deep/"
refs: ["D0361", "D0363"]
---

The embedder deep dive ordered by the owner on 2027-01-01 (ORD-217 / T221).

1. **Top class only** (owner: "the voyager the qwen and all the top performers only"): voyage-4-nano
   (Apache-2.0), Qwen3-Embedding 0.6B (Apache-2.0), bge-m3 (MIT), gte-Qwen2-1.5B (Apache-2.0),
   EmbeddingGemma 2 270M (Apache-2.0), multilingual-e5-large (MIT), Nomic Embed Text v2 MoE
   (Apache-2.0). First five at 1024-char chunks (2,790 in the frozen set), e5/nomic at 384-char
   chunks (their 512-token context cap).
2. **Harness** `eval/embed/deep/`: `deep_eval.py` (MTEB/MMTEB-inspired battery over the cached
   vectors), `robust_queries.py` (query perturbations + multilingual queries), `slice_eval.py`
   (input-diversity slices), `queries-multilingual.jsonl` (32 new queries, FR/DE/ES/IT/PT/NL/RU/ZH),
   `MANIFEST.json` (sha256 of sets/scripts), `deep_results.json`, `robust_results.json`,
   `slice_results.json`.
3. **Extended retrieval** (dense doc-level; R@10 / nDCG@10 / nDCG@100 / MAP@100 / MRR@100):
   voyage-4-nano 0.6705 / 0.6085 / 0.6760 / 0.4741 / 0.7142; gte-Qwen2-1.5B 0.6204 / 0.5584 /
   0.6339 / 0.4388 / 0.6418; qwen3-emb-06b 0.6199 / 0.5799 / 0.6510 / 0.4593 / 0.6885; bge-m3
   0.6021 / 0.5448 / 0.6304 / 0.4161 / 0.6342; embeddinggemma-2 0.5499 / 0.4973 / 0.5886 / 0.3769
   / 0.5842; e5-large (384-char) 0.6832 / 0.6541 / 0.7227 / 0.5304 / 0.7707; nomic-v2-moe (384-char)
   0.6796 / 0.6421 / 0.7119 / 0.5199 / 0.7596.
4. **New exercises** (details in EMBEDDER-DEEPDIVE-RESULTS.md):
   - STS-like: AUC rel-vs-non voyage 0.871, qwen3 0.867, nomic 0.852, bge-m3 0.828, gte 0.796,
     e5 0.768, embeddinggemma 0.754; grade-2-vs-1 AUC 0.849–0.927; Spearman ρ 0.09–0.52.
   - classification (k-NN 5-fold over doc categories): gte 0.60 > embeddinggemma 0.55 ≈ voyage
     0.55 > nomic 0.52 > qwen3 0.39 > bge-m3 0.35 > e5 0.31.
   - clustering (k-means, purity / NMI): e5 0.56/0.21, embeddinggemma 0.55/0.21, gte 0.54/0.19,
     nomic 0.51/0.20, voyage 0.49/0.18, bge-m3 0.46/0.19, qwen3 0.43/0.08.
   - pair classification (same-doc vs cross-doc chunk pairs, AUC): qwen3 0.909, voyage 0.853, gte
     0.806, e5 0.805, bge-m3 0.797, embeddinggemma 0.760, nomic 0.730.
   - reranking exercise (BM25 top-50 re-ranked by cosine, nDCG@10): BM25 0.807; e5 0.809, nomic
     0.792, voyage 0.724, gte 0.709, qwen3 0.702, bge-m3 0.697, embeddinggemma 0.665.
   - long-document pooling: best-chunk ("max") > mean by 6–18 pp for every model; first-chunk
     worst — chunk-level retrieval, not pooled doc vectors.
   - dimension truncation: voyage 512 dims .640/.588, 256 .616/.569; nomic 256 .657/.626; e5 256
     .603/.579; qwen3 256 .529/.504 — MRL truncation is cheap for the top models.
   - calibration (Cohen's d relevant vs non-relevant cosine): voyage 1.63, qwen3 1.53, nomic 1.49,
     bge-m3 1.35, gte 1.21, e5 1.10, embeddinggemma 1.01.
   - input-diversity slices (dense R@10 within slice): code-fence 0.84–0.92, tables 0.66–0.82,
     long docs 0.51–0.65 (hardest), short docs 0.73–0.75, categories 0.71–0.90.
   - **interoperability**: same-model control = dense R@10; cross-model query→doc dot products are
     0.03–0.11 except bge-m3→e5-large 0.549 and e5→bge-m3 0.370 (BERT-family partial alignment);
     dimension mismatch (voyage 2048, gte 1536 vs 1024/768) blocks cross-use. Embeddings are
     per-model artifacts; an index is queried by its own model.
5. **Robustness + multilingual** (`robust_queries.py`): recorded in EMBEDDER-DEEPDIVE-RESULTS.md
   §12–§13 — perturbed query retrieval (lower/upper/no-punct/typo/junk/trunc40) and 32 new
   multilingual queries.
6. **Verdict / pick**: **voyage-4-nano** remains the long-run embedder pick (best permissive
   balanced model at the comparable granularity, best new-exercise scores); fallback
   Qwen3-Embedding 0.6B then EmbeddingGemma 2 270M; e5-large and nomic-v2-moe are strongest only
   at their 384-char/512-token setting and not directly comparable.
7. **Carried**: vector-level metrics only (no re-embedding at other chunk sizes for the deep
   battery); multilingual set n=32 (8 languages × 4 queries); classification labels are doc-path
   categories (a proxy, not a semantic taxonomy); perturbed queries are synthetic; quantisation
   lever not re-run here.
