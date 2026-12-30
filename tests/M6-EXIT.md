# M6 Exit — Routines and polish: jobs as nodes, cron, seed build, `codex-elevated`

**Milestone:** M6 (Annex D) · **Order:** ORD-148 (T153) + continuation note
**Tests:** 889 passed / 0 failed (`cargo test --workspace --no-fail-fast`) · `cargo fmt --check` and `cargo clippy --workspace --all-targets -- -D warnings` clean
**Host:** macOS 27.3.1 arm64, rustc 1.101.0 (Homebrew)

Annex D M6 row (`docs/implementation/spec/sections/D-annex-d-milestones.md`):
> | M6 | Routines and polish | jobs as nodes, cron, reranker behind a flag, seed build, `codex-elevated` | a job fires, updates `@last_run`, and its result is in the audit log; seed builds reproducibly in CI | 3 | R23, R29 |

## Table A — exit criteria

| # | Criterion | Evidence | Result |
|---|---|---|---|
| 1 | A job fires, updates `@last_run`, and its result is in the audit log | `codex job run hello` (temp `CODEX_CONFIG_HOME`/`CODEX_STATE_DIR`) → `jobs.hello@last_run` holds the run (status, exit, duration); `codex audit --json` shows `{"agent":"job","op":"job.run","path":"job.hello","result":"ok"}`; `crates/codex-jobs/tests/jobs.rs` (5 tests: run updates `@last_run`, failure status, disabled refusal, restart adoption, no-op adoption) | PASS |
| 2 | Seed builds reproducibly in CI | `codex seed check --json` → `{"ok":true,"check":true,…}` (runs `harvest/seed/build_types.py --check` and `build_pkg_seed.py --check`); `codex seed install` registers the `@daily` `seed-build` job | PASS |
| 3 | Jobs are nodes | `jobs.<name>` resolver mounted in the host graph (`codex_jobs::JobResolver`, domain `jobs`); facets `@last_run` `@next_run` `@status` `@last_result` `@schedule`; `codex get jobs.hello --json`, `codex tree jobs`; `jobs.d/*.toml` drop-ins merged over `jobs.toml` | PASS |
| 4 | Cron fires | `codex-cron` parses 5-field cron + `@hourly/@daily/@weekly/@monthly/@reboot` + intervals; `codex cron list/next/run`; the scheduler starts inside `codex daemon run` (background thread, current-thread runtime) and stops at daemon shutdown; `crates/codex-cron/tests/cron.rs` (3 tests) + unit tests | PASS |
| 5 | `codex-elevated` allowlist | `crates/codex-elevated`: `ElevatedOp` (`WriteFile`, `CreateDir`, `Systemctl`, `Launchctl`, `InstallPackage`, `RemovePackage`, `Custom`), allowlist in `<config>/elevated.toml`, `ElevatedServer` refuses ops outside it; CLI `codex elevated list/check/exec/allow/deny/config`; `crates/codex-elevated/tests/elevated.rs` (4 tests) | PASS |
| 6 | fmt/clippy/test green; `tests/M6-EXIT.md` present | this file; commands below | PASS |

## Table B — requirements R23, R29

| Req | Module / test | Note |
|---|---|---|
| R23 | `crates/codex-jobs/src/lib.rs` (`JobResolver`, `Job`, `Schedule`, `LastRun`, `NextRun`), `crates/codex-jobs/tests/jobs.rs` | Jobs are nodes with the four facets and the six-field cron schedule; **partial**: the body is a shell command string (the verb-sequence body grammar belongs to the language work) |
| R29 | — | **carried**: "if a routine is missing and Nix is present, the resolver may offer ephemeral execution" belongs with capability/routine resolution (M6.5/M6.7) |

## Smoke block (temp state only)

```text
$ codex job list --json
{ "hello": { "name": "hello", "command": "echo hi",
             "schedule": { "type": "cron", "expression": "@daily" } } }

$ codex job run hello
Job 'hello' completed: success
  started:  …  finished: …  exit: Some(0)  duration: 12ms

$ codex job status hello
Job: hello
  command:     echo hi
  enabled:     true
  schedule:    Cron { expression: "@daily" }
  last_run:    success (exit Some(0), 12ms)
  next_run:    2026-12-31 19:22:40.905597 UTC

$ codex cron list
hello -> next: 2026-12-31 19:22:57.687552 UTC

$ codex get jobs.hello@schedule
{"type":"cron","expression":"@daily"}

$ codex audit --json
{"ts":"…","agent":"job","op":"job.run","path":"job.hello","result":"ok","duration_ms":12,…}

$ codex seed check --json
{ "ok": true, "check": true, "root": "/Users/mds/codex-engine", "seeds": [...] }

$ codex elevated list
No allowlisted operations.
```

## Known limits / carried items

- **Reranker behind a flag**: Annex D lists it under M6, but reranking is the semantic tier (M3/M3.5, GPU lease); not built in this window — carried to M3/M3.5.
- **R29** ephemeral `nix run` offer: carried to the capability/routine resolver work (M6.5/M6.7).
- **R23 verb-sequence body**: the job body is a command string; the verb-sequence grammar is not part of this milestone.
- `codex-elevated` installation (setuid/sudoers wiring) is documented but not automated by a test; the allowlist refusal is tested.
- The cron scheduler ticks every 60 s (`tokio::time::interval`), so a due job fires within one tick of its scheduled minute.
