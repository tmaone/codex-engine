# EMBEDDERS-RESULTS — embedders, thorough: ceiling on our corpus, the long-run pick (T216 / ORD-212)

Date: 2027-01-01 · Record: D361 · Exit: `tests/EMBEDDERS-EXIT.md` · Harness: `eval/embed/`
(README, MANIFEST, LICENCES, results) · Numbers: `eval/embed/results/*.json` · Bench row:
`benches/M3.5.md`.

## Verdict

**Long-run pick: Qwen3-Embedding 0.6B (Q8_0 GGUF, Apache-2.0)** — best dense retrieval and best
hybrid nDCG@10/MRR measured on our frozen set; fallback **EmbeddingGemma 2 270M** (Q8_0,
Apache-2.0), which ties on hybrid recall@5/10. **Ceiling known (measured five models):** hybrid
RRF(BM25 + dense) recall@10 0.8051, nDCG@10 0.8141, MRR 0.8876; dense recall@10 0.6199,
nDCG@10 0.5801. The incumbent bge-small-en-v1.5 (MIT) sits **3.9 pp recall@10 / 4.3 pp nDCG@10**
below the hybrid ceiling and **14.6 pp recall@10 / 13.5 pp nDCG@10** below the dense ceiling.
The ceiling is partial: only models present on this host in llama.cpp-loadable form were measured
(§6 lists what was not).

## Host, set, method

- Host Apple M1 (8 cores, 16,384 MB unified), macOS 26.1; engine llama.cpp 1.2.0 build 13368
  (`llama-server --embeddings --pooling <p>`); date 2027-01-01.
- Frozen set (`eval/embed/MANIFEST.json`): 531 corpus documents (plans, decision records, exit
  docs, benches; 1.93M chars) — sha256 `da247478…aeb`, and 212 queries — sha256 `64751d6d…2da`:
  60 `exact_identifier`, 40 `code_path`, 66 `title_question`, 30 `long_document`, 16 `multilingual`
  (hand-written FR/DE/ES/IT/PT/NL). Grading by construction: 2 = anchor document, 1 = shares the
  identifier/path or ≥ 2 distinctive title words.
- Retrieval unit = document: chunks at 1024 chars (paragraph packing) → 2,791 chunks; the chunk
  ranking collapses to documents; top 50 scored. Metrics: recall@1/5/10/50, MRR, nDCG@10 (graded
  gains 2^g−1); `hybrid` = RRF(k=60) over dense chunk ranking and an inverted-index BM25(k1 1.5,
  b 0.75) chunk ranking.
- The incumbent is bge-small-en-v1.5 measured as its f16 GGUF (384 dims, CLS pooling) — the
  production ONNX int8 embedder is the same model; the f16 GGUF is the like-for-like build here.

## Base results (five models, 2,791 chunks, 212 queries)

| model | licence | dims | build | pooling | dense R@1 | R@5 | R@10 | R@50 | MRR | nDCG@10 | hybrid R@5 | R@10 | R@50 | MRR | nDCG@10 |
|---|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **bge-small-en-v1.5 (incumbent)** | MIT | 384 | f16 GGUF | cls | 0.1586 | 0.3453 | 0.4739 | 0.7391 | 0.5565 | 0.4450 | 0.6643 | 0.7661 | 0.8979 | 0.8530 | 0.7708 |
| **Qwen3-Embedding 0.6B** | Apache-2.0 | 1024 | Q8_0 GGUF | last | **0.1995** | **0.4758** | **0.6199** | **0.8215** | **0.6883** | **0.5801** | 0.6858 | 0.8011 | **0.9341** | **0.8876** | **0.8141** |
| **EmbeddingGemma 2 270M** | Apache-2.0 | 768 | Q8_0 GGUF | mean | 0.1502 | 0.4169 | 0.5499 | 0.8019 | 0.5839 | 0.4973 | **0.6973** | **0.8051** | 0.9258 | 0.8771 | 0.8085 |
| EmbeddingGemma 300M (older) | Gemma Terms (gated) | 768 | QAT Q8_0 GGUF | mean | 0.1368 | 0.3927 | 0.5127 | 0.7870 | 0.5568 | 0.4644 | 0.7102 | 0.7939 | 0.9023 | 0.8780 | 0.8115 |
| Jina embeddings v5 nano | **CC-BY-NC-4.0** (measure-only) | 768 | Q8_0 GGUF | last | 0.0675 | 0.2123 | 0.2804 | 0.4417 | 0.3668 | 0.2639 | 0.5198 | 0.7220 | 0.9165 | 0.5996 | 0.5847 |

