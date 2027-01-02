# eval/rerank/LICENCES.md — reranker licence ledger (T218 / ORD-214, read 2027-01-01)

Every licence was read from the model card on Hugging Face (`cardData.license` via
`https://huggingface.co/api/models/<id>`, `gated`), anonymous requests, 2027-01-01.
`measure-only` = non-commercial weights: measured, never shipped. `adoption-eligible` =
permissive (Apache-2.0 / MIT).

## Adoption-eligible (permissive)

| candidate | HF id (as checked) | licence (card) | state on this host |
|---|---|---|---|
| Qwen3-Reranker 0.6B | `Qwen/Qwen3-Reranker-0.6B` | apache-2.0 | GGUF Q8_0 at `data/emb/models/qwen3-rerank-06b/` — measured |
| Qwen3-Reranker 4B | `Qwen/Qwen3-Reranker-4B` | apache-2.0 | not on host — not measured |
| Qwen3-Reranker 8B | `Qwen/Qwen3-Reranker-8B` | apache-2.0 | not on host — not measured |
| bge-reranker-v2-m3 | `BAAI/bge-reranker-v2-m3` | apache-2.0 | FP16 GGUF fetched to `/Volumes/ext/models/reranker-eval/` — measured (see caveat in the results doc); ONNX int8 bundle at `data/emb/models/bge-reranker/` not runnable here |
| mxbai-rerank-base-v2 | `mixedbread-ai/mxbai-rerank-base-v2` | apache-2.0 | not on host |
| mxbai-rerank-large-v2 | `mixedbread-ai/mxbai-rerank-large-v2` | apache-2.0 | not on host |
| gte-multilingual-reranker-base | `Alibaba-NLP/gte-multilingual-reranker-base` | apache-2.0 | not on host |
| hs-rerank-1 (114M int8 ONNX) | `hindsight-ai/hs-rerank-1` | **mit** | not on host (ONNX; llama.cpp harness not applicable) |
| ColBERTv2 (late interaction) | `colbert-ir/colbertv2.0` | mit | not on host (late-interaction; not a llama.cpp `/v1/rerank` model) |
| ms-marco-MiniLM-L6-v2 | `cross-encoder/ms-marco-MiniLM-L6-v2` | apache-2.0 | Q8_0 GGUF fetched to `/Volumes/ext/models/reranker-eval/` — measured (caveat) |
| zerank-2 | `zeroentropy/zerank-2-reranker` | **apache-2.0** (verified on card) | not on host |

## Measure-only (non-commercial weights; never shipped)

| candidate | HF id | licence (card) | state |
|---|---|---|---|
| Jina Reranker v2 | `jinaai/jina-reranker-v2-base-multilingual` | cc-by-nc-4.0 | not on host |
| Jina Reranker v3 | `jinaai/jina-reranker-v3` | cc-by-nc-4.0 | GGUF Q4_K_M at `data/emb/models/jina-reranker-v3/` — measured with caveat |
| Jina Reranker v3.5 | `jinaai/jina-reranker-v3.5` | cc-by-nc-4.0 | not on host |

## Notes

- Licences verified 2027-01-01 from the Hugging Face model API (anonymous; no token used, no gated
  repo involved).
- Two GGUF downloads for this order (bge-reranker-v2-m3 FP16 1.16 GB, ms-marco-MiniLM-L6-v2 Q8_0
  25 MB) landed in `/Volumes/ext/models/reranker-eval/`, the models root, never in the repo.
- `zerank-2` was named in the order as "verify licence on the card": the card says apache-2.0.

## ORD-216 continuation A (checked 2027-01-02, HF API cardData)

| candidate | HF id | licence (card) | state |
|---|---|---|---|
| gte-reranker-modernbert-base | `Alibaba-NLP/gte-reranker-modernbert-base` | apache-2.0 | measured — jolleyboy GGUF Q8_0 161 MB (new pick) |
| mxbai-rerank-base-v2 | `mixedbread-ai/mxbai-rerank-base-v2` | apache-2.0 | GGUF Q8_0 531 MB (DevQuasar-11) fetched, queued |
| mxbai-rerank-large-v2 | `mixedbread-ai/mxbai-rerank-large-v2` | apache-2.0 | GGUF Q8_0 1.65 GB (mradermacher) fetched, queued |
| nemotron-3.5-rerank-1b | `nvidia/Nemotron-3.5-Rerank-1B-BF16` | other — `openmdw-1.1` (OpenMDW License Agreement v1.1) | GGUF f16 2.29 GB (vitalyff) fetched, queued; terms-conditioned |
| nemotron-3.5-rerank-8b | `nvidia/Nemotron-3.5-Rerank-8B-BF16` | other — `openmdw-1.1` | GGUF rank Q4_K_M 4.90 GB (netprojects) fetched, queued; terms-conditioned |
| qwen3-reranker-4b | `Qwen/Qwen3-Reranker-4B` | apache-2.0 | GGUF Q4_K_M 2.50 GB (mradermacher) fetched, queued |
| qwen3-reranker-8b | `Qwen/Qwen3-Reranker-8B` | apache-2.0 | GGUF Q4_K_M 5.03 GB (mradermacher) fetched, queued |
| zerank-2 | `zeroentropy/zerank-2-reranker` | apache-2.0 | GGUF Q4_K_M 2.50 GB (mradermacher) fetched, queued |
| hs-rerank-1 | `hindsight-ai/hs-rerank-1` | mit | ONNX int8 only, no GGUF; no python onnxruntime; not measured |
