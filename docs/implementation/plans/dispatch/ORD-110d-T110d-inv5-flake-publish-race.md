# ORD-110d — T110d: the Linux INV5 flake — history-dir race at publish + a harness that hides child stderr

status: queued for the development session · milestone: M1.5 (fix); refs: ORD-108 Part B (INV5),
ORD-105 (state.rs), spec §24.5 step 9, §J.1 INV5; CI run 52683720899 (ubuntu-24.04, job
163043724990)

## Evidence (CI on `main`, linux, 2026-12-30 05:04:29Z)

```
E_BUSY: another commit holds the lock for `/tmp/.tmpYQaTMk/home/app.json` (E_BUSY after 250 ms)
E_VALIDATION: cannot open the history file
  `/tmp/.tmpYQaTMk/state/history/9bb31f50…fc.jsonl`: No such file or directory (os error 2)
test inv5_two_processes_on_two_keys_both_land ... FAILED
panicked at crates/codex-cli/tests/inv5.rs:87:13: attempt 1: unexpected failure for k1:   <-- empty
```

Two problems in one run — and the rerun of PR #2 (52682324798, 05:11:09Z) pinned problem 2 alone:
this time the only child output was `E_BUSY: another commit holds the lock … (E_BUSY after 250 ms)`
and the test still failed with the same empty `unexpected failure for k1:` — because `spawn()`
left stderr inherited, `wait_with_output()` returned `""`, `starts_with("E_BUSY: ")` was false, and
a **perfectly retriable** outcome was reported as a failure. So most of the flake rate on CI is
the harness; the one `E_VALIDATION` is a second, rarer product race (both must be fixed).

1. **Product race (rare, Linux)**: one `codex set` got `E_BUSY` (fine, retriable — it waited the
   250 ms lock window while the other held it), the other committed through step 8 and then failed
   **step 9 `append_history`: ENOENT opening `state/history/<key>.jsonl` with `create+append`** —
   i.e. the `state/history` directory was not there at publish time although `StateDir::at` in the
   same process had just run `ensure_dir` on it. The 60× loop on the ubuntu VM did not reproduce
   (so it is timing-dependent), so the code must be made robust by construction, not just by hope:
   - `ensure_dir`/`StateDir::at`: tolerate a concurrent creator on every step (stat → create →
     re-stat; `AlreadyExists` means re-check it is a real directory, not an error);
   - every writer (`append_history`, `write_epoch`, snapshot store, lock open) creates its own
     parent directory (0700, real dir check) immediately before use — never assume an earlier
     process/step left it there;
   - audit the step-9 failure semantics: a failure *after* the rename means the file landed but the
     epoch/history record did not. State in a doc comment (and in RESULT) what the caller sees and
     whether the state is self-repairable; if the record can be written idempotently after the fact
     (history line derived from the outcome), nothing may be lost silently.
2. **Test harness hides the reason**: `Command::spawn()` uses inherited stdio, so
   `wait_with_output()` returns empty stderr and the assertion printed `unexpected failure for k1:`
   with nothing after the colon. Capture child stdout+stderr (`Stdio::piped()`) and include the
   message in the assert; keep FAILING the attempt classification unchanged (E_CONFLICT / E_BUSY
   only). Also print both children's stderr when a retry happens, so a future CI failure is
   diagnosable from the log.

## Scope (allowed paths)
`crates/codex-write/src/**` (state.rs / commit.rs only as the fix needs), `crates/codex-cli/tests/inv5.rs`,
this order file, one line in `plans/NEXT-STEPS.md`. `codex-lang` is being edited by ORD-110c —
do not touch it; if ORD-110c's tree is still uncommitted, commit only your files (explicit paths).

## Acceptance
- `inv5` green in a loop of **300 iterations on the ubuntu VM** (`codex-ubuntu-26.04`, start it,
  copy the tree, stop it after) plus 50 locally; the harness now prints child stderr on failure.
- A unit test for the state-dir hardening: calling `append_history`/`write_epoch`/snapshot store
  after the directories were removed succeeds (they re-create them 0700), and `StateDir::at` on a
  dir that exists is Ok.
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo test --workspace` green; `## ACK` / `## RESULT` (what the race was, the fix, the loop
  numbers, the step-9 semantics decision); commit + push `main`.

Executor: the **development** session (sequential, `main`); persona per `AGENTS.md`.
Env: host macOS arm64; VM `codex-ubuntu-26.04` (started for the loop, stop afterwards); CI on
`main` now runs ubuntu-24.04 + macos-latest + docs; the macOS hosted-runner queue is slow today.

## ACK
