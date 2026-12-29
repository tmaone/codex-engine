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

Mode: **Principal Rust Architect** (Principal Data Scientist for the history/prev semantics). ACK delivered 2026-12-29 by the development session.

- In scope: `crates/codex-write/**`, root `Cargo.toml` / `Cargo.lock`, this order file, one line in
  `plans/NEXT-STEPS.md`.
- Out of scope and untouched: `codex-formats`, `codex-proto`.
- New dep (allowed list only): `diffy = "0.5"` (0.5.2) — pure-Rust diff3/merge; no hand-written
  diff3.

## RESULT

Mode: **Principal Rust Architect** (Principal Data Scientist for history semantics). New modules
`src/history.rs` (`HistoryEntry`, `CommitLogEntry`, `RING_DEPTH = 8`, `history`, `prev`,
`ring_history`, `commits_for`), `src/rollback.rs` (`rollback_cell`, `rollback_file`, the diff3
merge and W1–W7 re-validation); `commit.rs` factored to `CommitRequest { file, base_hash,
result_hash, new_bytes, op, cell, meta }` + `commit_request` (`commit_plan` converts its plan and
delegates). `tests/history.rs` 13 tests + 3 unit tests (hex, hunk bounds, diff3 clean) = **16 new,
350 green** (334 prior unchanged); fmt/clippy clean; no new `unsafe`; docs only `Q01`.

### Decisions (as requested)
1. **History / `@prev` semantics + ring** — `commits_for(file)` reads the whole
   `state/history/<key>.jsonl` newest first (no cap; corrupt line → `E_VALIDATION` with the line
   number). `history(file, cell)` parses every entry's old and new snapshot with the file's adapter
   (`adapter_for` on the extension, probe = newest snapshot or disk) and records the cell's value
   via its selector (`None` when the cell is absent or the snapshot does not parse); **only entries
   that touched the cell** (`prev != value`) are returned, newest first. `prev(file, cell, steps)`
   = `history[steps-1].prev` (`steps` clamped to ≥ 1; no history → `Ok(None)`, never an error).
   Ring: a process-wide `Mutex<HashMap<(canonical file, cell string), VecDeque<HistoryEntry>>>`
   capped at 8 newest entries, refreshed by each `history` call; `ring_history(file, cell)` exposes
   it (10 commits → `history` returns 10, `ring_history` returns the newest 8; tested).
2. **Rollback codes** — `rollback_cell` with no touching commit / steps past the history / the
   previous value is `None` (the cell did not exist before that epoch) → `E_NOT_FOUND`, hint "no
   previous value for `<cell>` in `<file>`" + the touching-commit count (or "did not exist before
   epoch N"). A re-application the gate refuses: `E_VALIDATION` passes through unchanged (type
   strictness: the gate's "declared type" W2 refusal); `E_ANCHOR_GONE` / `E_NOT_FOUND` /
   `E_TYPE` from the gate become `E_CONFLICT` ("rollback cannot re-apply the value … to the file's
   current shape") with the original message and span; other gate errors (unreadable, format,
   managed) pass through. The re-application is planned with `PlanOptions::new(file.parent())` —
   the file's own directory is the root, so containment is trivially satisfied and the §24.8 table
   still applies; it is committed as `CommitRequest::from_plan(&plan, "rollback")` (op recorded
   `"rollback"`, cell recorded in the request but not in the history line, whose shape stays the
   T105 one). A re-application identical to the current bytes → `CommitOutcome::Unchanged`.
