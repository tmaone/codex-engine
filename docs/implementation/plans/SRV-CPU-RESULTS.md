# SRV-CPU-RESULTS — U4: `srv/cpu`, a remote session on a peer (T211 / ORD-207)

Date: 2027-01-01 · Record: D356 · Exit: `tests/SRV-CPU-EXIT.md` · Refs: 2-R102 §3.2 (c9 `run`,
back9 `fore`), ORD-204 (the `srv` registry), ORD-205 (jobs), ORD-206 (answers).

## 1. What a session is

A session is a **leased job with a PTY** on the node that runs it: not digested, not cached
(2-R102 §3.2 — a session is not reproducible work). It has

```
{ id: s-<8 hex>, node, principal, argv, cwd, lease_secs, started, expires,
  state: running|exited|expired|closed, exit, expired, transcript }
```

and its **ledger record** is a `JobRecord` of the jobs ledger (`codex_jobs::session`):
`capability_class = "cpu.run"`, `digest = ""`, `bundle = "session"`, `cached = false`,
`state = running|done|cancelled`, `result = { session, node, argv, cwd, lease_secs, state, exit,
expired, transcript, created, updated }`, `provenance = { node, capability: "cpu.run", toolchain:
{ program }, time }`. So the transcript lands as the graph cell `jobs.<id>.result` on the node
that ran it, and `codex jobs status <id> --json` shows the session.

The transcript is bounded to its tail (`TRANSCRIPT_MAX` = 64 KiB).

## 2. The ops (protocol)

