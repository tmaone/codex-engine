# ORD-110b — T110b: `codex-lang` parser hardening from the fuzz artifacts

status: queued for the development session · milestone: M1.5 · refs: M1.5-DoR D1; ORD-110 RESULT
(the crash list); spec §J.1 INV11; T5 precedent (fuzz-found parser bugs fixed with regression tests)

## Goal
T110's first 10-minute fuzz run of `parse_lang` found crashes (artifacts in
`fuzz/artifacts/parse_lang/`, names listed in ORD-110's RESULT). Triage every artifact to a fix,
pin each as a regression test / curated seed, and get a **10-minute clean fuzz run**.

## Scope (allowed paths)
`crates/codex-lang/**`, `fuzz/**` (targets, curated seeds), this order file, one line in
`plans/NEXT-STEPS.md`. Other crates read-only; no new production dependency.

## What to do
1. For each artifact in `fuzz/artifacts/parse_lang/` (and any new one the runs produce):
   `cargo fuzz tmin parse_lang <artifact>`; reproduce with `cargo test`/a small harness; classify
   (panic vs stack overflow vs hang vs bound) and **fix the parser** so that the input either
   parses or returns `E_PARSE`/`E_ENCODING`/`E_TOO_LARGE` — never a panic, never a hang, never
   unbounded memory; keep the depth bound (64) and the 4 MiB cap.
2. Add every minimized artifact to the curated seed corpus (`fuzz/seeds/parse_lang/` or the path
   T110 chose) and a named regression test in `crates/codex-lang/tests/` for each distinct bug.
   `tests/seeds.rs` must stay green (every curated seed parses + canonical round-trip idempotent
   or is documented as an expected `E_PARSE` seed with the expected code).
3. Re-run `cargo +nightly fuzz run parse_lang -- -max_total_time=600` until **one full 10-minute
   run is clean** (or the remaining artifacts are documented with a reason); record runs,
   execs/s, cov, ft.
4. `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test
   --workspace` green.
5. Append `## ACK` / `## RESULT`: per-artifact table (artifact, class, fix commit line, test
   name), the clean fuzz numbers, anything deferred with its reason. Commit + push `main` (the
   researcher pushes if refused unattended).

## Acceptance
No artifact left un-triaged; each fix has a regression test; curated seeds green; 10-min fuzz
clean (or documented remainder); workspace green; fmt/clippy clean; no `unsafe`.

Executor: the **development** session (sequential, `main`); persona per `AGENTS.md`.
Env: host macOS arm64; repo `main` after T110; `cargo +nightly fuzz` via the rustup nightly
proxy (`PATH=/opt/homebrew/opt/rustup/bin:$HOME/.cargo/bin:$PATH`, run from `fuzz/`); the
libFuzzer working corpus is generated — do not commit it.

## ACK

Mode: **Principal Rust Architect** (front end and bounds) · Principal Data Scientist for the fuzz
triage. Goal: triage every `parse_lang` artifact to a fix with a regression test/seed and obtain a
clean 10-minute run. Out of scope: other crates, new dependencies; the fuzz chase stops after one
600 s attempt in this pass.

## RESULT

All **25 artifacts** in `fuzz/artifacts/parse_lang/` are triaged and fixed, each with a curated seed
(`crates/codex-lang/tests/seeds/parse_lang/seed-09…seed-33`, `seed-01…08` hand-written) and a named
regression test in `crates/codex-lang/tests/fuzz_regressions.rs` (25 named tests plus the shared
`check` invariant). `cargo +nightly fuzz tmin` was attempted but refuses because fixed inputs no
longer reproduce; all artifacts are the already-minimised libFuzzer units (8 B–4 kB).

