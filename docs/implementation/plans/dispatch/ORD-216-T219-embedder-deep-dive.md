
1. **Top class measured through the board** (`EMBEDDER-DEEPDIVE-RESULTS.md`; `eval/embed/deep/`):
   - extended retrieval (dense doc level, R@10 / nDCG@10 / nDCG@100 / MAP@100 / MRR@100):
     **voyage-4-nano 0.6705 / 0.6085 / 0.6760 / 0.4741 / 0.7142** (best permissive at 1024-char
     chunks); gte-Qwen2-1.5B 0.6204 / 0.5584; qwen3-emb-06b 0.6199 / 0.5799; bge-m3 0.6021 /
     0.5448; embeddinggemma-2 0.5499 / 0.4973; e5-large (384-char) 0.6832 / 0.6541; nomic-v2-moe
     (384-char) 0.6796 / 0.6421.
   - STS-like AUC rel-vs-non: voyage 0.871, qwen3 0.867, nomic 0.852, bge-m3 0.828, gte 0.796,
     e5 0.768, embeddinggemma 0.754; grade-2-vs-1 AUC 0.849–0.927.
   - classification (k-NN 5-fold): gte 0.60, embeddinggemma 0.55, voyage 0.55, nomic 0.52,
     qwen3 0.39, bge-m3 0.35, e5 0.31; clustering purity/NMI: e5 0.56/0.21 … qwen3 0.43/0.08.
   - pair classification AUC: qwen3 0.909, voyage 0.853, gte 0.806, e5 0.805, bge-m3 0.797,
     embeddinggemma 0.760, nomic 0.730.
   - BM25 re-rank: BM25 nDCG@10 0.807; e5 0.809, nomic 0.792 help, the rest hurt → RRF fusion
     is the better combination.
   - pooling: best-chunk beats doc mean by 6–18 pp for every model; dimension truncation at
     256 dims: voyage .616/.569, nomic .657/.626, e5 .603/.579; calibration Cohen's d: voyage
     1.63 → embeddinggemma 1.01.
   - input-diversity slices: code fences 0.84–0.92, tables 0.66–0.82, long docs 0.51–0.65
     (hardest), short docs 0.73–0.75.
   - **interoperability**: cross-model R@10 0.03–0.11 except bge-m3→e5 0.549 / e5→bge-m3 0.370;
     dimension mismatch (2048/1536 vs 1024/768) blocks cross-use; index must be queried by its
     own model.
   - **robustness** (perturbed queries): lower-casing harmless; upper-casing hurts embeddinggemma
     (0.550→0.451) and bge-m3 (−0.058); typos −4…−13 pp; junk suffix −5…−10 pp; nomic and voyage
     most tolerant.
   - **multilingual probes** (32 queries, FR/DE/ES/IT/PT/NL/RU/ZH): bge-m3 1.000, e5 0.969,
     embeddinggemma 0.750, nomic 0.750, voyage 0.719, gte 0.688, **qwen3-emb-06b 0.250** (its
     English instruction-prefix template misaligns non-English identifier-heavy queries — a
     measured, recorded finding).
2. **Verdict/pick**: voyage-4-nano stays the long-run embedder pick (fallback Qwen3-Embedding
   0.6B, then EmbeddingGemma 2 270M); bge-m3/e5 are the multilingual leaders; e5/nomic top raw
   scores only at their 384-char/512-token granularity.
3. **Delivered**: `eval/embed/deep/` harness + MANIFEST; `EMBEDDER-DEEPDIVE-RESULTS.md`; D0364;
   `tests/EMBEDDER-DEEPDIVE-EXIT.md`; bench rows `benches/M3.5.md` (§8, §10 notes); 2-R103 §9 with
   the owner's verbatim order; NEXT-STEPS.
4. **Carried**: deep battery vector-level only at current chunk sizes; multilingual n=32;
   doc-path categories as labels; synthetic perturbations; quantisation lever not re-run.
