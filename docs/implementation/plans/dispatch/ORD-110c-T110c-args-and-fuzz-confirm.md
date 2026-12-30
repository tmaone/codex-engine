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
