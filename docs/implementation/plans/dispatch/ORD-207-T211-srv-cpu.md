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

## RESULT