Qwen3-Embedding was measured with the card's instruction prefix
(`Instruct: Given a web search query, retrieve relevant passages that answer the query\nQuery: `).

### Cost and latency (single-query request; corpus embed on this host)

| model | query p50 | query p95 | chunks/s | ms/chunk | index (fp32-equiv) | server RSS peak |
|---|---:|---:|---:|---:|---:|---:|
| bge-small-en-v1.5 | 14.9 ms | 17.5 ms | 71.2 | 14.0 | 4.29 MB | 205 MB |
| Qwen3-Embedding 0.6B | 36.4 ms | 50.9 ms | 7.8 | 127.8 | 11.43 MB | 1,696 MB |
| EmbeddingGemma 2 270M | 22.2 ms | 29.6 ms | 14.2 | 70.2 | 8.57 MB | 534 MB |
| EmbeddingGemma 300M | 14.7 ms | 19.3 ms | 24.5 | 40.8 | 8.57 MB | 494 MB |
| Jina v5 nano | 17.4 ms | 19.8 ms | 26.9 | 37.2 | 8.57 MB | 384 MB |

(p95 = 95th percentile of the 212 single-query requests; RSS = llama-server resident set while
loaded; index size = dims × 2,791 chunks × 4 B.)

## Levers

- **Hybrid (BM25 + dense RRF) lifts every model**: incumbent hybrid R@10 0.7661 vs dense 0.4739
  (+29.2 pp); Qwen3 0.8011 vs 0.6199 (+18.1); EmbeddingGemma 2 0.8051 vs 0.5499 (+25.5). BM25
  carries exact-identifier and code-path queries; dense carries the NL and multilingual slices.
