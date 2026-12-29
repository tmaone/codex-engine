# ORD-105 — T105: `codex-write` committer — §24.5 steps 1–9 (lock, CAS, temp, metadata, durability, snapshots, rename, verify, publish)

status: queued for the development session · milestone: M1 · refs: M1-DoR D6 + T105; spec §24.5
(exact sequence, round-14 C87-1/3/37), §24.4 W7, §9.4 (CAS + one re-plan), §29.2 state layout,
§29.4, NFR3 (commit ≤ 50 ms p50 / 250 ms p99), §J.1 INV1/INV5/INV6

## Goal
The **commit half** of `codex-write`: taking a `WritePlan` from T104 it does the whole §24.5
sequence — sidecar lock, re-read + CAS, temp file in the same directory, metadata copy, durability,
content-addressed snapshots of old and new bytes, atomic rename, post-rename verification, and the
publish record (epoch + history entry). Real file writes, safely; no CLI wiring yet (T107).

## Scope (allowed paths)
`crates/codex-write/**`, root `Cargo.toml` / `Cargo.lock`, this order file, one line in
`plans/NEXT-STEPS.md`. `codex-formats` / `codex-proto` are read-only (if a helper must become
public, say so in RESULT rather than editing; a tiny scope amendment will follow).

## What to build (M1-DoR D6)

- **State root (§29.2)** — `StateDir` type: `CODEX_STATE_DIR` env override (tests always set it;
  never touch the real one); else `$XDG_STATE_HOME/codex` → `~/.local/state/codex` (Linux),
  `~/Library/Application Support/codex` (macOS). Create with 0700, files 0600, verify non-symlink
  dirs on open. Sub-dirs used in M1: `snapshots/`, `run/locks/`, `history/`, and an `epoch` counter
  file.
- **`commit.rs` public API**:
  - `CommitOptions { state: StateDir, agent: String, ts: u64 (ms, injectable for tests), lock_
    wait_ms: u64 (default 250) }`.
  - `commit_plan(&WritePlan, &CommitOptions) -> Result<CommitOutcome, CodexError>`.
  - `CommitOutcome::Committed(CommitRecord)` | `CommitOutcome::Unchanged` (INV1: `plan.new_bytes ==
    plan.old_bytes` → no write, no rename, no snapshot, mtime untouched).
  - `CommitRecord { file, canonical_path, epoch: u64, old_hash: [u8; 32], new_hash: [u8; 32], op:
    "set|append|remove|rollback", agent, ts, snapshot_old: PathBuf, snapshot_new: PathBuf }`.
- **Step 1 — sidecar lock** (§24.5.1): never-unlinked lockfile
  `state/run/locks/<key>.lock` keyed by `(parent_dev, parent_ino, NFC-folded basename)` — define
  `key = blake3(dev_le ‖ ino_le ‖ nfc(basename))` hex (add a tiny dep only if NFC needs one —
  `unicode-normalization` is acceptable; record the choice), `openat` + `flock(LOCK_EX |
  LOCK_NB)` in a retry loop for up to `lock_wait_ms` (250 ms default), then `E_BUSY` with hint
  "retry after N ms". Lockfile is never unlinked (spec). Use `rustix` for flock/openat/fcntl/
  fchmod/fchown/xattr/renameat/fsync (safe bindings; no `unsafe` unless a narrow, argued
  `#[allow(unsafe_code)]` wrapper is unavoidable — e.g. macOS `fcopyfile(COPYFILE_STAT|
  COPYFILE_ACL)`; justify in RESULT, one function, `// SAFETY:` comment). Allowed new deps:
  `rustix = "1.1"`, optionally `xattr` / `exacl` / `unicode-normalization` (justify each in
  RESULT; nothing else).
