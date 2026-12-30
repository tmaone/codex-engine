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

Accepted and implemented on branch `main` (development session, sequential). Persona: Principal
Rust Architect (front end, evaluator, budget) + Principal Data Scientist (the table of tests).

## RESULT

Implemented T114 in `crates/codex-lang/src/stdlib.rs` and wired into `eval.rs` / parser / writer /
`value.rs`. No CLI surface changed; `crates/codex-cli/tests/` smoke was not needed.

### Builtin table (function form and postfix receiver form)

One table in `stdlib.rs`: name → parameter names (in order), required count, human signature.
Named arguments are matched by parameter name for **any** parameter; duplicates and unknown names
are `E_TYPE`; arity errors are `E_TYPE` with the signature (e.g. `sort(xs, by = …)`). Pipeline
`x |> f(...)` and postfix `x.f(...)` both prepend `x` as the first positional argument
(`x.f(args) = f(x, args)`), including when named arguments are present. Resolution order:
lexical binding / Map field (T112/T113 wins) → mounted `fn.*` → builtin → `E_NOT_FOUND`.

- List: `len(xs)` (List/Str-chars/Map), `first(xs)`, `last(xs)`, `is_empty(x)` (List/Str/Map),
  `append(xs, x)`, `prepend(xs, x)`, `remove_at(xs, i)`, `insert_at(xs, i, x)`, `reverse(xs)`,
  `flatten(xs)`, `zip(xs, ys)`, `enumerate(xs)`, `take(xs, n)`, `drop(xs, n)`,
  `sort(xs, by = …)`, `unique(xs, by = …)` (**`uniq` is accepted as an alias**, matching the §8.7
  seed spelling), `group(xs, by = …)`, `map(xs, f)`, `filter(xs, p)`, `any(xs, p)`, `all(xs, p)`,
  `find(xs, p)`, `count(xs, p = …)`, `index_of(xs, v)`, `intersect(xs, ys)`, `diff(xs, ys)`,
  `union(xs, ys)`, `fold(xs, init, f)`, `reduce(xs, f)`, `sum(xs)`, `avg(xs)`, `min(xs)`,
  `max(xs)`, `join(xs, sep = ":")`.
- Strings/regex: `split(s, sep)` (literal separator, never regex), `lines(s)`, `join(xs, sep = ":")`,
  `replace(s, pat, rep, literal = false)` (Str pattern = literal; Regex pattern = regex replacement
  syntax, unless `literal = true` which treats the regex source as a literal), `match(s, re)` and
  `re_match(s, re)`, `upper(s)`, `lower(s)`, `trim(s)`, `starts_with(s, prefix)`,
  `ends_with(s, suffix)`, `contains(haystack, needle)` (Str substring / List membership / Map key),
  `glob(pattern, s)` (pure regex translation of `* ? [..] [!/^..]` with `(?s)`; no filesystem walk).
- Parse/render: `parse.json(s)` / `parse_json(s)`, `render.json(v)` / `render_json(v)`,
  `parse.toml(s)` / `parse_toml(s)`, `render.toml(v)` / `render_toml(v)`. Both path spellings are
  recognized as builtins when the base identifier is unbound (`parse.json(s)` parses as a member
  call, then resolves builtin `parse.json`); `parse`/`render` as bare identifiers stay ordinary.
- Read-only trio: `exists(path)` Bool, `read(path)` Str (UTF-8; missing → `E_NOT_FOUND`, non-UTF-8
  → `E_ENCODING`, other I/O/read errors → `E_VALIDATION`), `which(name)` Str or `null` from `PATH`
  (executable regular file check on Unix); no grant, no write, no ambient authority.
- Slice `xs[a..b]` is syntax in the postfix index path (not a named builtin): List only, half-open,
  open ends allowed (`xs[2..]`, `xs[..2]`), negative or reversed/out-of-range bounds → `E_SHAPE`
  naming the bounds and the length; `a == b == len` yields an empty list.

### Decisions

- **`match` naming**: `re_match` is the canonical builtin name; `match` is registered as a callable
  postfix member (`s.match(re)`) via the parser's keyword-member allowance, so the keyword form for
  `match` statements stays reserved. `match` is callable postfix; use `re_match(s, re)` when a bare
  function call is needed.
- **Regex `match` result**: `null` on no match; otherwise a List of Str/null captures with the whole
  match at index 0 (`[full, group1, …]`). `~=`/`!~` remain the Bool matchers from T111.
- **`split`** is literal; **`replace`** treats Str pattern as literal and Regex pattern as regex
  replacement (`$1` syntax), with `literal = true` forcing literal replacement for a Regex.
