# ORD-005 — T5: grammar parser subset + `cargo fuzz` target

status: queued for the development session · milestone: M0 · refs: M0-DoR D5 + T5; spec
§7.2 (path + facet surface), §8 (the productions M0 needs); no evaluator

## Goal
Make the parser surface of M0 complete and fuzzed: the grammar subset `get`/`tree` need (cell paths,
`~`, indices, `@facet` selectors, quoted strings, escapes, `(args)` slots parsed but not evaluated)
as a proper parser (logos + winnow or a hand-written RD — pick one, say why), an AST, and fuzzing.

## Scope (allowed paths)
`crates/codex-proto/**` (parser module / AST), `fuzz/` (or `crates/codex-proto/fuzz/`), root
`Cargo.toml`/`Cargo.lock`, this order file, one line in `plans/NEXT-STEPS.md`.

## What to build
- Full §7.2 productions + the §8 subset the CLI needs (string literals, escapes, numeric indices,
  `~`, `@` facet selectors, `(args)`), with spans on every node and every error (`E_PARSE`).
- Property tests (proptest): round-trip for valid inputs, never-panic on arbitrary bytes, errors
  always carry a span inside the input.
- `cargo fuzz` target (libFuzzer) + seed corpus committed; run a **10-minute continuous fuzz** now
  (`-max_total_time=600`, CPU only, modest while the ultra job runs) — record the command + result
  in RESULT; the full **1-hour run** is the M0 exit check, executed at T7/D8.
- No evaluator, no semantics beyond path/facet parsing.

## Acceptance
fmt / clippy -D warnings / test workspace green; fuzz target builds; 10-min fuzz clean (1 h at T7/D8); append
`## ACK` / `## RESULT`; commit + push `main`.

Executor: the **development** session (formerly implementation), working sequentially in the main checkout on branch `main`; persona per repo `AGENTS.md` (name your principal mode(s) first line); commit + push `main`. Kanban is the ledger only; the researcher verifies and folds.

Env: host macOS arm64, cargo 1.101; ultra GPU job running (do not touch); Lima VMs stopped except when this order says otherwise; colima/dockhand running (do not touch); repo main includes T2 merged (`a6edc8e`) and this order.
