# eval/embed — the embedder evaluation harness (T216 / ORD-212, 2027-01-01)

The frozen set and the measurement harness for the thorough embedder evaluation: every credible
2026 candidate measured on **our** corpus, ceiling first, adoption pick second.

| file | what it is |
|---|---|
| `build_set.py` | deterministic builder: `corpus.jsonl` (531 documents: plans, decision records, exit docs, benches), `queries.jsonl` (212 queries, graded relevance), `MANIFEST.json` (sha256 freeze) |
| `corpus.jsonl` | the frozen corpus — one JSON per document `{id, title, source, text}` (531 docs, 1.93M chars) |
| `queries.jsonl` | 212 frozen queries: 60 `exact_identifier`, 40 `code_path`, 66 `title_question`, 30 `long_document`, 16 `multilingual`; `grades` maps document id → 2 (anchor) or 1 (shares the identifier/path or ≥ 2 distinctive title words) |
| `MANIFEST.json` | the freeze: sha256 of both files, counts, grading rule |
| `measure.py` | the runner: starts `llama-server --embeddings --pooling <p>` on the chosen GGUF, embeds every chunk (chunk size configurable), embeds the queries (optional instruction prefix), scores dense and hybrid (BM25 + RRF k=60) retrieval per subset, records latency/cost |
| `run_all.sh` | the five locally runnable models, one server at a time → `results/<model>.json` |
| `LICENCES.md` | licence per candidate, read from the model card on Hugging Face (2027-01-01) |
| `results/` | one JSON per measured model (metrics, latency, cost) |

## What the metrics are

- Retrieval unit = **document**; chunks of the top-k chunk ranking are collapsed to documents
  (best chunk first), then top-k docs scored.
- `recall@k` = |top-k ∩ judged| / |judged| (judged = grade ≥ 1); `MRR` = reciprocal rank of the
  first judged doc; `nDCG@10` with graded gains `2^grade − 1`, ideal graded.
- `dense` = cosine over normalised embeddings; `hybrid_bm25_rrf60` = RRF(k=60) over the dense
  chunk ranking and an inverted-index BM25 (k1 1.5, b 0.75) chunk ranking.
- Latency: query embed p50/p95 (single-query request, ms), corpus embed seconds, chunks/s,
  ms/chunk; cost: dims × chunks × 4 B (fp32 equivalent), server RSS peak.

## Run

```sh
python3 eval/embed/build_set.py              # rebuild the frozen set (deterministic; --check later)
bash eval/embed/run_all.sh                   # all local embedders → eval/embed/results/*.json
python3 eval/embed/measure.py --model qwen3-emb-06b \
  --gguf data/emb/models/qwen3-emb-06b/Qwen3-Embedding-0.6B-Q8_0.gguf \
  --pooling last --query-prefix 'Instruct: Given a web search query, retrieve relevant passages that answer the query
Query: ' --out eval/embed/results/qwen3-emb-06b.json
```

Levers: `--chunk-chars 256|512|1024`, `--mrl 256|512|1024` (truncate + renormalise), `--query-prefix`
on/off, `--no-hybrid`; pooling per the card (`last` for Qwen3-Embedding and Jina v5, `mean` for
EmbeddingGemma, `cls` for bge-small).

## Limits (honest)

- The corpus is Markdown documents; chunking is fixed-size paragraph packing (no semantic chunker).
- Queries are built deterministically from the documents (no LLM paraphrase), so `title_question`
  and `long_document` lean lexical; the multilingual slice is 16 hand-written queries.
- Quantised GGUF builds only (Q8_0 / f16); no fp32 or ONNX int8 comparison in this harness.
- A model is measured only if its weights are on this host in a llama.cpp-loadable form.
