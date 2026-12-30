# ORD-110 — T110: `codex-lang` front end — lexer, parser, AST with spans, canonical writer, fuzz target

status: queued for the development session · milestone: M1.5 · refs: M1.5-DoR D1; spec §8.2 grammar
+ v3.9 additions (SR-01…SR-04, SR-06), §8.1, §8.3, §8.5, §17.3 (`E_PARSE` + span); M1 error model
(D226: `codex_proto::CodexError`, `Coded(ErrorPayload)`); §J.1 INV11 (parser is bounded)

## Goal
New crate **`crates/codex-lang`** (lib only for now): the complete front end of the language —
tokeniser, parser for the §8.2 grammar with the v3.9 additions, an AST with a `Span` on every
node, parse errors as `codex_proto::CodexError` (`E_PARSE` + span + hint), and the **canonical
ASCII writer** (AST → source, round-trip). No evaluator, no CLI verbs yet.

## Scope (allowed paths)
`crates/codex-lang/**` (new), `fuzz/**` (a new target + seeds), root `Cargo.toml` / `Cargo.lock`,
this order file, one line in `plans/NEXT-STEPS.md`. Other crates read-only; the error type is
`codex_proto::CodexError` (D226) — no private error enum.

## Grammar to cover (read §8.2 whole, including the v3.9 block and the notes after it)

- **Statements**: `let`, `fn` (`export` optional, dotted `mount_path`), `if`/`else if`/`else`,
  `for x in expr`, `while expr`, `match expr { pattern => expr|block … }`, `assign`
  (`[set] cellpath (=|+=|-=) expr`), `expr`, `cmd_stmt` (statement start only: verb ident + arg
  atoms + actions), redirects (`> >> !> !>> :> :>> <`) on an expr statement or a block; statement
  separators newline or `;`; leading newlines; optional trailing newline.
- **Expressions** (precedence low → high): comparisons `== != < <= > >= ~= !~ in` (and glyph
  `≡ ≠ ≤ ≥ ≃ ≄ ∈`); `|`/`&` (eager, equal); `||`/`&&` (equal, left-assoc; keyword `or`/`and`,
  glyph `∨ ∧`); `|>` (alias `->`, display `▷`); postfix; primaries. Arithmetic operators per §8.3
  (add `+ - * / %`, unary `-`, `!`/`not`) at the precedence §8.3 states — if §8.3 does not pin a
  level, pick the conventional one and record it.
- **Postfix**: `.segment`, `.segment(args)`, `.(args)`, `@facet` (`@ident`/`@"str"`), `~action`
  (`~ident[(args)]`), `[brackets]` (env overlay if `ENV_IDENT[=expr]` list, else index/slice
  `a..b`).
- **Primaries**: literals — number (int/float, `_` separators if §8.3 says), **size** (`4MiB`,
  `2GB` …), **duration** (`2s`, `1m30s` …), **percent** (`50%`), strings: short `"…"` with
  `{expr}` interpolation (no newline inside), fenced ```` ``` ```` (closing fence alone on its
  line, longer fence if content has backticks, common leading whitespace stripped, `{expr}`
  interpolation), raw `r"…"` / `r```…``` (no escapes, no interpolation); `true`/`false`/`null`;
  list `[…]`; map `{ key: expr }`; **regex literal** (the spec's grammar names `regex` but no
  surface syntax is written down — decide `/…/` in prefix position with `\/` escape, `/` infix
  stays division; record the decision), **glob literal** `'…'` (a Query, not a Str);
  `cellpath`; `ident(args)` call; `(expr)`; `block`; **lambda** `ident => expr` and
  `(params) => expr`; bare `ENV_IDENT` (`^[A-Z_][A-Z0-9_]*$`); **flag-like arg atoms** (`-l`,
  `-la`, `--json`, `-n5`) accepted **only** in call / command argument position (lexer context
  rule; record it); `..` range; keyword aliases `and or not in`.
