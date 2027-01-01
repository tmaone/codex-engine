---
id: "D342"
type: "dec"
title: "T199 (ORD-195, first cut) the engine split — `crates/codex-daemon` + the `codexd` binary (the control RPC, the `hello` protocol handshake, the arbiter, the work/journal seam, the session stream, the vault slot, the cron thread), `crates/codex-client` (handshake + RPC client + the shared state-file contract), `codex daemon run` execs `codexd run`; the verbs, the dependency guard and the mount adapters carried"
status: "agreed"
defined_in: "2-R101 §2–§5 (the process model and the binary split); spec §6.2 (per-user daemon), §18.2 (the unit), §18.5 (the upgrade handoff)"
reason: "ORD-195 (T199) first cut delivered; tests/ENGINE-SPLIT-EXIT.md; results docs/implementation/plans/ENGINE-SPLIT-RESULTS.md"
refs: ["2-R101", "6.2", "18.2", "18.5"]
---

ORD-195 delivered as a first cut; `tests/ENGINE-SPLIT-EXIT.md` is the acceptance record and
`docs/implementation/plans/ENGINE-SPLIT-RESULTS.md` the account. The remainder is carried (item 8).

1. **The engine is its own crate and binary.** `crates/codex-daemon` (lib `codex_daemon`, bin
   `codexd`) holds the daemon runtime moved out of `codex-cli/src/daemon_cmd.rs`:
   `engine::run_daemon` (the foreground engine), the control socket server (`respond`,
   `handle_client`) with the existing ops, the lease arbiter, the work/journal seam and its
   threads, the session journal stream, the vault slot, the cron scheduler thread, the
   single-instance lock and the detached spawn. `codexd run [--socket] [--state-dir] [--adopt]
   [--detach]` is what a unit will supervise; `codexd status [--socket] [--state-dir] [--json]`
   does the handshake and the `status` op.
2. **`codex daemon run` keeps working as the compatibility entry**: the CLI `exec`s `codexd run`
   with the same arguments (`$CODEXD` overrides the binary; the default is `codexd` beside `codex`),
   so the pid, the signals and the exit status are the engine's. A missing `codexd` is the typed
   `E_DAEMON_DOWN` with the build hint. The units' `ExecStart=<bin> daemon run` is therefore
   unchanged; ORD-197 switches the unit to the libexec `codexd` path (recorded in §18.2's note).
3. **`crates/codex-client`** depends only on `codex-proto`, `codex-write` and `serde_json`: the
   protocol version constants and `hello_request()`, the `Client` (handshake in `connect`,
   newline-JSON `call`, a second `hello` cannot be sent through `call`), the `ClientError` types
   (`Down`, `Protocol { client, engine, min, max, detail }`, `Io`) and the shared state-file
   contract (`state`: `DaemonState`, the job/handoff types, the session readers, the daemon log,
   the state-root and socket-path rules). Both sides of the split use this one copy.
4. **The protocol handshake** (2-R101 §3.1): `hello` with `protocol`, `client`; the engine answers
   `{ok, protocol, engine: "codexd", min, max, version}` inside `[PROTOCOL_MIN, PROTOCOL_MAX]`, or
   `{ok:false, error:"E_PROTOCOL_MISMATCH", client, engine, min, max}` outside it. A client sees a
   typed `E_PROTOCOL_MISMATCH` naming both versions — for an out-of-range engine, a refused
   handshake, and an engine older than protocol 1 (it answers `E_NOT_FOUND` to `hello`; "engine
   protocol unknown", "older than protocol 1") — with the `codex daemon upgrade` hint. A missing
   socket is `E_DAEMON_DOWN` with the `codex daemon run` hint. `PROTOCOL_VERSION = 1`.
5. **A connection serves its requests until it is idle for the timeout.** `handle_client` ran with
   a read timeout on a connection accepted from a nonblocking listener — Rust's `accept` copies the
   nonblocking flag, so the read after the first reply returned `WouldBlock` at once and the
   connection closed after one request (a pipelined request only worked if already buffered; the
   one-request-per-connection CLI never saw it). Fixed: the connection is put back in blocking mode
   before the timeout is set (class fix, not a client workaround); `Client::call` still re-opens
   and re-handshakes once if the connection has gone.
6. **The upgrade restart knows the engine.** `service_cmd::spawn_upgrade_daemon` spawns
   `codexd run --adopt` when the recorded binary is the engine (its name starts with `codexd`) and
   `daemon run --adopt` for a `codex` front; the daemon's recorded `binary` is now `codexd`, so the
   upgrade's `prev_binary` is the engine path.
7. **Numbers** (release, M1, 2027-01-01): `codex` 81,604,224 → 81,324,192 B (flat — the dependency
   tree did not change in this cut); `codexd` 3,567,440 B; `codex get` worst single-cell median
   61.5 → 61.6 ms (p95 67.8 → 72.3 ms on `env.PATH --json`; all PASS ≤ 80 ms). The movement arrives
   with the verb move.
8. **Carried to the next order(s)**: the 18 daemon-verb modules (≈13.4k lines: net, models, mount,
   home, jobs, cron, index, recall, embed, tui, theme, fonts, session, contract, secret, service,
   env-tui) move into `codex-daemon` and the CLI forwards over `codex-client` (typed `E_DAEMON_DOWN`
   without an engine) — only then does the dependency guard pass (today `codex-cli`'s normal tree
   still has iroh ×9, libp2p ×56, ort ×1, ratatui ×8, codex-netnode/models/index/jobs/cron/tui) and
   only then do the 53 daemon-verb CLI test files get an engine fixture; the mount adapters become
   `codexd` hidden subcommands (`codex-elevated` stays a separate binary: a setuid engine or front
   would be a surface); the engine hosts netnode serve, models serve, the mount daemon, the index
   and the audit.
