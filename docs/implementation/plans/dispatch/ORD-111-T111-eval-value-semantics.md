# ORD-111 — T111: `EvalValue` and the value semantics (truthiness, equality/order, numbers, units, strings, lists/maps, regex)

status: queued for the development session · milestone: M1.5 · refs: M1.5-DoR D2; spec §8.3
(truthiness, equality, comparison, semantics), §8.14 (types, units arithmetic table, vector rules),
§8.1 (everything is a value), §17.3 codes (`E_TYPE`, `E_SHAPE`, `E_VALIDATION`); §8.8 (errors are
values); spec §8.2 string interpolation; M1.5-DoR risks 2–3, 6

## Goal
The **value layer** of the evaluator in `codex-lang`: `EvalValue` (the T2-deferred type), the
conversions to/from `codex_proto::DataValue`, and the pure evaluation of **expressions** over
literals and operators — truthiness, type-strict equality/order, numeric widening, the unit
arithmetic table, string interpolation, lists/maps, regexes, `in`. No statements, no control
flow, no builtins, no budget yet (T112, T114) — but the API is shaped so T112 wraps it directly.

## Scope (allowed paths)
`crates/codex-lang/**`, root `Cargo.toml` / `Cargo.lock` (one new production dependency allowed:
`regex = "1"` — justify with the licence/activity note in RESULT; `regex-lite` only if you argue
it), this order file, one line in `plans/NEXT-STEPS.md`.

## What to build

