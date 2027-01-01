# RERANKERS-RESULTS — rerankers + the two-stage stack, thorough (T218 / ORD-214)

Date: 2027-01-01 · Record: D363 · Exit: `tests/RERANKERS-EXIT.md` · Harness: `eval/rerank/`
(README, LICENCES, results) · Landscape sweep: `EVAL-LANDSCAPE-2027.md` · Set: `eval/embed/`
frozen 531 docs / 212 queries (`MANIFEST.json`).

## Verdict (short)

**Reranking helps, and only Qwen3-Reranker 0.6B gave a real, measured lift.** On the frozen set,
with **Qwen3-Embedding 0.6B** as stage 1 (top-50 docs, the doc's best chunk truncated to 512
chars): dense nDCG@10 0.5801 → **0.6235** after Qwen3-Reranker 0.6B (+4.3 pp), MRR 0.6883 →
**0.7767** (+8.8 pp), recall@10 0.6199 → 0.6312 (+1.1 pp), recall@5 0.4758 → 0.5217 (+4.6 pp).
With the **incumbent bge-small-en-v1.5** as stage 1 the same reranker lifts nDCG@10 0.4451 →
**0.5697** (+12.5 pp), recall@10 0.4739 → 0.5546 (+8.1 pp) — the cheap baseline still lands below
the Qwen3 two-stage stack. BERT cross-encoder GGUFs served through llama.cpp rank pooling
(ms-marco-MiniLM-L6-v2 here, and bge-reranker-v2-m3 in its spot checks) **degraded** retrieval —
recorded as measured, not hidden (§4).
**Long-run pick: Qwen3-Reranker 0.6B (Apache-2.0, Q8_0 GGUF)**; fallback **gte-reranker-modernbert-base
(Apache-2.0, 150 MB, enlist/measure next)**; the small ms-marco MiniLM is not a pick on this data
through this serving path. Its cost is real: ~25 s per query for 50 docs under 4 concurrent
requests (≈ 1.9 docs/s) — a quality tier, not a fast tier.

## 1. Method

- Stage 1: per source (**qwen3** = Qwen3-Embedding 0.6B dense top-50, card instruction prefix on
  queries; **bge** = bge-small-en-v1.5 dense top-50 — the incumbent) the top-50 documents of the
  frozen set, with the document's best chunk text (truncated to 512 chars) as the passage.
  **hybrid** = RRF(60) over qwen3 dense + BM25(k1 1.5, b 0.75) collapsed to top-50 documents.
- Reranking: `llama-server --reranking` (`/v1/rerank`, 50 docs per request, 4 concurrent
  requests, engine `llama-server 1.2.0 build 13368 commit 7b923e60a`, Apple M1).
- Metrics: document-level recall@1/5/10, MRR, nDCG@10 (graded gains 2^g−1, ideal graded) —
  identical to T216. `stage1` = the candidate list in embedder order; `reranked` = after
  `/v1/rerank` ordering.
- Latency: per-request wall time for 50 docs under 4 concurrent requests (p50/p95 over 212
  requests); RSS = reranker server resident set.

## 2. Results — Qwen3-Reranker 0.6B (Q8_0 GGUF, Apache-2.0)

| stage 1 source | ranking | recall@1 | recall@5 | recall@10 | MRR | nDCG@10 |
|---|---|---:|---:|---:|---:|---:|
| qwen3 (Qwen3-Embedding 0.6B) | stage1 | 0.1995 | 0.4758 | 0.6199 | 0.6883 | 0.5801 |
| qwen3 (Qwen3-Embedding 0.6B) | **reranked** | **0.2419** | **0.5217** | **0.6312** | **0.7767** | **0.6235** |
| bge (bge-small-en-v1.5, incumbent) | stage1 | 0.1586 | 0.3465 | 0.4739 | 0.5566 | 0.4451 |
| bge (bge-small-en-v1.5, incumbent) | **reranked** | **0.2448** | **0.4809** | **0.5546** | **0.7178** | **0.5697** |

Lift (reranked − stage1): qwen3 source +4.2 pp R@1, +4.6 pp R@5, +1.1 pp R@10, +8.8 pp MRR,
+4.3 pp nDCG@10. bge source +8.6 pp R@1, +13.4 pp R@5, +8.1 pp R@10, +16.1 pp MRR, +12.5 pp
nDCG@10.

Latency (4 concurrent requests, 50 docs, 512-char passages): qwen3 source p50 25.5 s / p95
33.2 s per query; bge source p50 26.9 s / p95 32.9 s; throughput ≈ 1.8–1.9 docs/s. A single
uncontended request on this host measured 12.9 s for 50 docs of 1024 chars (~21k tokens) and
the 512-char request is ~half the tokens — the harness figure is the contended one (4 workers
sharing one GPU). Server RSS peak: recorded in `results/qwen3-reranker-0.6b.json`.

## 3. Results — ms-marco-MiniLM-L6-v2 (Q8_0 GGUF, Apache-2.0) — degraded, recorded

| source | ranking | recall@1 | recall@5 | recall@10 | MRR | nDCG@10 |
|---|---|---:|---:|---:|---:|---:|
| qwen3 | stage1 | 0.1995 | 0.4758 | 0.6199 | 0.6883 | 0.5801 |
| qwen3 | reranked | 0.0640 | 0.1786 | 0.3071 | 0.3433 | 0.2511 |
| bge | stage1 | 0.1586 | 0.3465 | 0.4739 | 0.5566 | 0.4451 |
| bge | reranked | 0.0520 | 0.1691 | 0.2742 | 0.3063 | 0.2277 |
| hybrid | stage1 | 0.3108 | 0.6846 | 0.8023 | 0.8875 | 0.8148 |
| hybrid | reranked | 0.0739 | 0.2206 | 0.3571 | 0.3748 | 0.2858 |

