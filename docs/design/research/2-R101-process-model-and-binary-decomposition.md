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
| **ORD-195** | T199 | **the engine split** — **partly done** (D342, `ENGINE-SPLIT-RESULTS.md`, `tests/ENGINE-SPLIT-EXIT.md`): `crates/codex-daemon` with the `codexd` binary (`codexd run`/`status`) holding the moved daemon engine (the control RPC + the `hello` handshake, the lease arbiter, the work/journal seam, the session journal stream, the vault slot, the cron scheduler thread); `crates/codex-client` (the protocol handshake + the RPC client + the shared state-file types); `codex daemon run` execs `codexd run` (compat, unit command unchanged), `codex daemon lease` and the CLI's socket calls go through `codex-client`; typed `E_DAEMON_DOWN` / `E_PROTOCOL_MISMATCH`; **not done in T199**: the domain verbs (net/models/mount/jobs/cron/index/tui/…) still live in `codex-cli` (its dep tree still links netnode/models/index/jobs/cron/tui), so the dependency guard is not switched on; the mount adapters are not `codexd` subcommands; the `9pfuse`/in-process engine roles (netnode serve, models serve, mountd) are not yet hosted by `codexd` | carried to T199-B / ORD-196 |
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

---

## 9. Addendum (owner direction, 2026-12-31, second pass) — placement, the workspace front, the REPL surface revised

### 9.1 The daemon's substance and its scope

Agreed: the LaunchDaemon scenario is valid for a headless Mac that just sits there serving —
and for a desktop it is the same thing running silently. What makes it a daemon is **the
filesystem work, the background jobs and routines, the graph operations it performs on the
system's graphs, and the automations it carries (auto-update, etc.)**; the login keychain caveat
stands (the daemon unlocks lazily after the first login; the LaunchAgent fallback is identical in
effect for a desktop user).

### 9.2 Where the files live: PATH is the front, libexec is the rest

- **On PATH** (`bin/`): `codex` (the REPL + the domain verbs) and **`codex-workspace`** (the
  workspace front) — the two names a user types.
- **In `libexec/codex/`** (not on PATH, not meant to be found): `codexd` (the engine the unit
  runs), the mount/9p adapters (hidden `codexd` subcommands, so no extra files), and the
  setuid `codex-elevated`. The `bin` entries may be symlinks into `libexec` (the Homebrew
  Cellar pattern); the unit's command path is the libexec one.

### 9.3 The workspace front is its own binary: `codex-workspace`

The owner asks whether the workspace UI should be a proper front surface, separate from the
`codex` REPL binary. **Yes** — with the same boundary rule as the rest of 2-R101:

- **What it is**: `crates/codex-workspace` (bin `codex-workspace`) — the terminal workspace:
  panes, the graph views, status bars, widgets, themes, keymaps, the prompt; a **client** of
  `codex-client` (the local graph + the engine RPC), never of the engine crates.
- **Why separate** (the same reasons as 2-R101 §1–§3, now for the UI): the UI's dependencies
  (`ratatui`, terminal crates) and its release cadence are its own; a long-lived session with
  panes and subscriptions has a different memory/CPU profile than a one-shot REPL; a UI crash
  (terminal state) must not take the REPL with it; the workspace is the *primary* surface and
  deserves its own help, views, theme assets and NFR bench (`benches/TUI-NFR.md`); the REPL
  binary stays a language tool.
- **Invocation**: `codex-workspace` (PATH), and `codex i` / `codex --interactive` from the REPL
  binary (execs the sibling `codex-workspace`). `codex tui` stays a hidden alias for a while.
- **What it must not become**: a place where semantics grow. Views are read models over the
  graph; every mutation is the client → engine → gate path.
- **Complement**: a shared `codex-views`/view-model layer in `codex-client` (cell → display
  value, labels, glyph selection from the theme tokens) so the workspace and any future surface
  render the same data the same way; subscriptions over the engine RPC (`watch`) are the
  live-update channel.

