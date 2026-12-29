# Model pipeline for codex-engine (round 12, 2026-12-21)

Sources: model lists from installed **fastembed 0.10.0** (PyPI, 2026-12-14) and **fastembed-rs** crate 8.0.0 / `main` (2026-12-16); HF cards/API fetched 2026-12-21. Latency measured here: Apple M1, 16 GB, onnxruntime CPU, 4 threads, 1,000 chunks × 45 tokens (a floor for M4-class hardware). `*` = MTEB-v1-era card figure, not comparable with MTEB v2; UNVERIFIED = single non-official source or extrapolation.

## 1. Embedders (fastembed)

Rust crate ships: all-MiniLM-L6/L12, bge-small/base/large-en-v1.5 (+fp16 Q), bge-m3, modernbert-embed-large, multilingual-e5 small/base/large, mxbai (+Q), gte-base/large (+Q), **jina-embeddings-v2-base-code**, jina-v2-small/base-en, **embeddinggemma-300M (+Q,+Q4)**, arctic xs/s/m/m-long/l (+Q), nomic-v1/v1.5 (+Q). It does **not** ship Qwen3-Embedding, EmbeddingGemma-2, constella, potion or bge-reranker-v2-m3-int8 — those are Python-only (0.9–0.10). Python 0.10.0 no longer exposes `TextClassification`/`ZeroShotClassification` (import fails); it is now embed + sparse + rerank only.

- **D11's 162 MB is real but not the default.** jina-v2-base-code's repo has `onnx/model.onnx` 641 MB, fp16 321 MB, `model_quantized.onnx` **161.9 MB** (int8). fastembed-rs registers the fp32 file, so 162 MB needs `UserDefinedEmbeddingModel` pointed at the quantised ONNX or an upstream PR. NFR6's 200 MB only holds for that int8 file.
- **embeddinggemma-300m was released 2025-07-17, not Dec 2025**; licence `gemma`, 768d/2048 ctx; MTEB multi 61.15, eng v2 68.32, code v1 68.76. Successor **EmbeddingGemma-2** (created 2026-09-14, Apache-2.0) is 270M text/740M total, 768d (MRL 128–512), 8K ctx: 61.36 multi, 68.46 eng, **78.68 code**. Neither fastembed list has it yet; `onnx-community/embeddinggemma-2-ONNX` exists.
- **Qwen3-Embedding-0.6B** (2025-06-03, Apache-2.0, 1024d MRL, 32K, instruction-aware): MTEB multi mean 64.33/retrieval 61.41; eng v2 70.70/61.83. Python only, 1.12 GB quantised. 4B/8B exist for build time; no text successor as of Dec 2026.
- **2026 additions**: granite-embedding-small-english-r2 (0.18 GB, Apache-2.0), Qdrant **constella** (preview 2026-09-29: stella 400M document encoder plus constella-zero/nano query encoders on the same 1024d space — swap query encoder without re-embedding), potion/model2vec static embeddings (30–130 MB).

## 2. Rerankers (fastembed)

Python: ms-marco-MiniLM-L-6/L-12 (0.08/0.12 GB, Apache-2.0), jina-reranker-v1-tiny/turbo-en (0.13/0.15, Apache-2.0, 8K ctx), **bge-reranker-v2-m3-int8** (0.57, Apache-2.0, multilingual; new in 0.10), bge-reranker-base (1.04, MIT), jina-reranker-v2-base-multilingual (1.11, **CC-BY-NC-4.0**), bge-reranker-v2-m3 (2.27, Apache-2.0). Rust: only bge-reranker-base, bge-reranker-v2-m3 (rozgo ONNX), jina-turbo-en, jina-v2-multilingual. **Qwen3-Reranker-0.6B is in no fastembed release**; as a model it is 0.6B Apache-2.0, MTEB-R 65.80/MMTEB-R 66.36/MTEB-Code 73.42 (Qwen card 2025-06-05) and needs an ONNX export.

