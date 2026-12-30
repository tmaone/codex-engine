# ORD-110c — T110c: call arguments are full expressions (CI-found counterexample) + the clean fuzz confirmation

status: queued for the development session · milestone: M1.5 · refs: M1.5-DoR D1; ORD-110/110b
RESULT; spec §8.2 (args are exprs — no narrower production is written), §8.4; CI run 52682152913
(ubuntu, `roundtrip_ast_and_idempotent` counterexample)

## Finding (from the post-merge CI run on `main`)

The `codex-lang` proptest `roundtrip_ast_and_idempotent` failed on a random seed with the minimal
input **`set env.FOO = f(-true |> f(0))`** → `E_PARSE: expected ')', found '|>'`. Your own generator
emits a pipeline expression as a call argument (`f({a})` with `a = -true |> f(0)`), so parser and
generator disagree. §8.2 writes `ident "(" args ")"` and defines no narrower `args` production than
`expr` — **ruling: a call's parenthesised argument list takes full `expr`s** (pipelines `|>`/`->`,
comparison and boolean chains included, unambiguous since `,` and `)` terminate). Command
arguments (`cmd_stmt`, `bin.x(-l, …)` arg atoms / paren args) keep their own rule.

## Scope (allowed paths)
`crates/codex-lang/**`, `fuzz/**`, this order file, one line in `plans/NEXT-STEPS.md`.

## What to do

1. **Parser/writer**: parse call arguments (and method-call arguments `.( … )` / `.m( … )`) as full
   `expr`s; adjust the canonical writer's parenthesisation rules so a pipeline/boolean/lambda
   argument round-trips (add parentheses only where precedence needs them); check `f(a, b |> g)` and
   `f(x => x + 1)` (if a lambda as an argument is ambiguous in your grammar, parenthesise it in the
   writer and say so in RESULT).
2. **Regression**: a named test for the exact CI input `set env.FOO = f(-true |> f(0))` (parse,
   canonical round-trip, idempotent); add the generator's failing case to
   `crates/codex-lang/tests/roundtrip.proptest-regressions`.
3. **Fuzz confirmation** (T110b handed the clean run to this task): one
   `cargo +nightly fuzz run parse_lang -- -max_total_time=600` attempt from `fuzz/`; if it finds a
   crash, fix only small ones (≤ ~20 lines) with a seed + regression test, record the artifact, and
   run at most one more 600 s attempt. Record runs / execs/s / cov / ft honestly — a clean run is
   what we want, an honest "still crashing at N s" with the artifact is acceptable.
4. `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
   `cargo test --workspace` green (439 prior tests unchanged apart from additions).
5. Append `## ACK` / `## RESULT` (decision recorded: argument precedence; writer rules; fuzz
   numbers); commit + push `main` (the researcher pushes if refused unattended).

## Acceptance
The CI counterexample parses and round-trips; a full program with a pipeline argument round-trips
(AST equality unspanned, canonical idempotent); workspace green; fmt/clippy clean; fuzz state
reported honestly; no `unsafe`.

Executor: the **development** session (sequential, `main`); persona per `AGENTS.md`.
Env: host macOS arm64; repo `main` at `c5c0403` (T110b rebased onto the merged GitHub curation:
CI now runs ubuntu + macOS + docs); `fuzz/` has `parse_lang`; curated seeds in
`crates/codex-lang/tests/seeds/parse_lang/`.

## ACK

Mode: **Principal Rust Architect** (call-argument grammar + writer) · Principal Data Scientist
for the fuzz confirmation. Goal: call argument lists take full exprs (§8.2 ruling; CI
counterexample `set env.FOO = f(-true |> f(0))` parses/round-trips/idempotent), named regression
plus proptest seed, and the honest fuzz state after at most two 600 s attempts. Out of scope:
other crates, new dependencies.

## RESULT

