### O.3 Measured tier numbers (R-IMPL-1, P3, P7)

LLM tiers at 4K context, Q4_K_M, Metal (files in parentheses): **0.8B 793 MiB (508)**, **2B 1,485 MiB (1,222)**, **4B 3,000 MiB (2,614)**; CPU-only adds ~500 MiB at the same context (0.8B: 1,259 vs 764 MiB). Embedders/rerankers, onnxruntime 1.32 CPU EP: bge-small int8 442 MiB peak; EmbeddingGemma-2 Q8 1,484; Qwen3-Embedding-0.6B int8 1,913; bge-reranker-v2-m3 int8 **1,696** (Annex I.6 charged 0.60 GB — 2.8×); fp32 1,785. Tokenizers: 35 MiB at 30k vocabulary, **353 / 382 / 150 MiB** at 250k / 262k / 152k (charge 0.05 GB).

Consequences: `standard` (2.0–2.5 GB) holds **only at its ceiling and only with the small int8 embedder** (2.19 after load, 2.51 peak); with EmbeddingGemma-2 it is 3.60 GB and fails. `max` with 4B@8K + EmbeddingGemma-2 Q8 + the int8 reranker is **7.07 GB**; it holds at 4.20 GB (4B@8K, small embedder, reranker off), 4.28 GB (2B@8K, small embedder, reranker on) or 4.47 GB (4B@16K, small embedder, no reranker).
