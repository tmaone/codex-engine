# 2-R101 — Process model and binary decomposition: the engine (`codexd`), the surfaces, the helpers

**Date:** 2026-12-31 · **Status:** draft (owner review) · **Related:** spec §6.2 (process model, round-14: one per-user daemon), §18.2 (the daemon unit), §18.5 (upgrade handoff), D21 (amended by round-14), D308/D309 (the surfaces, the domains), 2-R100 §13–14 (the mount layering)

---

## 1. The problem, stated precisely

The **implementation is monolithic in the binary, but fragmented in the process**. Today:

- **One binary — `codex`** — links every heavy dependency in the workspace: `codex-netnode`
  (iroh, libp2p), `codex-models` (ort), `codex-index` (tantivy), `codex-tui` (ratatui), mcp,
  journal, secrets, cron… (`crates/codex-cli/Cargo.toml` depends on 24 workspace crates). The
  debug binary is ~210 MB; every surface pays for the engine's dependencies and compile time.
- **The roles are separate subcommands started by hand**, not one engine: `codex daemon run`
  (control socket, lease arbiter, jobs), `codex net serve [--iroh|--libp2p]` (the node), `codex
  models serve` (model serving), `codex mount` (spawns `codex-mount-fuse`), `codex cron` jobs —
  each a subcommand of the same binary, each started separately.
- The spec's process model (§6.2, round-14) says the opposite shape: **one per-user daemon**
  (`LaunchAgent` / `systemd --user`) plus a per-user worker, MCP bridges and CLI/TUI clients;
  the heavy shared things (weights, the T0 index) live in the daemon.

So the two axes are crossed: the *code* is one lump; the *processes* are many loose subcommands.
The owner's steer: **individualise the daemon** — a self-contained, autonomous, always-there
engine — and separate the **front** (surfaces) from the **back** (engine), with the daemon not
needing the user's regular involvement.

## 2. The target process model

| Process | Binary | Lifetime / how started | Owns | Heavy deps | Clients |
|---|---|---|---|---|---|
| **Engine** | `codexd` | the unit (`dev.codex.engine.daemon`, `codex-daemon.service`), KeepAlive, started at login or on demand (socket activation), restarted on upgrade | the **control RPC** (socket), the **node** (iroh/libp2p serve, roster, shares, mirrors), the **model service** (serve, embedder, quotas), the **mount daemon** (volumes, adapters), the **scheduler** (jobs, cron), the **lease arbiter**, the **index** (tantivy), the **audit** logs, the **secrets** access, health + roles | iroh, libp2p, ort, tantivy, netnode, models, index, jobs, cron, vfs/mountd | every client below |
| **Front — CLI** | `codex` | per invocation (one-shot) | nothing; local graph reads in-process; daemon-backed domains over the socket | clap, codex-graph, codex-proto, codex-client | the user, scripts |
| **Front — TUI** | `codex-tui` (or `codex` with the `tui` feature) | per session | nothing | ratatui + codex-client | the user |
| **Front — REPL / eval** | `codex` (bare) | per session | nothing | codex-lang + codex-client | the user |
| **Front — MCP bridge** | `codex mcp` | per MCP client (stateless, V40) | nothing | JSON-RPC + codex-client | MCP hosts |
| **Front — jobs / script** | `codex` one-shot | per job | nothing; submits to the engine's scheduler | codex-client | cron/jobs |
| **Helpers** | `codex-mount-fuse`, `codex-mount-fskit`, `codex-9p`, `codex-elevated` | spawned by the engine or by the CLI | the transport or the privilege | libfuse-t / fuser / FSKit; setuid | the engine |

One user, one engine. Round-14 of §6.2 retired the machine daemon and the broker; the per-user
daemon mmaps the shared weights and the T0 seed cache from a machine cache directory so several
daemons share pages through the OS. **The spec's `codex worker` process** (per active session)
is the one open question: the implementation does not need a separate worker if the engine
carries the write queue and the watchers; either implement the worker as an optional child for
the session-heavy roles, or amend §6.2 to say the per-user engine is the worker (a D record).

## 3. The boundaries that make it hold

1. **The socket is the contract.** The JSON request/reply the daemon socket already speaks becomes
   a *versioned* public contract: a `protocol` handshake with min/max, one crate owns the
   types, every error is the typed envelope. Both binaries are built from the same workspace and
   released together, but the handshake lets a newer CLI meet an older engine with a typed
   "upgrade needed" instead of a parse failure.
2. **Local vs daemon domains.** The address layer is the primary interface (§37.7): reading the
   local graph (`codex get`, `codex tree`, `codex graph …` for env/fs/bin/shell) is **in the
   CLI** and needs no engine — the M0 cold-start budget (≤ 80 ms `codex get`) depends on it.
   Daemon-backed domains — `net`, `share`, `models` (serve/infer), `mount`, `jobs`, leases,
   `daemon` (§18.2) — go over the socket; if the engine is not running the CLI either
   auto-spawns it (§6.2 auto-spawn with backoff) or answers a typed `E_DAEMON_DOWN` with the
   hint. Never a silent fallback that changes semantics.