- **Zero-shot classification**: BTZSC (ICLR 2026, arXiv 2603.11991; 22 datasets): Qwen3-Reranker-8B 0.72 macro-F1; **Qwen3-Reranker-0.6B 0.61**, above the best NLI cross-encoder (0.60) and best embedder (0.62, GTE-large-en-v1.5); ms-marco-MiniLM-L6 only 0.42.
- **Worth it only if the shortlist has headroom**: Qdrant's study (2026-08-23) shows the gain over tuned fusion is dataset-dependent (WANDS never crossed zero; gaps up to 0.487 nDCG@10 on others). Typical lift +6–10 nDCG@10; cost is candidates × pairs, so cap at top-20–50 and fall back to fusion order on timeout. For 200-label classification, 200 pairs/document costs ~15–20× the embedder for a gain embeddings nearly match — use it only over a top-8 shortlist.

## 3. Small instruct/parse models (2026)

- **Qwen3.5** (2026-02-24/28, Apache-2.0): 0.8B/2B/4B/9B/27B, 262K ctx, vision encoder on every size, Gated-DeltaNet hybrid. 4B Q4_K_M ≈ 2.7 GB; reported TAU2-Bench 79.9, **BFCL-v4 50.3**; 9B BFCL-v4 66.1. Qwen3 (2025-04, Apache-2.0) 0.6B/1.7B/4B remain cheaper CPU options; our earlier 87.5/33.5 tok/s figures are this family.
- **Gemma 4** (2026-03-02, **Apache-2.0** — licence change): E2B/E4B/12B/26B-A4B/31B, 128K ctx on edge sizes, native function calling; "E" = per-layer embeddings, files larger than the name suggests. Gemma 3 270M is obsolete for classification (BTZSC 0.28 F1; 1B 0.36).
- **Llama 3.2 1B/3B** (2024, Llama Community Licence): BFCL-v3-era 10.8/22.0 — stale, licence friction. **SmolLM3-3B** (2025-07, Apache-2.0) has no 2026 successor found. **Phi-4-mini 3.8B** (MIT) is still the safe 4B in 2026 tool-calling guides (BTZSC 0.43). **Granite 4.2 3B/8B** (2026-08-07, Apache-2.0) and **Nemotron-3-Nano-4B** (2026-03-07, NVIDIA Open) are alternates.
- **2026 throughput**: Qwen3.5-0.8B 8-bit on M4/16 GB: 111.6 tok/s decode, 2,509 tok/s prefill (oMLX 2026-12-05); Qwen3.5-4B Q4 on M4/16 GB: 29.7 tok/s (RigBase 2026-12-11). llama.cpp 0.6.0 (2026-10-05) parallel decode 2.6× on M4, but its new Metal flash-attention kernel is M5-only. BFCL v3/v4 are not comparable.

## 4. Build time (8–12 GB unified)

Local: Qwen3.5-9B Q4 (~5.5 GB) or Qwen3.5-4B Q8 (~4.3 GB) via llama.cpp/Ollama with **JSON-schema constrained decoding**. 14B Q4 (~9 GB) fits 12 GB only; 70B does not. Hosted for bulk: ~$0.03–0.10/M input tokens (inference.net 2026-12-06: llama-3.2-1b $0.027, gemma-3-4b $0.05); 10k descriptions × 700 tokens ≈ $0.7–4, batch halves it. Hosted only for public metadata; captured collections stay local.
- **man pages → fields**: prompt + schema + validator + regex fallback. 90–97% field exact-match on clean pages (UNVERIFIED), lower on nested syntax; measure on 200–300 labelled pages.
- **tool descriptions, synonyms**: LLM + schema; filter synonyms by BM25 corpus presence.
- **200-label classification**: never ask for a direct pick. Embed → top-15 shortlist → reranker or LLM. Expect ~0.55–0.62 macro-F1 at ≤77 labels (BTZSC), degrading to ~0.45–0.55 at 200 (UNVERIFIED extrapolation); track top-3 recall for human-in-the-loop.
- **Evaluation**: 300–500 held-out items/task; macro-F1, per-class confusion, abstain rate, schema-valid rate; two annotators for a κ sample; frozen regression set for every model bump.

## 5. Fine-tuning

