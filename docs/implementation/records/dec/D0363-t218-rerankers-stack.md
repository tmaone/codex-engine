---
id: "D363"
type: "dec"
title: "T218 (ORD-214) — rerankers + the two-stage stack: Qwen3-Reranker 0.6B lifts dense nDCG@10 0.5801 → 0.6235 (Qwen3-Embedding 0.6B stage 1) and 0.4451 → 0.5697 (incumbent bge-small stage 1); long-run pick Qwen3-Reranker 0.6B (Apache-2.0), fallback gte-reranker-modernbert-base; llama.cpp-served BERT cross-encoders degraded (measured); wave-2 embedders and the Qwen4-35B unblocking recorded"
status: "agreed"
defined_in: "ORD-214 (T218); owner steer 2027-01-01 (thorough, fan-out research); 2-R103 §4; ORD-212 (T216)"
reason: "ORD-214 (T218) delivered; tests/RERANKERS-EXIT.md; docs/implementation/plans/RERANKERS-RESULTS.md; harness eval/rerank/; landscape sweep EVAL-LANDSCAPE-2027.md"
refs: ["D0270", "D0359", "D0360", "D0361"]
---

The reranker evaluation of ORD-214 / T218, plus the second-wave embedders and the Qwen4-35B
unblocking that the owner's thoroughness directive pulled into the same sitting.

1. **Harness** (`eval/rerank/rerank_eval.py`): stage-1 candidate lists from the frozen set
   (`eval/embed/`: 531 docs, 212 queries) — `qwen3` (Qwen3-Embedding 0.6B dense top-50, card
   instruction prefix) and `bge` (bge-small-en-v1.5 dense top-50, the incumbent) — plus a hybrid
   list (BM25+RRF60); each doc's best chunk truncated to 512 chars; `POST /v1/rerank` 50 docs per
   request, 4 concurrent requests, engine `llama-server 1.2.0 build 13368 commit 7b923e60a`
   (`--reranking`). Metrics identical to T216 (R@1/5/10, MRR, nDCG@10).
2. **Qwen3-Reranker 0.6B (Q8_0, Apache-2.0) measured** — qwen3 source: stage1 0.1995/0.4758/
   0.6199/0.6883/0.5801 → reranked 0.2419/0.5217/0.6312/0.7767/0.6235 (R@1/R@5/R@10/MRR/
   nDCG@10; +4.3 pp nDCG, +8.8 pp MRR). bge source: 0.1586/0.3465/0.4739/0.5566/0.4451 →
   0.2448/0.4809/0.5546/0.7178/0.5697 (+12.5 pp nDCG). Latency: p50 25.5–26.9 s per query for 50
   docs at 4 concurrent requests (~1.8–1.9 docs/s); single uncontended request ~12.9 s at
   1024-char passages.
3. **Negative result, recorded**: ms-marco-MiniLM-L6-v2 (Apache-2.0, BERT cross-encoder, Q8_0)
   served through llama.cpp `--reranking` degraded every list (qwen3 source nDCG 0.5801 →
   0.2511; bge 0.4451 → 0.2277; hybrid 0.8148 → 0.2858), because the rank-pooling path does not
   read the BERT classifier head (`bert.classifier.output_labels`); `--pooling cls` returned HTTP
   501. A BERT cross-encoder needs another serving path.
4. **Licence ledger** (`eval/rerank/LICENCES.md`, card-read, HF API 2027-01-01):
   adoption-eligible apache-2.0 — Qwen3-Reranker 0.6B/4B/8B, bge-reranker-v2-m3, mxbai-rerank
   base/large-v2, gte-multilingual-reranker-base, gte-reranker-modernbert-base,
   ms-marco-MiniLM-L6-v2, zerank-2-reranker; mit — hs-rerank-1, ColBERTv2; `openmdw-1.1`
   (`other`) — Nemotron-3.5-Rerank-1B/8B; **measure-only cc-by-nc-4.0** — Jina Reranker v2, v3,
   v3.5.
5. **Ceiling and pick**: best dense two-stage measured = Qwen3-Embedding 0.6B → Qwen3-Reranker
   0.6B (nDCG@10 0.6235, MRR 0.7767, R@10 0.6312; hybrid R@10 0.8011 remains the best recall on
   the set). **Long-run pick: Qwen3-Reranker 0.6B (Apache-2.0); fallback:
   gte-reranker-modernbert-base (Apache-2.0, 150 MB, next to measure).** Cost: fast tier
   bge-small (14.9 ms, 205 MB) vs quality tier Qwen3-Embedding + Qwen3-Reranker (~36 ms + 6–13 s
   single request / 50 docs; the reranker is a quality tier, not interactive latency).
   Measure-only: Jina Reranker v3 (CC-BY-NC-4.0; GGUF local, not run in the harness in this pass).
