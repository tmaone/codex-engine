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

## ACK
accepted — 2026-12-30, development session (mode: implement + verify). Scope as written:
`crates/codex-proto/**` (parser/AST), `fuzz/`, root `Cargo.toml`/`Cargo.lock`, this order file, one
line in `plans/NEXT-STEPS.md`. ACK recorded with RESULT in the same commit.

## RESULT
commit `67562ef` (on `main`; this RESULT rides in the docs commit after it).

**Parser choice — hand-written recursive descent (kept), not `logos` + `winnow`.** The §7.2/§8.2
subset already lived as a fused lexer/parser in `crates/codex-proto/src/path.rs` (`Parser`), and
that is the right shape for it: the surface is context-sensitive (`~` is the home segment after
`.` and an action after a segment; `-` is a sign in a number and part of an identifier; `@` is a
facet only after a path), every node/error carries an exact `Span` with `line:col`, and no new
dependency is needed. `lib.rs` now documents the grammar subset, the AST type map
(`CellPath`/`Segment`/`SegmentKind`/`CallArgs`/`Literal`/`CellExpr`/`FacetSel`/`Action`/
`FacetRequest`), and what is out of M0 (statements, pipelines, interpolation, fenced/raw strings,
glob literals, env-overlay `[…]`, glyph aliases — M1.5 `codex-lang`).

**Fixes the fuzzer (and the property tests) forced — all in `path.rs`**
1. **Recursion bound.** Nested literals/argument lists (`foo.bar([[[[…`) recursed without limit
   → stack overflow on arbitrary input. `Parser::depth` + `MAX_PARSE_DEPTH = 64`; deeper input is
   `E_PARSE: nesting is deeper than 64 levels`. Tests: `parser_props.rs`
   `deeply_nested_literals_…`, `nesting_through_call_arguments_…`.
