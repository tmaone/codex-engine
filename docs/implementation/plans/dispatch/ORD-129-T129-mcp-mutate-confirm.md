# ORD-129 — T129: the MCP `mutate` tool through the write gate — dry-run diff, one-shot `confirm_token`, `E_NEEDS_CONFIRM`, `expect_hash`

status: queued for the development session · milestone: M4 · refs: M4-DoR D5; spec §17.2 (`mutate`:
`path`, `op ∈ {set, append, remove, rollback}`, `value?`, `expect_hash?`, `dry_run? = false`,
`confirm_token?`; destructiveHint true, idempotentHint false; the confirmation paragraph),
§19.2 (`confirm = never | outside_roots | always`), §24 (the gate: plan, anchors, commit,
history, rollback, one re-plan on `E_CONFLICT`), §25/§19.6 (audit); ORD-116 (`set` through the
gate), ORD-110 (`commit_options`/`should_replan`), ORD-128 (identity, grants, audit)

## Goal
`mutate` is real: a granted agent writes a cell (fish/TOML/JSON value) through the existing M1/M1.5
write gate — `dry_run` returns the diff and a one-shot `confirm_token`, a confirm-required write
without a token is `E_NEEDS_CONFIRM` (nothing changes), the token is verified bound and consumed
on use, `expect_hash` gives optimistic concurrency, and every attempt is in the audit chain.

## Scope (allowed paths)
`crates/codex-mcp/**` (tools/server/session; a `mutate.rs` module), `crates/codex-mcp/tests/**`,
`crates/codex-cli/src/write.rs` only if a small pub(crate) exposure is needed (prefer calling the
existing `write.rs` helpers from `codex-mcp` via the `codex-cli` seam — decide and record; a
`codex-write`/`codex-formats` API addition is acceptable if it is the clean seam), this order
file, one line in `plans/NEXT-STEPS.md`. No `unsafe`; no `unwrap`/`expect` in library code.

## What to build

- **`mutate` tool**: inputs per §17.2; validation: `op` one of set/append/remove/rollback
  (rollback needs no `value`; set needs `value`; append/remove need a value/items — record the
  shapes: append with a list appends items, with a scalar appends one; remove with a value
  removes matching items); `path` canonical cell path, must resolve to a writable cell
  (`E_NOT_FOUND` for unknown, `E_VALIDATION` for a non-writable address like a binary or an
  unknown root); unknown op → `E_VALIDATION`.
- **Grants**: `mutate` absent from `tools/list` and refused (`E_GRANT_DENIED`) when the agent has
  `write = false` or the bridge is `--read-only`. Write inside `roots` → allowed (needs confirm
  only when `confirm = always`). Write outside `roots`: `confirm = never` → `E_GRANT_DENIED`; `confirm
  = outside_roots|always` → **needs_confirm** (below); the path containment check is the same
  symlink-safe rule T128 uses.
- **The gate path**: reuse the ORD-116 `set` machinery (`set_cell(addr, op, value, dry_run,
  break_link)` + the one re-plan on `E_CONFLICT` via `should_replan`): value from the JSON
  argument → `DataValue` (non-data → `E_VALIDATION`), `Op::Set`/`SetAppend`/`SetRemove`; the
  `rollback` op calls the existing rollback path for that address (the last commit of that path
  → the previous state); comments intact (the fish adapter), history + snapshot + state as today;
  errors keep their codes (`E_CONFLICT`, `E_MANAGED`, `E_VALIDATION` W2, …) mapped into the
  §17.3 envelope with the hint. One re-plan on `E_CONFLICT` from the commit (as the CLI).
- **`expect_hash`**: if given, it is compared with the base hash the plan was computed from; a
  mismatch → `E_CONFLICT` naming both hashes, **no write** (record what the base hash is: the
  cell's current value hash / anchor hash — define it so `resolve` can report the same value in
  its `@meta`, e.g. a `hash` field).
