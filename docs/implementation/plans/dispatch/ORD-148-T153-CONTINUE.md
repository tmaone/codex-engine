CONTINUE — T153 (M6, ORD-148) hit the iteration budget at 150/150 before finishing. The work
below is in the working tree (uncommitted); the session is resumed. Finish the task, do not
start over.

State (checked by the researcher):
- `crates/codex-jobs/`, `crates/codex-cron/`, `crates/codex-elevated/` exist (untracked);
  `crates/codex-cli/src/{job_cmd.rs, cron_cmd.rs, elevated_cmd.rs}` exist; `Cargo.toml`,
  `Cargo.lock`, `crates/codex-cli/Cargo.toml`, `cli.rs`, `main.rs` modified.
- `cargo check --workspace` fails in `codex-cli` with 4 errors: `mismatched types` ×3 and
  "`match` arms have incompatible types" (async handlers returning Result vs sync arms in the
  `codex-cli` dispatch), plus 2 warnings.
- `tests/M6-EXIT.md` and `benches/M6.md` were not created.

What remains (finish, then verify per ORD-148):
1. Fix the 4 compile errors in `codex-cli` (make the job/cron/elevated handlers uniform — the
   same shape as the existing CLI handlers; the async handlers can be `block_on`ed inside one
   sync match arm, or make the handlers sync — record which).
2. Clear warnings; `cargo fmt --all`; `cargo clippy --workspace --all-targets -- -D warnings`.
3. `cargo test --workspace --no-fail-fast` green (862 prior tests + the new crate tests).
4. Write `tests/M6-EXIT.md` (Table A: Annex D M6 exit — job fires and updates `@last_run`, its
   result is in the audit log; seed build reproduces in CI; cron fires; `codex-elevated` allowlist
   refuses outside ops — Table B: R23, R29; smoke block; known limits) and `benches/M6.md`
   (brief: job store, cron parse, elevated allowlist timings or counts).
5. Append `## RESULT` to ORD-148 (what landed, crate sizes, tests count, errors fixed, limits).
6. Commit + push `main` (conventional messages), then kanban complete `t_7d3a1c9e`.
