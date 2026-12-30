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