- **Glyph layer (SR-03)**: the lexer accepts the glyph forms and normalises to ASCII tokens
  (table in §8.2: `|>`/`->`/`▷`, `=>`/`⇒`, `&&`/`∧`, `||`/`∨`, `&`/`⋏`, `|`/`⋎`, `!`/`¬`,
  `!=`/`≠`, `>=`/`≥`, `<=`/`≤`, `~=`/`≃`, `!~`/`≄`, `..`/`‥`, `in`/`∈`, `==`/`≡`, `=`/`≔`);
  the canonical writer emits ASCII only. LaTeX names (`\to` …) only if trivial — otherwise note
  them as REPL-layer (out of M1.5).
- **Not in the grammar, on purpose** (reject with `E_PARSE` + hint): `import`/modules, `try`,
  generics, macros, heredocs `<<`.

## AST and spans

- Every node carries its `Span { start, end }` (byte offsets + line/col via a `LineIndex`) —
  enough for `CODE: message at line:col` and for the evaluator's errors later.
- Interpolation is AST, not string surgery: `Str` = parts (`Lit` | `Expr(Box<Expr>)`).
- Keep the AST small and owned (`Box`/`Vec`), `Clone + Debug + PartialEq`; rustdoc on every public
  item; no `unwrap`/`expect` on input in library code; no `unsafe`.
- **Canonical writer**: `write_canonical(&Program) -> String` emitting the canonical ASCII source
  (stable spacing, one statement per line, parentheses only where precedence needs them or the
  author wrote them — pick the rule and record it), with the property
  `parse(write_canonical(ast)) == ast` (modulo spans) and `write(parse(write(x))) == write(x)`.

## Bounds, errors, fuzz

- Parse depth bound (64) and a source-size bound (4 MiB, as the adapters); a nesting/`{`
  flood → `E_PARSE` "nesting too deep", never a stack overflow (the parser must be iterative or
  depth-counted — INV11's parser half).
- Errors: `CodexError::Parse` or `Coded(E_PARSE)` with `span` + `hint`; never a panic on any
  input byte string (arbitrary UTF-8 and invalid UTF-8 → `E_PARSE`/`E_ENCODING`).
- **Fuzz target** `fuzz/fuzz_targets/parse_lang.rs` (libfuzzer, like `parse`), seeded corpus
  (the grammar's example snippets, the §8.7 script examples, the exit-script sketch); run it
  **10 minutes now** and report the run count / coverage; a 1-hour run happens at T117.
  Any crash found: fix + a regression test in `crates/codex-lang/tests/`.

## Tests

`crates/codex-lang/tests/` — goldens per construct (statements, every literal kind, strings with
interpolation incl. nested braces and fenced/raw, precedence table cases from §8.2/§8.3, pipelines
`|>` and `->`, eager vs shell booleans, postfix chains, facets/actions, env overlays vs index,
lambdas, patterns, redirects, `cmd_stmt`, flag atoms, glyph inputs normalised, keyword aliases),
`E_PARSE` cases (each with span), depth/size bounds, round-trip proptest (generated ASTs or
snippets), canonical-writer idempotence; unit tests for the lexer (spans, escapes, unicode).

## Acceptance
`cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`
green (388 prior tests unchanged); no new `unsafe`; `python3 tools/docs/check.py` no new findings;
fuzz 10-min clean; append `## ACK` / `## RESULT` (decisions: regex literal syntax, arithmetic
precedence, canonical writer rules, flag-atom lexing, keyword/glyph normalisation, interpolation
AST, depth bound; the fuzz numbers); commit + push `main` (the researcher pushes if refused
unattended).

Executor: the **development** session, working sequentially in the main checkout on branch `main`;
persona per repo `AGENTS.md` (name your principal mode(s) first line); commit + push `main`.
Kanban is the ledger only; the researcher verifies and folds.

Env: host macOS arm64, cargo 1.101; ultra GPU job running (do not touch); Lima VMs stopped; repo
`main` at `ebe08b4` (M1 sign-off) — 388 tests green; `fuzz/` already has the `parse` target.

## ACK