2. **Bracket postfix asymmetry** (fuzz artifact `crash-51c49e1f…`, input
   `k.(z.[*](z.[*]?.ɏAs)?.ɏAs)`). A dotted bracket segment (`z.[*](x)`) was parsed with a call,
   but the canonical writer prints bracket segments without the dot (`z[*](x)?`) and the postfix
   `[`…`]` branch accepted no `(args)`/`?` → the canonical text did not re-parse. Both branches
   now share `parse_call_and_optional`; `z[*](x)?`, `z[0](x)?`, `z[1..3](…)` are accepted
   (superset of §8.2's postfix list — the AST always allowed a call on a bracket segment).
3. **Non-finite float literals** (fuzz artifact `crash-3b321712…`, input `o.(-6e888…8)`).
   `f64::from_str` returned `-inf` for the out-of-range literal and `{f:?}` writes `-inf`, which
   is not a literal → canonical text did not re-parse. A float literal must now be finite;
   out-of-range is `E_PARSE: float `…` is out of range for f64`.

**New tests** (`crates/codex-proto/tests/`, proptest 1.x dev-dependency)
- `parser_props.rs` (7 tests, 512 cases each): paths/exprs/facet requests round-trip through the
  canonical writer (spans zeroed); arbitrary Unicode text never panics; every `E_PARSE` span is
  in-bounds, on char boundaries, and its `line:col` equals `line_col(source, start)`; canonical
  output of parsed arbitrary bytes is stable; nesting limits.
- `parser_regressions.rs` (4 tests): the two fuzz inputs and the bracket-call forms, the finite
  float boundary (`1e308`, `-1.7976931348623157e308`, `5e-324`, `0.0`), and a list of typical
  paths/exprs that must stay stable.

**Fuzz target** (`fuzz/`, own Cargo workspace — not in root workspace/CI)
- `Cargo.toml` (`libfuzzer-sys 0.4`, `codex-proto` path dep), `fuzz_targets/parse.rs`: UTF-8
  bytes → `parse_path`, `parse_expr`, `parse_facet_request`; if a parse succeeds its canonical
  text must re-parse and write the same text. `fuzz/.gitignore` hides `target/`, `artifacts/`,
  `coverage/`, `Cargo.lock`; `fuzz/README.md` has the run commands.
- Seed corpus `fuzz/corpus/parse/` — 22 files: the §7.2 forms (env.PATH, `fs.~`, quoted keys,
  escapes, index/range/wildcard, `?`, quoted facet, action, call args, `.()` shorthand, bare
  facets, invalid roots/unterminated/unknown facet/unknown action, deep nesting) plus the two
  fuzz-found regressions (`seed-21`, `seed-22`).

**Commands + outcomes** (macOS arm64; `cargo 1.101.0` stable for the workspace, nightly for fuzz)
- tooling installed once: `rustup toolchain install nightly --profile minimal` (the rustup proxy
  is `/opt/homebrew/opt/rustup/bin/cargo`; Homebrew's `cargo` is not the rustup proxy, so fuzz
  runs need `PATH=/opt/homebrew/opt/rustup/bin:…` + `RUSTUP_TOOLCHAIN=nightly`), `cargo install
  cargo-fuzz` (0.13.2).
- `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -- -D warnings`
  clean; `cargo test --workspace` green: codex-proto 86 + 7 props + 4 regressions, codex-graph
  44 + 7, codex-cli 3 + 19.
- `cargo +nightly fuzz build parse` → builds.
- **10-minute run** (`cargo fuzz run parse -- -max_total_time=600 -print_final_stats=1`, single
  process, CPU only):
  - run 1: crash after ~3 min (`crash-51c49e1f…`, bracket-call) → fixed; rerun.
  - run 2: crash after ~1 min (`crash-3b321712…`, non-finite float) → fixed; rerun.
  - run 3 (final, clean): `Done 9905086 runs in 601 second(s)`, `stat::average_exec_per_sec:
    16481`, `stat::new_units_added: 16994`, `cov: 1868 ft: 9623 corp: 2352/161Kb`, exit 0.
    Fuzz-generated corpus units went to scratch (repo corpus stays the 22 seeds); artifacts
    trashed.
- The 1-hour run is the M0 exit check at T7/D8: `cargo +nightly fuzz run parse -- -max_total_time=3600`.

**Decisions / notes for the researcher**
1. **`?` ambiguity (spec-level).** §7.2 has `?` on a segment (`cellpath := root { "." segment [ "?" ] }`)
   and on an expression (`expr := cellpath { facet } [ "?" ]`). For `env.PATH?` the token is
   parsed as the *last segment's* `?` (existing T2 test); an expression-level `?` is only
   distinguishable after a facet/action (`env.PATH@type?`, `env.PATH~undo?`) or on a bare root
   (`env?`). A hand-built `CellExpr{optional}` whose path ends in a non-optional segment with no
   facets writes `foo.bar?` and re-reads as segment-optional — the canonical writer cannot
   express it; the proptest generator excludes that one shape. Worth a record/clarification, or a
   canonical rule, when §8's grammar is tightened.
2. **Action set.** `ActionKind` is the closed R285 set `{verify, on_fail, dry_run, undo}`; the
   §7.2 prose examples mention `~refresh` (`bin.rg.env~refresh`) and `~undo` — `~refresh` is
   rejected today as `E_PARSE` (unknown action). Flagging for a record (either the example is
   illustrative or the closed set is missing an action).
3. **Bracket segment `(args)`.** Accepted after postfix brackets (`z[*](x)?`) though §8.2's
   postfix list only puts `( args )` after `.segment`; the AST and writer already allowed it.
4. **`Literal::Float` is finite-only by construction** (parsing rejects out-of-range);
   programmatic `Float(NaN/inf)` would not write a re-parseable literal — M1.5 evaluator's concern.
5. **CI** does not run the fuzz crate (needs nightly + libFuzzer); the property tests run in CI.
   The workspace's `.github/workflows/ci.yml` is unchanged.

**Next step**: ORD-006 (T6 benches) / ORD-007 (T7 fixtures + golden files) / ORD-008 (D8 records);
the 1-hour fuzz run happens at T7/D8.
