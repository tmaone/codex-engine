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

Mode: **Principal Rust Architect / Principal AI Developer**. Scope: `crates/codex-mcp/**`, `crates/codex-cli/tests/mcp_cli.rs`, this order file, `plans/NEXT-STEPS.md`. No `unsafe`, no literal secret-shaped strings, no `unwrap`/`expect` in new library code. Decision recorded below: `codex-mcp` cannot depend on `codex-cli` (cyclic), so T129 calls `codex-write`'s public gate API directly instead of exposing `write.rs`; no `codex-write`/`codex-formats` API addition was needed.

## RESULT

- **Seam decision**: `crates/codex-mcp/src/mutate.rs` implements the tool over the public `codex-write` API (`plan_write`, `commit_plan`, `rollback_cell`, `rollback_cell_intent`, `adapter_for`, `PlanOptions`, `CommitOptions`, `StateDir`). The small config-address parse (canonical path, `~`/`$HOME` expansion, in-file `root.<rest>` cell, selector) lives in `mutate.rs`; the gate's root is the target file's parent and agent root containment is enforced by `Identity::target_allowed` (same symlink-safe rule as T128). No `codex-cli` dependency was added and `write.rs` was untouched.
- **Base hash**: `base_hash` is the full 64-hex BLAKE3 of the canonical JSON bytes of the cell's current `DataValue` (`mutate::value_hash`, the same canonical form the index uses), not the whole-file hash. `ConfigResolver::leaf_cell` now sets `Facet::Hash` from this value hash (instead of the possibly stale index node hash), so `resolve` `@meta.hash` reports the same value as `base_hash` before and after a write. `expect_hash` is compared case-insensitively against this base hash.
- **Patch hash**: `patch_hash` is the full 64-hex BLAKE3 of canonical JSON `{path, op, base_hash, new_hash, replacement, result_hash}` where `replacement` is `patch.replacement` and `result_hash` is the plan's resulting whole-file BLAKE3. It is deterministic for the same canonical path, op, arguments, base and plan, so changing the value, op or path invalidates the token; `expect_hash` mismatch and token base mismatch are `E_CONFLICT`.
- **Confirm token mechanism + storage**: state-backed JSON at `<state>/confirm/<token>.json` (dir 0700, file 0600) with `{version, id, agent_id, path, base_hash, patch_hash, created_at, expires_at}`; token is 32-byte hex generated from `/dev/urandom` via `agents::generate_token_hex`. TTL is 600 s (`expires_at = now + 600`); `expires_in_s` is 600 in dry-run/E_NEEDS_CONFIRM. Verification checks hex shape, existence, agent id, canonical path, expiry (`now >= expires_at`), base hash (mismatch → `E_CONFLICT` naming both), and patch hash; consumption is an atomic rename to `<token>.used` under a process mutex before commit, so the token is one-shot and needs no session id. Unknown, malformed, used, expired, wrong-agent, wrong-path or wrong-argument tokens are refused with `E_GRANT_DENIED` (hint: dry-run first). Clock is injectable with `Server::with_now_unix` for deterministic expiry tests; CLI uses wall clock and the expiry is stored in the token record.
- **Needs-confirm payload**: structured error `code = E_NEEDS_CONFIRM`, message, hint ("call mutate with `dry_run: true` first…; nothing was written"), plus top-level `path`, `op`, `base_hash`, `patch_hash`, `expires_in_s` (600), `needs_confirm: true`; no target file write. The stateless rmcp bridge has no session elicitation here, so the structured error payload is the recorded form. `dry_run: true` on a confirm-required write returns `needs_confirm: true`, `plan` lines, `confirm_token`, `expires_in_s`, `base_hash`, `patch_hash`, `committed: false` and writes no target file.
- **Value shapes for append/remove**: JSON argument → `DataValue` (invalid tagged data → `E_VALIDATION`). `set` → `Op::Set`; `append` scalar → `Op::SetAppend` (one item), `append` list → items appended in order (a one-item list uses `SetAppend`; a multi-item list is folded into one `Op::Set` of the resulting list with existing-item de-duplication); `remove` scalar → `Op::SetRemove`, `remove` list → all matching items removed (one item uses `SetRemove`, multiple items folded into `Op::Set` for lists, or string keys for maps); empty lists are `E_VALIDATION`; gate W2 type errors (e.g. a scalar for a fish list cell) keep `E_VALIDATION` with the gate message.
- **Rollback semantics**: `rollback` takes no `value`; it plans with `rollback_cell_intent(target, steps=1)` and commits with `rollback_cell(target, 1)`, restoring the previous state of the last commit for that cell path through the existing history/snapshot/state path; dry-run returns the intent plan; `new_hash` is the restored cell value's hash. Other ops read the resulting value from the plan/committed file to compute `new_hash`.
- **Grant/policy rules**: `write = false`, unknown agent and `--read-only` deny before planning/commit (`E_GRANT_DENIED`, tool absent from `tools/list` as T128); `confirm = never` inside roots commits without a token, outside roots → `E_GRANT_DENIED`; `confirm = outside_roots` inside roots commits without a token, outside roots → needs confirm; `confirm = always` needs confirm inside and outside roots. A token presented on any call is verified and consumed; a commit that is confirm-required without a token returns `E_NEEDS_CONFIRM`.
- **Errors and re-plan**: unknown cell → `E_NOT_FOUND` (adapter anchor-gone mapped); non-config/unknown root → `E_VALIDATION`; unknown op/missing value/bad argument types → `E_VALIDATION`; `expect_hash` mismatch → `E_CONFLICT` naming expected and current base hashes, no write; token base mismatch → `E_CONFLICT`; other token failures → `E_GRANT_DENIED`; gate errors keep their codes (`E_CONFLICT`, `E_MANAGED`, W2 `E_VALIDATION`, …) with hints. Direct unbound commits retry once on `E_CONFLICT` (ORD-110 `should_replan`, skipping `overwritten_by_other`); commits bound by `expect_hash` or a confirm token do not re-plan past a changed base.
- **Audit**: `audit_attempt` now carries `base_hash`/`new_hash` from the result (or error payload), sets `result = dry_run` when the structured result has `dry_run: true`, otherwise `ok`/`error`, and passes the token id as `warnings: ["confirm_token=<token>"]` on the dry run that issued it and the commit that consumed it; `append_call_full` is the public helper (`append_call` retained with null hashes). `status` and `jobs` remain excluded as in T128; every `mutate` attempt (validation, refused, dry-run, commit) is one chain line; `codex audit --verify` passes.
- **Tests**: new `crates/codex-mcp/tests/mutate.rs` (5 tests: set/append/remove/rollback with comments/history/snapshots/resolve hash, dry-run no-write plan, E_NEEDS_CONFIRM + dry-run token + one-shot/argument/agent binding, expired token/confirm never/confirm always/expect_hash, validation + audit chain/token warning), one new `mcp_cli.rs` stdio test (dry-run token → commit → `codex audit --verify` ok); T128 auth tests updated for T129 behavior (`mutate` writer now `E_NEEDS_CONFIRM`, fish value as list) and unsupported-tool test now uses `jobs`. `cargo fmt --all -- --check` clean, `cargo clippy --workspace --all-targets -- -D warnings` clean, `cargo test --workspace` **686 passed / 0 failed** (680 prior + 6 new; no prior test removed). No `unsafe`, no literal secret-shaped strings, no `unwrap`/`expect` in new library code. Docs: `tools/docs/build.py`/`check.py` not rerun because no spec/record files were edited (only dispatch/plans); baseline remains records 813 / Q01 only.
- **Commit**: see the repository commit following this result (`feat(mcp): add mutate through the write gate with confirm tokens and expect_hash (T129)`); push `origin main` remains blocked by the unattended remote-write guard and is reported to the user.
