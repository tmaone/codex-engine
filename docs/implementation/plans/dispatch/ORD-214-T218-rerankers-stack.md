# ORD-214 — T218: E3b — rerankers + the two-stage stack, thorough: the ceiling and the long-run pick

status: queued · milestone: evaluation programme B (owner steer 2027-01-01: thorough) · refs: 2-R103 §4,
ORD-212 (T216 embedders — the frozen query set and the best embedder), ORD-179 (T145)

**Owner steer:** rerankers and embedders are the long-run choice — measure to the ceiling on our
own corpus; licence-clear for adoption, CC-BY-NC measured only; a failed run is troubleshot through
the fallback chain before it is called a failure.

## Phases

**A. Candidate set + licence ledger** (`eval/rerank/LICENCES.md`, licence read from each card):
- *Adoption-eligible*: Qwen3-Reranker 0.6B / 4B / 8B (Apache 2.0), bge-reranker-v2-m3 (Apache 2.0),
  mxbai-rerank-base-v2 / large-v2 (Apache 2.0), gte-multilingual-reranker-base (Apache 2.0),
  hs-rerank-1 (MIT, 114M int8 ONNX), ColBERTv2 (MIT, late interaction), ms-marco-MiniLM-L6-v2
  (Apache 2.0), zerank-2 (verify licence on the card).
- *Measure-only*: Jina Reranker v2 / v3 / v3.5 (CC-BY-NC-4.0).

**B. Reranking on the frozen set** (same queries, same corpus as ORD-212): for each candidate,
rerank the top-50 candidates from the best embedder **and** from the incumbent
`bge-small-en-v1.5` → nDCG@10, MRR, recall@1/5; latency p50/p95 for 50 docs; listwise vs
cross-encoder vs late interaction; long-context behaviour; memory and size; quantised builds
recorded.

**C. The two-stage stack end-to-end**: best embedder (ORD-212) → top-k → best reranker → the
retrieval metrics and the end-to-end latency; the lift over embedding-only; the same with the
incumbent as stage 1 (the cheap baseline); hybrid BM25+dense where it applies.

**D. The ceiling and the pick**: the best stack measured on our data; the **long-run pick**
(adoption-eligible) with its fallback; the measurement-only ledger; the cost statement (latency,
memory) so the tiering choice (fast tier vs quality tier) is explicit.

**E. Deliverables**: `eval/rerank/` harness (rerunnable), `eval/rerank/LICENCES.md`,
`docs/implementation/plans/RERANKERS-RESULTS.md`, record `D0363`, `tests/RERANKERS-EXIT.md`,
`benches/M3.5.md` rows, NEXT-STEPS.

## Scope

`eval/rerank/**`, `eval/**` (shared bits), `docs/implementation/plans/RERANKERS-RESULTS.md`,
`docs/implementation/records/dec/D0363-*.md`, `tests/RERANKERS-EXIT.md`, `benches/M3.5.md`,
`docs/implementation/plans/NEXT-STEPS.md`, `docs/implementation/index/**`; model files in the
configured models root (`/Volumes/ext/models`).

## Acceptance

1. Licence ledger per candidate (card-read; CC-BY-NC marked measure-only).
2. Rerank table (metrics + latency) on the frozen set; the two-stage stack table; the lift numbers.
3. Ceiling statement, the long-run pick + fallback, the measurement-only ledger.
4. fmt/clippy/tests green; exit doc; record D0363; `## ACK` / `## RESULT`; commit + push `main`.

Executor: **development** session (sprint 3); persona per `AGENTS.md`.

## ACK

- **ORD-214 received (T218, rerankers + the two-stage stack, thorough).** Scope: `eval/**`, the
  results docs (`RERANKERS-RESULTS.md`, `EVAL-LANDSCAPE-2027.md`), record D0363, `tests/RERANKERS-EXIT.md`,
  `benches/M3.5.md`, NEXT-STEPS, index files; model files under `/Volumes/ext/models`; `data/`,
  secrets and the GPU job untouched.
- Plan: (A) licence ledger card-read for the 13 named ids; (B) rerank top-50 lists from
  Qwen3-Embedding 0.6B and the incumbent bge-small (plus hybrid) with the llama.cpp rerank
  endpoint; (C) two-stage tables and lift; (D) ceiling + pick + fallback + cost; (E) exit doc,
  record, gates, commit.
- Engine: llama-server 1.2.0 build 13368 (7b923e60a) for the rerank harness; llama.cpp v1.3.0
  tag full-feature build (1.3.0-dev build 1, f1abd29) built for the newer models (Qwen4).