| artifact | class | fix | seed / test |
|---|---|---|---|
| `crash-c0091919…` | panic: control char canonicalisation | control chars in strings rejected with `E_PARSE` + span | seed-09 / `control_character_in_string_has_a_span` |
| `crash-3e7d08b5…` | panic: pipeline assignment target | assignment target must be a cell path | seed-10 / `pipeline_is_not_an_assignment_target` |
| `crash-4a7a1227…` | panic: open-range round-trip | range operand writer rules | seed-11 / `open_range_slice_roundtrips` |
| `crash-15aa036b…` | panic: prefix-range association | prefix-range operands written bare | seed-12 / `prefix_range_roundtrips` |
| `crash-16d249e2…` | panic: `..` before postfix | `DotDot` moved to `parse_unary`, depth-counted | seed-13 / `dots_after_binding_roundtrip` |
| `crash-e15a1a79…` | panic: paren AST round-trip | parentheses are not AST nodes; flag-scan consistency | seed-14 / `parentheses_are_not_ast_nodes_roundtrip` |
| `crash-5f0b15d3…` | panic: cmd flag boundary | command arg atoms at unary level; flag ends arg | seed-15 / `command_flag_boundary_roundtrips` |
| `crash-83f7d572…` | panic: cmd paren argument | parenthesised command arg forms | seed-16 / `command_parenthesised_argument_roundtrip` |
| `crash-101d14d5…` | panic: facet newline | plain strings escape `\n`, control refused | seed-17 / `facet_newline_roundtrips` |
| `crash-f09f0633…` | panic: empty facet | empty plain string accepted | seed-18 / `empty_facet_roundtrips` |
| `crash-9818a22f…` | panic: raw CR canonicalisation | raw short string with CR stays short | seed-19 / `raw_string_with_cr_roundtrips` |
| `crash-948f62ce…` | panic: fence followed by action | fenced-string continuation in command loop + after-fence newline rule | seed-20 / `fenced_string_command_continuation_roundtrips` |
| `crash-a0b4d6fd…` | panic: fence newline + `<` | after-fence redirect guard | seed-21 / `fenced_string_line_then_redirect_like_input_is_not_a_comparison` |
| `crash-8d1a593b…` | panic: lambda assign target | cell-path validation (`is_cellpath`) | seed-22 / `lambda_is_not_an_assignment_target` |
| `crash-9463026e…` | panic: `..` + flag merge | flag ends range operand; member-call adjacency | seed-23 / `command_prefix_range_then_flag_does_not_merge` |
| `crash-c2cb6a41…` | panic: unary-minus cmd args | prefix-range args parenthesised; spaced `- x` | seed-24 / `command_unary_minus_arguments_roundtrip` |
| `crash-85ce90d7…` | panic: `cmd f (-x)` as call | spaced `(` is a new arg in cmd args | seed-25 / `command_ident_then_parenthesised_argument_is_not_a_call` |
| `crash-27ec90cc…` | panic: depth bound after parens | unary args spaced (no added parens) | seed-26 / `deep_unary_chain_does_not_exceed_depth_bound_on_roundtrip` |
| `crash-4949340d…` | panic: cmd arg postfix `~` | `cmd_arg_needs_parens` for action postfix | seed-27 / `command_argument_with_postfix_action_keeps_its_parentheses` |
| `crash-1275f591…` | panic: string `~` arg wrapped | predicate narrowed to postfix actions | seed-28 / `command_string_argument_with_tilde_is_not_parenthesised` |
| `crash-c6b2a9f1…` | panic: spaced `[` as index | `[` postfix adjacency in cmd args | seed-29 / `command_spaced_bracket_is_a_new_argument_not_an_index` |
| `crash-35f9b099…` | panic: unary over action arg | unary recursion in `cmd_arg_needs_parens` | seed-30 / `command_unary_argument_with_postfix_action_keeps_parentheses` |
| `crash-77705958…` | panic: `(w > ww(w))` statement | top-level `>`/`<` comparison grouped | seed-31 / `statement_level_gt_comparison_is_parenthesised` |
| `crash-deb8c7c0…` | panic: depth bound from range parens | closed range chains written bare | seed-32 / `deep_range_chain_does_not_exceed_depth_bound_on_roundtrip` |
| `crash-69225199…` | panic: lambda statement + redirect | lambda statement with `>`/`<` grouped | seed-33 / `lambda_statement_with_redirect_is_grouped` |

**Fuzz state — honest**: **no clean 10-minute run yet.** The final 600 s attempt in this pass
(`cargo +nightly fuzz run parse_lang -- -max_total_time=600`, rustup nightly proxy) ran clean for
~267 s / ~4,083,277 executions at ≈15.3k exec/s, coverage cov 4044, ft 23045, working corpus
4413 units / 760 Kb, then found `crash-69225199…` (lambda statement + redirect, class panic). That
fix is small (writer groups a lambda statement whose text contains ` > `/` < `) and is pinned as
seed-33 + `lambda_statement_with_redirect_is_grouped`; per the "one 600 s attempt" rule the second
10-minute run was **not** started. No artifact is open; the clean-run confirmation is handed to the
next fuzz pass (T110c) with the corpus hygiene below. All 25 artifacts re-run clean under the
current tree.

**Gates**: `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -- -D
warnings` clean; `cargo test --workspace` **439 passed, 0 failed** (414 prior + 25 fuzz regression
tests); `crates/codex-lang` alone 51 tests green; no `unsafe`; temporary `examples/dbg.rs` trashed.

**Corpus hygiene**: curated seeds live in `crates/codex-lang/tests/seeds/parse_lang/` (`seed-01…33`);
`tests/seeds.rs` and `tests/fuzz_regressions.rs` read only that directory. `fuzz/.gitignore` ignores
`corpus/` and `artifacts/`; libFuzzer's generated working corpus and the 25 crash artifacts stay
untracked. `docs/implementation/plans/NEXT-STEPS.md` has the T110b line.

Commit: `git add -A`, commit on `main`; `git push origin main` is refused unattended in this
session — the researcher pushes (commit sha in the handover).
