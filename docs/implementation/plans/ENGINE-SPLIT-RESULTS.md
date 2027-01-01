# ENGINE-SPLIT-RESULTS — the engine split: `codex-daemon` (`codexd`), `codex-client`, the protocol handshake (T199 / ORD-195, first cut)

Date: 2027-01-01 · Record: D342 · Exit: `tests/ENGINE-SPLIT-EXIT.md` · Host: Apple M1 (arm64, macOS
27.3.1, 16 GB), rustc 1.101.0, commit e640e2c as the "before" tree.

**Verdict.** The engine runtime moved out of `codex-cli` into a new `crates/codex-daemon` with the
`codexd` binary, and a new `crates/codex-client` owns the control-socket contract (the protocol
handshake, the RPC client, the shared state-file types). `codex daemon run` now execs `codexd run`
with the same arguments. **The rest of ORD-195 is carried**: the domain verbs (net, models, mount,
home, jobs, cron, index, recall, embed, tui, theme, fonts, session, contract, secret, service) still
live in `codex-cli` and still link the daemon-only crates, so the dependency guard is not switched
on; the mount adapters are not `codexd` subcommands; the engine does not yet host the netnode serve,
the models serve or the mount daemon. The order was split at the start (see the ORD-195 `## ACK`):
moving those verbs is ≈13.4k lines across 18 modules and needs a running engine in 53 of the 64 CLI
test files, which is the work of ORD-196 ("the surfaces on `codex-client`") as much as of this order.

## What moved

| piece | now in | notes |
|---|---|---|
| the control socket server (`respond`, `handle_client`), the lease arbiter, the work/journal seam + threads, the session journal stream, the vault slot, the cron scheduler thread, the single-instance lock, `run_daemon`, `spawn_detached` | `crates/codex-daemon/src/engine.rs` (1,806 lines) | moved from `codex-cli/src/daemon_cmd.rs`; the same functions, same ops |
| `DaemonState`, `daemon.json`'s shape, the job/ handoff files, the session readers, the daemon log, the state-root/socket rules (§18.3), the time helpers | `crates/codex-client/src/state.rs` (640 lines) | one copy shared by the engine and the CLI (no duplicated format) |
| `codex daemon run` | `codex-cli/src/daemon_cmd.rs::exec_codexd` | `exec`s `codexd run` with `--socket`, `--state-dir`, `--adopt`, `--detach`; `$CODEXD` overrides the binary path, the default is `codexd` beside `codex` |
| `codex daemon lease`, `secret`'s `vault.get` | `codex-cli/src/daemon_cmd.rs::socket_call` / `socket_try` | through `codex_client::Client` (handshake first); a protocol mismatch is `E_PROTOCOL_MISMATCH` |
| the upgrade rollback / restart path | `codex-cli/src/service_cmd.rs::spawn_upgrade_daemon` | spawns `codexd run --adopt` when the recorded binary is the engine, `daemon run --adopt` for a `codex` front |

`codexd` verbs: `codexd run [--socket <s>] [--state-dir <d>] [--adopt] [--detach]` (the engine in
the foreground, what a unit supervises), `codexd status [--socket <s>] [--state-dir <d>] [--json]`
(the handshake + the `status` op), `codexd --version`. `codex daemon status --json` is unchanged and
talks to the running engine (`service status` → `probe_daemon` → `daemon.json` + the socket).

## The protocol handshake (2-R101 §3.1)

- `codex-client/src/protocol.rs`: `PROTOCOL_VERSION = 1`, `PROTOCOL_MIN = 1`, `PROTOCOL_MAX = 1`;
  the `hello` request `{"op":"hello","protocol":1,"client":"codex"}`.
- Engine answer: `{"ok":true,"op":"hello","protocol":1,"engine":"codexd","min":1,"max":1,
  "version":…}`, or `{"ok":false,"error":"E_PROTOCOL_MISMATCH","client":N,"engine":1,"min":1,
  "max":1}` when the client's protocol is outside the engine's range.
- Client: a matching answer proceeds; an engine outside the client's range, an engine that refuses
  the handshake, and an engine too old to know `hello` (it answers `E_NOT_FOUND`) are all the typed
  `E_PROTOCOL_MISMATCH` naming both versions with the `codex daemon upgrade` hint.
- Every connection starts with the handshake: `Client::connect` → `hello`, then `call`. The engine
  serves a connection in a loop with a 300 ms idle timeout; `Client::call` re-opens (re-handshakes)
  once if the connection has gone.

## The engine fix the handshake exposed

`handle_client` set a read timeout on a socket accepted from a **nonblocking** listener, and Rust's
`accept` copies the listener's nonblocking flag onto the connection — so the second read on a
connection returned `WouldBlock` at once and the connection closed after one request (a pipelined
second request only worked because it was already buffered). The CLI never noticed (one request per
connection). `handle_client` now puts the connection back in blocking mode before setting the
timeout (`crates/codex-daemon/src/engine.rs`), so a connection serves its requests until it is idle
for the timeout.

## Numbers (release, `--offline`, this host, 2027-01-01)