3. **Dependency direction is enforced, not wished.** The front crates (`codex-cli`,
   `codex-client`) must not depend on `codex-netnode`, `codex-models`, `codex-index`,
   `codex-jobs`, `codex-cron`, `codex-mount*`, `codex-tui`. A CI guard (`cargo tree -p codex-cli
   --edges normal | grep -E 'iroh|libp2p|ort |tantivy|ratatui'` must be empty) keeps the
   boundary honest the way `clippy -D warnings` keeps the code honest.
4. **One audit, one gate, one state.** Everything the engine does is the same code path the CLI
   uses today (the gate, the audit, the netnode client) — the split moves *where* it runs, never
   *what* it does. State lives in files (already): the engine is crash-only and restarts clean.
5. **The engine's autonomy.** The unit is the supervisor: `KeepAlive`/`Restart=always`, socket
   activation so that the first client wakes the engine, `SIGHUP` reload of config, log rotation
   to the journal, idle policy (unload the ONNX scratchpad after 30 s, round-14), health and
   **roles** on `daemon status --json` (net up/down, models loaded, mounts attached, jobs queued,
   leases held), and the §18.5 upgrade handoff for a separate binary (stop → swap → start →
   verify → roll back). Peer credentials checked on the socket (`getpeereid` / `SO_PEERCRED`);
   one user only; never root.
6. **Surfaces ride one client crate.** `codex-client`: (a) the local graph reader, (b) the engine
   RPC client. Each surface — CLI, REPL/eval, script, jobs, MCP, TUI — is a thin presentation
   adapter over it. A surface is not a place where logic grows; MCP is stateless; the TUI is a
   view; the REPL is the language crate over the client.

## 4. What the split buys (and what it costs)

| Measure | Today | After | Note |
|---|---|---|---|
| `codex` binary size | links 24 crates incl. iroh/ort/tantivy/ratatui | front only (graph, proto, client, lang) | release size and cold start both fall; measure before/after |
| `codex get` cold start (p95 ≤ 80 ms) | met, but at risk as crates grow | decoupled from the engine's deps | the budget stays an Annex I gate |
| compile time per change | any front change rebuilds netnode/models/index | front-only changes rebuild the front | the 150-turn order budgets benefit too |
| engine build | one binary | `codexd` is the big binary — built once, upgraded independently | `daemon upgrade` (§18.5) already exists |
| UX | the user starts `codex net serve` and `codex daemon run` | install the unit once; the engine is always there | "autonomy, function, capability, manageability, upgradability" |
| failure domain | one binary, many roles | jobs/net/models/mounts live and die with the engine; a CLI crash never drops a share | — |

Costs: a second binary to ship, sign and install (the tarball carries both — trivial), the
protocol versioning discipline (worth having anyway), and the temptation to put logic in the CLI
"just this once" (the CI guard answers it).

## 5. Order of work

| order | T | what | depends |
|---|---|---|---|
| **ORD-195** | T199 | **the engine split**: `crates/codex-daemon` (the control RPC + the roles: netnode serve, models serve, mountd, scheduler, arbiter, index, audit) and the `codexd` binary; `codex daemon run` execs `codexd` (compat); the CLI loses the daemon-only deps; the CI dependency guard; the protocol handshake; before/after size + cold-start numbers | — |
| **ORD-196** | T200 | **the surfaces on `codex-client`**: the client crate (local graph read + RPC); the CLI, the REPL/eval, the script, `codex mcp`, `codex-tui` (separate binary) over it; `codex tui` execs `codex-tui` | ORD-195 |
| **ORD-197** | T201 | **the engine's autonomy**: the unit runs `codexd`; socket activation; roles on `daemon status --json`; `SIGHUP` reload; idle policy; log rotation; upgrade handoff against the separate binary; the system scope | ORD-195 |

## 6. The decision to take