Unsloth **decision models** (LoRA r=64 + classification head, 1–2 epochs): Qwen3.5-0.8B 36→73% typed-decisions, BANKING77 7→74%, CLINC150 19→76%; Qwen3.5-2B 33→78%, 81% held-out; Llama-3.2-3B 79% in 4.1 GB/30 min; Gemma 4 E4B 77% at 14.4 GB; Qwen3.5-4B 76% in 10 min on an L4 (unsloth docs, Oct 2026). On Apple Silicon (mlx-lm LoRA): Qwen3-1.7B 4-bit, 200 rows ≈4 min, 3 GB peak, 20 MB adapter, but 49/50 on-template vs 22–37/50 off-template (overfits template); Qwen3-4B, 364 rows, 45 min, 29 MB adapter (blog measurements, UNVERIFIED).
- **Data**: 300–3,000 rows; a 200-class head needs ≥20–50 rows/class. Adapters 20–100 MB; merged Q4 0.8B ≈0.5 GB — incompatible with NFR6's 200 MB, so a shipped fine-tune means the generous tier or build-time-only use.
- **Licences**: Qwen3/Qwen3.5, Gemma 4, EmbeddingGemma-2, Granite 4.2, SmolLM3 are Apache-2.0 in 2026 → derived weights distributable with NOTICE. Phi-4-mini MIT. Avoid Llama 3.2 (Community Licence: naming, pass-through, 700M MAU) and Gemma 3 (Gemma Terms) for shipped artifacts; jina-reranker-v2 CC-BY-NC-4.0 cannot ship commercially.

## 6. Non-LLM classification

Embedding zero-shot is O(1) per doc after label vectors are cached, plateaus at 0.58–0.62, degrades with label count. kNN over 20–50 labels/class and TF-IDF + linear (fastText) are the supervised floor: with 100+ rows/class fastText typically reaches 0.85–0.90 on 200 classes in seconds (UNVERIFIED for our taxonomy). Active learning (small top-1/top-2 margin, low reranker score) over 300–500 items has the best ROI. Build a **hierarchy** (domain → capability → object) so no decision has >20 siblings; dedupe candidates by embedding clustering at cosine >0.88 plus LLM confirmation. fastembed's NLI route is gone; a modern reranker strictly beats it (0.61 vs 0.60).

## 7. Runtime budget and latency

Measured warm, 1k chunks (process high-water RSS in parentheses; models loaded sequentially, so treat RSS as upper bounds): all-MiniLM-L6 8.5 s (335 MB incl. Python), bge-small-en-v1.5 13.4 s (597), nomic-Q 16.5–20.5 s (876), embeddinggemma-300m fp32 47.7 s (1,800), jina-code fp32 44.8 s (2,354), Qwen3-Embedding-0.6B-Q 166–187 s (4,609). Per chunk: 8–13 ms small, ~45 ms for 300M–640MB models, ~170 ms for Qwen3-0.6B-Q (300k nodes ≈ 14 h); cold load 3–11 s. Rerankers, 45-token docs: jina-turbo 9.1 ms/pair, bge-reranker-v2-m3-int8 76 ms/pair — 30 candidates ≈ 0.3 s vs 2.3 s; scoring all 200 labels with the int8 reranker costs ~15 s/document, so label scoring must stay shortlist-only.
- **~200 MB**: bge-small-en-v1.5 (67 MB), arctic-xs (90 MB) or jina-code int8 (162 MB); no reranker/LLM. RSS 350–600 MB.
- **~700 MB**: jina-code int8 162 MB + Qwen3.5-0.8B Q4 (~0.52 GB) for parse; reranker lazy (jina-turbo 0.15 GB on demand). Alternative embeddinggemma-300M Q8 (~0.31 GB) + 0.8B Q4 = 0.83 GB, slightly over.
- **~1.5 GB**: embeddinggemma-300M/EmbeddingGemma-2 Q8 (~0.3 GB) + bge-reranker-v2-m3-int8 0.57 GB + 0.8B Q4 0.52 GB ≈ 1.4 GB; or Qwen3-Embedding-0.6B-Q 1.12 GB + turbo reranker 0.15 GB.
- **Idle unload**: one timer per component; evict reranker → parse LLM → embedder after 5–15 min idle (Ollama `keep_alive` defaults to 5 min, 0 = immediate; llama.cpp server also idles out). Reload 3–11 s suits a background agent. Count RSS (weights + 150–250 MB runtime), not weights alone.

