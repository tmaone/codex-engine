### J.1 Invariants

| # | Invariant | Test |
|---|---|---|
| INV1 | A write whose value equals the current value produces a byte-identical file, and reports `unchanged` | property + every fixture |
| INV2 | After any `set`, re-parsing yields exactly the requested value at the cell (type-strict) | property |
| INV3 | No byte outside the patch range differs; a reparse gives the same node shapes outside it | property, token-level diff |
| INV4 | `rollback` after `set` restores the prior value and leaves a file that still parses | property |
| INV5 | Two concurrent `set`s to two keys of one file both land; neither overwrites the other's key | interleaving test with a barrier |
| INV6 | An external edit between plan and commit yields `E_CONFLICT`, file unchanged (or one re-plan, per §9.4) | injected race |
| INV7 | Paths with `..`, an absolute path, a symlink out of the root, a device node, a hardlink are each refused with `E_UNSAFE_PATH`/`E_MANAGED` and no file is opened for write | table of adversarial paths |
| INV8 | A planted secret (AWS key, PEM block, `sk-…`, `ghp_…`) appears in no index file, no audit line, no preview; a grep of the cache/state directories returns zero hits | fixture + filesystem grep |
| INV9 | `recall` with a fixed index and epoch returns identical ordering across runs and across threads | repeat-run equality |
| INV10 | `set x v` twice equals `set x v` once (idempotent commit; second is `unchanged`) | property |
| INV11 | `codex-lang` evaluation is deterministic and bounded: step, depth, heap (32 MiB) and deadline limits return `E_BUDGET` instead of diverging or OOM | property + adversarial script |
| INV12 | No plane or scope value on a `@secret` cell is ever written to a journal, snapshot, index, log or preview; precedence is a poset and `UserLogin`/`UserShell` are incomparable | planted-secret grep + precedence matrix |
| INV13 | Two contracts writing overlapping canonical `ResourceKey`s never run concurrently; no AB-BA deadlock under virtual-clock stress; no lease is released while its holder lives | scheduler stress model |
| INV14 | A three-way rollback preserves third-party hunks and its merged bytes pass `W1–W7`; `E_VERIFY` after rename never clobbers | injected race + adapter round-trip |
| INV15 | A destructive action is verified by two independent witnesses, and any effect outside the declared `EffectSignature` fails the node | fixture + fault injection |
| INV16 | A session file torn at any byte recovers by truncation to the last valid record; a digest footer at close detects tampering | truncation sweep |
| INV17 | A plan-cache hit re-validates its `PlanKey` + `GraphAnchor`; a stale anchor always re-grounds | anchor-mutation test |
| INV18 | `sys.*` has one schema and one published ID across macOS and Linux; a missing source is `unknown` with a reason, never 0 or absent | cross-platform fixture table |