**Decision — argument precedence.** A call's parenthesised argument list, including method-call
arguments (`.m(…)`) and pipe application (`.(…)`), takes **full expressions** — pipelines (`|>` /
`->`), comparisons, boolean chains and lambdas included; `,` and `)` terminate an argument. The
parser already parsed call args as full exprs; the defect was flag interception: `-true` was taken
as a flag atom (`--`-style name scan) because the lexer gave it a keyword token, leaving `|>` before
`)`. Fix: (1) `flag_scan` now accepts only name-like tokens (`-`, identifier, `=`, number), so
keyword operands (`-true`, `-null`) are unary expressions; (2) in call-argument position a flag
atom is accepted only when it is the whole argument (`comma` or `)` — optionally after newlines —
immediately ends the list element), so `f(-x |> g)` is the pipeline of `-x`, while `bin.wc(-l)` and
`bin.grep(-la, x)` remain flag atoms. Command argument atoms (`cmd_stmt`) keep their own rule
(`parse_arg_atom(false)`: flags always atoms, unary-level expressions, flag ends the previous arg).

**Writer rules for arguments.** Argument expressions are written as full expressions; precedence
parentheses are the normal `write_expr(child, min_prec)` rule. A lambda argument is written bare
(`f(x => x + 1)`): `try_lambda` runs in `parse_expr`, and the enclosing `,`/`)` delimit the body
unambiguously in this grammar, so no extra parentheses are inserted. A leading unary minus in an
argument is written `- true` (space) so it cannot re-lex as a flag; a pipeline argument therefore
canonicalises as `f(- true |> f(0))`, which re-parses to the same AST. Prefix ranges are written
as operands; no parens are added inside calls. `f(a, b |> g)`, `f(a and b || c, x == y)` and
`f(x => x + 1)` round-trip (AST equality modulo spans, idempotent canonical text).

**Regression.** Named test `call_arguments_are_full_expressions` in
`crates/codex-lang/tests/frontend.rs` asserts the exact CI input
`set env.FOO = f(-true |> f(0))` canonicalises to `set env.FOO = f(- true |> f(0))`, round-trips
and is idempotent, plus the `f(a, b |> g)` / lambda / boolean-chain cases. The generator's failing
`src` was added to `crates/codex-lang/tests/roundtrip.proptest-regressions` (the file's existing
entries were preserved; the proptest re-runs all of them green).

**Fuzz confirmation — honest, no clean 10-minute run yet.** Two attempts were allowed; both found
a crash, both fixes are small (≤ ~20 lines) and pinned with a seed + named test, and no third
attempt was started:
- Attempt 1 (`-max_total_time=600`): crashed after ~308 s at ~4,505,975 executions, exec/s 14629,
  cov 4184, ft 24205, working corpus 4666 units / 831 Kb — artifact `crash-9f83dfc9…`. Class:
  panic, canonical re-parse hit the 64-depth bound because the writer parenthesised every prefix
  range operand in a deep `.. + .. + …` chain. Fix: prefix ranges (`start: None`) have operand
  precedence 9 in `expr_precedence` (they are parsed in `parse_unary`, a following operator cannot
  bind into them). Seed-34 + `partial_range_chain_does_not_exceed_depth_bound_on_roundtrip`.
- Attempt 2 (`-max_total_time=600`): crashed near the end at ~6,775,550 executions, exec/s 12142,
  cov 4223, ft 24717, working corpus 4892 units / 904 Kb — artifact `crash-391d817c…`. Class:
  panic, round-trip AST mismatch because a `>` comparison nested in an `&&` expression statement
  was cut by the statement-level redirect parser. Fix: the writer groups an expression statement
  whenever its rendered text contains ` > ` or ` < ` (covers top-level, nested and lambda-body
  comparisons). Seed-35 + `nested_gt_comparison_statement_is_grouped`.
All 27 artifact seeds (25 from T110b + seed-34/35) and the curated `seed-01…08` pass; the clean
10-minute confirmation remains outstanding for the next fuzz pass — no artifact is left un-triaged.

**Gates.** `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -- -D
warnings` clean; `cargo test --workspace` **442 passed, 0 failed** (439 prior + 3 additions:
frontend call-arg test, two fuzz regression tests); `crates/codex-lang` 53 tests green; no
`unsafe`. Corpus hygiene unchanged: curated seeds in `crates/codex-lang/tests/seeds/parse_lang/`,
`fuzz/corpus/` and `fuzz/artifacts/` ignored.

Commit: `git add -A`, commit on `main`; `git push origin main` refused unattended — the researcher
pushes.