## 8. Prior art and upgrades

Continue, Cline, Aider and Cody normalise on an OpenAI-compatible endpoint to Ollama/llama.cpp with separate chat/edit/autocomplete/embedding roles (Continue indexes with nomic-embed-text). Aider's repo map is tree-sitter + graph ranking, no embeddings — precedent for lexical-first. Ollama exposes per-tag **digests**, `POST /api/copy` snapshots, `keep_alive` unload, JSON-schema structured outputs. tantivy 0.27.0 (2026-10-17) + fastembed-rs 8.0.0 is the Rust-native hybrid; pgvector treats a model change as a full re-embed (spec V55). Blue-green (D14): namespace by (model, dim, quant, chunker), dual-write to a shadow index, backfill, shadow-evaluate, alias-flip reads, keep the old index warm for rollback; version an "embedding contract" (model revision, dim, distance, preprocessing, chunking, index version).

## (a) Table

|Embedder|ONNX GB|dim (ctx)|licence|quality|
|---|---|---|---|---|
|all-MiniLM-L6-v2|0.09|384 (256)|Apache-2.0|MTEB-ret 41.95*|
|bge-small-en-v1.5|0.067|384 (512)|MIT|~51.7*|
|arctic-xs/s/m/l|0.09/0.13/0.43/1.02|384/384/768/1024|Apache-2.0|50.15/51.98/54.90/55.98|
|nomic-embed-text-v1.5-Q|0.13|768 (8192)|Apache-2.0|~52.9*|
|mxbai-embed-large-v1|0.64|1024 (512)|Apache-2.0|~54.4*|
|jina-v2-base-code|0.64 (0.162 int8)|768 (8192)|Apache-2.0|code-specialised|
|embeddinggemma-300m|1.24|768 (2048)|Gemma|61.15/68.32/68.76|
|embeddinggemma-2|270M text|768 MRL (8192)|Apache-2.0|61.36/68.46/**78.68**|
|Qwen3-Embedding-0.6B-Q|1.12|1024 (32K)|Apache-2.0|64.33/61.41 retr|
|bge-m3 (Rust only)|2.2*|1024 (8192)|MIT|59.56*|
|**Reranker**||||
|ms-marco-MiniLM-L6|0.08|—|Apache-2.0|BTZSC 0.42|
|jina-reranker-v1-turbo-en|0.15|8K|Apache-2.0|fast English|
|bge-reranker-v2-m3-int8|0.57|—|Apache-2.0|multilingual, Py only|
|bge-reranker-base|1.04|—|MIT|Eng/Chinese|
|jina-reranker-v2-multiling.|1.11|1K|**CC-BY-NC-4.0**|BEIR 53.17|
|Qwen3-Reranker-0.6B|~1.2 fp32|32K|Apache-2.0|MTEB-R 65.80; BTZSC 0.61|

## (b)–(d)

**(b)** Local Qwen3.5-9B Q4 (4B Q8 on 8 GB) + JSON-schema decoding for man-page parsing, tool annotation, synonyms and dedupe confirmation; embedding shortlist + bge-reranker-v2-m3-int8 or the LLM over top-15 for the 200-label taxonomy; label 300–500 uncertain items; fine-tune a Qwen3.5-0.8B/2B decision head only if the gap remains. Cost: local hours, or ~$1–20 hosted for 10k items. Data: 300–500 eval items; 20–50/class for a fine-tune.

**(c)** 200 MB: bge-small-en-v1.5 (or jina-code int8) + BM25/fuzzy, no reranker/LLM. 700 MB: jina-code int8 162 MB + Qwen3.5-0.8B Q4, reranker lazy. 1.5 GB: embeddinggemma-300M/EmbeddingGemma-2 Q8 + bge-reranker-v2-m3-int8 + 0.8B Q4. Idle-evict all, reranker first.

**(d)** Fine-tuning wins when the taxonomy is stable and fine-grained (≥50–200 labels), ≥300–500 labelled rows (≥20–50/class), measured zero-shot macro-F1 below ~0.75 with clear headroom, calibrated confidence or no runtime LLM is needed, and the licence allows redistributing derived weights. It loses when labels churn, classes are few, or the 200 MB budget binds.
