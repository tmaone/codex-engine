# eval/rerank — the reranker harness (T218 / ORD-214, 2027-01-01)

Two-stage evaluation on the ORD-212 frozen set (`eval/embed/MANIFEST.json`: 531 docs, 212
queries, sha256 pinned): a stage-1 retrieval list (top-50 documents) is produced from the
embedder vectors, then reranked by a cross-encoder/reranker served by `llama-server --reranking`
(`/v1/rerank`), and both rankings are scored on document-level graded relevance.

| file | what it is |
|---|---|
| `rerank_eval.py` | the runner: stage-1 top-50 docs per source (per query), passage = the doc's best chunk (truncated to 512 chars), `POST /v1/rerank` with 50 docs, metrics before/after, latency p50/p95, RSS |
| `LICENCES.md` | licence per reranker candidate, read from the HF cards (2027-01-01) |
| `results/<reranker>.json` | one JSON per measured reranker × source (`stage1` and `reranked` metrics, latency) |
| `run_*.sh` | the run scripts used for the recorded results |

## Sources (stage 1)

| source | list |
|---|---|
| `qwen3` | Qwen3-Embedding 0.6B dense top-50 (the ORD-212 pick; queries carry the card instruction prefix) |
| `bge` | bge-small-en-v1.5 dense top-50 (the incumbent baseline) |
| `hybrid` | RRF(60) over `qwen3` dense and BM25(k1 1.5, b 0.75) chunk rankings, collapsed to top-50 docs |

## Metrics

Document-level and identical to FORD-212's scorer: recall@1/5/10, MRR, nDCG@10 (graded gains
2^g−1, ideal graded). `stage1` scores the candidate list in the embedder's order; `reranked`
scores the list reordered by `/v1/rerank` `relevance_score` (descending, ties by stage-1 order).
Latency: per-query rerank time for 50 documents (ms), p50/p95; RSS of the reranker server.

## Run

```sh
python3 eval/rerank/rerank_eval.py --name qwen3-reranker-0.6b \
  --gguf data/emb/models/qwen3-rerank-06b/qwen3-reranker-0.6b-q8_0.gguf \
  --sources qwen3,bge --out eval/rerank/results/qwen3-reranker-0.6b.json
```

## Serving caveat (read the results doc)

`llama-server --reranking` applies rank pooling (pooling type 4) to every reranker GGUF. That is
the correct path for Qwen3-Reranker builds (they carry `qwen3.pooling_type` and a yes/no
ranking template). BERT-style cross-encoder conversions without rank-pooling metadata are served
through the same path and their scores degrade retrieval — recorded as measured in
`RERANKERS-RESULTS.md`, not hidden.
