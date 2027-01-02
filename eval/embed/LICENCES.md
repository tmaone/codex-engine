# eval/embed/LICENCES.md — candidate licence ledger (T216 / ORD-212, read 2027-01-01)

Every licence below was read from the model card on Hugging Face (`cardData.license` via
`https://huggingface.co/api/models/<id>`, plus the README where a card overrides the field), not
from memory. `measure-only` = measured, never shipped (non-commercial or research weights).
`adoption-eligible` = permissive licence (Apache-2.0 / MIT): could be shipped.

## Adoption-eligible (permissive)

| candidate | HF id (as checked) | licence (card) | state on this host |
|---|---|---|---|
| **incumbent** bge-small-en-v1.5 (baseline) | `BAAI/bge-small-en-v1.5` | MIT | ONNX int8 at `data/emb/models/bge-small/`; GGUF f16 fetched into `/Volumes/ext/models/embedder-eval/bge-small-en-v1.5-f16.gguf` for this eval |
| Qwen3-Embedding 0.6B | `Qwen/Qwen3-Embedding-0.6B` | apache-2.0 | GGUF Q8_0 at `data/emb/models/qwen3-emb-06b/` — measured |
| Qwen3-Embedding 4B | `Qwen/Qwen3-Embedding-4B` | apache-2.0 | not on host — not measured |
| Qwen3-Embedding 8B | `Qwen/Qwen3-Embedding-8B` | apache-2.0 | not on host — not measured |
| Microsoft Harrier-OSS-v1-27B | requested id `microsoft/Harrier-OSS-v1-27B` → **404 (not found)**; `microsoft/harrier-oss-v1-270m` and `microsoft/harrier-oss-v1-0.6b` | MIT (270m, 0.6b cards) | not on host — the 27B id does not resolve on HF (recorded); the two small ids exist under MIT |
| EmbeddingGemma 2 270M | `google/embeddinggemma-2` | apache-2.0 | GGUF Q8_0 fetched to `/Volumes/ext/models/embedder-eval/embeddinggemma-2-Q8_0.gguf` — measured |
| EmbeddingGemma 300M (older, local) | `google/embeddinggemma-300m` | **gemma** licence, gated (`gated: manual`) | GGUF QAT Q8_0 at `data/emb/models/gemma-300m/` — measured; **not permissive**: Gemma Terms of Use (a conditioned licence, not adoption-eligible as apache/mit) — kept in the table below as terms-conditioned |
| BGE-M3 | `BAAI/bge-m3` | mit | not on host — not measured |
| Nomic Embed Text v2 | `nomic-ai/nomic-embed-text-v2-moe` | apache-2.0 | not on host — not measured |
| multilingual-e5-large | `intfloat/multilingual-e5-large` | mit | not on host |
| e5-mistral-7b-instruct | `intfloat/e5-mistral-7b-instruct` | mit | not on host |
| gte-Qwen2-1.5B-instruct | `Alibaba-NLP/gte-Qwen2-1.5B-instruct` | apache-2.0 | not on host |
| gte-Qwen3-8B | `Alibaba-NLP/gte-Qwen3-8B` → **404**, HF search `gte-Qwen3` finds no such id | — | not found (recorded) |
| Snowflake Arctic Embed L v2.0 | `Snowflake/snowflake-arctic-embed-l-v2.0` | apache-2.0 | not on host |
| Granite 97M R2 | `ibm-granite/granite-embedding-97m-multilingual-r2` | apache-2.0 | ONNX int8 at `data/emb/models/granite-97m/` (not runnable via llama.cpp) |
| voyage-4-nano | `MongoDB/voyage-4-nano` | **apache-2.0** (verified — weights public on HF) | not on host |
| KaLM-Embedding-Gemma3-12B | requested `KaLM-Embedding/KaLM-embedding-gemma3-12B-2511` → **404**; `HIT-TMG/KaLM-embedding-multilingual-mini-instruct-v1.5` | MIT (HIT-TMG mini) | not on host; the 12B id does not resolve |
| mxbai-embed-large-v1 | `mixedbread-ai/mxbai-embed-large-v1` | apache-2.0 | not on host |
| Stella | `NovaSearch/stella_en_400M_v5` | mit | not on host |
| Linq-Embed-Mistral | `Linq-AI-Research/Linq-Embed-Mistral` | **cc-by-nc-4.0** | not on host — **measure-only** (not permissive; moved to the ledger below) |
| Granite/gte/harrier small ONNX models (`data/emb/models/{granite-97m, gte-modernbert, harrier-270m}`) | — | on-host ONNX bundles from an earlier order; licences per their cards (granite apache-2.0; harrier MIT) | ONNX — not runnable through llama.cpp in this harness |