3. **Hash resolution** — input is trimmed and lowercased; must be 1–64 hex digits else
   `E_VALIDATION`. A matching entry is one whose `old_hash` **or** `new_hash` equals (64-hex) /
   starts with (shorter) the handle — either way the merge reverts that entry: `ancestor` =
   `snapshot(new_hash)` (post-commit), `ours` = `snapshot(old_hash)` (pre-commit, the bytes we want
   back), `theirs` = disk now. A full 64-hex takes the newest matching entry (an exact snapshot
   identity; no ambiguity); a shorter prefix that matches more than one entry → `E_AMBIGUOUS` with
   up to 5 candidates formatted `epoch N: old <16> new <16>`. No match / empty history / a
   referenced snapshot missing → `E_NOT_FOUND`; the hint lists the file's history snapshots
   (`snapshots in the history of <file>: epoch N: old <16> new <16>; …`; a file with no history
   says so).
4. **Merge crate / algorithm** — `diffy = "0.5"` (0.5.2, pure Rust, active) — `diffy::merge(ancestor,
   ours, theirs)` returns either the merged string or the marker-annotated conflict text; a hunk
   conflict is `E_CONFLICT` whose hint shows the first hunk: 2 context lines either side, the
   `<<<<<<<`/`=======`/`>>>>>>>` markers, at most 2 lines of each side (rest summarized "… (ours
   trimmed: 2 of N lines)"), ≤ 14 lines. No hand-written diff3. After a clean merge the bytes are
   re-validated: W5 (UTF-8), W6 cap → `E_TOO_LARGE`, W4 (mixed LF/CRLF introduced) →
   `E_VALIDATION`, W1 re-parse through the adapter — a parse failure is `E_VALIDATION` with the
   adapter's span and message "structural corruption after the three-way merge"; other adapter
   errors are wrapped likewise; other W1–W7 work (W2/W3/W7 metadata) was already checked at plan
   time / by the commit path.
5. **`CommitRequest` factoring** — `CommitRequest { file, base_hash, result_hash, new_bytes, op,
   cell: Option<String>, meta: Option<FileMeta> }`; `commit_plan(plan, opts)` builds
   `CommitRequest::from(plan)` and calls `commit_request(&req, opts)`; `rollback_file` builds a
   request with `op = "rollback"`, `cell = None`, `meta` from the current file. INV1 lives in
   `commit_request` (`result_hash == base_hash` → `Unchanged`). The `result_hash` consistency
   check against `blake3(new_bytes)` was dropped so the T105 verify test (doctored result_hash →
   `overwritten_by_other`) still exercises the post-rename verification path.
6. **Nothing-to-revert outcome** — `theirs == ours` before the merge, or a merge whose result
   equals `theirs` → `CommitOutcome::Unchanged` (nothing written, no snapshot, epoch unchanged, no
   history line); the CLI (T107) prints "nothing to revert". No `E_CONFLICT` for this case.
7. **Side effects** — not undone; stated in the module doc; CLI help is T107's.

### Tests (16 new)
History newest-first with snapshot values, `prev(1/2/3)` and `prev(4) → None`, untouched cell,
`commits_for` epochs; ring cap (10 commits → 10 entries, ring 8); INV4 for fish/toml/json (byte
goldens back to the original, `op = "rollback"`, epoch 2, old hash = set result, history pair
swap); rollback twice walks back two values; no-history/created-cell/steps-past-history →
`E_NOT_FOUND`; re-application over a third-party edit elsewhere in the file; re-application that
no longer fits (cell turned into a string) → `E_VALIDATION` type-strict, file untouched; three-way
restore keeps the third-party hunk and reverts ours (bytes pinned), reachable by `old_hash` and by
`new_hash`, snapshots/history/epoch shape like a `set`, no temp; 16-hex prefix accepted, unknown →
`E_NOT_FOUND` with the snapshot listing, fabricated two-entry prefix → `E_AMBIGUOUS` with 2
candidates (epoch 51 present); same-line third-party edit → `E_CONFLICT` hint with both markers
and both side lines ≤ 16 lines total, file untouched, lock released; structural corruption (clean
text merge leaving a dangling comma in JSON) → `E_VALIDATION` with span; nothing-to-revert →
`Unchanged`; rollback history line records `op = "rollback"`, epoch, hashes, snapshot paths, file
re-parses (toml).
