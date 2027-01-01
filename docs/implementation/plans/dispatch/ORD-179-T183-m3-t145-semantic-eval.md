# ORD-179 — T183: M3 T145 — evaluation and the gates

status: queued · milestone: M3 (T145) · refs: `M3-DoR.md` §3 T145, §4 exit criteria, D6/D7; Annex D M3; `M3-T143-RESULTS.md`; `M3-T144-RESULTS.md` open gap

**Gate (open, 2027-01-01):** `cards-full` is complete — **3,539 / 3,539 records** (`bg: complete`, last log 2027-01-01 08:34:57) — and the GPU lease is free; the three gates are **measured runs** on the reference host (16 GB M1), not CI tests.

CLI paths: from ORD-171 the CLI is domains + surfaces — use the new paths in all new code,
help text and tests (`codex graph …`, `codex act …`, `codex machine …`, `codex config …`,
`codex net …`, `codex daemon …`, `codex trust …`; surfaces `i/e/s/j/m`). Old spellings survive
only as hidden compatibility aliases and must not appear in new text.

## Goal

Evaluate the semantic tier honestly and record the three Annex D gates with numbers:

1. **The sidecar over the finished cards.** Build the semantic sidecar from the finished
   `cards-full` release with the real `OrtEmbedder` (bge-small, 33.8 MB, sha `bf64d054…`), using
   **card ids as the sidecar unit ids** so the lexical and dense lists share ids and RRF overlap is
   real (closes the open gap recorded in `M3-T144-RESULTS.md`: "dense ids are sidecar unit ids …
   a node-unit sidecar is the T145 rebuild"). Report units, ms/unit, total, namespace, contract
   hash.
2. **`eval/semantic/` — the subset, frozen before any measurement.** A committed, deterministic
   subset: queries with judged answers (from the 150-doc set + corpus queries), built by a script
   (`eval/semantic/build_subset.py` or equivalent) from the card/claims data, with the judged
   answers fixed in a committed JSON. **`eval/semantic/GATE.md` states the pre-stated margin and
   the three thresholds before the run** (e.g. +10 pp recall@5 hybrid vs BM25-only; p50 ≤ 90 ms
   warm; idle RSS ≤ 60 MB) — the exit compares against that file, and the file is committed
   before the measuring run.
3. **The harness.** `eval/semantic/run.py` (or a documented Rust harness) scores BM25-only
   (`--mode lexical`) vs hybrid (`--mode hybrid`) on the subset: recall@1/5/10, nDCG@10, MRR, with
   the query count and the per-list provenance counts; a latency harness (warm p50 over ≥ 50
   queries, cold load time) and an idle-RSS measurement (embedder unloaded, 5-min idle unload
   observed; record what is counted — the semantic remainder: sidecar mmap excluded/counted).
4. **`benches/M3.md`** — the measured numbers with host, commit, date: the BM25 vs hybrid table,
   the margin vs GATE.md, hybrid p50 warm, cold load, idle RSS, sidecar size, units.
5. **`tests/M3-T145-EXIT.md`** — Table A (the three Annex D criteria + fmt/clippy/tests) and
   Table B (R20, R25, R30) with the evidence names resolving.

## Scope (allowed paths)

`eval/semantic/**`, `benches/M3.md`, `crates/codex-index/**` (sidecar unit ids / any small
measurement hook), `crates/codex-cli/src/recall_cmd.rs` (measurement flags only, no new verbs),
`docs/implementation/plans/M3-T145-RESULTS.md`, record `D0326`, `tests/M3-T145-EXIT.md`,
`docs/implementation/plans/NEXT-STEPS.md`.

## Acceptance

1. `eval/semantic/GATE.md` exists and is committed **before** the measuring run, stating the
   pre-stated margin and the three thresholds; `eval/semantic/` carries the subset (queries +
   judged answers) with its builder script.
2. The measured run on the reference host with the GPU free: **hybrid ≥ the pre-stated margin
   over BM25-only** on the subset (recall@1/5/10, nDCG@10, MRR in `benches/M3.md`).
3. **Hybrid p50 ≤ 90 ms warm** (embedder loaded, the full sidecar built in this order), recorded
   with host/commit/date; cold load recorded.
4. **Idle RSS ≤ 60 MB** with the embedder unloaded (5-min idle unload observed), recorded with
   what is counted.
5. The sidecar built from the finished cards uses card ids as unit ids (real fusion overlap
   reported: queries where lexical and dense lists intersect).
6. `cargo fmt --check`, `clippy --workspace --all-targets -- -D warnings`, `cargo test
   --workspace --no-fail-fast` green; exit doc; record D0326; `## ACK` / `## RESULT`; commit +
   push `main`.

Executor: **development** session (sequential, `main`); persona per `AGENTS.md`.

## ACK

Executor: development session (sprint 3), 2027-01-01. Goal: evaluate the semantic tier honestly
on the finished `cards-full` release and record the three Annex D gates with numbers — the
sidecar over the cards keyed by card ids, a frozen `eval/semantic/` subset with a pre-stated
`GATE.md` committed before the run, a harness scoring BM25-only vs hybrid plus warm latency,
cold load and idle RSS, `benches/M3.md`, `tests/M3-EXIT.md`, record D0326. Out of scope:
`eval/semantic/GATE.md` and `subset.json` after the freeze, `crates/codex-models` (the EP/memory
findings are recorded for a follow-up), `data/`, secrets, the GPU job, other orders' files.

## RESULT

Delivered; **the gate fails on G3** — recorded as a miss with the number, no threshold moved.

1. **Frozen first** (`7bcf7d7`, before any measurement): `eval/semantic/GATE.md` (G1 hybrid
   recall@5 ≥ BM25 +10 pp; G2 hybrid p50 ≤ 90 ms warm; G3 idle RSS ≤ 60 MB after the 300 s
   embedder idle unload), `eval/semantic/subset.json` (218 queries: 68 capability labels from
   `data/claims/capabilities` + `capability-census`, 150 tldr intents; judged answers = program
   names with a card in the corpus), `build_subset.py` (`--check` verifies), `run.sh`.
2. **The corpus and the shared ids** (`crates/codex-index/src/cards.rs`,
   `tests/t145_cards.rs`): the cards-full release — 3,539 cards, 1,333 programs, 9 snapshots;
   card id `<family-dir>/<snapshot>/<program>` (the `data/cards` `card_id`, verified for all
   3,539); the lexical node and the dense unit carry the same id.
3. **The sidecar**: 3,539 units, real `OrtEmbedder` (bge-small-en-v1.5 `onnx/model.onnx`, sha
   `828e1496…`), 371.5 s / 105.0 ms per unit, `vectors.bin` 1,528,868 B, namespace = contract
   hash `d4e556f5…555971`, self-check 8/8; the lexical index 3,539 nodes, 10,162,617 B.
4. **Measured** (M1 16 GB, macOS 27.3.1, release build, GPU lease free; `benches/M3.md`,
   `benches/results/m3-semantic-eval.json`): BM25 recall@1/5/10 0.0947/0.2163/0.3448, nDCG@10
   0.2044, MRR 0.1721; hybrid 0.2766/0.4328/0.5443, 0.4051, 0.3882 → **G1 PASS (+21.66 pp)**;
   hybrid p50 **20.91 ms** (p95 36.43, max 43.10), cold load 796 ms → **G2 PASS**; fusion
   overlap 177/218 queries with both lists, `dense_unresolved 0`.
5. **G3 FAILS — 223.8 MB vs 60 MB** (`benches/results/m3-semantic-idle-rss.json`: warm
   633.3 MB → idle 223.8 MB after the unload fired at 302 s, `loaded=false, loads=1, unloads=1,
   idle_unloads=1`). The remainder is ONNX Runtime: probe `eval/semantic/ort-rss-probe.md` — a
   bare CPU-only session 14.5 → 208.7 → 209.3 MB after the drop (second session +4 MB: retained
   pool), default devices (CPU + CoreML NPU/GPU) 571.7 → 532.1 MB after `unload()` / `drop`.
   Counted: harness process RSS after the unload (binary, index mmap 10.2 MB, sidecar in heap,
   the harness's 3,539 corpus strings ≈ 20 MB).
6. **Docs**: `docs/implementation/plans/M3-RESULTS.md`, record `D0326`, `tests/M3-EXIT.md`
   (Table A: A1 PASS, A2 PASS, A3 **FAIL**, A4 PASS; Table B: R20 PASS, R25 PASS, R30 PARTIAL),
   NEXT-STEPS § T145, `benches/M3.md` final.
7. **Gates**: `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -- -D
   warnings` clean; `cargo test --workspace --no-fail-fast` **1425 passed / 0 failed / 3 ignored**
   (238 rows); `python3 tools/docs/build.py` records 924 (D326 indexed). Commit on `main` with
   explicit paths; push per the sprint rule (the researcher pushes).
8. **Follow-up for the next order in `crates/codex-models`** (out of ORD-179's paths): pin the
   CPU execution provider (D1/§30.5 say CPU; the session takes ort's default devices incl.
   CoreML NPU/GPU — CPU-only measured 573 → 209 MB loaded) and make the idle unload release the
   ORT pool (a worker process stopped when idle, or an ORT API); then re-measure G3 against the
   unchanged `GATE.md`.
