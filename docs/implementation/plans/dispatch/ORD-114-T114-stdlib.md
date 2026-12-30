# ORD-114 — T114: the standard library, L0–L1 (pure builtins: list vocabulary, strings, regex, parse/render)

status: queued for the development session · milestone: M1.5 · refs: M1.5-DoR D5; spec §8.7
(standard library seed list + list vocabulary v3.9 SR-07), §8.14 (vector/element rules, `E_SHAPE`),
§8.4 (composability, `|>`), ORD-112 RESULT (postfix/builtin placeholder), ORD-113 RESULT (registry
resolution order)

## Goal
The builtin stdlib the language scripts stand on: the §8.7 list/string/regex/parse/render verbs as
**pure** builtins callable both as `f(x, …)`/`x |> f(…)` and as postfix `x.f(…)` — element type
preserved, shape mismatch `E_SHAPE` (Q124's interim mapping at the proto boundary), laziness not
required, `by = …` keyword arguments supported where the spec writes them. No external commands
(T115), no writes (T116), no `each` (gated, T116+), no `read`/`exists`/`which` beyond the minimal
read-only trio named below.

## Scope (allowed paths)
`crates/codex-lang/**`, `crates/codex-cli/src/{fn_cmd.rs,cli.rs}` only if a builtin listing surface
is needed (not expected), `crates/codex-cli/tests/` for one smoke test, this order file, one line in
`plans/NEXT-STEPS.md`. New dependency allowed only if unavoidable: `serde_json` is already in
`codex-lang` (T113); `serde_yaml`/`toml` only if you justify (toml is already a workspace dep in
`codex-formats`; reuse it, do not duplicate a parser).

## What to build

- **Builtin registry** (`stdlib.rs`): name → signature (positional params, named params with
  defaults, e.g. `sort(by = …)`, `unique(by = …)`, `group(by = …)`, `join(sep = ":")`), kind
  (method/function — same table), arity errors `E_TYPE` with the signature. Resolution order
  becomes: lexical scope / Map field → mounted `fn.*` → **builtin** → `E_NOT_FOUND`; postfix
  `x.f(args)` = `f(x, args)` for builtins as well as closures (unify the T112 postfix path). A
  builtin name that collides with a keyword (`match`) is decided and recorded (e.g. callable only
  as `x.match(re)` / `match(x, re)` via a parser allowance, or named `re_match` with the keyword
  form reserved — pick one and say so).
- **List vocabulary (pure, new list, element type preserved)**:
  `len`, `first`, `last`, `is_empty`, `append(x)`, `prepend(x)`, `remove_at(i)`, `insert_at(i, x)`,
  `reverse`, `flatten` (one level; a non-list element stays), `zip(ys)` (pairs as 2-lists, shorter
  wins — record), `enumerate` (`[i, x]` pairs), slice `xs[a..b]` (half-open, negative indices?
  decide: out-of-range → `E_SHAPE`, record), `take(n)`, `drop(n)`, `sort(by = …)` (default: natural
  order via the §8.3 ordering; `by = f` a closure key; stable — record), `unique(by = …)` (keeps
  first occurrence), `group(by = …)` (Map key → List; key from `by` or the value itself if it is a
  valid Map key; non-key → `E_TYPE`), `map(f)`, `filter(p)`, `any(p)`, `all(p)`, `find(p)` (first
  match or `null`? record), `count(p)` (int), `index_of(v)` (-1 or `E_NOT_FOUND`? record),
  `intersect`, `diff`, `union` (order/duplicates semantics — record), `fold(init, f)`,
  `reduce(f)` (empty list → `E_VALIDATION` or `null`, record), `sum`, `avg`, `min`, `max`
  (numbers and Size/Duration per §8.14; empty list rules — record), `join(sep)`, `split(sep)`,
  `lines`.
  **Vector rules hold**: a `by`/`f` closure gets the element (and index? record — spec says `by = …`;
  if `f(x, i)` arity 2 is supported, record), element type preserved for `List<Path>`, mixed
  elements where an operator needs homogeneity → `E_TYPE`, shape mismatch → `E_SHAPE` with both
  lengths.
- **Strings and regex**: `split(sep)` (literal separator, not regex — record), `lines`, `join`,
  `replace(pat, rep)` (regex or literal? record: regex with a `literal = true` flag or two verbs —
  pick and say), `match` (verb or keyword decision above) — regex against a Str returns Bool or
  captures? (record; `~=` already exists in T111), `upper`/`lower`/`trim`/`starts_with`/`ends_with`/
  `contains` — implement the cheap ones if the spec's seed list needs them for the exit script
  (only if you add them to the table and RESULT), `parse/json(s)` / `render/json(v)`,
  `parse/toml(s)` / `render/toml(v)` (reuse `codex-formats`' toml parser via `DataValue`, or
  `toml` crate directly — record; parse errors → `E_VALIDATION` with the parser message, `render`
  of unsupported values → `E_TYPE`), `glob(pattern, s)` matcher if cheap (pure pattern match, no
  fs walk — record).
- **Read-only trio** (`exists`, `read`, `which`) **only if cheap**: `exists(path)` bool,
  `read(path)` Str (utf-8; non-utf8 → `E_ENCODING`; missing → `E_NOT_FOUND`), `which(name)` Str or
  `null` from `PATH`; these are read-only host reads — no grant, no write, record the decision and
  the error codes. If the host-path plumbing is not there yet, leave them for T115 and say so.
- **`in`**: already in T111 for Str/List/Map; make it work on the vocabulary's outputs (e.g.
  `"x" in split(...)`).
- **Tests** (`crates/codex-lang/tests/stdlib.rs`): a table per verb with normal + empty + type-error
  cases; element-type preservation (`List<Size>` sorted, summed; `List<Path>` through `filter`);
  `by` closures; `group`/`zip`/`enumerate` shapes; shape mismatch `E_SHAPE` messages with both
  lengths; parse/render round-trips for JSON and TOML; regex `replace`/`match` cases incl. invalid
  pattern `E_VALIDATION`; the whole stdlib usable through `|>` pipelines (`xs |> filter(…) |> sort(by
  = …) |> take(5)`) and postfix; a builtin name shadowed by a local `let`/`fn` wins (scope first).
  Budget: a big list through `map`/`sort` respects `EvalBudget` heap/steps (one test).

## Acceptance
`cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`
green (501 prior tests unchanged); no new `unsafe`; append `## ACK` / `## RESULT` (decisions: the
builtin table with signatures, `match` naming, `split`/`replace` semantics, `find`/`index_of`/
`reduce`/empty-list rules, `zip`/`unique`/`intersect`/`diff`/`union` semantics, slice bounds,
`by` closure arity, read-only trio status, `parse/toml` reuse); commit + push `main`.

Executor: the **development** session (sequential, `main`); persona per `AGENTS.md`.
Env: host macOS arm64, cargo 1.101; repo `main` at `7838026` (T113) — 501 tests green;
`codex-lang` has parser/AST/writer, `EvalValue`/semantics, evaluator+budget, `fn_store`/registry;
CI runs ubuntu + macOS + docs on every push.

## ACK