Whether the spec's `codex worker` (per-session process) is kept: the engine owns the write queue,
the watchers and the per-user T2 index; a separate worker is only worth it for heavy per-session
work the engine should not serialise (a second session's index, a long write batch). The
recommendation: **the per-user engine is the only long-lived process for v1** — amend §6.2's
table (a D record) and keep the worker name as a possible future child; do not build an empty
process today.

---

## 7. Sources

- Spec §6.2 (process model; the round-14 per-user collapse), §18.2 (the daemon verbs, the unit
  names, the system scope), §18.5 (the upgrade handoff), §37.7 (the address layer primary).
- D21 (one machine daemon — amended by round-14), D308 (the surfaces), D309 (the seven domains,
  the help registry), D332 (release packaging), D314 (the arbiter).
- Code: `crates/codex-cli/Cargo.toml` (24 workspace deps); `crates/codex-cli/src/daemon_cmd.rs`
  (`run_daemon`, the socket server); `net_cmd.rs` / `models_cmd.rs` (`serve`, `serve_iroh`,
  `serve_libp2p`); `crates/codex-cli/src/mount_cmd.rs` (the helper spawn).
- 2-R100 §13–§14 (the mount layering: the adapter is already thin; the engine owns it).

---

## 8. Addendum (owner direction, 2026-12-31) — the roles, the names, the scope default, what is absorbed

The owner's refinements:

### 8.1 The daemon's hook-up: scope default and the keychain caveat

The intent is an **always-there daemon**: install it into the system scope
(`/Library/LaunchDaemons/dev.codex.engine.daemon.plist`, running as the installing user per §18.2;
Linux `/etc/systemd/system/codex-daemon.service` with `User=`), and if the user declines, a
**user LaunchAgent** (`~/Library/LaunchAgents/…`) "is effectively the same thing". So `codex
daemon install` should propose the system scope first (consent through the elevated path; the
plist's `UserName` is the installing user) and fall back to the user scope on refusal
(`--user` explicit, or recorded `daemon.mode` in the graph).

**Caveat to design for** (macOS): a LaunchDaemon that runs as the user starts at **boot, before
the user logs in** — the login keychain is locked then. The daemon must start anyway (status,
queue, socket), report `keystore: locked`, and unlock lazily (retry when the session/keychain is
up; the node key stays in the credential store); it must not refuse to start because of the
locked keystore. The LaunchAgent (at login) has the keychain ready — the fallback is also the
simpler path.

### 8.2 The installed binaries: three, not many

| file | role | notes |
|---|---|---|
| `codex` | **the front**: the REPL default (pythonic), the seven domain verbs, `codex mcp`, and **`codex desk`** (the workspace terminal; the primary mode) | one binary; the workspace UI (`ratatui`) is linked in the front — it is a surface, not a separate install |
| `codexd` | **the engine**: the control RPC and every long-lived role; also the home of the **mount adapters** as hidden subcommands (`codexd mount-fuse …`, `codexd 9p`) spawned as children (process isolation, same binary) | links libfuse-t conditionally (build probe), stub otherwise — the current `codex-mount-fuse` pattern, moved |
| `codex-elevated` | **the privileged helper** — setuid/sudoers | stays separate on purpose: a setuid engine (network-facing, parsing packets) or a setuid front (clap + graph) would be a serious surface; a dedicated tiny binary is the least-privilege answer. **Never** share an inode/argv[0] with a setuid binary |

`codex mcp` is a subcommand (the MCP host launches `codex mcp`; stateless stdio JSON-RPC) — not a
separate binary. `codex desk` is the **name of the workspace terminal** (the old `tui` surface):
the name carries the product (a codex is an open book; the desk is where it is open), avoids
"tui"/"gui" and "IDE", and does not collide with the seven domain nouns or the surface verbs. A
shell alias/symlink `codex-desk` (argv[0] dispatch) is optional; the one binary stays `codex`.

### 8.3 The REPL binary, pythonic/julia-shaped

`codex` (bare, TTY) starts the interactive REPL; `codex <file>` evaluates a file; `codex -` reads
stdin; the ergonomics follow the two references (not the language):

| shape | python | julia | codex |
|---|---|---|---|
| evaluate an expression | `python -c '…'` | `julia -e '…'` | `codex -c '…'` (also `-e`) |
| run a script | `python file.py` | `julia file.jl` | `codex file.codex` |
| interactive after | `python -i file.py` | `julia -i` | `codex -i [file]` |
| syntax check only | `py_compile` | `julia --compile=min` | `codex --check` |
| module/verb run | `python -m mod` | `julia -m mod` | `codex -m <module>` (graph-native module/verb) |
| load before run | `PYTHONSTARTUP` | `--load`/`-L` | `codex -l <module>` / `CODEX_STARTUP` |
| search path | `PYTHONPATH` | `--project` | `CODEX_PATH`; `--workspace <dir>` |
| history / prompt | readline | JULIA_HISTORY | `CODEX_HISTORY`, `--prompt`, `CODEX_COLOR` |
| quiet | `-q` | `-q` | `-q`, `--json` |
| version / help | `-V` / `-h` | `-v` / `-h` | `-V`/`--version`, `-h`/`--help` |
| script args | `sys.argv` | `ARGS` | `codex.args`; `-- args…` |
| startup file off | `-S` | `--startup-file=no` | `--no-startup` / `--rc <file>` |

REPL commands stay a small set (`:help`, `:type`, `:load <file>`, `:quit`), with the language's
own `help`/`exit` as aliases; the startup file `~/.config/codex/repl.rc` is optional and silent.

### 8.4 What follows for the orders

- **ORD-195** (engine split): the mount adapters are absorbed as `codexd` hidden subcommands;
  `codex-elevated` stays a separate binary (the reason recorded in the record).
- **ORD-196** (surfaces on `codex-client`): the workspace terminal is `codex desk` inside the
  `codex` binary (not a separate `codex-tui` binary); `codex mcp` stays a subcommand.
- **ORD-197** (engine autonomy): `daemon install` proposes the system scope first
  (`/Library/LaunchDaemons` / `/etc/systemd/system`, consent through the elevated path), falls
  back to the user scope; the lazy keystore unlock when the keychain is locked at boot.
- **ORD-198** (new, T202): the REPL ergonomics of §8.3 (flags, env, startup file, REPL commands,
  exit codes, args) — the python/julia-shaped front.

