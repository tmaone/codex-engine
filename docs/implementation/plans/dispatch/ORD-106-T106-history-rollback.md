# ORD-106 — T106: history, `@prev`, and rollback (re-application + three-way file restore)

status: queued for the development session · milestone: M1 · refs: M1-DoR D7 + T106; spec §24.6
(history, rollback, round-14 three-way), §24.1 (`rollback path`), §24.4 W1–W7, §24.5 steps 1–9,
D20 (rollback is re-application, not byte reversion), §J.1 INV4

## Goal
On top of `plan_write`/`commit_plan` (T104/T105): read a cell's **history** from the per-file
history log + snapshots (`@history`, `@prev` — ring depth 8 in memory, older on demand),
`rollback <cell>` as a **re-application intent** planned against the current content (D20), and
`rollback --file <path>@<hash>` as a **three-way restore** through the same validation + commit
sequence. No CLI verbs yet (T107).

## Scope (allowed paths)
`crates/codex-write/**`, root `Cargo.toml` / `Cargo.lock`, this order file, one line in
`plans/NEXT-STEPS.md`. `codex-formats` / `codex-proto` read-only. Allowed new dependency:
`diffy = "0.5"` (pure-Rust diff/merge, active: 0.5.2 2026-08-31) — or a hand-written line-based
diff3; justify the choice in RESULT.

## What to build (M1-DoR D7)

- **History read (`history.rs`)**:
  - `HistoryEntry { epoch: u64, old_hash: [u8; 32], new_hash: [u8; 32], op: String, agent: String,
    ts: u64, value: Option<DataValue>, prev: Option<DataValue> }` — built from the
    `state/history/<key>.jsonl` lines T105 writes + `state/snapshots/<hash>` bytes + the adapter
    for the file (`codex-formats`): parse the snapshot, read the cell's value in `new_bytes`
    (`value`) and in `old_bytes` (`prev`), `None` where the cell is absent or the snapshot does
    not parse under the adapter.
  - `history(file, cell, opts) -> Result<Vec<HistoryEntry>, CodexError>` — newest first; **ring
    depth 8 in memory** (a cache keyed by `(file, cell)`, `VecDeque`); older entries read on
    demand from the log + snapshots (no fixed limit on the disk read; the ring is the display
    default).
  - `prev(file, cell, steps: u32, opts) -> Result<Option<DataValue>, CodexError>` — `@prev`:
    `steps = 1` is the value this cell had before the most recent commit that touched it (i.e.
    the `prev` of the newest entry whose `value` differs / the value in the old snapshot);
    `steps = n` walks n entries back; no history → `Ok(None)` (the facet renders as a reason, not
    an error — T107 decides the surface).
  - `commits_for(file, opts)` / `snapshots_for` if useful for the CLI list; keep the API small.
