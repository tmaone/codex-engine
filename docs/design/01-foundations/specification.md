# Foundations and architecture

*Reading edition — generated from `docs/implementation/spec/` by `tools/docs/build_design.py`. The normative source is the implementation spec; this is the same text grouped for a reader.*


## 6. Architecture

> **In brief** — *Concept:* the component architecture, the process model, where state lives, and the read and write paths in one page each · *Basis:* C4 for the per-user session; the round-1 layer design · *Stance:* one daemon, thin clients, a broker for heavy shared models, one writer per file · *Implementation:* Rust crates; unix socket IPC; state under the user's own directories · *Edges:* personal mode (daemon is the session) vs machine mode (worker per user)

### 6.1 Components

A cargo workspace; dependency direction strict, `codex-proto` depends on nothing but serde.

```
crates/
  codex-proto     values, cell-path grammar, facets, error taxonomy, wire types
  codex-lang      parser + evaluator for §8, value operators, Session trait, builtins (no I/O)
  codex-graph     node store, MountResolver + ChangeSource traits, resolvers, epoch, overlay, layers
  codex-recipe    component recipes, switch schemas, flag help derivation, provider table
  codex-formats   adapters: fish, zsh, bash, toml, json, jsonl, yaml, xml, plist, ini, csv, env, help, generic
  codex-write     planner, validator, committer (metadata-preserving), snapshots, history, journal
  codex-run       CommandProxy, argv allowlist, timeout, output capture
  codex-pkg       brew, apt, nix managers; metadata ingestion; description acquisition (D9)
  codex-index     tantivy schema, vector sidecar, path dictionary, embedder client, redaction, recall
  codex-jobs      tokio-cron-scheduler; job nodes
  codex-daemon    the process(es) of §6.2: session worker, machine daemon, broker role
  codex-mcp       stdio bridge (rmcp) → worker RPC
  codex-tui       ratatui client
  codex-cli       argv front end
```

Dependency rules that keep this from recombining into a ball of mud:

- `codex-proto` is pure data + parser. No I/O, no async, no platform code. Both the MCP bridge and
  the TUI speak it, so a field added there appears on both surfaces by construction.
- `codex-lang` is pure evaluation over a `Session` trait — no sockets, no files. Both an endpoint
  and a session worker link it (C5). What cannot happen: a value operator that quietly becomes a
  source op. The trait is the line.
- Adapters depend on `codex-proto` and `codex-graph` only. An adapter never touches the filesystem
  except through the buffer it was handed; that is what makes the round-trip property test (INV1–INV3, Annex J.1)
  possible.
- `codex-write` is the only crate that calls `rename(2)`. Nothing else in the workspace may write.
- `codex-daemon` is the only crate that spawns watchers or holds long-lived state.

**Round-14 (C87-17) — three concentric rings.** The workspace is split at hard IPC/crate seams:
**Ring 1 — Core Kernel (v1.0, shippable headless):** `codex-graph`, `codex-write`, `codex-lang`,
`codex-contract` + scheduler, `codex-journal`, CLI/REPL, MCP. **Ring 2 — Grounding & Intent Pack
(v1.1):** toolcards, `dev`/`container`/`net` resolvers, seeds/Nix, hybrid recall (§25–§26), NL→
Contract compiler (§14–§15, §27). **Ring 3 — Replaceable Workspace Client (v1.2):** TUI pane tree,
PTY relay, micro-panes, bars, themes/fonts/motion (§21). No Ring 1 or Ring 2 requirement depends on
Ring 3; Ring 3 is a client of Ring 1 IPC only. §29.1's crate list is the single workspace manifest.

### 6.2 Process model (C4 revision)

> **Round-14 (C87-18) supersedes the machine-daemon model below.** There is no `_codex` machine
> daemon, broker or multi-user socket: each user runs one per-user daemon that `mmap`s read-only
> shared weights and T0 seeds from a machine cache (see the round-14 block at the end of this
> section and §19.9). `personal` and `machine` are one architecture. The table and the `machine`
> mode text below are retained as the history of D21.

v0.1 had one daemon per user. Round 1's objection was weight: on a machine with several accounts
and several agents, N daemons means N copies of the one thing that is actually expensive — the
embedding model, and the tier-0 corpus that is identical for everyone. The model adopted: **one
machine daemon that owns what is heavy and shared; one light session worker per active user.**

| Process | Runs as | Lifetime | Owns | Holds a model? |
|---|---|---|---|---|
| `codexd` (machine daemon) | dedicated unprivileged service user (`_codex`) | boot / login to shutdown | the machine socket, the **broker** (model sessions), the T0 shared cache and index, package metadata, system jobs | **yes** |
| `codex worker` (session) | the user, forked by that user's own client | while the user has a session; exits after 15 min idle | that user's mounts (their roots + T0), overlay, write queue, watchers, T2 index, `ctx`, grants, audit | no |
| MCP bridge | the user | per MCP client | nothing | no |
| CLI / TUI | the user | per invocation / session | nothing | no |

Two deployment modes over the same code:

- **`personal`** — one process in the user's session does everything: machine daemon, broker and
  session worker collapse (`codex daemon --personal`). This is the default on a single-account
  laptop, and the only mode CI needs to exercise the language, write path and index.
- **`machine`** — `codexd` is installed as a LaunchDaemon / systemd system unit under `_codex`,
  sockets under a system runtime dir (`/var/run/codex`). Each user's client auto-spawns its own
  `codex worker` (socket in `$TMPDIR`/`$XDG_RUNTIME_DIR`, mode `0600`, dir `0700`); the worker
  connects to `codexd` for embed requests and the shared T0 index, and `codexd` verifies the peer's
  uid from the socket (`getpeereid` on macOS, `SO_PEERCRED` on Linux) on every call. A worker with a
  uid other than its own is refused — a session cannot borrow another's identity.

Why this shape and not the sshd pattern (root controller that forks per-user workers): root would
reintroduce a privileged listener (D17 says never), and per-thread credential switching for file
I/O does not exist on macOS. The unprivileged split gets the memory win — one model, one shared
tier-0 index — with neither problem. What it costs: the broker hop for each embed (a UDS round trip
per query, single-digit ms locally) and one extra process per active user.

Details that still hold from v0.1:

- **Auto-spawn.** A client that finds no worker socket spawns `codex worker --detach` and retries
  with backoff for up to 2 s. Nothing else has to be running for reads.
- **MCP bridge per client**, stateless (V40: MCP 2026-07-28 has no handshake, no sessions),
  restartable without loss.
- **CLI fallback.** With no worker, one-shot reads run the embedded engine; a write takes an
  advisory `flock` on the target file and runs the full plan/commit/verify path in-process — the
  same guarantee minus the queue.
- **Never privileged.** Neither process is root. Paths needing root yield `E_FORBIDDEN` with a hint
  naming the exact `sudo codex-elevated …` command (D17, §19.7). The machine daemon's authority is
  strictly smaller than any user's: it reads T0 and writes its own cache, nothing else.
- **Socket path length.** macOS caps `sun_path` at 104 bytes; the per-user socket lives under
  `$TMPDIR` or a short alias, never under a deep home path.