- **Step 2 — re-read + CAS** (§24.5.2, §9.4): open the parent dir fd, open the leaf with
  `O_RDONLY | O_NOFOLLOW | O_CLOEXEC` (a symlink that appeared since the plan → `E_UNSAFE_PATH`),
  re-verify `(st_dev, st_ino)` against the plan's `FileMeta`, read + hash: `hash(disk_now) !=
  plan.patch.base_hash` → `E_CONFLICT` with both hashes (16-hex prefix in the message) and a hint
  "re-plan against the current content (§9.4: one re-plan allowed)" — **no retry inside commit**;
  the caller re-plans (T107 CLI does one).
- **Step 3 — temp file** (§24.5.3): `openat(parent_fd, ".codex.<pid>.<rand>.tmp", O_RDWR |
  O_CREAT | O_EXCL | O_NOFOLLOW | O_CLOEXEC, 0600)` in the same directory; non-writable parent →
  `E_DIR_NOT_WRITABLE`; `rand` from OS entropy (`/dev/urandom` or `rustix::rand` — not a weak
  counter); **stale sweep**: `sweep_stale_tmp(dir)` removes `.codex.<pid>*.tmp` whose PID is not
  alive (`kill(pid, 0)` via rustix → ESRCH), called at commit start and on every commit error
  path; never removes a live PID's temp.
- **Step 4 — write bytes, then metadata** (§24.5.4): `write_all(new_bytes)` first, then:
  - **Linux**: fd-based `fchown` (best-effort, ignore `EPERM`) → **`fchmod` first** → copy
    xattrs: `flistxattr`/`fgetxattr`/`fsetxattr` for `user.*`, and `system.posix_acl_access`
    **last**; `EOPNOTSUPP` is a clean no-op; failures on `security.*` are warnings (in
    `CommitRecord`/RESULT), never abort.
  - **macOS**: read `st_flags`; `UF_IMMUTABLE | SF_IMMUTABLE` set → `E_FORBIDDEN` + hint
    `chflags nouchg <path>`; copy `COPYFILE_STAT | COPYFILE_ACL` (owner/mode/flags/ACL/times);
    xattrs via the `xattr`-style list, **skipping** `com.apple.provenance`, `com.apple.decmpfs`,
    `com.apple.macl`. Do **not** copy the old file's mtime blindly — the commit changes mtime; copy
    mode, owner, flags, xattrs, ACLs (a metadata-copy that sets times is fine, the rename sets
    nothing itself; state what you chose and pin it in a test).
- **Step 5 — durability** (§24.5.5): `fcntl(tmp_fd, F_BARRIERFSYNC)` on macOS (rustix's fcntl
  equivalent, or a one-line argued unsafe wrapper if rustix lacks the constant),
  `fdatasync(tmp_fd)` on Linux.
- **Step 6 — snapshots** (§24.5.6): store **old bytes** and **new bytes** content-addressed in
  `state/snapshots/<blake3 hex>` (raw bytes, 0600, written temp+rename, idempotent if present);
  a `snapshot(<hash>) -> Option<Vec<u8>>` reader. The `clonefile`/`FICLONE` fast path and `.zst`
  compression are deferred (files here are config-sized) — record the deferral in RESULT.
- **Step 7 — rename** (§24.5.7): `renameat(parent_fd, tmp_name, parent_fd, leaf)`, then
  `F_FULLFSYNC` on the parent dir fd (macOS) / `fsync` (Linux); close fds. On any error before the
  rename: remove the temp, release the lock (drop closes it), return the error.
- **Step 8 — verify** (§24.5.8, §29.4): re-open the leaf (`O_RDONLY|O_NOFOLLOW`), read, hash;
  `!= plan.patch.result_hash` → `E_CONFLICT` whose message starts `overwritten_by_other:` and
  whose hint names the snapshot handle (`state/snapshots/<old_hash>`); **never auto-restore**.
  (`E_CONFLICT_POST_COMMIT` is named in §24.5 but is not a §17.3 code — use `E_CONFLICT` +
  `overwritten_by_other` in the message; recorded in OPEN-ITEMS.)
- **Step 9 — publish (M1 subset)** (§24.5.9): the global `state/epoch` counter (u64, atomic
  replace via temp+rename, starts at 0; first commit epoch 1); append one JSON line to
  `state/history/<key>.jsonl`: `{epoch, canonical_path, old_hash, new_hash, op, agent, ts,
  snapshot_old, snapshot_new}` (the record T106's `@history` reads). Daemon-only parts of step 9
  (own_writes registry, node invalidation, index delta, audit line, change event) are deferred —
  list them in RESULT as deferred, not forgotten. `own_writes` is not needed by a single-process
  CLI.
- **Lock ordering / error paths**: every early return after step 3 removes the temp; the lock
  releases on drop; the temp name is never reused; the stale sweep runs on error.
- **Tests** (`crates/codex-write/tests/commit.rs`; temp state dir per test via `CODEX_STATE_DIR`):
  - happy path on fish (`golden_config.fish`), toml and json temp files: bytes = `new_bytes`,
    mode preserved (e.g. 0644 stays 0644), snapshot(old) == old bytes and snapshot(new) == new,
    `CommitRecord` epoch 1 then 2 on a second commit, history jsonl has both lines, no
    `.codex.*.tmp` left, `state/epoch` == 2;
  - **INV1**: plan with identical bytes → `Unchanged`, mtime and bytes untouched, epoch unchanged;
  - **INV6**: external edit between plan and commit → `E_CONFLICT`, file bytes unchanged, lock
    released (a subsequent commit acquires it), no temp left;
  - **lock**: hold the lock from the test (flock the lock path) → `E_BUSY` within ~`lock_wait_ms`
    with the retry hint; release → commit succeeds; lockfile persists after release (never
    unlinked);
  - **INV5 shape**: plan A and plan B on two keys of one file; commit A; commit B without re-plan
    → `E_CONFLICT`; re-plan B against the new bytes and commit → both keys changed, file parses;
  - metadata: user xattr survives on Linux (skip on macOS with a note) / mode + owner stay, ACL
    copy exercised where the platform allows (macOS: `chmod +a` via `std::process::Command`
    "chmod", skip if unavailable); immutable-flag path tested via meta injection or skipped with
    a recorded reason;
  - stale sweep: `.codex.<dead pid>.tmp` removed, `.codex.<current pid>.tmp` kept;
  - verify step: doctor the plan's `result_hash` → post-rename verify reports `E_CONFLICT`
    `overwritten_by_other` with the snapshot hint (and the bytes on disk are the written ones —
    tested in a temp dir);
  - state dir hardening: created 0700, snapshot files 0600; `key` lock name stable across calls
    and different for two files;
  - error after temp creation (e.g. read-only parent via chmod after plan? or injected) leaves no
    temp.

## Acceptance
`cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`
green (316 prior tests unchanged); no `unsafe` (or exactly one argued wrapper), no panics on input;
`python3 tools/docs/check.py` no new findings; append `## ACK` / `## RESULT` (decisions: lock key
bytes, metadata approach + deps added, mtime choice, snapshot storage, epoch counter, deferred step-9
parts, `E_CONFLICT_POST_COMMIT` handling); commit + push `main` (the researcher pushes if refused
unattended).

Executor: the **development** session, working sequentially in the main checkout on branch `main`;
persona per repo `AGENTS.md` (name your principal mode(s) first line); commit + push `main`.
Kanban is the ledger only; the researcher verifies and folds.

Env: host macOS arm64, cargo 1.101; ultra GPU job running (do not touch); Lima VMs stopped; repo
`main` at `3867829` (T104) — 316 tests green; `codex-write` exists with `plan_write`, refusals,
render, `meta.rs` (`FileMeta`), `select.rs`.

## ACK