- **`rollback_cell(target, steps, opts)`** (D20, `rollback path`):
  - read the history for the cell; no entry → `E_NOT_FOUND` with hint "no previous value for
    `<cell>` in `<file>`" (record the code choice);
  - take the previous value (`prev(..., steps)`), build `Op::Set` with it and run the **full gate**
    (`plan_write` against the current file bytes — re-application: the old value is re-planned in
    the file as it is now, comments and all) then `commit_plan` with `op = "rollback"`;
  - if the old value no longer fits the current shape (type conflict, anchor gone, adapter refuses
    the re-application) → `E_CONFLICT` (or the adapter's `E_VALIDATION`) naming the reason, file
    untouched; `E_CONFLICT` from the gate (file moved) is surfaced like any other commit conflict.
- **`rollback_file(file, hash, opts)`** (`rollback --file path@hash`, §24.6 round-14):
  - resolve `hash` (64-hex or 16-hex prefix; ambiguous prefix → `E_AMBIGUOUS` with candidates) to
    a history entry: match an entry's `old_hash` (restore to that snapshot) or its `new_hash`
    (revert that commit → restore its `old_hash`); no entry → `E_NOT_FOUND` with the snapshots
    present for the file;
  - inputs: `ancestor = snapshot(entry.new_hash)` (the **post-commit** bytes of the write we are
    reverting), `ours = snapshot(entry.old_hash)` (the pre-commit bytes), `theirs = disk_now`
    (read under the lock or before plan; CAS at commit catches a later change);
  - merge with `merge3(ancestor, ours, theirs)`: (a) clean merge → `merged`; (b) hunk conflict →
    `E_CONFLICT` whose message/hint shows the conflicting hunk (both sides + context, ≤ 14 lines);
    (c) clean merge that does not re-parse through the adapter → `E_VALIDATION` with the adapter's
    span (structural corruption even without a text conflict, per §24.6);
  - W5/W6/W4 on the merged bytes; then commit through the §24.5 sequence: a `CommitRequest {
    file, base_hash: blake3(disk_now), result_hash: blake3(merged), new_bytes: merged, op:
    "rollback", cell: None }` API — factor `commit_plan` so it takes that request (the `WritePlan`
    converts into one), so the lock/CAS/temp/metadata/durability/snapshot/rename/verify path is
    the same code; epoch + history record as usual;
  - if `theirs` already equals `ours` (nothing of ours left to revert) → `CommitOutcome::Unchanged`
    semantics / `E_CONFLICT`? decide and record (recommended: `Unchanged` when merged ==
    theirs; a message says there is nothing to revert).
  - Side effects are not undone — a doc comment states it; the CLI help text is T107's.
- **Tests** (`crates/codex-write/tests/history.rs`; temp state dir):
  - three commits on one fish file (golden config): `history` newest first with values from the
    snapshots; `prev(steps=1/2/3)`; ring depth 8 (commit 10 times with distinct values →
    `history` still shows 10 from disk, the in-memory ring holds the newest 8 — test the cap via
    the API that exposes it); `prev` on a cell never touched → `None`;
  - **INV4 (fish, toml, json)**: `set` then `rollback_cell` → prior value back, file parses,
    every comment/untouched byte intact (byte golden), history shows `op = "rollback"`, epoch
    incremented; rollback twice walks back two values; rollback with no history → `E_NOT_FOUND`;
    rollback after an external third-party edit that keeps the anchor valid → re-applied cleanly;
    rollback whose re-application no longer fits (e.g. cell type changed by a later commit) →
    `E_CONFLICT`/`E_VALIDATION`, file untouched;
  - **three-way restore**: commit A (ours), external edit by a "third party" in another line, then
    `rollback_file(old_hash)` → the third-party hunk **kept**, our change reverted, bytes pinned;
    hash accepted as the `new_hash` too (reverts the commit); prefix resolution + ambiguous prefix
    → `E_AMBIGUOUS`; unknown hash → `E_NOT_FOUND`;
  - **hunk conflict**: third party edits the same line we changed → `E_CONFLICT` with the hunk
    shown, file untouched, lock released, no temp; **structural corruption**: a merge that is
    clean textually but produces bytes the adapter refuses (craft with a multi-line JSON object
    where a line removal leaves, e.g., a dangling comma or a fish `end` mismatch) →
    `E_VALIDATION` with span; if such a case turns out not constructible, say so in RESULT;
  - nothing-to-revert: `disk_now == ours` → documented outcome;
  - the shared commit path is really shared: rollback's commit leaves snapshots/epoch/history/
    verify identical in shape to a normal `set`.

## Acceptance
`cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`
green (334 prior tests unchanged); no new `unsafe`; `python3 tools/docs/check.py` no new findings;
append `## ACK` / `## RESULT` (decisions: history/prev semantics + ring, rollback codes, hash
resolution, merge crate/algorithm, `CommitRequest` factoring, nothing-to-revert outcome); commit +
push `main` (the researcher pushes if refused unattended).

Executor: the **development** session, working sequentially in the main checkout on branch `main`;
persona per repo `AGENTS.md` (name your principal mode(s) first line); commit + push `main`.
Kanban is the ledger only; the researcher verifies and folds.

Env: host macOS arm64, cargo 1.101; ultra GPU job running (do not touch); Lima VMs stopped; repo
`main` at `34bcd5c` (T105) — 334 tests green; `codex-write` has `plan_write`, `commit_plan`,
`state.rs` (`StateDir`, snapshots, history jsonl, epoch), `sys.rs` (macOS wrappers).

## ACK
