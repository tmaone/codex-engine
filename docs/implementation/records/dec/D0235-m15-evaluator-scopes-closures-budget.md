---
id: "D235"
type: "dec"
title: "M1.5 evaluator: Rc<RefCell<Env>> scope chain, closures snapshot by value, let/fn/for/while yield null, block/if/match values, arity E_TYPE; EvalBudget defaults (steps 10M, depth 64, heap 32 MiB, deadline every 256 steps)"
status: "agreed"
defined_in: "§8.3"
reason: "M1.5-RESULTS.md (ORD-112)"
refs: ["8.3", "8.4", "J.1"]
---

T112 built the statement evaluator (`eval.rs`, `budget.rs`). A lexical environment is a chain of `Rc<RefCell<Env>>` frames; `let`/params append, `name = expr` updates the nearest binding (local only — `set`, `+=`/`-=` and non-identifier targets are `E_VALIDATION` until T116). Closures and lambdas capture a flattened snapshot of visible bindings by value (§8.3), so later outer assignment does not change them and there is no `Rc` cycle; a call rehydrates the snapshot and binds the closure's own name for recursion. `let`, `fn`, `for`, `while` yield `null`; a block's value is its last statement (`if`/`match` yield the branch/arm value). Arity mismatch is `E_TYPE` with the signature; `for` over a Map iterates keys in insertion order; unresolved names are `EvalErrorCode::NotFound` (`E_NOT_FOUND`). `&`/`|` are eager (left error wins, sibling not evaluated), `&&`/`||` short-circuit. Postfix `.name` reads a Map field, `.name(args)` calls a closure stored there; non-Map postfix says builtins arrive in T114. `EvalBudget { max_steps = 10_000_000, max_depth = 64, max_heap_bytes = 32 MiB, deadline: Option<Instant> }` — depth 64 rather than 128 because 128 nested calls overflowed the 2 MiB debug test-thread stack; heap charged with `checked_add` before allocating; deadline checked every 256 steps; exceeding any limit yields `E_BUDGET` naming the limit; INV11 adversarial tests (recursion, `while true`, heap bombs, deadline) pass.