- **`value.rs`** — `pub enum EvalValue` per §8.14: `Null, Bool(bool), Int(i64), Float(f64),
  Str(String), Size(…), Duration(…), Percent(…), Regex(…), List(Vec<EvalValue>),
  Map(ordered map), CellPath(…), Error{…}, Opaque(…)`; `Stream`/`Builder`/`Contract` may be
  placeholders only if a variant needs them. Units: `Size` in bytes (decimal kB/MB/GB/TB = 10³,
  binary KiB/MiB/GiB/TiB = 2¹⁰; keep a display unit so a literal prints back the way it was
  written), `Duration` in ns (ms s min h d w), `Percent` 0–100 (reject outside? spec says 0–100 —
  decide and record). `Regex` wraps the compiled regex plus its source text.
  - `EvalValue::to_data_value() / from_data_value(&DataValue)` (`codex-proto`): Lossless for the
    shared kinds; units as a documented tagged representation (e.g. `Map{"$size": "4MiB"}` or
    whatever §7.1's DataValue allows — record the mapping); `Regex`/`Error`/`Opaque` are not
    DataValues (error or tagged).
  - `Display`/`to_text()` for values (interpolation and printing): numbers without a trailing
    `.0`, floats shortest round-trip, strings unquoted in text position, lists `[a, b]`,
    maps `{k: v}`, units with their unit suffix; a single documented rule.
  - `Debug` everywhere (workspace lint), `Clone`, `PartialEq` coming from the semantics module.
- **`semantics.rs`** (or `eval.rs` expression layer) — pure functions / an `Evaluator` with a
  `Scope` trait (variable lookup; T112 supplies bindings):
  - **truthiness** exactly §8.3 (`null`, `false`, `0`/`0.0`?, `""`, empty list/map false; the rest
    true — decide the `0.0`/NaN case and record);
  - **equality**: type-strict, structural for List/Map; Int↔Float compare after numeric widening
    (the only coercion); `E_TYPE` for cross-type (`Size` vs `Str`) and for unorderable kinds
    (`Regex`, `Error`, …); NaN is never equal and never ordered (record the rule; Float total order
    only if §8.3 demands it);
  - **ordering** `< <= > >=` on Int/Float/Str/Size (within one dimension only)/Duration/Percent;
    cross-dimension (`500MB + 3h`, `1MiB < 2kB` is fine — same dimension) → `E_TYPE` with both
    units printed;
  - **arithmetic**: `+ - * / %`, unary `-`, `!`/`not` at the parser's precedence; `+` on strings
    and lists (concat; mixed element types are the vector rule's problem); **unit arithmetic
    table exactly §8.14**: `Size/Size → Float`, `Size*Float → Size`, `Size/Int → Size`,
    `Duration/Duration → Float`, `Size*Percent → Size`, `Duration+Duration → Duration`,
    `Duration-Duration`, `Size±Size`, `Duration*Int|Float`, `Percent±Percent`, `Percent*Float`…
    — only the operations in the table; anything else `E_TYPE` with both units printed;
  - **vector rules (§8.14)**: a `List` broadcasts against a scalar element-wise for binary
    operators (`sizes > 500MB`, `prices * 1.25`); two lists of equal length pairwise; length
    mismatch `E_SHAPE` with both lengths; `sum/mean/min/max/count` are T114 builtins, not here;
    `Size` summed/mean stays `Size`;
  - **strings**: `{expr}` interpolation is evaluated (evaluate each `Expr` part against the scope
    and `to_text()` it); `~=` / `!~` (Str vs Regex, List element-wise?), `in` membership (Str in
    Str, element in List, key in Map);
  - **regex**: literal compilation at evaluation (an invalid pattern is `E_VALIDATION` with the
    span; decide whether to pre-compile in the AST pass and record), `match` verb belongs to
    T114.
  - **errors are values**: an evaluation step that fails returns `EvalValue::Error{ code,
    message, span? }` (§8.1/§8.8) — operators propagate the first error operand left-to-right;
    the crate-level `Result` form is for the evaluator API (`evaluate_expr(&Expr, &mut Scope) ->
    EvalValue`), and a helper `EvalValue::into_result()`; record the exact shape. Cross-type is
    `E_TYPE`, shape `E_SHAPE`, division by zero `E_VALIDATION` (message says which) — never a
    panic; no `unwrap`/`expect` in library code; no `unsafe`.
- **Tests** (`crates/codex-lang/tests/semantics.rs`, unit tests in the modules): table-driven per
  operator covering every §8.3/§8.14 case (truthiness table, equality matrix incl. every cross
  type, ordering, every unit-table row and every refusal with both units in the message, vector
  broadcast + pairwise + length mismatch, string concat/interpolation with nested braces,
  regex `~=`/`!~`/invalid pattern, `in` on Str/List/Map, error propagation order); proptest:
  equality reflexive/symmetric, ordering transitive on a sample, `Int`/`Float` widening
  consistency, unit round-trip through `Display`; `to_data_value`/`from_data_value` round-trip for
  the lossless kinds.

## Acceptance
`cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`
green (443 prior tests unchanged); no new `unsafe`; `python3 tools/docs/check.py` no new findings;
append `## ACK` / `## RESULT` (decisions: EvalValue shape + unit representation + DataValue
mapping, Display rules, truthiness of 0.0/NaN, NaN comparison, division by zero code, regex
compile timing, error propagation, Scope trait shape, regex crate justification); commit + push
`main`.

Executor: the **development** session (sequential, `main`); persona per `AGENTS.md`.
Env: host macOS arm64, cargo 1.101; repo `main` at `cb87d10` (T110d) — 443 tests green; CI runs
ubuntu + macOS + docs on every push; `codex-lang` has the parser/AST/writer + `parse_bytes`.

## ACK

Mode: **Principal Rust Architect** — value layer, unit arithmetic, and pure expression semantics
in `codex-lang`. Goal: `EvalValue` + `DataValue` conversions + expression evaluator per §8.3/§8.14
with table-driven tests and proptests; errors as values; no statements/control flow/builtins.
Out of scope: other crates, statements (T112), builtins (T114), budget.

## RESULT

**`EvalValue` shape** (`crates/codex-lang/src/value.rs`): `Null, Bool(bool), Int(i64),
Float(f64), Str(String), Size(SizeValue), Duration(DurationValue), Percent(f64),
Regex(RegexValue), List(Vec<EvalValue>), Map(EvalMap), CellPath(String), Error(EvalError),
Opaque(String)`. `Stream`/`Builder`/`Contract` are not needed by T111 and are not added; `Opaque`
covers tool values and `Glob` literals. `EvalMap` is an insertion-ordered string map (re-insert
keeps position). `EvalError { code: EvalErrorCode, message: String, span: Option<Span> }`;
`EvalErrorCode::{Type, Shape, Validation}` spells `E_TYPE` / `E_SHAPE` / `E_VALIDATION`.
Because `codex-proto`'s `ErrorCode` has no `Shape` variant (out of scope to change),
`into_result()` maps `Type`→`ErrorCode::Type`, `Shape`→`ErrorCode::Validation` with an `E_SHAPE:`
message prefix, `Validation`→`ErrorCode::Validation`, attaching the span. `PartialEq` for
`EvalValue` lives in `semantics.rs`: semantic equality for comparable kinds (type-strict,
Int↔Float widening, structural lists/maps, NaN never equal) plus structural identity for
`Error`/`Regex`/`Opaque`/`CellPath` so tests can assert error values; the language `==` operator
still returns `E_TYPE` for those kinds. `RegexValue` keeps `pattern`, `flags` and the compiled
`regex::Regex` (compiled at evaluation; the parser/AST stores the raw pattern).

**Units.** `SizeValue { bytes, unit }` with `SizeUnit::{B, KB, MB, GB, TB, KiB, MiB, GiB, TiB}`
(decimal 10³, binary 2¹⁰); the unit is kept for display so a literal prints back as written;
`DurationValue { nanos, display: Option<DurationUnit> }` (`ns us ms s min h d w`); `Percent` is
the numeric 0–100 inclusive and literals/results outside that range are `E_VALIDATION`
(no clamping). Decimal kilobyte displays as `KB` to match the lexer's accepted suffix (the spec
prose writes `kB`; the T110 lexer accepts `KB`/`PB`, so `Display` is re-parseable source).
`parse_size_literal`, `parse_duration_literal`, `parse_percent_literal` are public and use exact
u128 arithmetic for literals (a size/duration literal must be a whole number of bytes/nanoseconds).

**DataValue mapping** — native, not tagged, because `codex-proto` already carries these variants:
`Null/Bool/Int/Float/Str/List/Map` map one-to-one; `Size`↔`DataValue::Size{bytes, base}` (base
derived from the display unit; `from_data_value` picks the largest base unit that divides the
byte count exactly, fallback `B`); `Duration`↔`DataValue::Duration(i128 ns)` (display unit
recomputed as the largest exact unit); `Percent`↔`DataValue::Percent`; `Regex`↔
`DataValue::Regex{pattern, flags}`. `CellPath`→`DataValue::Ref` when `parse_path` accepts it;
`Error`/`Opaque` have no `DataValue` and return an `E_VALIDATION` error value; `DataValue::Error`
becomes an error value; `Bytes`, `Path`, `Table`, `Ref`, `Date`, `Range` have no `EvalValue`
counterpart and `from_data_value` returns `E_VALIDATION`. Round-trips are lossless for the shared
kinds (tests/proptest).

**Display / `to_text()` rules** (one rule, used by interpolation and printing): `null`,
`true`/`false`; `Int` decimal; `Float` shortest round-trip with no trailing `.0` (`NaN`, `inf`,
`-inf` as written); `Str` unquoted in text position; `Size`/`Duration` with their stored unit
suffix (fractional value in that unit when needed); `Percent` `N%`; `Regex` `/pattern/flags`;
`List` `[a, b]`; `Map` `{k: v}` in insertion order; `CellPath` as written; `Opaque` its text;
`Error` `CODE: message`. No quoting occurs inside lists/maps (text position throughout).

**Truthiness (decided).** §8.3 plus: `0.0` and `-0.0` are false; `NaN` is **true** (it is not
zero), as are infinities; `null`, `false`, `0`, `""`, empty list/map are false; everything else
true. `is_truthy` is public; the evaluator propagates error operands before applying truthiness.

**Equality/order (decided).** Type-strict; Int↔Float is the only coercion (compare after widening
to `f64`). Structural for List/Map (maps order-insensitive by keys); equality of different types
is `E_TYPE`; `Regex`/`Error`/`Opaque`/`CellPath` equality is `E_TYPE`; ordering is defined only on
Int/Float, Str, Size (same dimension: any decimal/binary base), Duration and Percent; anything
else is `E_TYPE` with both types/units printed (`Size (500MB)` and `Duration (3h)`). `NaN == NaN`
is `false`, `NaN != NaN` is `true`; ordering involving NaN is `E_VALIDATION` ("NaN cannot be
ordered"). Float total order is not used.

**Arithmetic/units (table exactly §8.14).** Numeric: Int stays Int when both Int (checked; overflow
`E_VALIDATION`), any Float widens; `/` on Int is truncating and `%` is remainder. Size: `±` Size
(`-` underflow `E_VALIDATION`), `/` Size→Float ratio, `* Int|Float → Size`, `/ Int|Float → Size`
(truncation/rounding to bytes; zero `E_VALIDATION`), `* Percent → Size` (symmetric); Size scaled
results round to the nearest byte. Duration: `±`, `* Int|Float`, `/ Int|Float`, `/ Duration →
Float`. Percent: `±` (range checked), `* / Int|Float`, `/ Percent → Float`. Symmetric scalar forms
(`Int/Float * Size`, `Int/Float * Duration`) are accepted as the same table rows; every other
pair is `E_TYPE` naming both operands with units. Division/remainder by zero is `E_VALIDATION`
and the message says which (`Int / Int`, `Int % Int`, `Float division`, `Size / Size`,
`Duration / Duration`, …). Unary `-` on Int (checked), Float, Duration; `!`/`not` truthiness.

**Vectors.** A List broadcasts against a scalar element-wise for arithmetic, ordering and regex
match (`sizes > 500MB`, `prices * 1.25`, `[10MB, 600MB] * 50%`); two lists operate pairwise for
those operators, and equal length is required (`E_SHAPE`, message carries both lengths and the
`E_SHAPE` spelling). `List + List` concatenates (including mixed elements; concat does not
coerce); equal-length pairwise does not apply to `+`. `List == List` is structural equality, not
a broadcast. `in` is not broadcast.

**Strings, regex, `in`, errors.** Interpolation evaluates each AST `StrPart::Expr` in the scope
and appends `to_text()`; an error inside interpolation becomes the string's error value; nested
braces are AST nesting and work. Regex literals compile at evaluation time (not in the parser or
an AST pass); an invalid pattern is `E_VALIDATION` with the literal's span. `~=`/`!~` require
`Str ~= Regex` (search semantics `is_match`; lists broadcast); anything else `E_TYPE`. `in`:
substring for `Str in Str`, semantic equality scan for element in List, `contains_key` for Str in
Map; wrong kinds `E_TYPE`. Error propagation is left-to-right: the left error wins without
evaluating the right; eager `&`/`|` evaluate both (left error still wins) and return Bool; `&&`/
`||` short-circuit (`false && …` → `false`, `true || …` → `true`) and otherwise return the
truthiness of the evaluated operand; `evaluate_expr(&Expr, &dyn Scope) -> EvalValue`, with
`EvalValue::into_result()` for callers wanting `codex_proto::CodexError`. `Scope` is `pub trait
Scope { fn get(&self, name: &str) -> Option<EvalValue>; }` with `EmptyScope`; `EnvRead` looks up
`env.<NAME>` then the bare name; an unbound identifier/env is `E_VALIDATION` with a span. Calls,
blocks, lambdas, ranges, postfix steps and pipelines are `E_VALIDATION` error values in this
layer (T112/T114), never panics.

**Regex crate justification.** Added `regex = "1"` (resolved 1.13.2; `MIT OR Apache-2.0`,
maintained under `rust-lang/regex`, no `unsafe`, no PCRE), the canonical linear-time regex engine
used across Rust; pulls `aho-corasick`, `memchr`, `regex-automata`, `regex-syntax` — all
permissively licensed.

**Tests.** New `crates/codex-lang/tests/semantics.rs`: **22 tests** — truthiness table, full
cross-type equality matrix, NaN rules, ordering, every unit-table row and refusals naming both
units, division/remainder by zero codes, vector broadcast/pairwise/shape, string concat +
interpolation incl. nested braces, regex `~=`/`!~`/invalid pattern, `in` on Str/List/Map, error
propagation/short-circuit, scope/env reads, DataValue round-trips, and proptests for equality
reflexivity/symmetry, Int/Float widening consistency, ordering transitivity, size/duration
`Display` round-trips through the literal parser, and DataValue round-trips. `crates/codex-lang`
is 76 tests; workspace **465 passed, 0 failed** (443 prior unchanged + 22 new); `cargo fmt --all --
--check` clean; `cargo clippy --workspace --all-targets -- -D warnings` clean; no `unsafe`; no
new findings from `tools/docs/check.py` (known `Q01` only). Commit on `main`; `git push origin
main` refused unattended — the researcher pushes.
