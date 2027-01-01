# M3-T145 — the semantic evaluation and the gate — exit

T145 / ORD-179. The semantic tier evaluated on the finished `cards-full` release: the sidecar
keyed by card ids, the frozen 218-query subset with `GATE.md` committed before the run, the
harness (BM25-only vs hybrid, latency, idle RSS), `benches/M3.md`.

Host: Apple M1 (arm64), 16 GB, macOS 27.3.1; GPU lease free. Date 2027-01-01. Commit `7bcf7d7`
(the frozen gate); the harness tree commits with this doc. Raw numbers:
`benches/results/m3-semantic-eval.json`, `benches/results/m3-semantic-idle-rss.json`.

## Table A — the Annex D M3 exit criteria (M3-DoR §4) + the gates

| # | Criterion | Verdict | Evidence |
|---|---|---|---|
| A1 | **hybrid beats BM25-only by the pre-stated margin on the semantic subset** — margin frozen in GATE.md before the run, numbers in `benches/M3.md` | **PASS** | `benches/results/m3-semantic-eval.json`: `metrics.lexical.overall.recall_at_5 = 0.21627`, `metrics.hybrid.overall.recall_at_5 = 0.43285`, `delta_pp.recall_at_5 = 21.658` vs `gate.g1_margin_pp.threshold = 10.0` → `pass: true`. Support: recall@1 0.0947→0.2766 (+18.19 pp), recall@10 0.3448→0.5443 (+19.95), nDCG@10 0.2044→0.4051 (+20.07), MRR 0.1721→0.3882 (+21.62); per class @5: capability 0.2375→0.5053 (+26.79), intent 0.2067→0.4000 (+19.33). `eval/semantic/GATE.md` + `eval/semantic/subset.json` committed in `7bcf7d7` before the run; `build_subset.py --check` passes. |
| A2 | **hybrid p50 ≤ 90 ms warm** on the reference host, embedder loaded, the sidecar built in this order; recorded with host/commit/date | **PASS** | `latency_ms.hybrid_warm` (n 218): `p50 = 20.9087`, `p95 = 36.43`, `max = 43.10`, mean 22.07; `gate.g2_p50_ms.measured = 20.9087`, `threshold = 90.0`, `pass: true`; `latency_ms.hybrid_cold_ms = 796.3` (cold load, recorded); BM25 only p50 1.83 ms. Sidecar: 3,539 units, `sidecar.ms_per_unit = 104.99`, `sidecar.build_ms = 371545`, `sidecar.eval_self_recall_at_1 = "8/8"`, namespace/contract `d4e556f5…555971`, 2,000,717 B; index 10,162,617 B. Host/commit/date in the JSON (`host`, `commit: 7bcf7d7`, `date`). |
| A3 | **idle RSS ≤ 60 MB** with the embedder unloaded (5-min idle unload observed; the remainder recorded with what is counted) | **FAIL — 223.8 MB** | `benches/results/m3-semantic-idle-rss.json`: warm `rss_mb 633.30` (loaded), `idle.idle_unload_secs 302`, `idle.loaded false`, `loads 1`, `unloads 1`, `idle_unloads 1`, `idle.rss_mb = 223.83` → `gate.g3_idle_rss_mb.pass: false` (`observed_unload: true`). Counted: the harness process RSS after the unload (binary, index mmap 10.2 MB, sidecar 1.5 MB in heap, the harness's 3,539 corpus strings ≈ 20 MB). Cause: ONNX Runtime retains the session pool — probe `eval/semantic/ort-rss-probe.md`: CPU-only ort session 14.5 → 208.7 → 209.3 MB after the drop (second session +4 MB); default devices (CPU + CoreML NPU/GPU) 571.7 → 532.1 MB after `unload()` / `drop`. GATE.md unchanged; recorded as a miss (see `## RESULT` of the order). |
| A4 | fmt/clippy/test green; `E_INDEX_VERSION` gate tested; exit doc present; `docs/` baseline (`Q01` only) | **PASS** | `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -- -D warnings` clean (exit 0); `cargo test --workspace --no-fail-fast` **1425 passed / 0 failed / 3 ignored** (238 rows); this doc; `python3 tools/docs/build.py` records 924 (D326 indexed), `check.py` only the pre-existing `Q01` unresolved. |

## Table B — requirements (Annex B.4: R20, R25, R30)

| req | text (Annex B.4) | Verdict | Evidence |
|---|---|---|---|
| **R20** [P1] | Descriptions, doc comments and package summaries are indexed as text, in the user's language, retrievable by either client | **PASS** | The produced card descriptions are indexed as text: `crates/codex-index/src/cards.rs::card_nodes` sets `value_text` = the produced description and the cell path = the card id; the BM25 list retrieves them (lexical recall@5 0.2163 / @10 0.3448 on 218 natural-language queries) and the hybrid list fuses with them (`m3-semantic-eval.json` `metrics`, `provenance`); hermetic: `crates/codex-index/tests/t145_cards.rs::the_card_corpus_gives_one_id_to_the_lexical_and_dense_lists` (BM25 finds `grep` for "search text for a regular expression"); `cards.rs` unit tests. |
| **R25** [P1] | Semantic retrieval is hybrid: fuzzy (nucleo) + BM25 (tantivy) + dense vectors fused by rank, optionally reranked (§25) | **PASS** | Hybrid = BM25 (tantivy) + dense (sidecar) fused by RRF (k 60, weights 1.0/0.8) with per-list provenance: `codex-index/src/hybrid.rs` (T144, D312); measured here: `provenance.queries_with_both_lists = 177/218`, `results_both_lists = 1286`, `dense_unresolved_total = 0`, G1 +21.66 pp. Note (D312, unchanged): the fuzzy stage serves name/path queries through the router's lexical class and is not a third RRF list; reranking is the M6 flag. |
| **R30** [P1] | The dense model is a jina code model, quantised, loaded lazily and unloaded when idle | **PARTIAL** | Lazy load (first embed builds the session; cold load 796 ms) and the idle-unload rule (fired at 302 s, `idle_unloads 1`, `loaded false`) both observed. **Misses**: (1) the memory is not returned after the unload → A3 FAIL, 223.8 MB (`eval/semantic/ort-rss-probe.md`: ORT retains ~194–530 MB after the session drop); (2) the model is bge-small-en-v1.5 `onnx/model.onnx` (fp32, 133 MB, sha `828e1496…`), vectors int8 in the sidecar — the incumbent recorded in M3-DoR D1–D3, not a jina code model; (3) the session's device list on this host includes CoreML NPU/GPU (not pinned to the CPU EP that D1/§30.5 state). Follow-up: `crates/codex-models` (CPU EP pin, an unload that releases the ORT pool or a worker process). |

## Order acceptance (ORD-179)

| # | Acceptance | Verdict |
|---|---|---|
| 1 | `eval/semantic/GATE.md` exists and is committed **before** the measuring run; `eval/semantic/` carries the subset (queries + judged answers) with its builder script | PASS — `7bcf7d7` (GATE.md, subset.json 218 queries, build_subset.py, run.sh); no edit since |
| 2 | Measured run: hybrid ≥ the pre-stated margin over BM25-only (recall@1/5/10, nDCG@10, MRR in `benches/M3.md`) | PASS — +21.66 pp recall@5; all five metrics reported |
| 3 | Hybrid p50 ≤ 90 ms warm recorded with host/commit/date; cold load recorded | PASS — 20.91 ms; cold 796 ms |
| 4 | Idle RSS ≤ 60 MB with the embedder unloaded (5-min idle unload observed), recorded with what is counted | **FAIL** — 223.8 MB; unload observed at 302 s; counted set in `benches/M3.md` § Idle RSS |
| 5 | Sidecar built from the finished cards uses card ids as unit ids (real fusion overlap reported) | PASS — 3,539 units = card ids; 177/218 queries with both lists; `dense_unresolved 0` |
| 6 | fmt/clippy/tests green; exit doc; record D0326; `## ACK`/`## RESULT`; commit + push `main` | PASS (commit; push — see RESULT) |

## Notes

- **The gate fails** (G1 PASS, G2 PASS, G3 FAIL). Nothing in `GATE.md` was moved, the subset was
  not re-cut, no run was discarded. `benches/M3.md` and `M3-RESULTS.md` state the verdict.
- **nDCG fix**: the first scoring pass let a program with two cards in the top-10 score twice
  (nDCG 1.016); the harness now dedupes program-level (first card only). recall@5 unchanged.
- **150-doc set absent**: `data/program-surface/EVAL-set-150.jsonl` is not on disk; the subset's
  corpus-query class is 150 tldr intents on the claims data.
- **Scope**: no `crates/codex-models` change (out of ORD-179 paths) — the EP pin and the memory
  release are recorded as the follow-up, with the probe numbers in `eval/semantic/ort-rss-probe.md`.
- **A clean tree after `make clean`**: the first full-suite run failed 4 mount tests
  (`mount_conformance`, `mount_live`, `mount_sources`) because `target/debug/codex-mount-fuse` was
  not present after the `make clean` housekeeping; after `cargo build -p codex-mount-fuse` the
  three files pass (8 passed, 1 ignored) and the full suite is 1425 / 0. Not caused by this
  order's code.
