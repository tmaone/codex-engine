# ORD-207 — T211: U4 — `srv/cpu`: a remote session on a peer

status: queued · milestone: M10.5 · refs: 2-R102 §3.2 (c9 `run`, back9 `fore`), ORD-204 (`srv`), ORD-205 (jobs)

**Goal**
1. **`srv/cpu`** — a session on a peer over the mesh: PTY + env + working directory, lease-bound,
   grant-checked, audited; a session is a leased job with a PTY (not cached, not digested).
2. **CLI**: `codex cpu <node> [--cwd <dir>] [-- <command…>]` — attach a session; `codex cpu list`;
   the transcript lands as a graph cell; `RUN_EXTERNAL` is the non-interactive form.
3. **Safety**: the session runs as the peer's engine user with the grant's scope; a lease expiry ends
   it; SIGINT/`exit` closes cleanly; nothing outside the granted roots.
4. Docs: `docs/implementation/plans/SRV-CPU-RESULTS.md`, record `D0356`, `tests/SRV-CPU-EXIT.md`.

**Scope**: `crates/codex-netnode/src/**`, `crates/codex-cli/src/**`, `crates/codex-client/**`,
`crates/codex-jobs/**`, `crates/codex-cli/tests/**`, docs above.

**Acceptance**: a command runs on the peer and its output streams to the caller; the transcript is
in the graph; the lease ends the session; a grant-denied session is refused with a typed error;
fmt/clippy/tests green; exit doc; record D0356; ACK/RESULT; commit + push `main`.

## ACK

Executor: development session (sequential, `main`), 2027-01-01. Goal: `srv/cpu` — a session on a
peer over the mesh (PTY + env + cwd, lease-bound, grant-checked, audited; a session is a leased
job with a PTY, not cached, not digested); CLI `codex cpu <node> [--cwd <dir>] [-- <command…>]`
and `codex cpu list`; the transcript a graph cell; `RUN_EXTERNAL` the non-interactive form; the
session runs as the peer's engine user inside the grant's scope, the lease ends it, `exit`/EOF
closes cleanly, nothing outside the granted roots. Docs `SRV-CPU-RESULTS.md`, D0356,
`tests/SRV-CPU-EXIT.md`. Out of scope: `data/`, secrets, the GPU job, other orders' files.

## RESULT

Delivered; D356; results `docs/implementation/plans/SRV-CPU-RESULTS.md`; exit
`tests/SRV-CPU-EXIT.md`.

1. **The session** (`crates/codex-netnode/src/session.rs`, `crates/codex-jobs/src/session.rs`):
   a PTY child (`portable-pty`) with argv, cwd, env and a lease; id `s-<8 hex>`; its ledger record
   is a `JobRecord` of the jobs ledger (`capability_class: cpu.run`, `digest: ""`, `cached: false`,
   `state: running|done|cancelled`, `result` with the transcript, 64 KiB tail) — the graph cell
   `jobs.<id>.result` on the node that ran it.
2. **Ops**: `SESSION_OPEN|INPUT|POLL|CLOSE|LIST`, all under `cpu.run` (`protocol::CPU_RUN`),
   added to `protocol::OPS`/`IMPLEMENTED`.
3. **Safety**: `cpu.run` is evaluated with the cwd as the path (membership, capability, grant user,
   expiry, the grant's `--root`s) — outside the roots is `E_GRANT_DENIED`; the child runs as the
   node's engine user; every `SESSION_*` op sweeps expired leases (kill, state `expired`, record
   `cancelled`, `expired: true`); `exit` ends the process, `SESSION_CLOSE` kills a running child;
   the CLI sends Ctrl-D to the PTY on stdin EOF.
4. **Surface**: `codex cpu <node> [--cwd <dir>] [--lease <secs>] [--json] [-- <command…>]` and
   `codex cpu list <node>`; engine verb `crates/codex-daemon/src/verbs/cpu.rs`; help `cpu` command
   + domain; `srv/cpu` now `live` (`netnode:cpu`) with the session IDL.
5. **Carried**: the session table is in process (a node restart forgets sessions; ledger records
   remain); no `SESSION_RESIZE`; the CLI does not trap SIGINT (the lease ends the session);
   `argv[0]` is not allowlisted.
6. **Gates**: fmt clean (exit 0); clippy clean (exit 0); `cargo test --workspace --no-fail-fast` 249 rows, 1490 passed, 0 failed, 3 ignored;
   `python3 tools/docs/build.py` 932 records, 1 unknown id (pre-existing Q01). The T211 commit is on `main`; push pending if the
   session's remote-write guard blocks it.
