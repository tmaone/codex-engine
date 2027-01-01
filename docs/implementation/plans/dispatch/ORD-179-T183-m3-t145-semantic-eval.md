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

## RESULT