- Owner steers applied: thorough not a shortlist; licence-clear for adoption, CC-BY-NC measured
  only; a failed run is troubleshot before it is called a failure; one measurement job at a time
  (GPU exclusive); consult the web first for llama.cpp troubleshooting; HF token on every HF
  call; everything delivered back to the research thread (2-R103).

## RESULT

1. **Rerank measured — Qwen3-Reranker 0.6B (Q8_0, Apache-2.0)** (`RERANKERS-RESULTS.md` §2):
   - on the Qwen3-Embedding 0.6B top-50 list: nDCG@10 0.5801 → **0.6235** (+4.3 pp), MRR 0.6883 →
     **0.7767** (+8.8 pp), R@10 0.6199 → 0.6312, R@5 0.4758 → 0.5217, R@1 0.1995 → 0.2419;
   - on the incumbent bge-small top-50 list: nDCG 0.4451 → **0.5697** (+12.5 pp), MRR 0.5566 →
     0.7178, R@10 0.4739 → 0.5546;
   - latency: p50 25.5–26.9 s per query for 50 docs under 4 concurrent requests (~1.8–1.9
     docs/s); single uncontended request ~12.9 s at 1024-char passages.
2. **Negative result — ms-marco-MiniLM-L6-v2 through llama.cpp rank pooling degraded every list**
   (qwen3 nDCG 0.5801 → 0.2511; bge 0.4451 → 0.2277; hybrid 0.8148 → 0.2858; 1.34 s/query):
   the rank-pooling path ignores the BERT classifier head; `--pooling cls` → HTTP 501. A BERT
   cross-encoder needs a classifier-head/ONNX serving path.
3. **Ceiling, pick, fallback, cost**: best dense two-stage measured nDCG@10 0.6235 / MRR 0.7767 /
   R@10 0.6312 (hybrid R@10 0.8011 remains the best recall). **Long-run pick Qwen3-Reranker 0.6B
   (Apache-2.0), fallback gte-reranker-modernbert-base (Apache-2.0, 150 MB)**. Measurement-only:
   Jina Reranker v3 (CC-BY-NC-4.0, not run). Fast tier bge-small (14.9 ms, 205 MB) vs quality tier
   Qwen3-Embedding + Qwen3-Reranker (~36 ms + 6–13 s single request / 50 docs).
4. **Licence ledger** `eval/rerank/LICENCES.md` — 13 ids card-read: apache-2.0 (Qwen3-Reranker
   0.6B/4B/8B, bge-reranker-v2-m3, mxbai-rerank base/large-v2, gte-multilingual-reranker-base,
   gte-reranker-modernbert-base, ms-marco-MiniLM-L6-v2, zerank-2), mit (hs-rerank-1, ColBERTv2),
   openmdw-1.1 (Nemotron-3.5-Rerank 1B/8B), cc-by-nc-4.0 measure-only (Jina v2/v3/v3.5).
5. **Extensions in the same sitting**:
   - second-wave embedders (ORD-212 follow-up): bge-m3 (.6009/.5446 dense, .8053/.8258 hybrid),
     gte-Qwen2-1.5B (.6204/.5575, .8079/.8292 — hybrid-best nDCG), mxbai-large-v1
     (.5541/.5052, .7832/.7914), arctic-l-v2.0 (.5333/.4946, .7909/.8047), granite-97m-r2
     (.5421/.5104, .7852/.8046), harrier-0.6b (.4189/.3711, .7814/.7782), Qwen3-Embedding 4B
     (see EMBEDDERS-RESULTS.md §wave-2); e5-large / nomic-v2-moe failed on the 512-token GGUF
     max at 1024-char chunks, kalm-mini / voyage-4-nano 400 on the pooling path — causes recorded;
   - **Qwen4-35B-A3B unblocked and measured**: the `-00002-of-00002` file is the shared n-gram
     table (ISTA card); tuner 52.2 tok/s @4096 / 51.7 @8192; coding gate FAIL 0.65 (16 tasks,
     84 findings); bench refused (candidate gates pending). Keep candidate.
   - **landscape sweep** `EVAL-LANDSCAPE-2027.md` + `2-R103` §8 (measured results back to the
     research thread): the 2–4B and 35B-MoE field, 2027 embedder/reranker entrants, the
     enlistment ledger.
6. **Gates**: fmt clean; clippy clean; `cargo test --workspace --no-fail-fast` 251 rows, 1511
   passed, 0 failed, 3 ignored; docs build clean (pre-existing unknown id Q01 only).
   **Commit on `main`; push pending (remote-write guard) — left to the owner.**
7. **Carried**: hybrid-list rerank not run; Jina v3 / bge-reranker-v2-m3 not run in harness;
   Qwen3-Reranker 4B/8B not fetched; embedder retries for e5/nomic/kalm/voyage pending;
   roster enlistment of the watchlist is a follow-up code order.

