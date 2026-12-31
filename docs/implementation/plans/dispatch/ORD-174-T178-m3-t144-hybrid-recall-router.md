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

ACK — ORD-174 (T144) taken: `codex_index::hybrid` (RRF k=60, router class table, modes, response
fields) under `crates/codex-index/**`, `recall_cmd.rs` + `cli.rs` (`--mode`), new
`crates/codex-index/tests/hybrid.rs` and `crates/codex-cli/tests/m3_t144.rs`,
`plans/M3-T144-RESULTS.md`, record D312, `tests/M3-T144-EXIT.md`, NEXT-STEPS.

## RESULT

Delivered on `main`; `tests/M3-T144-EXIT.md`; `docs/implementation/plans/M3-T144-RESULTS.md`;
record D312; NEXT-STEPS entry added.

- `crates/codex-index/src/hybrid.rs` (re-exported from the crate root): `RRF_K = 60`,
  `WEIGHT_LEXICAL = 1.0`, `WEIGHT_DENSE = 0.8` (fuzzy 0.4 recorded), `rrf_fuse` →
  `FusedId { id, rrf, provenance[] }` (rank 1-based, `Σ w/(k+rank)`, ties by list count / best
  contribution / best rank / first appearance — never alphabetical); router `decide(QueryShape)`
  (natural_language + package_intent → hybrid; literal_path, path_prefix, name_ish, flag_lookup →
  lexical), `shape_name`, `route`; `hybrid_recall(layout, query, RecallMode, limit,
  Option<&dyn ModelRuntime>) -> HybridResult { query, class, mode, requested, degraded,
  degraded_reason, route_used, total, dense_unresolved, results[] }`; `HybridCard { flatten card,
  provenance[], rrf? }`; fetch depth `clamp(4·limit, 20, 200)`.
- Modes: `--mode lexical` = BM25 order (identical ids and text table to `--route lexical`),
  `--mode hybrid` = RRF over lexical + dense, `--mode semantic` = dense only, `--mode auto` =
  router. Any dense failure (no model file, degraded runtime, no sidecar, `E_INDEX_VERSION`) →
  `degraded: "semantic"` + reason, `route_used: ["lexical"]`, lexical answer, exit 0.
- CLI: `codex graph recall "<q>" [--limit n] [--mode auto|lexical|hybrid|semantic] [--json]`;
  `--mode` given → one JSON object, no `--mode` → the legacy §25.1 cards array (router still sends
  a description query to the hybrid tier); text table unchanged; degraded stderr line only with
  `--mode`; `--route` untouched (`--route semantic` still `E_VALIDATION`); `CODEX_EMBED_TINY=1`
  selects `TinyEmbedder` hermeticly; registry about for `graph recall` updated.
- Read-only: a cache/HOME walk before and after `--mode hybrid|semantic|lexical` is unchanged.
- Tests: `codex-index/tests/hybrid.rs` (5) + 2 `hybrid.rs` unit tests; `codex-cli/tests/m3_t144.rs`
  (6); `recall_cli.rs` and every M2 test unchanged and green.
- `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -- -D warnings`
  clean; `cargo test --workspace --no-fail-fast` **1212 passed, 0 failed**.
- Gap recorded: fusion is by id; the dense list carries sidecar unit ids, so with T143's cards
  corpus (card ids ≠ cell paths) overlap is fixture-driven — a node-unit sidecar is the T145
  rebuild; unresolved dense ids are counted in `dense_unresolved`.
- Commit on `main`; push blocked by the approval guard.