6. **Second-wave embedders** (the T216 "not on host" list, same frozen set, llama-server 1.2.0
   build 13368, 2,791 chunks at 1024 chars unless noted): bge-m3 (MIT) dense R@10 0.6009 / nDCG
   0.5446, hybrid 0.8053 / 0.8258; gte-Qwen2-1.5B (Apache-2.0) 0.6204 / 0.5575, hybrid 0.8079 /
   0.8292 (hybrid-best nDCG; 68 ms/query, 3.1 chunks/s, 2.2 GB); mxbai-large-v1 (Apache-2.0)
   0.5541 / 0.5052, hybrid 0.7832 / 0.7914; arctic-l-v2.0 (Apache-2.0) 0.5333 / 0.4946, hybrid
   0.7909 / 0.8047; granite-97m-r2 (Apache-2.0, 97M) 0.5421 / 0.5104, hybrid 0.7852 / 0.8046
   (11.1 ms/query, 69 chunks/s — fast tier); harrier-0.6b (MIT) 0.4189 / 0.3711, hybrid 0.7814 /
   0.7782; **Qwen3-Embedding 4B** (Apache-2.0) — result in `eval/embed/results/qwen3-emb-4b.json`
   (see EMBEDDERS-RESULTS.md §wave-2). **Failed and recorded**: e5-large and nomic-v2-moe — the
   GGUF caps the context at 512 tokens, so 1024-char chunks (525 tokens) returned HTTP 400 "input
   is larger than the max context size (512 tokens)"; kalm-mini and voyage-4-nano returned 400
   on the pooling path (GGUF without pooling metadata → server pooling NONE → "Pooling type
   'none' is not OAI compatible"); each is a tuning problem with the documented fix (smaller
   chunks / explicit `--pooling mean|last`), recorded rather than hidden; any rerun numbers are
   in EMBEDDERS-RESULTS.md.
7. **Qwen4-35B-A3B unblocked and measured** (the T215 block lifted): the ISTA-DASLab card's
   `-00002-of-00002` file is the shared n-gram table (`ngram/Qwen4-35B-A3B-ngram-Q8_0.gguf`),
   symlinked beside the IQ2_S build; llama.cpp v1.3.0 full-feature build (Metal, Accelerate,
   BLAS, dynamic backends, OpenSSL; `1.3.0-dev build 1 commit f1abd29`) in
   `~/.hermes/tools/llama.cpp-v1.3.0/build-full`; tuner: 52.2 tok/s @ ctx 4096, 51.7 @ 8192
   (41 GPU layers, kv f16, flash on); coding gate full 16 tasks: **FAIL overall 0.65**
   (tool_call_validity 0.4375, framework_proficiency 0.6875, chains_delivery 0.8125,
   code_terminal_quality 0.4375, safety 0.875) — strongest LLM measured so far (2B 0.375, 4B
   subset 0.0875), still fails every threshold; `codex models bench` refused (candidate gates
   pending). Keep candidate, do not adopt.
8. **Landscape sweep** (`EVAL-LANDSCAPE-2027.md`): HF API 2027-01-01 inventory of the 2–4B and
   35B-MoE LLM classes (gemma-4-E2B/E4B/E12B/26B-A4B/31B are apache-2.0; Qwen3.5-9B; Qwen3.6-35B-A3B;
   Qwen4-35B-A3B 1M ctx), the 2027 embedder entrants (pplx-embed-v2-late-9b MIT, granite-small-r2,
   Bilge-1B, Param2-1.4B, WeMM-0.9B, Qwen3-VL-Embedding) and reranker entrants (gte-reranker-
   modernbert-base, Nemotron-3.5-Rerank 1B/8B, zerank-2), plus the **enlistment ledger** of
   candidates to register without a local run (roster enlistment is a follow-up code order).
9. **Carried**: no rerank pass over the hybrid list (latency); Jina Reranker v3 and
   bge-reranker-v2-m3 not run in harness; Qwen3-Reranker 4B/8B not fetched; wave-2 e5/nomic/kalm/
   voyage retries pending; multilingual slice n=16; deterministic queries lean lexical.
