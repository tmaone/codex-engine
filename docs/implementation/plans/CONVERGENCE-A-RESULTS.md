# Convergence A — sign-off (2026-12-31)

**Status:** closed · **Order:** ORD-166 (T170) · **Tests:** 1119 passing · **Exit:**
`tests/CONVERGENCE-A-EXIT.md` · **Decisions:** D0304 (feature commit `4bf8e59`)

## What landed
- `codex-formats`: `impl Adapter for ZshAdapter`/`BashAdapter` + `EnvAdapter` (`/etc/environment`,
  `environment.d/*.conf`), shared Adapter write path (`plan_adapter_write` →
  `commit_adapter_write`: root containment `E_UNSAFE_PATH`, base-hash CAS `E_CONFLICT`, atomic).
- `codex-proto`: 10 intent facets (text, actors, goal, objects, constraints, success, plan,
  state, report, confidence); `codex-intent` sets them on the intent cell (`@goal` etc. resolve).
- `codex-lang`: `intent.plan(s)` / `intent.run(id)` / `intent.verify(id)` builtins
  (`intent.run` refused without the write grant).
- `codex-intent`: on-demand runner layer in the ensure chain (`present → on-demand →
  package-manager → cannot`; `nix run`/`uvx`/`npx` named); `lease.rs` write-set leases (TTL
  120 s, monotonic fencing token) acquired/released by `Engine::run`, collision → `E_BUSY` +
  `blocked_by`.
- `codex-cli`: `shell.zsh.config.*`/`shell.bash.config.*` views, adapter write path via
  `codex set`, `--allow-outside-state` for ENV surfaces.
- Tests: 5 `codex-intent/tests/convergence_a.rs`, 3 `codex-lang/tests/intent_builtins.rs`,
  5 `codex-cli/tests/convergence_a.rs` — **1119 passed / 0 failed** (1106 + 13); fmt/clippy clean.

## Deviations / carried
`codex-write::select::all()` still registers json/toml/fish only (zsh/bash/env go through the
shared `codex_formats` Adapter write path; no `.codex-state` history entry for them); the lease
table is process-wide (cross-process leases = the daemon arbiter, carried); on-demand runners are
planned, not executed; intent ids are uuidv7 (`intent."<id>"`).

## Next
ORD-167 (T171): convergence B.
