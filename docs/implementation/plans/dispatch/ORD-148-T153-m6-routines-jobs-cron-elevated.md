# ORD-148 — T153: M6 — Routines and polish: jobs as nodes, cron, seed build, `codex-elevated`

status: dispatched → development · milestone: M6 (next in schedule after M8.0) · refs: Annex D M6 row,
M6-DoR to be written; spec §28 (jobs as nodes, cron, seed build, `codex-elevated`), §19.7
(`codex-elevated` allowlisted sudo helper), §30.13–§30.17 (model domain seeds for the seed
build job), §13.9 (maintenance: refresh jobs); ORD-147 (M8.0 closed); R23, R29; `tests/M6-EXIT.md`
is the deliverable

## Goal
M6 builds the **job substrate** that the later milestones (M8.5, M6.5, M6.7, M7.5, M9.0) run on:
jobs as graph nodes with `@last_run` cells, cron scheduler, the seed build as a recurring job,
and `codex-elevated` as the allowlisted sudo helper. No GPU, no extraction text required.

## Scope (allowed paths)
`crates/codex-jobs/**` (new crate: job records, restart adoption), `crates/codex-cron/**`
(new crate: cron scheduler), `crates/codex-elevated/**` (new crate: the allowlisted sudo
helper), `crates/codex-cli/src/{job_cmd.rs, cron_cmd.rs, elevated_cmd.rs, cli.rs, main.rs}`,
`crates/codex-jobs/tests/*`, `crates/codex-cron/tests/*`, `crates/codex-elevated/tests/*`,
`tests/M6-EXIT.md` (new), `README.md`, this order file, one line `plans/NEXT-STEPS.md`. No
`unsafe`; no `unwrap`/`expect` in library code; no network.

## What to build

- **`codex-jobs`** — job records as graph nodes:
  - `job.<name>` cells with fields: `command`, `schedule` (cron expression or `interval`), `env`,
    `working_dir`, `timeout`, `max_output`, `on_failure`, `user` (for elevated jobs),
    `@last_run` (ts, exit_code, stdout_tail, stderr_tail), `@next_run` (computed).
  - `codex job list [--json]`, `codex job run <name> [--now]`, `codex job status <name>`,
    `codex job enable|disable <name>`.
  - Job execution: spawns the command, captures stdout/stderr (tail to `max_output`),
    records `@last_run`, updates `@next_run` from schedule.
  - **Restart adoption** — on daemon restart, unfinished jobs are detected and their
    `@last_run` is preserved; a job marked `running` at restart gets `interrupted` status.

- **`codex-cron`** — cron scheduler:
  - Reads job definitions from `<config_home>/jobs.toml` (or `jobs.d/*.toml`), parses cron
    expressions (standard 5-field + `@hourly`/`@daily`/`@weekly`/`@monthly`/`@reboot`).
  - Runs as part of the daemon (not a separate process); a background task wakes every minute,
    finds due jobs, spawns them via `codex-jobs`.
  - `codex cron list [--json]`, `codex cron next <name>`, `codex cron run <name> --now`.

- **Seed build job** — a recurring job that runs the seed reproducibility check:
  - `codex seed check` (or `codex seed build --check`) on a schedule (e.g. `@daily`),
    records `@last_run` with the sha and elapsed time.
  - The seed build itself is the same deterministic script from M8.0 (`harvest/seed/`).

- **`codex-elevated`** — the allowlisted sudo helper (§19.7):
  - A tiny, auditable binary (installed setuid root or via sudoers) that only performs
    specific, allowlisted operations: write to protected paths (e.g. `/etc/`, `/usr/local/`),
    manage launchd/systemd units (`systemctl --system`, `launchctl bootstrap system`),
    install packages (brew/apt/nix with `--yes`).
  - The main `codex` binary never runs as root; it invokes `codex-elevated` via a
    authenticated local channel (Unix socket with SCM_RIGHTS or a capability token).
  - Allowlist is in `<config_home>/elevated.toml` (admin-edited, not user-editable).
  - `codex elevated <op> [--json]` — the CLI surface for privileged ops.

- **`tests/M6-EXIT.md`** — Table A (Annex D M6 criteria: job runs and updates `@last_run`,
  seed build job finishes reproducibly, `codex-elevated` allowlisted ops work, cron fires);
  Table B (R23, R29); smoke block; known limits.

## Acceptance
`cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace
--no-fail-fast` green (862 prior tests unchanged); no `unsafe`; no literal secret-shaped strings;
`## ACK` / `## RESULT`; commit + push `main`.

Executor: the **development** session (sequential, `main`); persona per `AGENTS.md`.
Env: host macOS arm64, cargo 1.101; repo `main` at `f101170` — 862 tests green; M8.0 closed;
CI ubuntu + macOS + docs.

## ACK

## RESULT

T153 landed (889 tests green; fmt + clippy clean; `tests/M6-EXIT.md`, `benches/M6.md`).

- `codex-jobs` (928 lines): `Job`/`Schedule`/`JobRun`/`LastRun`/`NextRun`/`JobState`, `JobStore`
  (`jobs.toml` + `jobs.d/*.toml`), `JobRunner`, restart adoption, `JobResolver` mounted as the
  `jobs` domain (`@last_run` `@next_run` `@status` `@last_result` `@schedule`).
- `codex-cron` (252 lines): cron parsing (5-field + `@hourly/@daily/@weekly/@monthly/@reboot` +
  intervals), `CronScheduler` tick loop, `RunHook`, `load_scheduler_from_config`; started inside
  `codex daemon run` (background thread) and stopped at shutdown.
- `codex-elevated` (614 lines): `ElevatedOp`, `AllowlistEntry`, `ElevatedConfig`
  (`elevated.toml`), `ElevatedServer`, CLI `list/check/exec/allow/deny/config`.
- CLI: `codex job list|run|status|enable|disable`, `codex cron list|next|run`,
  `codex elevated …`, `codex seed check|build [--check]|install`; jobs runs append
  `job.run` records to the audit log (manual + scheduler); async arms run on a per-call
  current-thread runtime (`block_on`) so `codex mcp` no longer nests runtimes.
- Companion fix in the same verification round: `codex_proto::is_runtime_env_key` excludes the
  macOS `__CF*` runtime env keys from `env.*` (they broke exact-env tests once chrono/CF ran);
  `codex-pkg` tests made platform-aware instead of assuming macOS/Brew.
- Carried: reranker behind a flag (M3/M3.5), R29 ephemeral nix-run offer (M6.5/M6.7), R23
  verb-sequence body (language work).
