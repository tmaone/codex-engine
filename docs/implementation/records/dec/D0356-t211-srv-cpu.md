---
id: "D356"
type: "dec"
title: "T211 (ORD-207) U4 — srv/cpu: a session on a peer is a leased job with a PTY — SESSION_OPEN|INPUT|POLL|CLOSE|LIST under cpu.run, the grant's roots on the cwd, the lease expiry ending the session, the transcript as the jobs ledger cell (not digested, not cached), codex cpu <node> …|list <node>, srv/cpu live"
status: "agreed"
defined_in: "2-R102 §3.2 (c9 run, back9 fore); ORD-204 (srv); ORD-205 (jobs)"
reason: "ORD-207 (T211) delivered; tests/SRV-CPU-EXIT.md; results docs/implementation/plans/SRV-CPU-RESULTS.md"
refs: ["2-R102", "D0354", "D0355"]
---

The implementation of ORD-207 / T211 (U4).

1. **A session is a leased job with a PTY** (`crates/codex-netnode/src/session.rs`,
   `crates/codex-jobs/src/session.rs`): not digested (`digest: ""`), not cached
   (`cached: false`), id `s-<8 hex>`; its ledger record is a `JobRecord` of the jobs ledger
   (`capability_class: cpu.run`, `state: running|done|cancelled`, `result` carries the summary and
   the transcript, bounded to its 64 KiB tail). The transcript is the graph cell
   `jobs.<id>.result` on the node that ran it.
2. **Ops**: `SESSION_OPEN` (argv, cwd, env, lease, rows, cols), `SESSION_INPUT`,
   `SESSION_POLL` (output since the last poll, `all`, `done`), `SESSION_CLOSE` (transcript),
   `SESSION_LIST`; all gated on `cpu.run` (`protocol::CPU_RUN`).
3. **Safety**: the gate evaluates `cpu.run` with the cwd as the path — outside the granted
   `--root`s is `E_GRANT_DENIED` (or `E_NEEDS_CONFIRM` with `outside_roots`); the child runs as the
   node's engine user; a session past its lease
   expiry is killed on the next `SESSION_*` op (state `expired`, record `cancelled`,
   `expired: true`); `exit` ends the process, `SESSION_CLOSE` kills a running child (the CLI sends
   Ctrl-D on stdin EOF so a remote shell exits).
4. **Surface**: `codex cpu <node> [--cwd <dir>] [--lease <secs>] [--json] [-- <command…>]` (attach:
   stream output, forward stdin, close on end) and `codex cpu list <node>`; engine verb
   `crates/codex-daemon/src/verbs/cpu.rs` (`VERBS` 20, `ENGINE_VERBS` 19); `srv/cpu` is `live`
   (`endpoint: netnode:cpu`) with the session IDL.
5. **Touched beyond the order's list (necessary)**: `crates/codex-daemon/**` (the verb seam,
   `connect_to` made `pub(crate)`), `crates/codex-cli/src/{main.rs,help.rs}` + the root-page
   golden, `crates/codex-netnode/src/srv.rs` + its tests (the entry goes live).
6. **Carried**: the session table is in process (a node restart forgets the sessions, the ledger
   records remain); no `SESSION_RESIZE`; the CLI does not trap SIGINT (the lease ends the session).