- **Instruction prefix** (Qwen3-Embedding, card's instruct format): WITH prefix dense R@10 0.6199
  / nDCG 0.5801 / MRR 0.6883; WITHOUT dense R@10 0.4656 / nDCG 0.4429 / MRR 0.5630 (−15.4 pp
  R@10, −13.7 pp nDCG). Hybrid: 0.8011 vs 0.7569 R@10. The prefix is not optional for this model.
- **MRL truncation** (dense, offline from the saved vectors, renormalised; `results/*-mrl.json`):
  Qwen3-Embedding 1024 → 512 → 256: R@10 0.6199 → 0.5759 → 0.5287, nDCG 0.5801 → 0.5406 → 0.5040;
  EmbeddingGemma 2 768 → 512 → 256: R@10 0.5499 → 0.5358 → 0.5267, nDCG 0.4973 → 0.4886 → 0.4679;
  EmbeddingGemma 300M: R@10 0.5127 → 0.5018 → 0.3967; bge-small 384 → 256: R@10 0.4739 → 0.4462;
  Jina v5 nano 768 → 512 → 256: R@10 0.2804 → 0.2688 → 0.2558. Truncation costs little until
  256 dims (except EmbeddingGemma 300M, which drops 11.6 pp at 256).
- **Chunking** (EmbeddingGemma 300M probe, dense + hybrid): chunk 512 chars / 5,086 chunks →
  dense R@10 0.5496, nDCG 0.5031, hybrid R@10 0.7920, nDCG 0.7940; chunk 1024 / 2,791 → dense
  0.5127 / 0.4644, hybrid 0.7939 / 0.8115; chunk 2048 / 1,565 → dense 0.5335 / 0.4993, hybrid
  **0.8043 / 0.8226**. Dense prefers small chunks (512), hybrid prefers large ones (2048) — at
  the cost of 3.2× the index size and 3.2× the embed time for 512. Ran on one model only
  (`results/gemma-300m-c512.json`, `-c2048.json`).
- **Per-subset** (all models, `results/*.json` → `metrics.per_subset`, dense vs hybrid R@10):
  Qwen3-Embedding 0.6B — `exact_identifier` 0.6168 → 0.9276, `code_path` 0.6119 → 0.9646,
  `title_question` 0.5629 → 0.6717, `long_document` 0.7157 → 0.7675, `multilingual` **0.7072 →
  0.5156** (BM25 noise drags the multilingual slice down; dense is much stronger there). The
  incumbent bge-small — `multilingual` dense 0.1810 vs Qwen3 0.7072 (+52.6 pp): the multilingual
  gain is the sharpest difference between the two. `exact_identifier` and `code_path` are
  BM25-dominated in hybrid; the multilingual slice is 16 hand-written queries — directional only.
- **Not run as levers**: context window (chunks are ~250–350 tokens; 8K vs 32K is not exercised),
  quantisation (one GGUF build per model; no fp32 or ONNX int8 comparison), semantic chunking
  (not built). Carried.

## The ceiling and the pick

- **Ceiling on our set (5 measured models)**: dense — Qwen3-Embedding 0.6B: R@1 0.1995, R@5
  0.4758, R@10 0.6199, R@50 0.8215, MRR 0.6883, nDCG@10 0.5801. Hybrid — best per metric:
  R@5 0.7102 (EmbeddingGemma 300M), R@10 0.8051 / R@50 0.9258 (EmbeddingGemma 2), MRR 0.8876 /
  nDCG@10 0.8141 / R@50 0.9341 (Qwen3-Embedding 0.6B).
- **Incumbent distance**: bge-small-en-v1.5 → dense ceiling: R@10 −0.146 (0.4739 vs 0.6199),
  nDCG@10 −0.135, MRR −0.132; hybrid: R@10 −0.039 (0.7661 vs 0.8051), nDCG@10 −0.043, MRR −0.035,
  R@5 −0.046.
- **Top three adoption-eligible measured**: 1. Qwen3-Embedding 0.6B (Apache-2.0, best dense and
  best hybrid nDCG/MRR); 2. EmbeddingGemma 2 270M (Apache-2.0, best hybrid R@10/R@5 — the
  fallback); 3. bge-small-en-v1.5 (MIT, the incumbent — fastest, smallest, lowest). The
  measure-only ledger: Jina v5 nano (CC-BY-NC-4.0) — measured, never shipped; EmbeddingGemma 300M
  is under Gemma Terms (gated), not permissive — measured, not an adoption pick.
- **Long-run pick**: Qwen3-Embedding 0.6B; **fallback**: EmbeddingGemma 2 270M. Reasons: the
  pick leads dense (the semantic-tier purpose) by 7.0 pp R@10 and 8.3 pp nDCG@10 over the
  fallback and is permissive; the fallback is near-identical on hybrid and much lighter.

## What was not measured (and why)

- **Not on this host / in llama.cpp-loadable form**: Qwen3-Embedding 4B and 8B, Harrier-OSS-v1
  270m/0.6b, BGE-M3, Nomic v2, multilingual-e5-large, e5-mistral-7b-instruct, gte-Qwen2-1.5B,
  Arctic Embed L v2.0, Granite 97M R2 (ONNX int8 only), voyage-4-nano, mxbai-embed-large-v1,
  Stella 400M, KaLM mini (ONNX). The ONNX bundles already in `data/emb/models/` (bge-small,
  granite-97m, gte-modernbert, harrier-270m) are not runnable through the llama.cpp harness; the
  incumbent was measured through its f16 GGUF instead.
- **Not found on Hugging Face (recorded)**: `microsoft/Harrier-OSS-v1-27B` (404),
  `Alibaba-NLP/gte-Qwen3-8B` (404), `KaLM-Embedding/KaLM-embedding-gemma3-12B-2511` (404).
- **Measure-only, not on host**: Jina v3, v4 (Qwen Research License), NV-Embed-v2, Linq-Embed
  (CC-BY-NC-4.0) — licences recorded in `eval/embed/LICENCES.md`, no numbers.

## Honest limits

- Five models measured, four with permissive/conditioned licences; the "ceiling" is the ceiling of
  the models on this host, not of the candidate list — larger embedders (4B/8B/27B) are unmeasured.
- Queries are deterministic constructions, not LLM paraphrases; lexical overlap is high in the
  `title_question` and `long_document` slices → BM25 (and so hybrid) is flattered relative to a
  human-semantic query distribution.
- One GGUF build per model (Q8_0; f16 for the incumbent); quantisation and context levers unrun.
- Chunking lever on one model only; no semantic chunker.
- The multilingual slice (16) is a directional check, not a multilingual benchmark.