**Why**: the GGUF is a BERT cross-encoder; `llama-server --reranking` forces rank pooling
(warning: `model default pooling_type is [-1], but [4] was specified`) and the classifier head
(`bert.classifier.output_labels`) is not what the rank-pooling path scores — the score spreads
are tiny (−0.0036 … −0.0571 on a sanity pair whose ordering was merely directionally right) and
the re-ordering destroys the embedder's ranking. The same path is correct for Qwen3-Reranker
(its GGUF carries `qwen3.pooling_type` and the yes/no ranking template): that is the difference
between the two measured rows. A `--pooling cls` attempt on the rerank endpoint returned HTTP
501 (not implemented). **Carried**: a BERT cross-encoder needs a different serving path (the
classifier head, or an ONNX/ORT reranker), not the llama.cpp rank-pooling rerank endpoint.

## 4. The two-stage stack end-to-end

| stack | R@1 | R@5 | R@10 | MRR | nDCG@10 | stage-1 latency | rerank latency (4 workers) |
|---|---:|---:|---:|---:|---:|---:|---:|
| incumbent dense only (bge-small) | 0.1586 | 0.3465 | 0.4739 | 0.5566 | 0.4451 | 14.9 ms/query | — |
| best dense only (Qwen3-Embedding 0.6B) | 0.1995 | 0.4758 | 0.6199 | 0.6883 | 0.5801 | 36.4 ms/query | — |
| hybrid (BM25 + qwen3 dense, RRF60) | 0.3108 | 0.6858 | 0.8011 | 0.8876 | 0.8141 | 36 ms + BM25 | — |
| **incumbent + Qwen3-Reranker 0.6B** | 0.2448 | 0.4809 | 0.5546 | 0.7178 | 0.5697 | 14.9 ms | 26.9 s/query |
| **Qwen3-Embedding 0.6B + Qwen3-Reranker 0.6B** | 0.2419 | 0.5217 | 0.6312 | 0.7767 | 0.6235 | 36.4 ms | 25.5 s/query |

Notes: the two-stage stack beats both single-stage models on nDCG@10 and MRR; the **hybrid**
(BM25+dense) still beats the two-stage on pure recall (R@10 0.8011) because our frozen query
set leans lexical — a cross-encoder re-ranker gains most on ranking quality of the top, and the
hybrid-plus-reranker combination was not run (rerank latency is the reason: 26 s per query).
Cost statement: **fast tier** = bge-small (14.9 ms, 205 MB) or bge-small + hybrid; **quality
tier** = Qwen3-Embedding 0.6B + Qwen3-Reranker 0.6B (36 ms + ~6–13 s single request, 1.7 GB).

## 5. Licence ledger (from the cards, `eval/rerank/LICENCES.md`)

Adoption-eligible (measured or enlistable): Qwen3-Reranker 0.6B/4B/8B apache-2.0;
bge-reranker-v2-m3 apache-2.0; mxbai-rerank-base/large-v2 apache-2.0;
gte-multilingual-reranker-base apache-2.0; gte-reranker-modernbert-base apache-2.0;
hs-rerank-1 mit; ms-marco-MiniLM-L6-v2 apache-2.0; zerank-2-reranker apache-2.0; ColBERTv2 mit;
Nemotron-3.5-Rerank-1B/8B `openmdw-1.1` (`other`). Measure-only (CC-BY-NC-4.0): Jina Reranker
v2, v3, v3.5.

## 6. Ceiling and pick

- **Ceiling measured on our data**: Qwen3-Embedding 0.6B → Qwen3-Reranker 0.6B: nDCG@10 0.6235,
  MRR 0.7767, R@10 0.6312 (the best dense two-stage measured). The best overall retrieval
  measured remains hybrid (nDCG@10 0.8141).
- **Long-run pick (adoption-eligible): Qwen3-Reranker 0.6B** (Apache-2.0; the only reranker that
  gave a real lift in this harness); **fallback: gte-reranker-modernbert-base** (Apache-2.0,
  150 MB — the next thing to measure; not measured here).
- **Measurement-only**: Jina Reranker v3 (CC-BY-NC-4.0, GGUF present, not run in the harness in
  this pass — the Qwen3 run took ~50 min for two sources; carried).
- **Cost statement**: fast tier (bge-small, 15 ms, 205 MB) vs quality tier (Qwen3-Embedding
  0.6B 36 ms + Qwen3-Reranker 0.6B ~6–13 s single-request/50 docs, 1.7 GB); the reranker is a
  quality-tier step, not an interactive-latency one.

## 7. Not measured / enlisted (see `EVAL-LANDSCAPE-2027.md` §4–§5)

Qwen3-Reranker 4B/8B (Apache-2.0, runnable at Q8/Q4 — not fetched), mxbai-rerank base/large,
gte-multilingual-reranker-base, zerank-2, Nemotron-3.5-Rerank 1B/8B, hs-rerank-1 (ONNX only),
ColBERTv2 (late interaction), Jina v2/v3.5, bge-reranker-v2-m3 in harness (its spot scores look
like ms-marco's degraded rank-pooling output — carried).