### 9.4 The REPL surface, revised

**Kept**: bare `codex` (REPL), `codex <file>`, `codex -` (stdin), `-e`/`--eval '<expr>'` (the
`-c` spelling dropped), `--check`, `-q`, `-V`/`--version`, `-h`/`--help`, `--no-startup`,
`--workspace <dir>`, `--prompt <str>` (the prompt symbol; `--prompt ''` empties it — a
nice-to-have, not first class), the env `CODEX_PATH`, `CODEX_STARTUP`, `CODEX_HISTORY`,
`CODEX_COLOR`, `CODEX_HOME`; the small REPL command set (`:help`, `:type`, `:load`, `:quit`);
`codex.args` after `--`; exit codes 0/1/2/130.

**Dropped**: `-m` (module run), `-l` (preload), `--rc <file>`, `--json` (the REPL's output is
the session; machine output stays on the domain verbs).

**The `-i` clash, resolved**: the owner names the workspace front `i` / `--interactive`
(`codex i`, `codex --interactive`, `codex-workspace`). Python's `-i` (stay interactive after a
script) is **not a REPL flag at all** (§10.5) — there is no after-script-stay flag; run the file,
then `codex`.

**The startup file is not `.rc`.** Names by category:

| category | candidates | reading |
|---|---|---|
| language startup | `startup.codex`, `init.codex`, `prelude.codex` | julia `startup.jl`, python `PYTHONSTARTUP`, ghci `~/.ghci` — a program run before the REPL |
| default program | `default.codex` (owner's suggestion) | "the default program": clear, but reads like a config file |
| session/boot | `boot.codex`, `session.codex`, `welcome.codex` | emphasises the session start |
| book flavour | `opening.codex`, `preface.codex`, `frontmatter.codex` | codex = a book; the opening pages |
| config-tree | `~/.config/codex/startup/…`, `repl.toml` | a settings file, not a program |

**Recommendation**: `~/.config/codex/startup.codex` (alias `init.codex` accepted); the env
`CODEX_STARTUP` points elsewhere; `--no-startup` skips it. (`default.codex` is fine if the owner
prefers it — the file is a program, and `startup.codex` says that more plainly.)

---

## 10. Addendum (owner direction, 2026-12-31, third pass) — the startup and config files

The owner's scheme, with the open choices given an answer:

### 10.1 The files

| file (under `~/.config/codex/`) | what it is | format | loaded by |
|---|---|---|---|
| `config.toml` | **the config of the binaries**: every key the REPL/CLI/engine read, **all defaults written out** so the user can edit any of them | TOML | `codex`, `codexd` |
| `workspace.toml` | **the workspace UI config**: layout, panes, bars, widgets, views, theme, keymaps, prompt | TOML | `codex-workspace` (via `codex i`) |
| `init.codex` | **the REPL startup program** — read at REPL start if it exists | codex language | `codex` |
| `workspace.codex` | **the workspace startup program** — the sequence/customisations run when `codex i` starts | codex language | `codex-workspace` |
| `.secrets` (+ the vault) | secrets — unchanged (D296) | — | — |

**`init.codex` is the name; `startup.codex` is the supported fallback.** Rule: if `init.codex`
exists it is read (and `startup.codex`, if also present, is **not** read — one startup, no
double-init; a hint in `--verbose` names the one used); else `startup.codex`; else none.
`CODEX_STARTUP=<path>` overrides both; `--no-startup` skips whichever would load.

### 10.2 Format: TOML only

The config palette already speaks TOML (`config.toml` tables: daemon, experimental, jobs,
models, network, pkg, ui; D296). YAML would add a second parser, a second comment/typing
discipline and an ambiguity surface (anchors, implicit types, the Norway problem) for no gain in
a Rust project whose own toolchain is TOML. **Decision: `config.toml` and `workspace.toml` are
TOML; no YAML variant.** (If a YAML file ever appears, it is an error naming the TOML path, not
a silent fallback.)

### 10.3 The default dump is generated from one schema

A `ConfigSchema` (key path, type, default, one-line description, since) in the config crate is
the single source of truth; `codex config init` writes `config.toml` **fully** from it (every
key present with its default, grouped under the tables, comments on every key) and
`codex-workspace --init` (or `codex config workspace init`) writes `workspace.toml` the same
way. The generator cannot drift from what the binaries read because both walk the same schema;
`codex config check` reports unknown or mistyped keys with the file and line. The two `.codex`
startup programs are **not** created by default (absent = silent); `--with-startup` writes
commented empty templates.

### 10.4 Precedence

env (`CODEX_*`) > project `.codex/config.toml` (if the palette already reads a project file —
otherwise user only) > `~/.config/codex/config.toml` > built-in defaults. `workspace.toml`
follows the same rule. `codex i` can edit both (and `codex config get|set|list|edit|defaults|reset`
stays the CLI way); a change that is safe to apply live is applied, the rest is marked "restart".

### 10.5 Flags, final

- `--json` **stays** (the owner's correction) on the REPL surface.
- The python `-i` is **not** a flag at all; `i` / `--interactive` is only the workspace front.
  (So `--inspect` from §9.4 is dropped too — there is no after-script-stay flag; run the file
  then `codex` again if wanted.)

---

## 11. Addendum (owner direction, 2026-12-31, fourth pass) — one daemon per machine, and runtime hygiene

### 11.1 "One per machine": what it really requires

The owner's aim: **one daemon per machine** — serving the user, an agent, or all users if the
machine has several — because two daemons for two users is not reasonable. Agreed as the *default
posture*; the spec's own round-14 (§6.2) says the per-user daemon is the identity unit, so the
answer has to distinguish the cases:

| case | one daemon? | how |
|---|---|---|
| single-user machine (the common case) | **yes — one per machine** | the system-scope unit (`/Library/LaunchDaemons`, `/etc/systemd/system`) running **as that user** — the default install; the user's agents (same uid) are clients of it |
| several users | the identity is per user | see below |

**Why a genuinely user-agnostic daemon is not free.** The daemon's per-user work needs the user's
*identity* — the node key in the login keychain — and the keychain is per-user and unlocked by
the user's session: a daemon running as `_codex` (or as another user) cannot unlock it. It also
needs per-user enforcement (grants, audit, lease ownership). So a single cross-user process can
only own the **userless** parts:

- **Model (A) — per-user daemons, shared pages by mmap** (round-14, the current spec): each user's
  daemon holds that user's keychain and audit; the weights and the T0 seed cache are mmapped from
  the machine cache, so the OS page cache keeps **one physical copy** across daemons. N daemons,
  one set of weights, no cross-user IPC. This is why round-14 retired the machine daemon.
- **Model (B) — one `_codex` service + per-user workers** (D21 as amended by round 6): the machine
  daemon (unprivileged `_codex`, socket `/run/codex/codexd.sock`, peer-uid verified on every call)
  owns the model cache, the T0 index and package metadata, brokering embeddings; the user's worker
  holds identity and per-user state. Two process kinds per user, one broker hop, a second socket
  layer — the complexity round-14 removed.

**Recommendation**: keep **A** — the per-user daemon is the identity boundary; the *system scope*
makes it one per machine in the single-user case (what the owner means by "the daemon");
agents that run as the user are the same uid and share that daemon. Re-open **B** only if a real
multi-user deployment appears (it costs the broker hop and a second socket; it buys one process
for the shared parts only). Do **not** build a cross-user daemon that holds users' secrets: the
keychain makes it impossible without lowering per-user security.

### 11.2 Runtime directory: canonical, not /tmp

- **System scope**: `/run/codex/` (Linux; the unit's `RuntimeDirectory=codex`) · `/var/run/codex/`
  (macOS = `/private/var/run/codex/`). Owner root, dir `0755`, sockets `0600`; the unit creates
  and removes it. Short by construction (`/run/codex/codexd.sock` = 22 bytes — the `sun_path` 104
  cap is satisfied without a temp dir).
- **Per-user scope**: `$XDG_RUNTIME_DIR/codex/` (Linux, validated: owned by the uid, mode `0700`)
  or `$TMPDIR/codex/` (macOS, `confstr(_CS_DARWIN_USER_TEMP_DIR)` — the OS per-user temp dir).
  **Never `/tmp`** (shared, sticky, world-writable), never under `$HOME` (104 bytes).
- The daemon checks the path length at start and falls back to the per-user dir with a typed
  warning.

### 11.3 Runtime hygiene and canonicalisation (the checklist the daemon and its helpers follow)

**Path binding and trust**
- Canonicalise once at start; record the canonical root in `daemon.json`; resolve and `stat` the
  parent: refuse a symlinked parent, a parent not owned by the uid (or root for the system scope),
  or one that is group/world-writable.
- Refuse to bind when the existing socket path is a symlink or a non-socket; if a stale socket
  exists, `connect` it first — only on `ECONNREFUSED`, and only when the inode's uid is ours, unlink
  it; never unlink a live socket. Bind to `name.<pid>.tmp` then `rename(2)` (atomic), so a partial
  path never appears. The `daemon.lock` (`flock`) stays the real mutual exclusion.
- Client-supplied paths (share paths, mountpoints, cells): reject absolute paths, `..`, NUL, and
  non-UTF-8 where the namespace is UTF-8; open relative to the volume root (`openat`-style), never
  follow a symlink in a state file (`O_NOFOLLOW`, `O_CLOEXEC` on every fd).
- `umask(0077)` first thing; dirs `0700`, files and sockets `0600`; verify the mode after create
  (a pre-existing world-writable dir is an error, not an override).

**Peer identity**
- On every accepted connection read the peer credentials — `SO_PEERCRED` (Linux) /
  `LOCAL_PEERCRED` + `getpeereid` (macOS) — and check the uid: per-user socket → `uid == our uid`;
  a system-scope socket → map the uid to a user with `getpwuid` (never a uid the client *declares*
  in its payload). A payload identity that conflicts with the peer uid is a refusal, not a
  preference.
- Never root; `NoNewPrivileges`; the only privileged path stays the separate `codex-elevated`
  binary (consent, grant, audit). The daemon never prints a secret to a log — `codex-redact` is on
  the logging path.

**Environment sanitisation for the daemon and the children it spawns**
- Spawn helpers (`codexd mount-fuse`, adapters) with `env_clear()` and a **fixed minimal
  environment**: `PATH` (a fixed list), `HOME`/`CODEX_HOME`, `TMPDIR`, `LANG`, the socket path —
  never the inherited environment; `DYLD_*`/`LD_*`/`LD_PRELOAD` never pass; `chdir` to the root;
  all other fds `CLOEXEC`.
- The unit's environment is explicit: launchd `EnvironmentVariables` = `CODEX_HOME` (and the
  socket if pinned); systemd `Environment=` the same; `UMask=0077`, `RuntimeDirectory=codex`,
  `NoNewPrivileges=true`, `ProtectSystem=strict` with the home writable, `PrivateTmp=true`,
  `ProtectKernelTunables=true`, `ProtectControlGroups=true`, `RestrictNamespaces=true`,
  `RestrictAddressFamilies=AF_UNIX AF_INET AF_INET6 AF_NETLINK`, `CapabilityBoundingSet=`
  (empty), `SystemCallFilter=@system-service`, `LockPersonality=true`, `LimitNOFILE=` — the
  systemd hardened-service pattern; on launchd: `Umask`, `ProcessType = Background`, `UserName`
  (system scope), `HardResourceLimits`.
- Validate `TMPDIR`/`XDG_RUNTIME_DIR`: owned by the uid and `0700`, else ignore (do not use a
  world-writable value).
- Close stdin; stdout/stderr to the journal (launchd/systemd); never log the environment.

