# ORD-174 — T178: M3 T144 — hybrid recall and the router

status: queued · milestone: M3 (DoR `M3-DoR.md` D4; tasks T144) · refs: `M3-DoR.md` D4; §26.4 (RRF), §25.3 (router); T143 (the sidecar); deliverable `tests/M3-T144-EXIT.md`

CLI paths: from ORD-171 the CLI is domains + surfaces — use the new paths in all new code,
help text and tests (`codex graph …`, `codex act …`, `codex machine <packages|tools|devenv|containers|providers> …`,
`codex config …`, `codex net …`, `codex daemon …`, `codex trust …`; surfaces `i/e/s/j/m`). Old
spellings survive only as hidden compatibility aliases and must not appear in new text.

## Goal
1. **Hybrid search in `codex-index`**: lexical (the existing BM25/`codex-index` path, unchanged)
   and dense (T143's sidecar scan) lists fused by **Reciprocal Rank Fusion** (k = 60): fused ids
   with per-list provenance (which list each id came from and its rank).
2. **The router** (§25.3): query class table — semantic/description queries → hybrid, path /
   glob / name queries → lexical — recorded as a table in code and as a `class` field in the
   response; a `--mode lexical|hybrid|semantic` override on `recall` wins over the router.
3. **Degradation**: embedder absent / contract mismatch / unloaded-over-budget → the hybrid
   request answers lexical with a recorded `degraded: semantic` field (never an error).
4. **CLI**: `codex graph recall "<query>" [--limit n] [--mode lexical|hybrid|semantic] [--json]`
   (the existing recall flags unchanged); text mode unchanged for lexical; JSON carries `class`,
   `degraded`, `results[]` with provenance.
5. `codex graph recall` stays read-only; the semantic path never writes to the graph.

## Scope (allowed paths)
`crates/codex-index/**` (hybrid module: RRF, router table, response fields), `crates/codex-cli/src/` (`recall_cmd.rs`, `cli.rs` — the `--mode` flag), `crates/codex-cli/tests/*` (new `m3_t144.rs`), `docs/implementation/plans/M3-T144-RESULTS.md` (short), new record D0312, `tests/M3-T144-EXIT.md`, this order, `plans/NEXT-STEPS.md`. No `unsafe`; no `unwrap`/`expect` in library code; fixtures temp-only.

## Acceptance
1. Hybrid returns fused ids with per-list provenance; with a fixed fixture both lists and the
   fused order are deterministic and match the RRF formula (k = 60).
2. Lexical-only queries are unchanged: the existing recall/index tests pass without edit, and
   `--mode lexical` returns exactly the lexical order.
3. Router classes: a path/name query selects lexical, a description query selects hybrid; both
   `class` and the chosen mode appear in `--json`.
4. Embedder absent (or contract mismatch): hybrid answers lexical + `degraded: semantic`; no
   error; exit 0.
5. `--mode semantic` with no sidecar degrades the same way (recorded), with the sidecar it
   queries dense only.
6. `codex graph recall "…" --mode hybrid --json` prints one object with `class`, `mode`,
   `degraded`, `results[]`; text mode output unchanged for lexical.
7. `cargo fmt --check`, `clippy --workspace --all-targets -- -D warnings`, `cargo test
   --workspace --no-fail-fast` green (prior suite unchanged); exit doc; record D0312;
   `## ACK` / `## RESULT`; commit + push `main`.

Executor: **development** session (sequential, `main`); persona per `AGENTS.md`.

## ACK

## RESULT