- **Dry run**: `dry_run = true` executes plan-only, returns the diff (the plan's before/after
  preview or plan lines — record the shape: `{plan: [...lines], base_hash, patch_hash,
  confirm_token?, needs_confirm: bool}`) and writes **no file**. When the write is
  confirm-required, the dry run also returns a **`confirm_token`**.
- **`confirm_token`** (D5): bound to `(agent_id, path, base_hash, patch_hash, expiry ≤ 10 min)`,
  one-shot, consumed on use; self-contained or state-backed (state file under
  `<state>/confirm/` 0600 — record the mechanism; it must be verifiable without a session id).
  Use: a call with `confirm_token` and `dry_run = false` verifies: agent matches, path matches,
  `base_hash` still the current base (else `E_CONFLICT`), `patch_hash` equals the recomputed plan
  for this call's arguments (a different value/op invalidates it), not expired, not used; then
  commits and consumes (a second use → refused, `E_VALIDATION`/`E_GRANT_DENIED` — record).
  A token presented without a prior dry run (unknown token) → refused.
- **Needs-confirm without a token**: `dry_run = false` and no `confirm_token` on a
  confirm-required write → **`E_NEEDS_CONFIRM`** with a structured payload naming the form
  (`path`, `op`, `base_hash`, `patch_hash`, `expires_in_s`) and the hint to call `mutate` with
  `dry_run = true` first; **nothing changes**. (If the protocol/rmcp offers the elicitation shape,
  add it; otherwise the structured error payload is the form — record.)
- **Audit**: the tool's line per attempt already exists from T128 (`op = "mutate"`,
  `base_hash`/`new_hash` where known, `result` = `ok` | `dry_run` | `error`, `code`); add the
  token id/nonce to the `warnings` or a recorded field (record).
- **Result**: `structuredContent` `{ok, path, op, base_hash, new_hash?, plan?/diff?, committed:
  bool, needs_confirm?: bool, ttlMs: 0, cacheScope: "private"}` + text mirror; on `rollback` the
  new hash is the restored value's.
- **Tests** (temp `HOME`/`CODEX_CONFIG_HOME`/`CODEX_STATE_DIR`; a fixture fish config in a temp
  root): inside roots with `confirm = never`: `set` commits (file content changes, comments
  intact, history/snapshot present), `resolve` reads the new value; `append`/`remove` on a list;
  `rollback` restores the previous value; `dry_run` returns a plan with no file change;
  `confirm = outside_roots`: a path outside roots → `dry_run` false → `E_NEEDS_CONFIRM` (file
  unchanged); `dry_run` true → diff + token; commit with the token → succeeds; the same token
  again → refused; a token used with a different value or path → refused; an expired token
  (clock injectable or expiry honoured via a testable `now` — record) → refused; a different
  agent's token → refused; `confirm = never` outside roots → `E_GRANT_DENIED`; `confirm =
  always` inside roots needs the token; `expect_hash` mismatch → `E_CONFLICT`, no write;
  `write = false` → tool absent; `--read-only` → tool absent; audit lines (dry_run, refused,
  committed) and `codex audit --verify` ok; JSON shape checks.

## Acceptance
`cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`
green (680 prior tests unchanged); no `unsafe`; no literal secret-shaped strings; `## ACK` /
`## RESULT` (base-hash definition, patch-hash definition, token mechanism + storage, needs-confirm
payload shape, value shapes for append/remove, rollback semantics, token field in audit);
commit + push `main`.

Executor: the **development** session (sequential, `main`); persona per `AGENTS.md`.
Env: host macOS arm64, cargo 1.101; repo `main` at `87c7c44` (T128) — 680 tests green;
`codex-mcp` has identity/grants/audit; `codex-cli/src/write.rs` has the gate seam from ORD-116;
`codex index`/`recall` live; CI runs ubuntu + macOS + docs.

## ACK