`cargo build --release -p codex-cli` on the before tree (f44481f) and `-p codex-cli -p codex-daemon`
on the after tree; the cold-start bench is `python3 benches/startup_bench.py --bin
target/release/codex --runs 20` (Annex I harness, one fresh process per run, 2 warm-up runs).

| measure | before (e640e2c) | after (this tree) |
|---|---:|---:|
| `target/release/codex` size | 81,604,224 B (81.6 MB) | 81,324,192 B (81.3 MB) |
| `target/release/codexd` size | — | 3,567,440 B (3.57 MB) |
| `codex get fs` median / p95 | 60.9 ms / 63.5 ms | 60.3 ms / 62.7 ms |
| `codex get env.PATH` median / p95 | 61.5 ms / 67.8 ms | 61.6 ms / 68.5 ms |
| `codex get env.PATH --json` median / p95 | 60.6 ms / 64.9 ms | 61.9 ms / 72.3 ms |
| worst single-cell `codex get` median | 61.5 ms | 61.6 ms (PASS ≤ 80 ms) |
| `codex --version` / `--help` median | 16.2 ms / 16.0 ms | 16.3 ms / 15.9 ms |

The before tree was built from `f44481f` (the parent of the T198 sign-off `e640e2c`, docs-only
difference) in a detached worktree sharing this target dir; the bench is the same script and host.
The after numbers are the *whole* `codex` binary — this cut did not change its dependency tree
(the verbs are carried), so the size and cold start are expected to be flat; the new binary is
`codexd` at 3.57 MB, which is what a unit will run. The size and cold-start drop arrive with the
verb move (T199-B), when `codex-cli` sheds `codex-netnode`, `codex-models`, `codex-index`,
`codex-jobs`, `codex-cron` and `codex-tui`.

## Tests

- `crates/codex-client/tests/handshake.rs` (7): matching handshake passes calls; an engine outside
  the range → typed protocol error naming client 1 / engine 2; an engine too old for `hello` →
  typed protocol error ("engine protocol unknown"); a refused handshake names the engine's version;
  a missing socket → `E_DAEMON_DOWN` with the `codex daemon run` hint; `hello` is the handshake's
  own; `ping` reads the engine's pid.
- `crates/codex-client/src/state.rs` unit tests (2, moved from `daemon_cmd`): rfc3339 timestamps;
  job-meta / handoff parsing.
- `crates/codex-daemon/tests/engine_handshake.rs` (2): `codexd run --socket --state-dir` starts the
  engine; the handshake + `ping`/`status`/`lease.acquire`/`lease.release`/`lease.list` answer over
  `codex-client`; `codexd status --json` reports the same pid; a raw client speaking protocol 99 is
  refused with `E_PROTOCOL_MISMATCH` carrying 99 and the engine's range.
- `crates/codex-cli/tests/engine_split.rs` (3): `codex daemon run` without the engine binary →
  `E_DAEMON_DOWN` + hint; `codex daemon run --socket --state-dir` execs `codexd` (same pid) and
  `codex daemon status --json` is live; a pre-handshake engine answers `E_NOT_FOUND` to `hello` →
  `codex daemon lease` reports `E_PROTOCOL_MISMATCH` naming client protocol 1 and the unknown engine,
  with the `codex daemon upgrade` hint.

## Carried (the rest of ORD-195)

1. **The verbs to the engine.** Move `net_cmd`, `home_cmd`, `models_cmd`, `mount_cmd`, `embed_cmd`,
   `index_cmd`, `recall_cmd`, `contract_cmd`, `cron_cmd`, `job_cmd`, `secret_cmd` (the vault side),
   `tui_cmd`/`theme_cmd`/`fonts_cmd`/`session_cmd` (the `codex-tui` users) and `env_cmd`'s tui part
   out of `codex-cli` into `codex-daemon`, with a request per verb (or a generic verb RPC); the CLI
   forwards over `codex-client` and answers `E_DAEMON_DOWN` without an engine.
2. **The dependency guard** (`cargo tree -p codex-cli --edges normal` must not contain iroh,
   libp2p, ort, tantivy, ratatui, codex-netnode, codex-models, codex-index, codex-jobs, codex-cron,
   codex-tui) — today's tree still contains iroh ×9, libp2p ×56, ort, ratatui ×8 and the six
   crates; switched on with item 1.
3. **The test-fixture migration**: 53 of 64 CLI test files exercise a daemon-backed verb with no
   engine running; each fixture must start `codexd` (or the CLI forwards to a test engine).
4. **The mount adapters as `codexd` hidden subcommands** (`codexd mount-fuse --driver …`), with
   `codex-mount-fuse` no longer installed; `codex-elevated` stays a separate binary (setuid/sudoers
   surface — a setuid engine or front must not exist).
5. **The remaining engine roles**: netnode serve, models serve, the mount daemon (`codex-mountd`),
   the index, the audit.
6. **The unit's command**: unchanged — `ExecStart=<bin> daemon run` (`codex`), which now execs
   `codexd run`; ORD-197 switches the unit to the libexec `codexd` path.
7. The before/after size + cold-start numbers will show movement only once item 1 lands.
