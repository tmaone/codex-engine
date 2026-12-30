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