- **Empty-list rules**: `sum([]) == 0` (Int); `avg([])`, `min([])`, `max([])` → `E_VALIDATION`;
  `reduce([])` → `E_VALIDATION`; `fold([], init, f)` → `init`; `first([])`/`last([])` →
  `E_NOT_FOUND`; `find` with no match → `null`; `index_of` absent → `-1`; `any([]) == false`,
  `all([]) == true`, `count([]) == 0`, `zip` shorter length wins.
- **Set verbs**: preserve first-list order and de-duplicate the result: `intersect` keeps first-list
  elements present in second, `diff` keeps first-list elements absent from second, `union` is
  `left ++ right` with first occurrences kept; all compare with §8.3 equality (type errors
  propagate as `E_TYPE`).
- **`sort`** is stable merge sort; default natural §8.3 ordering via the T111 scalar rules (Int↔Float
  widening, Size bytes, Duration nanos, Str lexicographic, Percent); mixed incomparable types →
  `E_TYPE`; NaN order → `E_VALIDATION`. **`unique`/`uniq`** keeps the first occurrence.
- **`group`** produces a Map keyed by `Str` only (the evaluator's Map key type); by-closure keys or
  self keys that are not Str → `E_TYPE`; buckets preserve encounter order.
- **`by`/predicate closure arity**: closures declaring two parameters receive `(element, index)`;
  one-parameter closures receive the element; `fold`/`reduce` closures declaring three parameters
  receive `(acc, element, index)` (0-based in `fold`, original element index in `reduce`, so
  `reduce` starts the index at 1 for the second element). Arity mismatch still reports the lambda
  signature via T112.
- **`sum`/`avg`/`min`/`max`** preserve element types: Int/Float (mixed widens to Float), Size
  (bytes, first unit kept), Duration (nanos, first display kept); `avg` on Size/Duration returns
  the same type with rounded numeric mean; numeric `avg` returns Float; empty via the rules above.
  `min`/`max` return the original element (including its unit).
- **`parse.json`/`render.json`**: `serde_json`; integers to Int when fitting i64, otherwise Float;
  objects → Map; non-finite Float render → `E_VALIDATION`; unsupported values (`Size`/`Duration`/
  `Regex`/Closure/Error/CellPath/Opaque/Null in TOML) → `E_TYPE`. **`parse.toml`/`render.toml`**
  use `toml_edit = "0.25"` directly in `codex-lang` (the same workspace version/dependency
  `codex-formats` already uses; no duplicate parser crate/version, no new transitive crate beyond
  what the workspace already resolves); TOML datetimes are parsed but rejected as unsupported
  `E_TYPE`; documents are Maps at root; parse errors → `E_VALIDATION` with the parser message;
  render nested Maps as inline tables.
- **Named arguments** are parser/AST/writer citizens (`ArgKind::Named { name, value }`, canonical
  `name = value`); closures/mounted functions reject named args with `E_TYPE` (only builtins bind
  them). A collision of a builtin name with a local binding or Map field stays scope-first, tested.
- **Budget and determinism**: builtins are pure and deterministic; builtins charge output heap
  (`Ctx::builtin_charge`) and one step per element/iteration (`Ctx::builtin_step`) through the same
  `EvalBudget` as the evaluator; budget errors are `E_BUDGET`; tests cover heap and step trips on a
  100-element `map`.
- **`E_ENCODING`** added to `EvalErrorCode` (`as_str` + `to_wire_code` → `ErrorCode::Encoding`).
- **Read-only trio** ships cheap in T114 as host reads with the codes above; no grant/consent gate
  because they are read-only and the order allowed the minimal trio; no `write` exists (writes stay
  `set`, T116).
- **`glob` argument order**: documented signature is `glob(pattern, s)`; postfix `s.glob(pattern)`
  passes the receiver first, so the builtin swaps when the first argument contains no glob
  metacharacters and the second does; this supports both spellings without a parser special case.
- **Dependency**: `toml_edit = "0.25"` added to `crates/codex-lang/Cargo.toml` (already a workspace
  dependency via `codex-formats`); no other new dependency.

### Tests / gates

`crates/codex-lang/tests/stdlib.rs`: 14 new tests covering the per-verb table (normal, empty,
type/shape errors), element-type preservation (`List<Size>`, `List<Duration>`), `by` closures
(including 2-arg index), `group`/`zip`/`enumerate` shapes, slice/vector `E_SHAPE` messages with
both lengths, JSON/TOML round-trips and invalid input, regex `replace`/`match`/invalid pattern,
`|>`/postfix composition, named arguments and writer round-trip, scope/Map-field shadowing, and
`EvalBudget` heap+step trips. Workspace: **515 passed, 0 failed** (501 prior unchanged + 14 new);
`cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -- -D warnings` clean;
no new `unsafe`; no new `unwrap`/`expect` in library code (tests use `expect`/`unwrap` only in
existing style). Committed on `main`; push blocked by the unattended remote-write guard and
reported to the user.