- **Shared tier-0, per-user tier-2.** T0 nodes (system configs, `/usr` binaries, package metadata)
  are identical for every session: cached and indexed once in `codexd`, read-only to workers. T2
  (the user's own files) is per worker and never leaves it. The split is by tier, which is exactly
  what `@tier` already records (§7.4).

D21 records this decision; §F keeps Q18 open on whether the machine mode ships in v1 or lands
after the personal mode is usable.

**Round-14 (C87-18) — `machine` mode collapses into one per-user architecture.** The `_codex`
machine daemon, the second socket layer, the broker hop and the T0/T2 index split are retired
(`D21` amended, `Q18` closed): every user's daemon is a `LaunchAgent`/`systemd --user` instance
that `mmap`s read-only shared model weights and the T0 seed index from a machine cache directory
(populated by package install or an optional one-shot `codex seed-sync`). The OS page cache shares
those pages across daemons with zero broker process and zero cross-user IPC; only the transient
ONNX activation scratchpad (~20–40 MB, unloaded after 30 s idle) is private. The per-user `codex
worker` process and the MCP bridge remain clients of that user's daemon.

### 6.3 Where state lives

One resolver (the `directories`/`dirs` convention), stated per platform because macOS users expect
`~/.config` for CLI tools anyway:

| Kind | Linux | macOS | Contents |
|---|---|---|---|
| config | `$XDG_CONFIG_HOME/codex` | `~/.config/codex` | `config.toml`, `providers.toml`, `agents/<id>.toml`, `fn/`, `prompts/`, `routines/`, `domains/`, `profiles/<name>/` (v3.12) |
| cache | `$XDG_CACHE_HOME/codex` | `~/Library/Caches/codex` | models, index, package-description corpus, eval sets |
| state | `$XDG_STATE_HOME/codex` | `~/.local/state/codex` | audit log, snapshots, history, jobs db |
| runtime | `$XDG_RUNTIME_DIR/codex` | `$TMPDIR/codex` | socket, lock files |
| data | `$XDG_DATA_HOME/codex` | `~/.local/share/codex` | built-in provider tables, authored descriptions |
| machine (only in `machine` mode) | `/var/lib/codex` · socket `/var/run/codex/codexd.sock` | `/usr/local/var/codex` · socket `/usr/local/var/run/codex/codexd.sock` | `_codex`-owned: model cache, T0 index, package metadata, shared sockets |

### 6.4 Read path

```
client ──cell path──▶ proto::parse ──▶ graph::resolve ──▶ resolver chain
                                                        │
                        ┌───────────────────────────────┴──────────────┐
                        ▼                                              ▼
                 skeleton (listing, env, PATH)              adapter::parse (file, lazy)
                        │                                              │
                        └──────────────▶ Node { value?, facets } ◀─────┘
                                                │
                                  serialize: facets requested only
```

Facet request discipline: a client asks for the facets it needs (`resolve(path, facets=["@value",
"@type"])`), and a facet that requires a parse triggers it. This is what keeps NFR1 reachable — a
listing never parses a file, and a `@type` request on an unparsed file costs the parse.
The transcript's "implicit unwrapping" (T2) is exactly this rule, made explicit.

### 6.5 Write path (summary; §24 is the normative text)

```
mutate(path, op, value)
   → resolve → authorize(grant) → adapter.plan (anchor, not offsets) → adapter.validate
   → overlay update (readable immediately)  ──ack──▶ client
   → queue (coalesce ≤ 25 ms) → committer: CAS on content hash, copy metadata, write temp,
     fsync, rename, fsync dir, re-read + verify, snapshot, epoch++, index delta, resume
```

## 9. Subsystem: coherence

> **In brief** — *Concept:* coherence between three copies (disk, cache, overlay): epochs and the six rules, watchers, compare-and-swap on every write, visible index lag, process-local facts, stated residual risks · *Basis:* the v0.1 coherence design; V rows on file watching · *Stance:* every mutation bumps the epoch; a stale plan is refused, not repaired · *Implementation:* overlay before disk on reads; CAS checks carry the epoch · *Edges:* not yet reviewed; the residual risks of §9.7 are named, not solved

Three copies of the truth exist at once (four with the index), and the source assumed they agree.
They will not. This section is the model that keeps them orderable.

### 9.1 The copies

| Copy | Authority | Updated by | Fails how | Repaired by |
|---|---|---|---|---|
| **Disk** | authoritative | anything on the machine | — | — |
| **Graph cache** (parsed values, facets) | derived | read on demand; invalidated by watcher | stale value served after an external edit | hash re-check on stale hit; epoch bump |
| **Overlay** (pending writes) | intention, not truth | `set`, `append`, `remove` | applied to a base that has since changed | CAS — never rebase silently |
| **Index** (tantivy + vectors) | derived, lagging | after commit; background pass | misses new content, serves deleted content | tombstone + content hash; `@stale`, `ttlMs` |

### 9.2 Epochs and the six rules

1. **Epoch is a counter, not a clock.** `u64`, incremented on every successful commit and every
   watcher-detected change. Nodes record the epoch they were materialised at; a result set records
   the epoch it was computed in.
2. **The hash is the identity of content, the epoch is the identity of a moment.** A cache entry is
   keyed by `(path, blake3(bytes))`, so an epoch bump does not invalidate a parse whose bytes did
   not change — the same file re-read after an unrelated write is a hit.
3. **Invalidation is by observation, not by trust.** `notify` is an optimisation; the `stat` and
   hash after it is the truth. mtime alone is never sufficient (coarse timestamps, `mv -p`, a
   restored backup with an old mtime).
4. **Reads see the overlay first** (read-your-writes, R8), then the cache, then disk.
5. **The index is never read for correctness.** A recall result carries `@stale` and a `ttlMs`;
   the client that acts on a card is expected to `resolve` the cell before mutating it, and the
   card includes the hash so the mutation can carry `expect_hash`.
6. **Writes are serialised per file** in the daemon's queue, in submission order, one plan at a
   time. Two pending writes to two keys of one file are applied as two sequential patches, each
   anchored structurally (D5, §24).

**Round-14 (C87-16, C87-2) — epoch pair and overlay isolation.** The graph epoch becomes
`Epoch { t0, user }`; `t0` is shared by the daemon, `user` is per-uid and never crosses a uid
boundary (NFR15). Dirty overlay entries are scoped to the writing `(client_id, patch_id)`: other
clients in the same session read last-committed state (Read Committed), the writer reads its own
writes (Read-Your-Writes). An async commit that fails after `accepted` drops the patch and emits
`write.failed { patch_id, base_hash, disk_hash }`; coalesced write B is chained to A's result hash
and re-planned once or aborted with `E_CONFLICT`.

### 9.3 Watchers

- One watcher per mount root that has one (`fs`, `config`, `env` files, `pkg` metadata dirs),
  recursive, via the `notify` crate (9.0).
- Events are debounced at 75 ms and coalesced per path; directories are treated as "one of my
  children may have changed" and children are re-stat'ed lazily rather than eagerly re-listed.
- macOS FSEvents is directory-granular and can coalesce or drop; the handler therefore re-lists
  the affected directory rather than trusting a per-file path from the event. This is the one place
  where the Linux and macOS paths genuinely differ, and it is contained here.
- **Self-suppression by content hash**: the committer records `(path, new_hash)` in an
  `own_writes` set *before* the rename; an event for that path whose re-hash matches is dropped.
  mtime-based suppression (the transcript's "suppression token") is not enough on a filesystem that
  coalesces events, and this is the bug it prevents.

**Round-14 (C87-13, C87-2) — watchers and `own_writes`.** Recursive `$HOME` watching is replaced by
demand-driven **parent-directory** watches for materialised config/env/pkg dirs and open panes,
Linux budget `min(2048, max_user_watches / 8)` with LRU eviction to stat-on-read, default ignores
(`.git`, `target`, `node_modules`), unified `IN_Q_OVERFLOW`/FSEvents stale-epoch rescan, and
watching the parent (never the file inode) so atomic rename cannot detach it. `own_writes` entries
are `(canonical_path, new_hash, expires_at = now + 2 s)` inserted **before** `renameat` and consumed
on the first matching event (C87-2). Pagination and `children` cursors key per directory
`(dev, ino, mtime, listing_hash)`, not on a global epoch.

### 9.4 Conflict: every write is a compare-and-swap

A patch carries `base_hash` — the hash of the file **at plan time**. At commit the committer
re-reads and hashes the file. If `hash(disk_now) != base_hash`, the write is refused with
`E_CONFLICT`, carrying both hashes and, when the adapter can produce it, a diff between the planned
result and the current content. Three outcomes, chosen by the caller:

| Option | What it does |
|---|---|
| `retry: re-plan` (default for `mutate` with `expect_hash` omitted) | re-resolve the anchor in the new content and re-plan **once**; if the anchor no longer exists or the value at the anchor already equals the target, return `E_ANCHOR_GONE` / `ok: unchanged` rather than forcing |
| `expect_hash = <h>` | no retry: the caller asserts the version it saw; mismatch is an error to the caller, which is what the agent surface uses (a card carries the hash) |
| third party changed the file *after* our rename | undetectable at commit. Detected at the next hash-check; recorded as an `overwritten_by_other` warning in the next read's facets for that cell (kept for one epoch). This is the true last-writer-wins residual (§9.6) |

### 9.5 Index lag is visible

`status()` reports `index_epoch`, `index_lag` (nodes whose content hash differs from the indexed
one) and `semantic_coverage` (share of nodes with a vector). Recall responses include
`{"ttlMs": …, "stale": bool, "coverage": …}`. The point is not to hide the lag but to make it
impossible to mistake the index for the graph.

### 9.6 Process-local things that are not files

`env.PATH` is the environment of the **daemon**, which was started at login-ish and will drift from
a shell that ran `set -gx PATH` since. This is not a bug to be papered over:

- `env.*` reports `@source = "daemon"` and `@stale_after` (the epoch of daemon start);
- a shell-derived view is a *different* node: `shell.fish.env` is computed from `config.fish` and
  `/etc/fish/conf.d/*` with a documented approximation (no command substitution, no `eval`), and
  carries `@desc_origin = "derived"` plus the list of files it read;
- a bare `env.X = v` (no plane target) is refused with `E_AMBIGUOUS`, naming the writable planes:
  `env.X@scope["user-shell"]`, `env.X@scope["user-login"]`, `env.X@scope["program"]`, `@session`.
  A target that names a writable plane dispatches to §10.4 (managed shell block or LaunchAgent
  plist). This keeps the graph from lying about process state while allowing explicit plane writes.

### 9.7 Residual risks (stated, not solved)

- A foreign process holding an open fd across our rename writes to an unlinked inode; its next save
  clobbers ours (V39). Mitigation: hash verification on read, the `overwritten_by_other` warning,
  snapshots. No lock protocol is shared with editors.
- `defaults`/cfprefsd: never written by us directly (V34), so the class is avoided rather than
  managed.
- Nix: home-manager re-links on the next activation and moves the user's file aside (V33). We
  refuse the write; a user who insists uses `--detach` (P2) and is told what will happen.

## 17. Interfaces

> **In brief** — *Concept:* the interface: one schema with two front ends, the MCP tool surface, the result envelope and error taxonomy, pagination, resources and subscriptions, the CLI, and the TUI/REPL bindings · *Basis:* T5; the MCP specification; C11 · *Stance:* parity: every action a person can take is a tool an agent can call, with the same envelope · *Implementation:* JSON-RPC over stdio and the unix socket; stream handles for large sets · *Edges:* the error taxonomy is shared with the contract's error classes (§16.9)

### 17.1 One schema, two front ends

`codex-proto` defines the request/response types once. The MCP bridge serialises them to MCP tool
results; the CLI to JSON on stdout; the TUI to widgets. Any field added there appears everywhere.
This is what keeps R17 and R19 from drifting apart over time.

**Versioning (v1.1, from C80).** The daemon and its clients live on the same machine and ship
together: there is no backward compatibility to keep and none is promised (D118). The protocol
carries `protocol: 1`; a client that finds a different major at the handshake refuses to attach
and prints the one-line fix (restart the client after the daemon updated). The MCP surface is
renegotiated per connection (its revision is negotiated by the handshake itself). A remote daemon
is out of scope for the first release; when it arrives it brings its own version rule (fail the
handshake, do not half-speak). Two interfaces (agent, user) could have been two binaries; they
are two front ends of one client build because they share the schema.

### 17.2 MCP tool surface

Targets MCP **2026-07-28** (V40): no handshake, no session, client capabilities in `_meta`. Tool
names are unprefixed; the transcript's `sys_resolve`/`sys_search`/`sys_mutate`/`sys_exec` map 1:1 to
`resolve`/`recall`/`mutate`/`exec` (D12 merges the two discovery names into one).

| Tool | Arguments | Annotations | Behaviour |
|---|---|---|---|
| `resolve` | `path`, `facets?=["@value"]`, `depth?=0` | readOnly, idempotent | one cell; `depth>0` expands children to that depth with their requested facets |
| `children` | `path`, `kinds?`, `cursor?`, `limit?=200` | readOnly, idempotent | paginated listing; reports `truncated` and `total?` |
| `recall` | `intent`, `scope?`, `limit?=8`, `mode?="auto"` | readOnly, idempotent | cards (§25.1); never a bare string |
| `mutate` | `path`, `op` ∈ {set, append, remove, rollback}, `value?`, `expect_hash?`, `dry_run?=false`, `confirm_token?` | destructiveHint true, idempotentHint false | dry run returns the diff and a token; otherwise commits per §24 |
| `exec` | `binary`, `argv?=[]`, `stdin_path?`, `timeout_ms?=10000` | destructiveHint true, openWorldHint true | argv only, allowlisted binary, captured stdout as value |
| `status` | — | readOnly | epoch, uptime, index lag, semantic coverage, model state, queue depth |
| `jobs` | `op` ∈ {list, run}, `name?` | readOnly for list | job nodes and their schedule (P2) |

Every tool returns structured content (`outputSchema` + `structuredContent`) with a text mirror
for older clients, per the 2026-07-28 tool guidance. Nothing returns only prose.

**`mutate` confirmation.** Grants decide whether a write is allowed at all (§19.2). When a write
is allowed but flagged `needs_confirm` (a cross-grant path, a `--detach` write, or a first write
from an agent to a path outside its configured roots), the tool returns `input_required` with an
elicitation form (never a secret field) and a `confirm_token` bound to
`(agent_id, path, base_hash, patch_hash, expiry≤10min)`, one-shot, consumed on use (V43, V57). The
client retries the same call with the token and a **different JSON-RPC id**, which is the
stateless-retry pattern the 2026-07-28 revision prescribes. A client that cannot be asked cannot
perform a confirm-required write: the "cannot be asked" path returns `E_NEEDS_CONFIRM` and changes
nothing.

**The read-only mode.** `--read-only` (or a grant with `write = false`) removes `mutate` and `exec`
from `tools/list` entirely rather than answering them with errors — the pattern the reference
filesystem server uses with `readOnlyHint` (V45, V57).

**Round-14 (C87-19, C87-4, C87-30).** The MCP manifest is complete and authoritative: `resolve`,
`children`, `recall`, `mutate`, `exec`, `intent_plan`, `contract_resolve`, `contract_apply`,
`contract_watch`, `session_find`, `session_get`, `jobs`, `status`. `confirm_token` is generalized
to `{ id: UuidV7, agent_id, scope: Mutation{path, base_hash, patch_hash} | Contract{plan_digest,
graph_epoch}, expires_at }`, persisted in `state.db` and consumed atomically in the same SQLite
transaction that enqueues the mutation/contract. `exec` grants bind to typed switch/capability
profiles with subcommand/flag allowlists (banning `-c`, `--exec`, `--upload-pack`, `--config-env`)
and path-typed arguments plus `stdin_path` must pass §19.3 containment.

### 17.3 Result envelope and error taxonomy

Success: `{ok: true, data: …, epoch, warnings: []}`. Failure: `{ok: false, error: {code, message,
path?, span?, hint?, candidates?}}` — a typed payload, also rendered as text. Tool-level errors are
returned *inside* the result with `isError: true` so the model can correct itself; protocol errors
(bad JSON-RPC) stay protocol errors.

| Code | When | Carries |
|---|---|---|
| `E_NOT_FOUND` | no such cell | nearest siblings (edit distance ≤ 2) |
| `E_AMBIGUOUS` | several cells match a name | up to 5 candidates |
| `E_PARSE` | file does not parse (pre-existing) | adapter, byte span, line:col |
| `E_UNSUPPORTED_FORMAT` | no adapter / not writable | format id |
| `E_NOT_WRITABLE` | kind or ownership forbids it | `@writable` value |
| `E_MANAGED` | owned by home-manager/brew/cfprefsd/… | owner + the route that does own it |
| `E_FORBIDDEN` | SIP, root-owned, device | reason |
| `E_NEEDS_ELEVATION` | under a root we do not own | the exact `sudo` command |
| `E_GRANT_DENIED` | outside the agent's grant | the grant id and the missing capability |
| `E_NEEDS_CONFIRM` | confirm-required write, client cannot ask | the token request |
| `E_CONFLICT` | base hash mismatch | both hashes, diff if available |
| `E_VALIDATION` | value/type/untouched-region failure | failing check W1–W7 |
| `E_SECRET_MASKED` | read of a secret without `--reveal` | the mask |
| `E_UNSAFE_PATH` | escapes root, symlink, hardlink, non-regular | resolved target and rule |
| `E_TOO_LARGE` / `E_BUSY` / `E_TIMEOUT` / `E_VERIFY` | caps and transient failures | the limit |
| `E_INDEX_VERSION` | query model ≠ index model | both ids |
| `E_STALE_CURSOR` | epoch moved past the cursor | the client restarts the listing |

**Round-14 (C87-19, C87-34, C87-37).** §17.3 is the consolidated `ErrorCode` enum: it adds
`E_TYPE`, `E_REGEX_UNSUPPORTED`, `E_ARG_TYPE`, `E_NO_SUCH_SWITCH`, `E_NOT_ALLOWED`, `E_BUDGET`,
`E_ANCHOR_GONE`, `E_ENCODING`, `E_UNSUPPORTED`, `E_TOO_MANY`, `E_BUSY`, `E_UNAVAILABLE`,
`E_TCC_DENIED`, `E_UNSAFE_PATH`, `E_DIR_NOT_WRITABLE`, `E_KEYRING_LOCKED`, `E_GRANT_DENIED`; removes
the phantom `E_LOCKED`/`E_GRANT`; every code maps to one `ContractErrorClass` and carries
`is_retryable()`.

### 17.4 Pagination

`children` returns `{items, next_cursor?, truncated}`. A cursor is an opaque base64 of
`(path, last_key, epoch)`; if the epoch has moved, the cursor is refused with `E_STALE_CURSOR` and
the client re-lists. Rationale: a paginated listing over live state that silently resumes on a
shifted ordering is a data-loss bug waiting to happen.

**Round-14 (C87-14, C87-16).** `children` cursors key on per-directory `(dev, ino, mtime,
listing_hash)` (or a subtree epoch), never the global epoch; `E_STALE_CURSOR` fires only when the
directory being paged changed. Streaming handles are capped (16/client, 30 s TTL), carry their
epoch, and are closed on disconnect. Epoch pairs (`Epoch { t0, user }`) keep cross-uid churn
invisible.

### 17.5 Resources and subscriptions

- `codex://node/<percent-encoded cell path>` → the node as JSON; `codex://node/<path>@<facet>` for
  a facet. Reading a resource is equivalent to `resolve` with text output.
- Change notification over the 2026-07-28 `subscriptions/listen` stream with `resourceSubscriptions`
  (V42); the TUI's inspector and an agent that wants to watch a file both use it.
- Every read result carries `ttlMs` and `cacheScope`: `env.*` 0 (never cache), config 1000,
  file listings 5000, search results 5000, package metadata 3 600 000. `cacheScope` is `private`
  for anything under `$HOME` and `public` for package metadata. This forces the freshness contract
  the live graph needs anyway (V42).

### 17.6 CLI

`codex get <path> [--facet f]… [--json]` · `codex tree <path> --depth n` ·
`codex recall "<intent>" [--limit n] [--json]` · `codex set <path> (=|+=|-=) <value> [--dry-run]` ·
`codex rollback <path> [-n k]` · `codex plan …` (alias for `--dry-run`) · `codex exec <bin> -- <argv…>` ·
`codex pkg search|describe|installed` · `codex jobs list|run|logs` · `codex index rebuild|status` ·
`codex audit [--since]` · `codex daemon [--detach]` · `codex mcp` (stdio bridge) · `codex tui`.

Exit codes: `0` ok, `1` generic error, `2` usage, `3` not found, `4` refused (`E_NOT_WRITABLE`,
`E_MANAGED`, `E_FORBIDDEN`, `E_GRANT_DENIED`), `5` conflict, `6` validation, `7` needs elevation,
`8` daemon unreachable. A script can branch on refusal versus failure without parsing text.

### 17.7 TUI and REPL

> **Superseded in v0.3 by §21.** What follows is the v0.2 baseline (three panes, one status bar).
> §21 keeps these commitments — one parser, no reedline, a ratatui-owned `TextArea`, span-rendered
> errors — and replaces the layout, key model, hosting, bars, find modal and progress model with
> the workspace chapter.

- Three panes: **viewport** (tree, or recall results as cards), **inspector** (the facets of the
  path in the prompt, live), **jobs/IO** (running jobs, pending commits, last N errors).
- Status bar: host, active shell, current cell path, running command, queue depth, index lag,
  system load (R24's list, plus the two the design needs).
- Prompt: the same grammar as the CLI; ghost completion from `codex-index::paths.dict` and facet
  names; `Ctrl+Space` opens the recall palette (candidates left, the card's fields right).
- No reedline: a ratatui-owned `TextArea` wired to the same `codex-proto` parser and completer,
  because reedline and ratatui cannot share the terminal (V26). `rat-widget` or `tui-textarea-2`
  (maintained; the original `tui-textarea` is not, V26).
- Errors render with the source span underlined and the "did you mean" list from
  `E_NOT_FOUND`/`E_AMBIGUOUS` (the suggestion generator is ours — ariadne renders, it does not
  suggest, V10).

## 18. Service attachment, installation and updates (new in v0.9, from C53)

> **In brief** — *Concept:* service attachment: what we attach to on each OS, the verb set mapped per manager, install scopes and default locations, stability, updates without interruption, status, and the no-manager fallback · *Basis:* C53; the daemon-service-managers annex (launchd bootstrap/bootout, systemd notify-reloads, OpenRC, ETXTBSY, drain bounds) · *Stance:* the user scope is the default and only the unit is written outside user dirs; the package manager owns what it installed; updates drain and defer rather than kill · *Implementation:* one binary (`codex daemon run`); templates printed by `codex service unit --print`; client state lives in client and journal · *Edges:* the update protocol's drain budget is 60 s; two generations are kept

One daemon per machine (§2 NG6), and it should live where the operating system expects a
daemon to live. Round 8 asks for the whole cycle — attach, detach, re-attach, install, update —
to be native and uneventful: the same binary that speaks to a user's terminal must be a unit
launchd, systemd or OpenRC can start, supervise and stop; installing it should be a system-level
act the user authorises; updating it should refresh the process without killing sessions.

### 18.1 What we attach to

| Platform | Service manager | Supervisor | Scope we use by default |
|---|---|---|---|
| macOS (25+) | **launchd** | `launchctl` | Per-user **LaunchAgent** in `~/Library/LaunchAgents`; a LaunchDaemon in `/Library/LaunchDaemons` only when installed system-wide |
| Linux with systemd (Debian, Fedora, Arch, openSUSE, NixOS, …) | **systemd** | `systemctl` | **user unit** in `~/.config/systemd/user` with linger; system unit only for a system install |
| Alpine, Gentoo | **OpenRC** | `rc-service` / `rc-update` | system service in `/etc/init.d` (OpenRC has no user manager) — or the user-space fallback below |
| Anything else (containers, CI, no init) | **none** | `codex daemon run` | foreground process, or `--supervised` under whatever runs the container |

The daemon and the CLI are one binary: `codex daemon run` is what the unit executes, `codex
service …` installs and controls the unit, `codex ui` / `codex` is the client. There is no separate
"service binary" to keep in step with the client.

**Round-14 (C87-35).** On Linux `systemd --user` linger is required for detached contracts
(`wait: detach`): `codex service install` reports linger state, and a `wait: detach` contract warns
when linger is disabled (SSH logout will terminate it); `--system` or a user-service alternative is
offered. `libsecret`/`gsettings` and macOS Keychain failure in headless SSH/containers surfaces
`E_KEYRING_LOCKED` with an unlock hint and an opt-in encrypted-file or env-fd secret provider.

### 18.2 The operations — one verb set, mapped per manager

`codex service install [--system]` · `load` · `start` · `status` · `stop` · `unload` ·
`uninstall` · `restart` · `upgrade` — each maps to the manager's own verb, and `--print` shows the
exact commands before anything runs (the same plan/dry-run discipline as §15.5).

| Operation | launchd (user) | systemd (`--user`) | OpenRC |
|---|---|---|---|
| install | write `~/Library/LaunchAgents/dev.codex.engine.agent.plist`, `launchctl bootstrap gui/$UID <plist>` | write `~/.config/systemd/user/codex.service`, `systemctl --user daemon-reload`, `enable --now` | write `/etc/init.d/codex` + `/etc/conf.d/codex`, `rc-update add codex default` |
| start | `launchctl kickstart gui/$UID/dev.codex.engine.agent` | `systemctl --user start codex` | `rc-service codex start` |
| status | `launchctl print gui/$UID/dev.codex.engine.agent` | `systemctl --user status codex` (`show -p` for fields) | `rc-service codex status` |
| stop | `launchctl kill SIGTERM gui/$UID/dev.codex.engine.agent` (parks, because `KeepAlive.SuccessfulExit=false`) | `systemctl --user stop codex` | `rc-service codex stop` |
| unload | `launchctl bootout gui/$UID/dev.codex.engine.agent` | `systemctl --user disable` | `rc-update del codex` |
| uninstall | `bootout` + remove plist | `disable --now` + remove unit | stop + remove script |
| restart | `kickstart -k` | `systemctl --user restart codex` | `rc-service codex restart` |
| upgrade | §18.5 handoff, then `kickstart` | §18.5 handoff | §18.5 handoff |

`load`/`unload` for launchd uses `bootstrap`/`bootout` — the legacy `launchctl load`/`unload` are
not used. `stop` is a signal, not an unload: `bootout` removes the job, `kill SIGTERM` ends the
process and the `KeepAlive.SuccessfulExit=false` rule keeps it parked. **Changing a plist needs
`bootout` then `bootstrap`** — `kickstart -k` restarts the running job but does not re-read a
changed plist; `bootstrap` on an already-loaded job fails. Unit templates are shipped by the binary
(`codex service unit --print`) so a unit is never hand-written; the same templates are what the
packages install.

### 18.3 Installation: default locations, and nothing outside them

Two scopes, both user-initiated:

- **User install (default).** The binary goes where the installation method puts it — the Homebrew
  prefix, a Nix profile, `~/.local/bin`, or the distribution's `/usr/bin` for a package. The unit
  is installed by `codex service install` and is the only system-visible file we write: one plist /
  one unit / one init script. State, journal, index, sockets stay in the user's own directories
  (`~/.local/state/codex`, `$XDG_RUNTIME_DIR/codex/daemon.sock`; on macOS
  `~/Library/Application Support/codex/`). A socket path stays under the `sun_path` limit (104 B on
  macOS, 108 B on Linux) — `$TMPDIR` on macOS is long, so the runtime socket lives under the
  user's Library/Runtime path, never in a build directory. Nothing is written to `/etc`, `/usr` or `/Library`
  unless the user asks for `--system`.
- **System install.** A LaunchDaemon / system unit / OpenRC service, a dedicated `_codex` service
  user, a `_codex`-owned state directory (§6.3). Used when the machine daemon serves several users; still
  installed by the user, never silently.
- **Distribution methods** are respected, not replaced (§2 NG1's boundary, §11): if the package
  manager owns the binary, the package owns the update; we contribute the unit through the
  package's own mechanism (`brew services` / formula `service` block, `home-manager` / `nix-darwin`
  options, `dh_installsystemd`, a `PKGBUILD` install script) and `codex service install` only
  installs a unit that points at the installed binary. We do not vendor a second copy of a
  package-managed binary, and we do not edit the package manager's files.

**Round-14 (C87-34, C87-18).** macOS TCC is a first-class prerequisite: a `LaunchAgent` does not
inherit Terminal's Full Disk Access, Folder Privacy (`~/Downloads`, `~/Pictures`, `Photos.sqlite`)
or Automation grants, so `codex service install` runs a `codex doctor --tcc` probe
(`sys.security.tcc`), dry-run preconditions declare the grants, and a denial returns
`E_TCC_DENIED` with the exact System Settings pane (Privacy & Security → Full Disk Access / Files
and Folders / Automation). The LaunchAgent is packaged in a signed minimal `.app` bundle with
`Info.plist` usage strings. `machine` mode's `_codex` state directory is `_codex`-owned, not
root-owned. There is no `_codex` broker: one per-user daemon reads shared model weights and T0
seeds read-only via OS page-cache `mmap` (see §6.2).

### 18.4 Stability: the daemon is long-lived

The unit is configured to be *supervised, restarted on failure, and left alone otherwise*:
`KeepAlive` with `SuccessfulExit=false` and `ThrottleInterval` ≥ 10 on launchd (the throttle
defaults to 10 s, so a crash loop is slow by design — `KeepAlive` also implies `RunAtLoad`, and an
explicit stop stays parked), `Restart=on-failure` with `RestartSec` and `WatchdogSec` +
`sd_notify(WATCHDOG=1)` on systemd (a missed watchdog raises SIGABRT), `supervise-daemon` on
OpenRC. `RuntimeDirectory` is removed at stop while `StateDirectory` is kept — sockets and
runtime files live in the former, the store in the latter. A LaunchAgent does not run before the
user logs in and cannot see the user's keychain from a system context; that is why user scope is
the default and system scope is the multi-user case. Configuration, toolchain and index changes
never require a restart: config and toolchain are data the daemon reads on change (watch + §10
planes), so `reload` is rarely needed and the client asking "please re-read" is a message, not a
signal. Where a reload *is* wanted, systemd's `Type=notify-reload` sends SIGHUP and the daemon
answers `RELOADING=1` then `READY=1`; `FileDescriptorStoreMax` + `FDSTORE=1` lets descriptors
survive a restart when the manager owns the socket.

**Round-14 (C87-7).** `Type=notify-reload` is used only on systemd ≥ 253 (it reloads config, not a
binary); older systemd uses `FDSTORE=1` + `systemctl --user restart`. On launchd,
`KeepAlive.SuccessfulExit=false` stays correct, but binary upgrades use
`launchctl kickstart -k gui/$UID/dev.codex.engine.agent` after `current` flips — never exit-0
handoff, which parks the agent.

### 18.5 Updates without interruption

An update is a small protocol with a bounded wait, not a kill:

1. **Prepare** — the new binary is already on disk (the package manager placed it, or `codex
   self-update` fetched it into a new generation directory `…/generations/<version>/` with
   `current` a symlink). Verify its signature/digest; start it once as `codex daemon check` to
   confirm it can open the store and migrate the schema.
2. **Drain** — new write jobs get `RETRY` + `Retry-After: 1`; stop accepting, keep serving reads,
   wait for the job ledger to empty for up to the drain budget (default **60 s**, configurable;
   each job's remaining time is known from the job table); at the budget, checkpoint the running
   job. If it cannot converge the update is **deferred** until the queue is idle rather than
   interrupting anything. A foreground job the user is watching is never cut.
3. **Hand off** — `sd_notify(STOPPING=1)` where systemd is listening, flush the journal, stop
   accepting. **If the supervisor owns the socket** (systemd `.socket`, launchd `Sockets`) there is
   nothing to pass: the daemon exits 0, the manager respawns into `current`, and the new process
   re-retrieves the descriptor (`LISTEN_FDS` / `launch_activate_socket`). **If the daemon owns the
   socket** it sends the listening descriptor and the state (`{generation, cursors}`) over a
   control channel with `SCM_RIGHTS`, waits for the new process's `ack`, then exits 0 — this is
   also the macOS path, where `SO_REUSEPORT` semantics are not relied on. Under systemd
   `Type=notify-reload` the manager sends SIGHUP and waits for `READY=1`; under launchd the
   default is exit-and-respawn (or `kickstart -k`).
   The new daemon adopts live jobs by pid + `txn` id (their output goes to journal files, not to
   a pipe that would break with the parent). The binary is always replaced by
   **write-through-rename**: Linux fails an in-place write over a running executable with
   `ETXTBSY`, and although macOS happens to allow it (probed: the old process survives an
   in-place overwrite), the convention is uniform and the old inode stays valid for the running
   process either way.
4. **Verify** — the new process reports `READY=1` (systemd) or connects back, the peer is checked
   (`SO_PEERCRED` / `getpeereid`), the journal replays, `/health` answers with the expected version
   and a schema epoch not lower than the old one. Bounds: 10 s to ready, 5 s to health; a failure
   rolls back to the previous generation and re-execs it.
5. **Commit** — `current` was flipped at handoff; two generations are kept for rollback (a
   rollback flips `current` back and replays the same journal); the third is removed by `codex
   self-update --gc`. Clients ride the restart out on their retry loop (≤ 30 s) with the
   `session.resume(id, since)` cursor.

**Client state is never in the daemon's memory.** The TUI's prompt buffer, scroll positions, open
panes, staged plans and the session's `since` cursor live in the client and in the journal (§22);
on reconnect the client sends `session.resume(id, since=last_seq)` and the daemon replays the gap.
A staged confirmation is re-validated against the plan anchor (§15.5) before it is accepted, so an
update cannot turn a stale plan into an action. Clients show one line — "daemon updated to 0.8.2 ·
session resumed" — and nothing else changes.

The update channel is the installation method: package-managed installs update through the package
manager (we surface "update available: 0.8.2 — `brew upgrade codex-engine`" and never shadow it);
self-installed binaries use `codex self-update` in the generation layout above. Every fetched
artifact is recorded (§11.6), including old generations, units and caches, so `codex uninstall`
lists exactly what it will remove and `--purge` removes state too.

**Round-14 (C87-7, C87-8) — the corrected handoff.** (1) `codex daemon check` opens a **snapshot copy**
(`VACUUM INTO state.db.pre-<ver>`) and migrations are expand-and-contract across generations `N`
and `N+1`; rollback restores the pre-upgrade snapshot. (2) On macOS the old daemon quiesces, flips
`current` and `launchctl kickstart -k`s the supervised agent; it does not spawn the child itself.
On unsupervised/OpenRC daemons the listening fd passes by `SCM_RIGHTS` single-threaded before the
spawner starts, with immediate `FD_CLOEXEC`; the old daemon stays alive holding the fd until the new
one reports `HEALTHY` (≤ 15 s) and otherwise resumes `accept()`, so rollback never loses the socket.
(3) Live jobs are spawned behind a persistent `codex job-shim` that records `{pid, start_time,
exit_code, signal, ended_at}` atomically to `jobs/<id>.status` and serves a control socket; a new
daemon adopts shims by `(pid, start_time)` and never calls `waitpid` on a reparented child. On Linux,
transient `systemd --user` cgroup-v2 scopes (`cgroup.kill`) provide the same guarantee. `D118`'s
lockstep protocol refusal is unchanged for clients; any remaining `machine` mode would need an
`UPGRADE_DRAIN` event (C87-18 removes that mode).

### 18.6 Status and inspection

`codex service status` reports the unit state, pid, uptime, version, socket path, worker count,
queue depth and last restart; `--json` is the same object an agent reads. The user-facing view is
the **daemon segment** in the top bar (§21.7.2) — what the daemon is doing *for this client* right
now.

### 18.7 When there is no service manager

Containers, CI and stripped systems have no init to attach to: `codex daemon run --foreground`
is the same daemon without supervision; `codex daemon run --supervised` (default when spawned by
the CLI inside a container) starts it once and keeps the socket; the client finds the socket by
path or `CODEX_DAEMON_SOCKET`. Nothing in the protocol depends on the supervisor.

---

## 29. Implementation notes

> **In brief** — *Concept:* the implementation decisions a first build must not make by accident: binaries, crates, the state layout, IPC, durability, testing hooks · *Basis:* §6, §24, §22.5 and the probes of rounds 5–12 · *Stance:* thin clients, one daemon, one writer per file, state under the user's directories · *Implementation:* Rust on tokio; length-prefixed JSON frames over a unix socket; SQLite WAL; JSONL journals · *Edges:* crate names are indicative; the state layout is the one referenced by §22 and §24

The design is implementable in Rust on tokio; this chapter fixes the parts that a first
implementation could otherwise decide by accident.

### 29.1 Binaries and crates

**Two binaries only** (round 14, C87-23; matches §6.1, §18.1 and `NFR9`):

| Binary | Role |
|---|---|
| `codex` | the single multicall binary: `codex` (CLI/REPL), `codex daemon run` (daemon), `codex worker`, `codex tui` (the workspace, §21), `codex mcp` (stdio MCP bridge), `codex run`, `codex service …`, `codex job-shim` (§28.4), `codex self-update` |
| `codex-elevated` | the allowlisted sudo helper only (§19.7) |

Crates (one Cargo workspace manifest, reconciled with §6.1): `codex-proto` (values, cells,
facets, epochs, `Contract<S>`, errors), `codex-lang` (parser, AST, evaluator; four passes — **canonicalise** (call-style fusion, glob literal and lambda desugaring, env bindings separated) → **dispatch** (elevation and method resolution, §8.9–8.10) → **ground** (selector evaluation and constraints, §8.11) → **emit** (the contract node)), `codex-graph`
(resolvers, domains, mounts), `codex-formats` (adapters, validators), `codex-write` (locks, gate,
snapshots, rollback), `codex-run` (argv synthesis, child sandbox, job-shim), `codex-pkg`
(catalogues, managers), `codex-ground` (tool cards, seeds, grounding), `codex-index` (tantivy,
vector segments, fusion), `codex-redact` (the single secret scrubber, §19.5), `codex-contract`
(compiler, scheduler, leases), `codex-journal` (session journals, `state.db`), `codex-jobs`
(job records, restart adoption), `codex-ipc` (frames, handles, subscriptions), `codex-daemon`
(wiring, upgrade handoff, health), `codex-mcp`, `codex-tui`, `codex-cli`, `codex-models` (asset store, loaders, memory governor,
adopted roster, bindings, host tuner, §30; §30.13–§30.17) and `codex-learn` (learned stores, ranking, distillation, evals, §31), `codex-net` (network
roster, pairing, transports, dispatch, §37) and `codex-share` (share manifests, blobs, modes,
§37.6). `codex-recipe` is
absorbed into `codex-ground` and `codex-core`/`codex-fs`/`codex-recall`/`codex-ipc`-style split
names exist only where §6.1 lists them.

### 29.2 State layout

```
~/.local/state/codex/            (macOS: ~/Library/Application Support/codex)   0700
  state.db  (sqlite: jobs, txns, subscriptions, leases recovery, confirm_tokens)
  cards/    (tool cards, jsonl per toolchain)
  snapshots/ (content-addressed, 0600)
  sessions/ (YYYY/MM/DD/<hhmm>-<ulid>.session, 0600; §22.3)
  audit.jsonl (hash-chained, 0600; §19.6)
  run/locks/ (sidecar lockfiles, §24.5)
~/Library/Caches/codex/          (Linux: ~/.cache/codex)                        0700
  index/    (tantivy dirs, immutable vector segments, versioned)
  seeds/    (types, catalogues, taxonomy — build artifacts)
  models/   (downloaded ONNX per manifest)
```

`$TMPDIR/codex/d.sock` on macOS (via `confstr(_CS_DARWIN_USER_TEMP_DIR)`, 49-byte prefix) and
`$XDG_RUNTIME_DIR/codex/d.sock` (fallback `/tmp/codex-<uid>/d.sock`) on Linux hold the runtime
socket; the directory is `0700`, owned by `euid`, and verified non-symlink before bind/connect.
Evictable `index/`, `models/`, `seeds/`, `catalogues/` are excluded from Time Machine
(`com.apple.metadata:com_apple_backup_excludeItem`). All state/cache roots are `0700` and files
`0600`, verified at startup (round 14, C87-5, C87-23, C87-37).

### 29.3 IPC

Length-prefixed JSON frames over the runtime socket (mode 0600), with a binary side-channel for
large sets via shared buffers or chunked frames (`StreamHandle` pages; ≤ 16 handles/client, 30 s
idle TTL, `stream.close`, §4.2). One request per connection multiplexed by id; subscriptions are
server-pushed frames (paced at ≤ 10 Hz) with a 256-frame bounded per-client queue that transitions
slow consumers to `Lagged { epoch, seq }` (round 14, C87-24). Protocol version checked at
handshake (`protocol: 1`).

### 29.4 Durability and executor topology

Every commit: temp file created with `openat(O_CREAT|O_EXCL|O_NOFOLLOW)` in the target dir,
bytes written, metadata copied (Linux: `fchown` → `fchmod` first → `user.*` + `acls` last;
macOS: `COPYFILE_STAT|ACL` plus non-kernel xattrs), `F_BARRIERFSYNC` (macOS) / `fdatasync`
(Linux) on the temp fd, `renameat`, `F_FULLFSYNC` on the parent directory (macOS) / `fsync`
(Linux), verify by re-read (`E_VERIFY` after rename is reported as `overwritten_by_other`, never
auto-restored), then record (round 14, C87-1, C87-5). SQLite WAL for `state.db`; journals are
JSONL with an 8 KiB preamble card and one digest footer at session close (§22.3); torn tails are
recovered by truncation (§22.5).

**Four execution planes** (round 14, C87-24), so Annex I budgets hold: (a) a 2–4-thread tokio
runtime strictly for UDS IPC, timers and coordination — no blocking syscalls; (b) a bounded
`rayon` CPU pool (`max(1, min(cores-1, 6))`) for nucleo, vector scans, tree-sitter and blake3;
(c) dedicated single-writer OS threads for SQLite WAL, journal batching and per-file commit
actors; (d) a dedicated ONNX inference worker (`intra_op ≤ 2` lite / `≤ 4` full, 30 s idle
unload). `mutate` / `contract.apply` / `journal.append` hand work to detached actors over
bounded `mpsc` + `oneshot` so dropping a client future never aborts a commit; graph and index
read hot paths use `ArcSwap`/`DashMap`; per-subscriber IPC queues are capped at 256 frames.
Synchronous `mutate` defaults to a `committed` reply (≤ 50 ms p50, ≤ 250 ms p99); the 25 ms
coalescing window applies only to explicit batch contracts.

### 29.5 Testing hooks

Every resolver, adapter and card parser is a pure function with a fixture; the scheduler, the
lease table and the arbitration are tested on a virtual clock; the TUI is tested on a snapshot
renderer with a fixed-width font metrics table (§J).


---

## Annex D — Milestones

> **In brief** — *Concept:* the order in which the system is built: milestones from the source's phases to the newest (M8.5), each with its acceptance condition · *Basis:* the source's phased plan; the review rounds' additions · *Stance:* each milestone closes a set of requirement IDs and has a way to see it working · *Implementation:* milestone acceptance is stated as observable behaviour, not as code written · *Edges:* M5.7 onwards are the feature rounds' milestones; M8.5 (contract and top-down) is the newest

Weeks are relative, assume one experienced Rust developer, and are proposals — the exit criterion
is the real gate, the week is the estimate.

| M | Name | Work | Exit criterion | Weeks | Requirements closed |
|---|---|---|---|---|---|
| M0 | Addressable core | `codex-proto`, `codex-graph`, resolvers for `env`/`fs`/`bin`, CLI `get`/`tree` | `codex get env.PATH --json` and `codex tree fs.~ --depth 2` on macOS and Linux in ≤ 80 ms cold; grammar parser fuzzed | 2 | R1, R2, R3 (files only), R10, R14, R28 |
| M1 | Write path | fish/JSON/TOML adapters, planner with anchors, committer (metadata copy, CAS), snapshots, `@prev`, rollback, `--dry-run` | INV1–INV6, INV10 pass on the fixture corpus; bench numbers in `benches/`; a fish `PATH` edit preserves every comment | 3 | R6, R8, R9, R12 (file side) |
| M2 | Discovery (lexical + fuzzy) | tantivy schema + index, path dictionary + nucleo, `recall` CLI, redaction pass, card shape | 250-query set: lexical ≥ its gate, fuzzy ≥ its gate; planted secrets absent (P8) | 3 | R18 (names), R25 (two of three tiers), R27 |
| M3 | Semantic tier | embedder runtime (jina v2 base code, lazy load/unload), 1-bit sidecar + int8 rescore, RRF, `E_INDEX_VERSION` gate, blue-green rebuild | hybrid beats BM25-only by the pre-stated margin on the semantic subset; hybrid p50 ≤ 90 ms warm; idle RSS ≤ 60 MB | 3 | R20, R25, R30 |
| **M3.5** (v1.1) | The model domain (SR-16) | `models` root domain, adopted roster with variants and gates, enlist profiles, bindings (class/function/local/network targets), the host tuner (`models.tuning`, `--measure`), coding gate harness `eval/coding/`, the characterisation pipeline (`eval/models/`, `codex models bench`, combo benches) and the `models/` folder (`models.md`, `findings.md`, `benchmarks.md`) | `codex models list` shows adopted with measurements; `codex models bench <id> --json` writes a characterisation record and `--combo minimal` reports a binding set; `models/models.md` is present and its roster tables match `codex models list --json`; `models.language.parse.default` = the 4B and `models.coding.default` = a node's served model resolve and run; binding embedding to none degrades the semantic tier and `models.coverage` says so; the tuner picks a 35B MoE profile on the 16 GB host and `models why` explains it; a dynamic-quant candidate passes its gates (2-R98) | 4 | R343–R353 |
| M4 | Agent surface | `rmcp` stdio bridge, grants, audit, `dry_run`+confirm tokens, subscriptions, `status` | Hermes Agent can resolve, recall and mutate a fish path end-to-end with one call each; a write outside the grant is refused with `E_GRANT_DENIED` | 2 | R19, R21, G2 |
| M5 | Machine coverage | zsh/bash adapters, `pkg` (brew/apt/nix) with metadata ingestion, shells + endpoints, provider table, TUI 3-pane | `shell.default`/`pkg.default` correct on this Mac and a Debian box; `pkg.search` answers with a named source; TUI usable for a real edit session | 4 | R13, R15, R16, R17, R22, R24, R26 |
| M6 | Routines and polish | jobs as nodes, cron, reranker behind a flag, seed build, `codex-elevated` | a job fires, updates `@last_run`, and its result is in the audit log; seed builds reproducibly in CI | 3 | R23, R29 |
| **M5.5** (v0.3) | Workspace | pane tree + layers + key map + focus/resize; **host pane relay** (`portable-pty` + emulator model rendered in a pane) with handover fallback; micro-pane engine + 5 built-in triggers; two bars from the segment registry; find modal (3 sections, dot narrowing, preview); theme tokens + 2 built-ins; job rows + sheet | `lazygit` runs in a pane, resizes, exits clean, restores; `Ctrl+F` finds `rg` → dots → edits `[ripgrep]` config inline and commits through the gate; a new listener spawns its ports micro-pane within 1 s; idle ≤ 1% CPU; NFR17–NFR21 pass | 5 | R44–R56 |
| **M5.7** (v0.4) | Journal, bars, glyphs, metrics | session writer (steps, 8 KiB card, footer), catalog, preamble query, find 4th section, echo, glyph/border tokens, `@hist` rings + 3 metric widgets | a 200-step session replays from its card alone; `Ctrl+F` finds it from `fish`; a SIGKILL mid-session leaves a readable prefix; the cpu widget at 1 Hz costs < 1%; the ASCII profile renders every screen | 4 | R57–R75 |
| **M5.5b** (v0.5) | Depth, pointer, fonts, themes | layer compositor with scrim; gradients; view strip; mouse reporting + hit list; glyph tiers + `:glyphs test`; font set + `fonts install`; six themes + `theme = terminal` | a modal visibly dims the grid but not the bars; foreground job dims the grid for >100 ms; click raises a floating job pane; every tab reachable by Alt+digit; `:glyphs test` switches tier; `theme = terminal` matches an iTerm2/kitty session; WCAG check passes | 3 | R76–R90 |
| **M5.9** (v0.6) | Planes, glyph grammar, themes 25 | plane model + view (sidebar/tree/edit modal), env cells with chains, write mechanisms with consent, per-binary env discovery cards, glyph grammar + safety bans, 25-theme set + derived muted | `env.TMPDIR@chain` shows the 4-row chain incl. user-login vs user-shell; editing a program-plane value stages and saves through the gate; an agent's env is one sidebar row; `bin.rg.env` resolves with its tier; `:glyphs test` catches Menlo's missing braille; `theme check` passes for all 25 | 4 | R91–R104 |
| **M6.5** (v0.7) | Intent compiler | intent parser + grounding dictionary; capability registry + ensure; typed plan + dry-run + undo; verification + report; `intent.plan/run` for agents; txn record; licence policy | the photo and csv intents produce plans whose dry-run names every enumerated item set; a missing `jq` becomes an `ensure` step; a Photos import verifies against the library count; an agent gets a plan in one call with ≤ 20 items of evidence; undo reverses the DAG | 5 | R105–R118 |
| **M6.7** (v0.8) | Toolchains and grounding | toolchain grammar + id + lock; baseline + extension families; capability providers; grounding pipeline (man/help/completions → tool card); learning layer (seed + on-demand); artifact registry + gc | `toolchain.use darwin-arm64-brew+nix` resolves and lists capabilities; enabling `ext[data]` installs `mlr` via nix and grounds it from its man page; a tool card has confidence per field; `toolchain gc` lists exactly what this program installed; no model needed to plan | 5 | R119–R131 |
| **M7.0** (v0.9) | Service attachment and motion | `codex service` verb set for launchd/systemd/OpenRC + foreground; unit templates; install scopes; supervision; update handoff with drain/verify/rollback; client resume; daemon segment; motion tokens + reduced mode | install on a macOS host and a systemd VM; upgrade under a running job with no lost output; session survives the restart; daemon segment shows only own work; reduced motion snapshot matches | 5 | R132–R147 |
| **M7.5** (v0.10) | Dev domain | dev/container registered; subdomain seeds (default + optional); OS baselines; dev.lang toolchain rows; dev.files views; dev.db default set; dev.lsp; extension families; intent/capability routing through dev.* | a first SQL query installs the dev.db default set; `dev.files.md."README.md".headings` resolves; `container.docker.ps` lists containers; `ext[data]` enables dev.data + dev.db; no model needed | 5 | R148–R160 |
| **M8.0** (v0.11) | Knowledge seeds: type universe + catalogues | merged type record from IANA/mime-db/linguist + host sources; recognition cell; catalogue ingest for brew/nix/debian/arch/alpine; popularity + ranking; classification; Nix sweep + option knowledge; Nix counter-offer | `type."x.ts"` reports two candidates; a dupe-finder query returns ranked candidates with pros/cons; Homebrew catalogue answers without network after refresh; nix meta sweep job finishes in < 30 s; declining Nix leaves everything working | 5 | R161–R171 |
| **M8.5** (v0.12) | Contract and top-down resolution | envelope + nodes + result chain; arbitration with leases; slot resolver with constraints; TUI ghost/popup; net.* cells | a contract with nested conditional/iterate/parallel runs and returns the chain; a blocked contract shows holder and lease; an ambiguous slot shows 2/5 candidates and Enter never accepts ghost; `/usr/bin` never offered; `net.listeners` marked partial unprivileged | 5 | R172–R185 |
| **M9.0** (v0.13) | The codex network | `codex-net` (roster-as-CRDT, pairing modes, iroh + libp2p transports, **DRISL op protocol + payloads (values / blobs / bundles)**, federation), `node` domain + auto-mount, capability catalog, peers as agents (grants, tokens, approval, audit), dispatch, `codex-share` (manifests, blobs, **Merkle block delta**, modes, **mirror role**), **workspace sets — the network-resident home** (`codex home attach`), **model serving** (`MODEL_*` ops, `models.serve` grant, §30.17), FUSE/FSKit mount | a macOS + Linux pair forms a network by short code with no coordinator required and keeps working when the coordinator is offline; `node.<alias>.config` read and write through the remote gate (audit both sides; refusal is `E_GRANT_DENIED`); a dispatch edits the remote fish PATH; a bundle (dataset/tree) reaches a remote and runs there; a share syncs two nodes with a conflict copy and a masked secret; a laptop's workspace set lives on a server mirror and a fresh host joins and `codex home attach` restores the same paths verified; a bound remote model (`models.coding.default = node.<alias>.models.coding`) answers a request over the network with audit on both sides; two federated networks exchange one capability over the libp2p backend | 7 | SR-14, SR-15 (§37) |
| **M1.5** (v0.2, review round 1) | Language core | `codex-lang` parser + evaluator, `let`/`fn`/`if`/`for`/`match`, functions as nodes, `fn.user.*`, `codex run`, L0–L1 | a 20-line script sorts a listing by size, filters with a regex, writes a value through the gate; `fn.user.*` visible to recall | 3 | R31, R32, R34, R42 |
| **M2.5** (v0.2) | Layers, components, context, switches | `@layers` + pair table, `comp.*` recipes, `ctx.*` (cwd/aliases/history), `@switches` derivation for the top 30 binaries | `comp.fish` reports its six surfaces on this machine; `shell.default@layers` names zsh and fish; `bin.rg(..., glob=…)` refuses a wrong type before spawn | 4 | R33, R35, R36, R37 |

Why this order, in one paragraph: the write path (M1) is ordered early even though its visible
payoff is smaller than discovery, because it is the only subsystem that can destroy data *and*
because it constrains the node model (anchors, base hashes, provenance, per-node history) that
M2–M4 would otherwise hard-code without it. The agent surface (M4) comes after discovery's two
cheap tiers because an agent with no recall is back to guessing names; the semantic tier (M3) comes
before it because "pick and choose" is the stated requirement. **What would change the order:** if
the first user of the system is a human exploring (not an agent editing), M4 can move behind M5 and
M1 can wait; the node model only needs `base_hash` from M0 regardless.


**Round-14 (C87-17) — concentric rings.** Milestones ship in rings with strict IPC
seams: **Ring 1 (v1.0 Headless Kernel)** — graph, write gate, `codex-lang`, contracts/scheduler,
journal, CLI/REPL, MCP (M0–M4, M1.5, M8.5); **Ring 2 (v1.1 Grounding & Intent)** — toolcards,
`dev`/`container`/`net`, seeds/Nix, hybrid recall, NL→Contract; **Ring 3 (v1.2 Replaceable
Workspace)** — TUI, PTY relay, micro-panes, themes/fonts/motion. No Ring 1/2 requirement depends on
Ring 3. **Ring 4 (v1.3 The codex network, SR-14/SR-15/SR-16)** — M9.0: the `node` domain, `codex-net`
(DRISL payloads), `codex-share` (mirror role, workspace sets — the network-resident home), model
serving over the network (§30.17); it sits after the rings whose deliverables it consumes (write gate M1, language
M1.5, recall M2, grants/audit M4, `pkg` M5, service attachment M7.0, `dev`/`container` M7.5,
contract/envelope M8.5) and nothing before it depends on a network. (Milestone table rows are
ordered by ring in Annex D; the week totals are unchanged.)

## Annex K — Status and how to read this document

> **In brief** — *Concept:* the document's own contract: version, provenance marks, ID scheme, how to review, which chapters are reviewed · *Basis:* review rounds C1–C64 and the verification log V1–V250 · *Stance:* cumulative versions; a new file per round, never an edit in place · *Implementation:* numbering and table checks are run by a script at build time; the register holds the wording of every requirement · *Edges:* the review frontier is §C, §9–§25 and §19–§J

This is **v2.6, Edition 2.6**: the whole of Editions 1–1.2 re-cut into the four parts the project
asks for — **I Conception** (what and why, the core ideas), **II Architecture** (the design and
its choices), **III The system end to end** (one request, the workspace, the journal, the agent),
**IV Implementation and algorithms** (the write gate, recall, semantics and models, chains,
scheduling, implementation notes) — with the ledgers in Annexes A–M. Nothing from v1.2 is
dropped: every chapter moved with its text, and a chapter's number changed to its place in the
new order (Annex G maps old to new). New in this edition: **§7.14 the root taxonomy** (`sys` is
the root domain), **§5 the core ideas**, **§20 the chain end to end**, **§23 the agent surface**,
**§26 semantics, fusion and the models**, **§27 chains**, **§28 scheduling**, **§29 implementation
notes**. Unreviewed chapters: §C, §9, §25, §I, §J (Annex K). Read §1, §5, §20, then Annex E and F.

Round 1's to round 10's change tables are in v0.2–v0.11 §K and `CHANGELOG.md`; they are not
repeated here. From v3.6 on the edition's own change table is §1's `What changed in vX.Y` block
and its record annex; v3.7 is at Annex U.

**Research by default.** From round 3 on, every round is answered with a fan-out research pass —
independent surveys plus verification against primary sources or host probes — usually two or
three passes — and the result is an annex in `02-research/` before the specification is revised.
It is not requested per round.

Three provenance marks are used throughout, and nothing in the document is unmarked:

| Mark | Meaning |
|---|---|
| **(binding Tn)** | the user asserted or chose this in turn *n* of the source; it holds unless he changes it |
| **(adopted)** | proposed by the exporting assistant, never objected to, carried forward by this spec; reversible at review |
| **(spec)** | added here — because the source did not address it, or because verification showed the source's version would not work (see Appendix H) |

Requirement IDs (`R`, `NFR`), goal IDs (`G`, `NG`), decisions (`D`) and open questions (`Q`) are
defined in the register and reused verbatim. Verification-log rows are cited as `Vn`.

The most useful form of review comment is *against an ID* ("R6: this should also cover `env -u`",
"Q3: drop YAML from wave 1"). Item-level objection is cheaper to act on than paragraph-level
rewriting.

**Round-14 (C87-26) — Spec Referential-Integrity Linter.** Annex K's build-time numbering check is
extended to a CI linter that parses every heading (`§N.M`), ID table (`P`, `R`, `NFR`, `D`, `Q`,
`INV`, `C87`), and backticked `E_*`/crate identifier, failing on a dangling `§` reference, a broken
range (`§A.x–B.y` with `A ≠ B`), a duplicate ID, an out-of-order heading, or an Annex G.1 gap.
`P1–P10` of Annex J.1 are renamed `INV1–INV18` (no collision with Principles `P1–P15`).

### Companion documents

| Path | What it is |
|---|---|
| `00-source/codex-ai-specification.rtf` | the original export, byte-for-byte |
| `00-source/codex-ai-specification.transcript.md` | the same text split into 8 numbered turns |
| `01-analysis/turn-by-turn-analysis.md` | per turn: what was said, what was replied, what became binding, what stayed open |
| `01-analysis/requirements-register.md` | G / NG / R / NFR / D / Q with source turn, status and priority |
| `02-research/verification-log.md` | 66 claims checked against primary sources (V1–V66), with the ones that changed the design |
| `02-research/modern-cli-landscape.md` | the "modern CLI class" survey asked for in C15, and the provider defaults derived from it |
| `02-research/tui-paradigms.md` | the TUI research asked for in C23: hosting, bars, keys, find modal, micro-panes, themes — with sources |
| `02-research/session-journal.md` | the round-3 research: how harnesses store transcripts, file-format engineering, crash safety — with sources |
| `02-research/visual-language.md` | the round-3 research: Plan 9/rio, border systems, glyph vocabulary, prompt echo, focus without hue |
| `02-research/metric-widgets.md` | the round-3 research: metric sources on macOS/Linux, measured costs, crates, ring buffers, widget prior art |
| `02-research/depth-and-mouse.md` | the round-4 research: SGR dim support, scrim recipes, gradient arithmetic, tab indicators, mouse protocols |
| `02-research/fonts-and-themes.md` | the round-4 research: Nerd Fonts, the font shortlist with licences and sizes, theme adoption, OSC palette queries |
| `02-research/configuration-planes.md` | the round-5 research: env planes on macOS/Linux (measured), prior art, secrets, edit safety |
| `02-research/themes-and-glyphs.md` | the round-5 research: 69 palettes scored, the 25-theme set, the glyph inventory with 13-font coverage |
| `02-research/nl-intent-planning.md` | the round-6 research: NL→ops prior art, DAGs and transactions, dry-run/trash/rollback, provisioning, verification, token cost |
| `02-research/example-intents.md` | the round-6 research: photos, download provenance, dedupe tools, csv→json, verification — measured on this host |
| `02-research/toolchain-baselines.md` | the round-7 research: BSD/GNU/BusyBox divergence, distro families, manager capabilities, the toolchain grammar |
| `02-research/cli-grounding-sources.md` | the round-7 research: man parsing, `--help`/completions/carapace/tldr, tool-card schema, small-model measurements |
| `02-research/daemon-service-managers.md` | the round-8 research: launchd/systemd/OpenRC operations, upgrade handoff, client continuity, packaging |
| `02-research/terminal-motion-status.md` | the round-8 research: perceived-performance thresholds, terminal motion mechanics, effect vocabulary, daemon-segment spec |
| `02-research/dev-domain-toolchains.md` | the round-9 research: language toolchains, LSP licences, OS dev baselines with measured sizes |
| `02-research/dev-filetype-tooling.md` | the round-9 research: filetype × parse/lint/fmt/LSP, default/optional sets, fs-vs-dev.files rules |
| `02-research/domain-tool-catalog.md` | the round-9 research: seven domains × default tools, licences, coverage estimate, survey shares |
| `02-research/filetype-universes.md` | the round-10 research: IANA, shared-mime-info, UTIs, libmagic, mime-db, linguist — counts, licences, collisions |
| `02-research/package-catalogues.md` | the round-10 research: manager endpoints, sizes, fields, popularity signals, ranking formula |
| `02-research/nix-knowledge-resource.md` | the round-10 research: derivation structure, nixpkgs sweep cost, options as config knowledge, install/uninstall |
| `02-research/execution-contract-prior-art.md` | the round-11 research: workflow schemas, envelopes, result formats, locks and queues |
| `02-research/slot-filling-prior-art.md` | the round-11 research: completion engines, ghost text, clarification policy, slot grammar, safety |
| `02-research/network-and-macos-nix.md` | the round-11 research: `net.*` cells and commands, network permissions, macOS Nix stack and option documents |
| `03-inspiration/plan9-rio-desktop.jpg` | the Plan 9 rio screenshot that prompted C31, with notes in `03-inspiration/README.md` |
| `01-analysis/review-round-1.md` | every round-1 comment, verbatim in short, and where it landed |
| `01-analysis/review-round-2.md` | the round-2 comments (C16–C23) and where they landed |

### What changed in v0.12 (review round 11)

Round 11 asked for the execution contract between frontends and the daemon, top-down grounding
with slot filling, a `net` domain and a correction to the Nix stance. Two chapters were added.

| # | Comment | Change |
|---|---|---|
| C61 | frontends compose the contract; composite: chained/nested/conditional/timed/measured/constrained/silent/verbose/dry-run; daemon parses, prioritises, resolves conflicts, executes, returns the result chain | **new §16**: envelope, modes, nodes, arbitration, result chain, error classes, prior art; R172–R177; D109–D113 |
| C61d | curate and complement the lists | added `idem_key`, `wait`, `report`, `secrets`, `annotations`, `schedule`, `limit`, `uncertain`, presentation fields for blocked jobs; §16.10 |
| C62 | upstream Nix installer, not Determinate; home-manager and nix-darwin on macOS | §13.8 rewritten: receipted upstream installer preferred, scripted = manual undo, existing install detected; option documents ingested with `writes[]`; R178; D108 revised |
| C63 | top-down grounding; specificity, exclusions, unions from the graph; slots filled or suggested in the TUI | **new §14.1–23.6, §14.8**: skeleton, slot kinds, constraints, uniqueness rule, ghost text/popup/keys; R179–R183; D114–D116 |
| C64 | a `net` root domain, researched | §14.7 and §7.5: measured `net.*` cells, tools, privileges, exemptions; R184–R185; D117 |

Structural note: inserting two chapters shifted §22–§29 of v0.11 to §24–§31. New rows:
R172–R185, NFR61–NFR64, D109–D117 (and D108 revised), Q84–Q92, milestone M8.5. The research
corrected the draft on the Nix installer (the receipted installer is upstream NixOS/nix-installer,
not Determinate), on `ip -j route`, on macOS `netstat` having no TCP table, and on the ghost-text
accept key — all fixed in §13.8, §14.5 and §14.7.

---

### Annex G.4 — Where each v1.2 chapter went (Edition 2)

| v1.2 | v2.0 | v1.2 | v2.0 | v1.2 | v2.0 |
|---|---|---|---|---|---|
| Part 0 | §1 | §12 | §24 | §23 | §14 |
| §1 | Annex K | §13 | §25 | §24 | §18 |
| §2 | §2 | §14 | §17 | §25 | §19 |
| §3 | Annex A | §15 | §21 | §26 | Annex I |
| §4 | §3 | §16 | §22 | §27 | Annex J |
| §5 | §4 | §17 | §10 | §28 | Annex D |
| §6 | Annex B | §18 | §15 | §29 | Annex E |
| §7 | Annex C | §19 | §11 | §30 | Annex F |
| §8 | §6 | §20 | §12 | §31 | Annex G |
| §9 | §7 | §21 | §13 | Appendix A | Annex H |
| §10 | §8 | §22 | §16 | new | §5, §20, §23, §26–§29 |
| §11 | §9 | | | | |

---
