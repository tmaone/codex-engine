# ORD-112 — T112: statements, closures, pipelines, and `EvalBudget` (INV11)

status: queued for the development session · milestone: M1.5 · refs: M1.5-DoR D3; spec §8.1–8.4
(blocks, functions, pipelines, postfix application), §8.8 (`EvalBudget` round-14 C87-16), §8.3
(bool chains, truthiness), §J.1 INV11; ORD-111 RESULT (EvalValue, Scope, `EvalErrorCode`, regex)

## Goal
The statement/control-flow half of the evaluator on top of T111's value layer: `let`, `fn`
(closures, defaults), `if/else`, `for`, `while`, `match`, blocks as values, lambdas, pipelines
`|>`/`->`, postfix application, eager vs short-circuit booleans, recursion, and the **`EvalBudget`
enforced on every allocation and loop back-edge** (`E_BUDGET`, never OOM/hang). No builtins
(`sum`, `sort` … T114), no `fn.user.*` registry (T113), no `set` writes (T116), no `codex run`.

## Scope (allowed paths)
`crates/codex-lang/**`, this order file, one line in `plans/NEXT-STEPS.md`. No new dependency
expected (T111 added `regex`).

## What to build

- **Evaluator core** (`crates/codex-lang/src/eval.rs`): a `Scope` chain (lexical environment:
  bindings from `let`/params/`for`/`match`; closures capture the environment — decide by
  reference-counted chain or ordered map snapshot and record; the T111 `Scope` trait is the
  lookup side).
  - `let name = expr` binds (re-binding shadows; record), value of a `let` statement = null or the
    value? (decide: a block's value is its last **expression** statement — record);
  - `fn name(params) { … }` binds a closure; default parameter values evaluated at call time in
    the callee scope; arity mismatch → `E_TYPE`/`E_VALIDATION` (record; hint the signature);
    recursion: self-name in scope; **depth cap** from the budget;
  - `if cond { … } else { … }` / `else if`; `for ident in expr { … }` iterates a List (or Map keys?
    record; a non-iterable → `E_TYPE`); `while cond { … }`; `match expr { pattern => … }` with
    literal / ident binding / `_` / `_ if guard` patterns, first match wins, no match → `E_TYPE`
    ("no match arm");
  - **blocks as values**: last expression is the value; empty block → `null`;
  - **lambdas/closures**: `x => expr`, `(a, b) => expr`; closures callable as values;
  - **calls**: `f(args)` (closure or lambda); `a |> f` ≡ `f(a)`; `a |> f(x)` ≡ `f(a, x)`; postfix
    `.name` / `.name(args)` on a Map containing a closure? Builtins are T114 — for now a postfix
    call on a non-closure returns `E_TYPE`/`E_NOT_FOUND` with a clear "builtins arrive in T114"
    message? No — do not fake builtins; unresolved names → `EvalValue::Error{ NotFound }`;
  - **booleans**: `&`/`|` eager (both operands evaluated, pure only; an execution there is
    `E_TYPE` — there are no executions yet; if an eager operand errors the sibling is **not**
    evaluated and the error propagates), `&&`/`||` short-circuit (right not evaluated when
    skipped; result is the truthiness of the last evaluated operand, `false` when skipped);
  - **errors as values**: a failing expression returns `EvalValue::Error`; statements propagate and
    stop the program; `evaluate_program(&Program, &mut Ctx) -> ProgramOutcome { value, error? }`
    (API: the top level returns the final value, an uncaught error carries code + span);
  - `match`/`if`/`for`/`while` bodies reached through blocks evaluate in their own scope for
    `let`; outer bindings visible (lexical).
- **`EvalBudget`** (`budget.rs`): `EvalBudget { max_steps, max_depth, max_heap_bytes: 32 MiB,
  deadline: Option<Instant> }` with documented defaults (suggest `max_steps = 10_000_000`,
  `max_depth = 128`, `deadline = None`; record); **checked on every allocation** (charge the
  estimated footprint of strings/lists/maps/closures before allocating — document the accounting
  table: Str len, List 24 B/elem + payload, Map entry cost, closure size; approximations are
  fine, documented) **and on every loop back-edge and call** (steps) and on recursion (depth);
  exceeding → `EvalValue::Error{ Budget }` (never a panic, never OOM — allocation sizes computed
  in checked arithmetic before reserving); the deadline checked every N steps (N = 256, record)
  with a monotonic clock — deterministic result when `deadline = None` (INV11's determinism half).
- **Tests** (`crates/codex-lang/tests/eval.rs` + unit tests):
  - control flow: `let`, shadowing, `if/else if/else`, `for` over lists, `while` countdown,
    `match` (literal, ident, `_`, guard, no-match error), blocks as values, nested scopes;
  - functions: defaults, recursion (`factorial`), closures capturing outer bindings, a closure
    returned from a block, arity errors, wrong-type args; pipelines `a |> f`, `a |> f(x)` ≡ `f(a, x)`
    and left-associativity; lambda calls;
  - booleans: `false && (1/0)` returns false (right not evaluated), `true || (1/0)` true,
    `true && 1` truthiness result, `&`/`|` evaluate both, eager operand error propagates without
    evaluating the sibling; truthiness combinations;
  - **INV11 adversarial**: unbounded recursion `fn f() { f() }` → `E_BUDGET` (depth), infinite
    `while true {}` → `E_BUDGET` (steps), step bomb `for i in [1,2,3] { … }` nested → `E_BUDGET`,
    heap bomb (doubling list `xs = xs + xs` in a loop) → `E_BUDGET` before an allocation, tiny
    deadline (e.g. 5 ms with a long loop) → deadline `E_BUDGET` (mark this test to avoid flakiness:
    generous loop, deadline 20 ms; if the machine is too fast, use a larger loop), determinism:
    same program twice with the same budget → identical value/error;
  - sub-second runtime for the normal tests; the budget defaults let a modest program finish.
- **Doc comments** on the public API; no `unwrap`/`expect` in library code; no `unsafe`.

## Acceptance
`cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`
green (465 prior tests unchanged); INV11 tests stable (run them 10× locally); append `## ACK` /
`## RESULT` (decisions: scope/closures representation, `let`/block value rule, arity error code,
`for` over a Map, budget defaults + accounting table, deadline check interval, postfix-call
placeholder behaviour); commit + push `main`.

Executor: the **development** session (sequential, `main`); persona per `AGENTS.md`.
Env: host macOS arm64, cargo 1.101; repo `main` at `d2b2b6a` (T111) — 465 tests green; CI runs
ubuntu + macOS + docs; `codex-lang` has parser/AST/writer + `EvalValue`/semantics (`value.rs`,
`semantics.rs`) and the `Scope` trait.

## ACK

Mode: **Principal Rust Architect** — evaluator control flow, closures, and INV11 budgeting. Goal:
`eval.rs` statement/expression evaluator + `budget.rs` `EvalBudget` over T111's value layer, with
tests covering control flow, functions, pipelines, booleans, errors and adversarial budgets. Out
of scope: builtins (T114), `fn.user.*` (T113), `set`/cell writes (T116), `codex run`, other crates.

## RESULT

**Environment and closure representation (decided).** A lexical environment is a chain of mutable
frames `Rc<RefCell<Env>>` (each frame a `Vec<(String, EvalValue)>` binding list plus parent).
Blocks, loop iterations and match arms push a child frame; `let`/params append to the current
frame; `name = expr` updates the nearest existing binding in the chain (needed for `while`
countdowns and the heap-bomb loop). This is **local binding assignment only**: `set` cell writes,
compound `+=`/`-=` and non-identifier targets are `E_VALIDATION` ("T116"). Closures and lambdas
capture a **flattened snapshot of visible bindings by value** (`Rc<Vec<(String, EvalValue)>>`),
so later assignment to an outer binding does not change a closure (§8.3 capture by value) and
there is no `Rc` cycle. A call rehydrates the snapshot into a fresh call frame, binds the
closure's own name to itself (recursion `fn f() { f() }` works without a cycle, including
`factorial`/`fib`), binds parameters, evaluates defaults at call time in the callee scope after
earlier parameters, and runs the body. Lambda calls, closure values stored in maps, and
`a |> f` / `a |> f(x)` all go through the same call path.

**`let` / block value rule (decided).** `let`, `fn`, `for`, `while` yield `null`; a block's value
is the value of its **last statement**: an expression statement yields its value, `if` yields the
selected branch's value (an `else if` recurses), `match` yields the selected arm's value, and an
empty block yields `null`. Blocks are their own scope; nested scopes see outer bindings; inner
bindings do not escape. Statements stop at the first `EvalValue::Error` and propagate it to the
program; `evaluate_program` returns `ProgramOutcome { value, error }` (`value = Null` and
`error = Some(EvalError { code, message, span })` on an uncaught error); `evaluate_expr_in` and
`Ctx::with_budget` are public for T112 callers/tests.

**Arity and types (decided).** Arity mismatch is `E_TYPE` with the signature in the message
(`f(a, b = …)` form), checked before evaluating the arguments; missing required/extra arguments
both fail; defaults are evaluated at call time after earlier params are bound. Calling a
non-closure is `E_TYPE` (`not callable`). Unresolved identifiers/functions are `E_NOT_FOUND`
(new `EvalErrorCode::NotFound`, wire `E_NOT_FOUND`; `Budget` similarly added and both map to the
native `codex_proto::ErrorCode`). A wrong-type argument surfaces as the operator's `E_TYPE` in the
callee.

**`for` over a Map (decided).** `for x in List` iterates elements; `for x in Map` iterates the
keys as `Str` in insertion order (`{a:1,b:2}` → `a`, `b`); any other iterable (Int, Str, …) is
`E_TYPE` ("`for` expects a List or Map"). Loop bodies are child scopes each iteration; each
iteration charges a step (loop back-edge).

**Booleans (verified).** `&`/`|` are eager: both operands evaluate, the left error wins and stops
evaluation of the right (the sibling is not evaluated — tests `(1 % 0) & (1 / 0)` yields remainder
by zero, `true & (1 / 0)` division by zero), result is Bool. `&&`/`||` short-circuit:
`false && …` is `false` and `true || …` is `true` without evaluating the right; otherwise the
result is the truthiness of the evaluated right operand (`true && 1` → Bool(true), `false || 0` →
Bool(false)).

**Postfix/builtins placeholder (decided — no builtins faked).** `.name` on a Map reads the field
(missing → `E_NOT_FOUND`); `.name(args)` on a Map calls a closure stored at `name`; a non-closure
field is `E_TYPE` ("not callable …; builtins arrive in T114"). `.name`/`.name(args)` on a non-Map
is `E_TYPE` naming the kind and saying builtins arrive in T114. `.(args)` calls a callable base,
otherwise `E_TYPE`; `[i]` indexes a List with a non-negative Int (`E_NOT_FOUND` out of range) or
a Map with a Str key; facets/actions/overlays are `E_VALIDATION` (T114/T116); `|>` requires a
callable on the right; unknown `f(…)` is `E_NOT_FOUND`. No `sum`/`sort`/`match` verb is
implemented in T112.

**`EvalBudget` (decided, `budget.rs`).** `EvalBudget { max_steps, max_depth, max_heap_bytes,
deadline }`: defaults **`max_steps = 10_000_000`**, **`max_depth = 64`** (deviation from the
suggested 128: in the debug test profile 128 nested calls overflowed the 2 MiB test-thread stack
in the recursive `fn f() { f() }` test; 64 passes comfortably and was verified 10×; recorded
here), **`max_heap_bytes = 32 MiB`**, **`deadline = None`**; deadline checked every
**256 steps** (`DEADLINE_CHECK_INTERVAL`, `Instant::now()` monotonic); `deadline = None` is fully
deterministic. Exceeding any limit yields `EvalValue::Error` with `EvalErrorCode::Budget` and the
spans attached; the message names the limit (`steps`, `recursion depth`, `heap`, `deadline`).
Steps are charged on statements, expressions, every call, and every loop iteration/back-edge;
depth is entered/left on every call; heap is checked with `checked_add` before allocating and is
**cumulative** (charged allocations are not refunded — deterministic and stops growth bombs even
when the old binding is dropped). Accounting table (approximate, documented in
`estimate_heap`/RESULT): scalars 16 B; `Str` 24 + len; `Regex` 32 + pattern + flags; `List` 24 +
Σ(16 + element estimate); `Map` 24 + Σ(24 + key len + value estimate); `CellPath`/`Opaque` 24 +
len; `Closure` 64; `Error` 32 + message len. Charged before allocation: list literal 24/elem, map
literal 40/entry, string literal/interpolation 24+len per part, args 24+flag len, env binding
64+name len, closure creation 64+24/param + captured snapshot estimate, call-frame snapshot
rehydration estimate, string concatenation 24+len+len, list concatenation 24+Σ(16+estimate),
vector result lists 24/len, regex literal 64+pattern. Defaults let modest programs finish
(`fact(10)` and `fib(8)` asserted under default budget).

**INV11 tests (all in `crates/codex-lang/tests/eval.rs`, 19 tests, run 10× locally green).**
Control flow (`let` shadowing, blocks/nested scopes, `if/else if/else`, `for` lists/maps/non-
iterable, `while` countdown, `match` literal/ident/`_`/guard/no-match error), functions (defaults,
recursion factorial, capture-by-value, closure returned from block, arity/type errors), pipelines
and lambdas (`a |> f`, `a |> f(x) == f(a, x)`, left-associativity, `5 |> (x => …)`), postfix
placeholders, booleans, errors/spans/stopping, budget defaults and accounting, adversarial budgets
(unbounded recursion → depth `E_BUDGET`, infinite `while true {}` → steps `E_BUDGET`, nested loop
step bomb → steps `E_BUDGET`, heap bomb `xs = xs + xs` in a loop → heap `E_BUDGET` while heap
accounted ≤ cap, 20 ms deadline loop → deadline `E_BUDGET`), determinism (same program + budget
twice → identical outcome for value and error; `fib(8)` = 21), and unsupported constructs return
error values rather than panicking.

**Gates.** New files `src/budget.rs`, `src/eval.rs`, `tests/eval.rs`; `value.rs`/`semantics.rs`
extended with `Closure`, `EvalErrorCode::{NotFound, Budget}`, and shared `pub(crate)` operator
helpers. `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -- -D
warnings` clean; `cargo test --workspace` **484 passed, 0 failed** (465 prior unchanged + 19 new);
`crates/codex-lang` 95 tests; no new dependency; no `unsafe`; library code has no `unwrap`/`expect`.
`tools/docs/check.py` shows only the known `Q01` finding. Commit on `main`; `git push origin
main` refused unattended — the researcher pushes.
