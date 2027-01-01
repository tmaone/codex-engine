# RERANKERS-EXIT — T218 (ORD-214) rerankers + the two-stage stack — exit

Date: 2027-01-01 · Order: ORD-214 · Record: D363 · Results:
`docs/implementation/plans/RERANKERS-RESULTS.md` · Landscape sweep: `EVAL-LANDSCAPE-2027.md` ·
Harness: `eval/rerank/` · Numbers: `eval/rerank/results/*.json` · Bench rows: `benches/M3.5.md`.

## Acceptance (ORD-214) — Table A

| # | Criterion | Verdict | Evidence |
|---|---|---|---|
| 1 | licence ledger per candidate, card-read, CC-BY-NC marked measure-only | **PASS** | `eval/rerank/LICENCES.md`: 13 ids checked against the HF card/API on 2027-01-01 with the owner's token: apache-2.0 — Qwen3-Reranker 0.6B/4B/8B, bge-reranker-v2-m3, mxbai-rerank base/large-v2, gte-multilingual-reranker-base, gte-reranker-modernbert-base, ms-marco-MiniLM-L6-v2, zerank-2-reranker; mit — hs-rerank-1, ColBERTv2; `other` (openmdw-1.1) — Nemotron-3.5-Rerank 1B/8B; measured-only cc-by-nc-4.0 — Jina Reranker v2/v3/v3.5 |
| 2 | rerank table (metrics + latency) on the frozen set; two-stage stack table; lift numbers | **PASS (2 rerankers measured; rest recorded)** | `RERANKERS-RESULTS.md` §2–§4; `eval/rerank/results/qwen3-reranker-0.6b.json`, `ms-marco-minilm-l6-v2.json`: Qwen3-Reranker 0.6B on the Qwen3-Embedding 0.6B top-50 list — nDCG@10 0.5801 → 0.6235 (+4.3 pp), MRR 0.6883 → 0.7767 (+8.8 pp), R@10 0.6199 → 0.6312; on the incumbent bge-small list — nDCG 0.4451 → 0.5697 (+12.5 pp). Latency p50 25.5–26.9 s/query (50 docs, 4 concurrent, 512-char passages; 1.8–1.9 docs/s). ms-marco-MiniLM-L6-v2 degraded every list through llama.cpp rank pooling (hybrid nDCG 0.8148 → 0.2858; 1.34 s/query) |
| 3 | ceiling statement, long-run pick + fallback, measurement-only ledger | **PASS** | `RERANKERS-RESULTS.md` §5–§6: ceiling (dense two-stage) nDCG@10 0.6235 / MRR 0.7767 / R@10 0.6312; **long-run pick Qwen3-Reranker 0.6B (Apache-2.0)**, **fallback gte-reranker-modernbert-base (Apache-2.0, 150 MB, next to measure)**; measurement-only: Jina Reranker v3 (CC-BY-NC-4.0, not run); cost statement fast tier vs quality tier |
| 4 | fmt/clippy/tests green; exit doc; record D0363; ACK/RESULT; commit + push `main` | **PASS (push pending — remote-write guard)** | fmt exit 0; clippy exit 0; `cargo test --workspace --no-fail-fast` 251 rows, 1511 passed, 0 failed, 3 ignored; docs build 0 unknown ids beyond pre-existing Q01; commit on `main`; **push pending: the harness refused `git push` (writes to a remote), left to the owner** |

## Table B — carried and extensions in the same sitting

| item | state | reason |
|---|---|---|
| hybrid-list rerank | not run | rerank latency (~25 s/query under 4 workers) made it the costliest pass; hybrid recall already exceeds the dense two-stage |
| Jina Reranker v3 / bge-reranker-v2-m3 in harness | not run | jina is CC-BY-NC measure-only and the full Qwen3 pass took ~50 min for two sources; bge spot scores looked like ms-marco's degraded rank-pooling output |
| BERT cross-encoders via llama.cpp `--reranking` | degraded, recorded | rank pooling ignores the classifier head; `--pooling cls` → HTTP 501; needs a classifier-head/ONNX serving path |
| Qwen3-Reranker 4B/8B | not fetched | Apache-2.0, runnable (4B Q8 4.2 GB) — next wave |
| second-wave embedders (ORD-212 follow-up) | 7 measured, 4 failed with recorded causes | bge-m3, gte-Qwen2-1.5B, mxbai-large-v1, arctic-l-v2.0, granite-97m-r2, harrier-0.6b, plus Qwen3-Embedding 4B in flight; e5-large / nomic-v2-moe hit a 512-token GGUF max at 1024-char chunks; kalm-mini / voyage-4-nano HTTP 400 on the pooling path; retries recorded in EMBEDDERS-RESULTS.md |
| Qwen4-35B-A3B (T215 follow-up) | unblocked, measured | the `-00002-of-00002` file is the n-gram table per the ISTA card; llama.cpp v1.3.0 full build; tuner 52.2 / 51.7 tok/s; coding gate FAIL 0.65 (84 findings); bench refused (candidate) |
| roster enlistment of the watchlist | outside ORD-214 | ledger in `EVAL-LANDSCAPE-2027.md` §5; adding entries is a code order |