| op | fields | capability | does |
|---|---|---|---|
| `SESSION_OPEN` | `argv` (empty = the node's `$SHELL`, else `/bin/sh`), `cwd` (empty = the grant's first root, else the node's `$HOME`), `env` (`K=V` lines), `lease` (seconds, default 300, capped at 86400), `rows`, `cols` | `cpu.run` | gate on `argv[0]` and the grant's roots on the cwd; spawn the PTY child; write the ledger record (`running`); reply `{session, job, node, state, argv, cwd, lease_secs, expires}` |
| `SESSION_POLL` | `session`, `all` | `cpu.run` | the output since the last poll (`all` = the whole transcript) + `{state, exit, expired, done, seq, expires}`; sweeps expired leases first |
| `SESSION_INPUT` | `session`, `data` | `cpu.run` | write to the PTY; `{written}`; a non-running session is `E_INVALID` |
| `SESSION_CLOSE` | `session` | `cpu.run` | kill a running child, settle the exit code, write the ledger record (`done` / `cancelled`), reply `{session, state, exit, expired, transcript}` |
| `SESSION_LIST` | — | `cpu.run` | `{count, sessions: [{session, principal, argv, cwd, state, exit, expired, lease_secs, started, expires}]}` |

`SESSION_*` are in `protocol::OPS` and `protocol::IMPLEMENTED`; `protocol::CPU_RUN = "cpu.run"`;
the capability map routes all five to it.

## 3. Safety

- **Grant-checked**: `SESSION_OPEN` evaluates `cpu.run` with the **cwd as the path** (the same
  `grants::evaluate` as every other op: membership, capability match, grant user, expiry, and the
  grant's `--root`s), so a cwd outside the granted roots is refused `E_GRANT_DENIED` (or
  `E_NEEDS_CONFIRM` when the grant says `outside_roots`). No grant → refused. `argv[0]` is not
  allowlisted (a session is the grant's `cpu.run` scope, confined by its roots).
- **The peer's engine user**: the child is spawned by the node's server process, inheriting its
  user (no setuid, no privilege change).
- **Lease**: `expires = started + lease_secs`; every `SESSION_*` op sweeps the table — a running
  session past its expiry is killed, its state becomes `expired`, the ledger record becomes
  `cancelled` with `expired: true` and the transcript. `SESSION_POLL` then reports
  `done: true`, which ends the caller's attach loop.
- **Closing**: `exit` in the remote shell ends the process (`state: exited`, `exit: 0`);
  `SESSION_CLOSE` kills a still-running child (SIGKILL through the PTY) and settles it `closed`.
  The CLI sends Ctrl-D to the PTY when its own stdin reaches EOF, so a remote shell sees the EOF
  and exits.
- **Audit**: `SESSION_OPEN` audits both the capability decision (the gate) and the cwd decision
  (`audit_decision("in", principal, "cpu.run", "SESSION_OPEN", cwd, …)`).

## 4. The surface

`codex cpu <node> [--cwd <dir>] [--lease <secs>] [--json] [-- <command…>]` — attach a session on
the peer alias `<node>`: open it, forward stdin (a reader thread → `SESSION_INPUT`; EOF → Ctrl-D),
poll the output every 30 ms and print it as it arrives, close when the session ends. The text form
streams the transcript to stdout; `--json` prints one object
`{node, session, job, state, exit, expired, transcript, cwd, lease_secs}`.

`codex cpu list <node> [--json]` — the node's sessions (`SESSION_LIST`): a table
`SESSION STATE EXIT LEASE CWD ARGV` or the JSON value.

Engine verb: `crates/codex-daemon/src/verbs/cpu.rs` (`VERBS` 20, `ENGINE_VERBS` 19); help: the
`cpu` command and the `cpu` domain; `srv/cpu` is now `live` (`endpoint: netnode:cpu`) with the
session IDL.

## 5. Acceptance (ORD-207)

| # | criterion | evidence |
|---|---|---|
| 1 | a command runs on the peer and its output streams to the caller | `cpu_session.rs::a_command_runs_on_the_peer_streams_its_output_…` (`codex cpu a -- /bin/echo hello from alice` → stdout carries the text) |
| 2 | the transcript is in the graph | the same test reads `codex get jobs.<session>.result` on alice (transcript) and `jobs status` (`capability_class cpu.run`, `cached false`, provenance node = alice) |
| 3 | the lease ends the session | `a_session_is_listed_while_it_runs_and_the_lease_ends_it`: `--lease 1 -- /bin/sleep 30` → `expired: true`, `state: cancelled`, elapsed < 20 s; the ledger record is `cancelled` with `result.expired: true` |
| 4 | a grant-denied session is refused with a typed error | `a_grant_denied_session_and_a_cwd_outside_the_roots_are_refused_typed` (no grant → `E_GRANT_DENIED`/`E_NEEDS_CONFIRM`; cwd `/` under a `work` root → `E_GRANT_DENIED … outside the granted roots`) |
| 5 | `codex cpu list` | the lease test: a running session is listed with its principal and cwd; the text table has its header |
| 6 | PTY + env + working directory | `the_working_directory_and_input_reach_the_session` (`/bin/pwd` prints the granted dir; `/bin/sh` reads `echo from-the-shell` + `exit` from stdin and exits 0) |
| 7 | `RUN_EXTERNAL` is the non-interactive form | `protocol::OPS` already carries `RUN_EXTERNAL` (the argv allowlist exec, capability `host.exec`); unchanged by this order |
| 8 | fmt/clippy/tests green, exit doc, D0356, ACK/RESULT, commit + push | `tests/SRV-CPU-EXIT.md` |

## 6. Scope notes and carried

- Touched beyond the order's list (necessary): `crates/codex-daemon/**` (the `cpu` engine verb and
  `connect_to` made `pub(crate)`), `crates/codex-cli/src/{main.rs,help.rs}` + the root-page golden
  (the `cpu` domain), `crates/codex-netnode/src/srv.rs` (the `cpu` entry becomes live), the srv
  registry tests.
- **Carried**: the session table is in-process — a node restart forgets the sessions (the ledger
  records remain); there is no `SESSION_RESIZE` (the PTY is opened 24×80 and the rows/cols fields
  are accepted but a resize op is not implemented); the CLI does not trap SIGINT (Ctrl-C kills the
  CLI; the lease then ends the session); `SESSION_LIST` needs `cpu.run` on the node; `env` is
  forwarded only when a caller passes it (the CLI passes none).