## Measure-only (non-commercial weights; never shipped)

| candidate | HF id | licence (card) |
|---|---|---|
| Jina embeddings v3 | `jinaai/jina-embeddings-v3` | cc-by-nc-4.0 |
| Jina embeddings v4 | `jinaai/jina-embeddings-v4` | **Qwen Research License** — the card states it was first released under cc-by-nc-4.0 in error and the correct licence is the Qwen Research License (Qwen-2.5-VL-3B derivation) — research-only |
| Jina embeddings v5 (text-nano-retrieval) | `jinaai/jina-embeddings-v5-text-nano-retrieval` | cc-by-nc-4.0 | GGUF Q8_0 at `data/emb/models/jina-v5-nano/` — measured (measure-only) |
| NV-Embed-v2 | `nvidia/NV-Embed-v2` | cc-by-nc-4.0 | not on host |
| Linq-Embed-Mistral | `Linq-AI-Research/Linq-Embed-Mistral` | cc-by-nc-4.0 | not on host |

## Terms-conditioned (neither permissive nor NC)

| candidate | HF id | licence (card) |
|---|---|---|
| EmbeddingGemma 300M (local GGUF) | `google/embeddinggemma-300m` | Gemma Terms of Use (gated, manual) — measured, not adoption-eligible as a permissive model |

## Not found / not open (recorded, not guessed)

| ordered name | outcome |
|---|---|
| `microsoft/Harrier-OSS-v1-27B` | 404 on the HF API; the Harrier-OSS-v1 family resolves as 270m and 0.6b (MIT) |
| `Alibaba-NLP/gte-Qwen3-8B` | 404; search finds no gte-Qwen3 |
| `KaLM-Embedding/KaLM-embedding-gemma3-12B-2511` | 404; the KaLM family on HF is `HIT-TMG/KaLM-embedding-*` |

## Notes

- Licences were verified 2027-01-01 via the Hugging Face model API (`cardData.license`,
  `gated`) plus the README where the card states an override (Jina v4).
- The two GGUF files fetched for this evaluation (bge-small f16 67.6 MB from
  `unsloth/bge-small-en-v1.5-GGUF`, EmbeddingGemma 2 Q8_0 309.9 MB from
  `unsloth/embeddinggemma-2-GGUF`) landed in `/Volumes/ext/models/embedder-eval/` (the models
  root), never in the repository.

## ORD-216 continuation A (checked 2027-01-02, HF API cardData)

| candidate | HF id | licence (card) | state |
|---|---|---|---|
| Qwen3-Embedding-8B | `Qwen/Qwen3-Embedding-8B` | apache-2.0 | measured — GGUF Q4_K_M 4.68 GB (Qwen/Qwen3-Embedding-8B-GGUF), `/Volumes/ext/models/embedder-eval/qwen3-emb-8b-q4_k_m.gguf` |
| Qwen3-VL-Embedding-8B | `Qwen/Qwen3-VL-Embedding-8B` | apache-2.0 | measured (text path) — mradermacher GGUF Q4_K_M 4.68 GB, `/Volumes/ext/models/embedder-eval/qwen3-vl-emb-8b-q4_k_m.gguf` |
| granite-embedding-small-english-r2 | `ibm-granite/granite-embedding-small-english-r2` | apache-2.0 | measured — generalinference GGUF Q8_0 52 MB |
| WeMM-Embedding-Omni-0.9B | `tencent/WeMM-Embedding-Omni-0.9B` | apache-2.0 | measured (text path, language GGUF Q4_K_M 1.15 GB, tencent/…-GGUF) |
| pplx-embed-v2-late-9b | `perplexity-ai/pplx-embed-v2-late-9b` | mit | not measured — no GGUF for late-9b; llama.cpp has no `pplx` arch |
| Param2-Embedding-1.4B | `bharatgenai/Param2-Embedding-1.4B` | apache-2.0 (gated: auto) | not measured — no GGUF repo found; custom modeling code |
| EmbeddingGemma-biomed | `google/embeddinggemma-biomed` | other — `health-ai-developer-foundations` (Google Health AI Developer Foundations terms) | measured — ggml-org GGUF Q8_0 310 MB; **terms-conditioned**, not adoption-eligible without reading the terms |
| Bilge-embedding-1B | `BILGEM-AI/Bilge-embedding-1B` | other — `bilge-community-1.0` (base repo gated/restricted — LICENSE not readable with this token) | measured via risorc GGUF Q8_0 1.35 GB; **terms-conditioned**: the `bilge-community-1.0` terms must be read before any adoption |
