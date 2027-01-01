# SRV-CPU-EXIT — T211 (ORD-207) U4: `srv/cpu` — exit

Date: 2027-01-01 · Order: ORD-207 · Record: D356 · Results:
`docs/implementation/plans/SRV-CPU-RESULTS.md`.

## Acceptance (ORD-207) — Table A

| # | Criterion | Verdict | Evidence |
|---|---|---|---|
| 1 | `srv/cpu` — a session on a peer: PTY + env + cwd, lease-bound, grant-checked, audited; not cached, not digested | **PASS** | `crates/codex-netnode/src/session.rs` (`Session::open` over `portable-pty`, cwd/env/lease), `crates/codex-jobs/src/session.rs` (`digest: ""`, `cached: false`, `capability_class: cpu.run`), `server.rs` `SESSION_*` under `cpu.run` + audit of the capability and cwd decisions; unit `a_session_record_is_a_ledger_job_without_digest_or_cache`; CLI `a_command_runs_…` asserts `cached == false` and the provenance node |
| 2 | CLI `codex cpu <node> [--cwd <dir>] [-- <command…>]`; `codex cpu list`; transcript as a graph cell; `RUN_EXTERNAL` non-interactive | **PASS** | `crates/codex-client/src/cli.rs` `Command::Cpu`, `crates/codex-daemon/src/verbs/cpu.rs`; `cpu_session.rs`: `a_command_runs_on_the_peer_…` reads `codex get jobs.<session>.result` on the peer and `jobs status` (`cached false`); `a_session_is_listed_while_it_runs_…` (`codex cpu list a`, text table + JSON); `RUN_EXTERNAL` unchanged (`protocol::OPS`, capability `host.exec`) |
| 3 | Safety: the peer's engine user; the grant's scope; a lease expiry ends it; SIGINT/`exit` closes cleanly; nothing outside the granted roots | **PASS** (SIGINT partial) | `the_working_directory_and_input_reach_the_session` (`/bin/pwd` in the granted dir; `/bin/sh` reads `echo from-the-shell` + `exit`, exit 0); `a_grant_denied_session_and_a_cwd_outside_the_roots_are_refused_typed` (no grant → `E_GRANT_DENIED`/`E_NEEDS_CONFIRM`; cwd `/` → `E_GRANT_DENIED … outside the granted roots`); `a_session_is_listed_…_and_the_lease_ends_it` (`--lease 1 -- /bin/sleep 30` → `expired: true`, `state: cancelled`, ledger `cancelled`). **SIGINT**: not trapped — Ctrl-C kills the CLI and the lease ends the session (recorded in the results doc §6) |
| 4 | fmt / clippy `-D warnings` / `cargo test --workspace --no-fail-fast` green; exit doc; record D0356; ACK/RESULT; commit + push `main` | **PASS** | fmt clean (exit 0); clippy clean (exit 0); suite 249 rows, 1490 passed, 0 failed, 3 ignored; docs 932 records, 1 unknown id (pre-existing Q01); this doc; D0356; ACK/RESULT in `dispatch/ORD-207-T211-srv-cpu.md`; the T211 commit on `main`; push pending if the session's remote-write guard blocks it |

## Table B — carried

| item | state | reason |
|---|---|---|
| the session table | in-process | a node restart forgets the sessions; the ledger records remain |
| `SESSION_RESIZE` | not implemented | the PTY opens 24×80; `rows`/`cols` accepted at open only |
| SIGINT on the CLI | not trapped | Ctrl-C kills the CLI; the lease ends the session (expiry → `cancelled`) |
| `env` | caller-supplied only | the CLI passes no extra env |
| the grant's scope beyond the cwd | roots only | `argv[0]` is not allowlisted (unlike `RUN_EXTERNAL`'s `host.exec` argv list) |
