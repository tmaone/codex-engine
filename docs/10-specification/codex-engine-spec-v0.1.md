# Codex Engine — Specification v0.1

| | |
|---|---|
| **Version** | 0.1 (iteration 1, for review) |
| **Date** | 2026-12-20 |
| **Working name** | `codex-engine` — see Q5, the name is not settled |
| **Source of truth** | design intent: this file · requirement wording: `../01-analysis/requirements-register.md` · external facts: `../02-research/verification-log.md` |
| **Derived from** | the 8-turn conversation in `../00-source/codex-ai-specification.transcript.md` |

## 1. Status and how to read this document

This document is the **first synthesis** of a design conversation. It is written for review, not for
implementation sign-off. Read §4, then §18 (decisions) and §19 (open questions); the rest is the
body that those two sections govern.

Three provenance marks are used throughout, and nothing in the document is unmarked:

| Mark | Meaning |
|---|---|
| **(binding Tn)** | the user asserted or chose this in turn *n* of the source; it holds unless he changes it |
| **(adopted)** | proposed by the exporting assistant, never objected to, carried forward by this spec; reversible at review |
| **(spec)** | added here — because the source did not address it, or because verification showed the source's version would not work (see Appendix A) |

Requirement IDs (`R`, `NFR`), goal IDs (`G`, `NG`), decisions (`D`) and open questions (`Q`) are
defined in the register and reused verbatim. Verification-log rows are cited as `Vn`.

The most useful form of review comment is *against an ID* ("R6: this should also cover `env -u`",
"Q3: drop YAML from wave 1"). Item-level objection is cheaper to act on than paragraph-level
rewriting.

### Companion documents

| Path | What it is |
|---|---|
| `../00-source/codex-ai-specification.rtf` | the original export, byte-for-byte |
| `../00-source/codex-ai-specification.transcript.md` | the same text split into 8 numbered turns |
| `../01-analysis/turn-by-turn-analysis.md` | per turn: what was said, what was replied, what became binding, what stayed open |
| `../01-analysis/requirements-register.md` | G / NG / R / NFR / D / Q with source turn, status and priority |
| `../02-research/verification-log.md` | 58 claims checked against primary sources, with the 15 that changed the design |

## 2. Purpose

Codex Engine is a local, single-user, Rust-hosted runtime that turns a machine's live configuration
surface — environment variables, `$PATH` binaries, configuration files of every common format,
installed shells, package-manager state, scheduled routines — into **one lazily materialised, typed,
addressable graph**, and serves that graph to two clients over one state: an interactive terminal
front end for the person at the keyboard, and an MCP server for AI agents.

It exists to replace a procedure with an address. Today an agent asked to change a shell path
searches for the file, greps for the assignment, reads it, guesses the edit, writes it back — on
every prompt, on every machine, because `~/.config` and `/etc` differ per user even where the OS
does not (T5). Codex Engine offers three deterministic moves instead: **resolve** a named cell,
**recall** a ranked set of annotated candidates when the name is unknown, and **mutate** the
specific block of a real file with a validated, reversible write.

### Design principles

These are the commitments that recur in every turn of the source; they are listed here because most
later decisions are consequences of one of them.

1. **State should be addressable, not searched for.** A path, not a procedure (T2, T5).
2. **Reads are the contract; writes are the risk.** Reads must be fast and cheap; every write must
   be block-accurate, validated, atomic and reversible (T3, T4).
3. **Two equal clients, one state.** The human and the agent see the same graph at the same time
   (T5, "at the same time").
4. **Small surface, deep reach.** Minimal syntax, minimal runtime, minimal models; maximal coverage
   of formats, managers, shells (T1, T4, T7).
5. **Extensibility approaches zero cost** by discovery rather than binding: a new binary in `$PATH`
   or a new file with a known format is addressable with no code written (T4).
6. **The machine stays the source of truth.** The graph is a view, not a copy; every claim it makes
   carries the provenance to check it (T5, "grounded to the particular setup").

## 3. Definitions

Terms the source used loosely, fixed here. Where a term is borrowed, the source is named — it
matters for what the semantics are.

| Term | Definition |
|---|---|
| **Graph** | The whole addressable model. A tree whose nodes are reached through *mount resolvers*; not a copy of the filesystem, a lazily populated view over it. |
| **Node** | One position in the graph: an identity (cell path), a value, facets, provenance, and a liveness state. A node is the unit of reading, mutating and recalling. |
| **Value** | Pure data held by a node: null, bool, int, float, string, bytes, path, list, map, table, ref, opaque, routine, stream, error (§9.1). Values are serde-serialisable and carry no graph identity. |
| **Cell** | A node considered as a *slot* — something `set` can target. "Cell path" is the address of a cell. The term is Nushell's: `CellPath { members: Vec<PathMember> }`, with optional segments, casing control and source spans (V50). Borrowed from Nushell; the model is ours, because nu crates are neither embeddable nor stable (V16). |
| **Cell path** | A dotted address: `shell.fish.config.functions.greet`. Grammar in §9.2. |
| **Domain** | A top-level namespace with its own resolver: `env`, `fs`, `bin`, `config`, `shell`, `pkg`, `fn`, `jobs`. |
| **Facet** | Metadata attached to a node and addressed with `@`: `@value`, `@desc`, `@prev`, `@source`, `@tier`, `@hash`, `@writable`, `@secret`. Facets are first-class, not comments: the interpreter can branch on them and the JSON schema describes them. |
| **Tier** | The *provenance class* of content: **T0** system core, **T1** package-manager-owned, **T2** user/runtime. A property of a node, not a priority and not a search order. The transcript's "tier 1 on top of tier 0" (T5) is exactly this: additive provenance, not precedence. |
| **Endpoint** | One of several objects of the same kind on the machine — `shell.installed.fish`, `shell.installed.zsh`, `pkg.managers.brew`, `pkg.managers.nix`. `shell.default` and `pkg.default` are pointers to the endpoint the machine actually uses (R15). |
| **Adapter** | A per-format module with four jobs: sniff, parse, plan an edit, validate an edit (§9.3). "Codec" and "node adapter" in the transcript mean this. |
| **Mount resolver** | A trait that produces children for a path on demand: `trait MountResolver { fn children(&self, path: &[Segment]) -> Result<Vec<Node>> }`. Nothing below a resolver exists until asked for. |
| **Routine** | A callable node: a built-in function (`fn.*`), a captured binary (`bin.*`), or a codec-provided operation (`ops.list`). |
| **CommandProxy** | The generic wrapper for any binary found in `$PATH` (§9.3, D6): maps structured arguments to argv, pipes stdin, captures stdout into a value. |
| **Epoch** | A monotonically increasing counter owned by the daemon and bumped on every graph mutation. Every cached node records the epoch it was loaded at; every patch records the epoch it was planned in. |
| **Overlay** | In-memory pending writes layered over disk state. Reads see the overlay before disk, so a caller reads its own writes (R8). |
| **Patch** | A validated, not-yet-committed edit: target file, byte range, replacement bytes, the content hash it was computed against, and the resulting hash. |
| **Snapshot** | The content-addressed copy of a file taken immediately before a commit. History is snapshots plus re-application intents (D20). |
| **Entry** | One index record: an id (cell path + chunk), text to search (redacted), a content hash, and a vector under a named model namespace (§12). |
| **Card** | An `AnnotatedCandidate` — one recall result, self-sufficient enough that the reader can act on it without another call (R27). |
| **Recall** | The single discovery operation combining fuzzy, lexical and semantic retrieval, fused and annotated (§12). "Search" in the transcript means this. |
| **Seed** | A prebuilt index that ships with a release. It covers material *we* authored, not third-party corpora (D9). |
| **Grant** | The capability record of one agent: allowed roots, allowed operations, whether exec and network are allowed (§14.2). |
| **Managed file** | A file whose content is owned by something else — home-manager's symlink into `/nix/store`, a Homebrew keg, cfprefsd's plist, an `apt`-installed unit (§11.8). |

Two uses of "tier" in the transcript not carried over: the language-maturity tiers of Turn 1 (a
evaluation table, not an architectural term), and the three-priority-tier ordering of package
managers. Both are dropped to keep this term single-valued.

## 4. Goals and non-goals

### Goals (each with the condition that says it is met)

| ID | Goal | Met when |
|---|---|---|
| G1 | One addressable, typed, live model of the machine's state | `resolve` on any of the seven domains returns a typed node with provenance, for a fresh shell and for a config file, without a prior scan |
| G2 | An agent resolves, recalls and mutates in one deterministic step instead of a search loop | For a stated intent, one `recall` produces cards that name the cell, and one `mutate` succeeds or fails with a reason — no follow-up discovery calls |
| G3 | The human has the same surface interactively | Ghost completion on cell paths, a facet inspector, and the same values the agent sees |
| G4 | Config mutation is block-level, comment-preserving, atomic, reversible | No write changes a byte outside the target block; every write is verifiable and undoable to a prior snapshot |
| G5 | Discovery is at the quality ceiling available locally | Hybrid recall beats BM25-only on the project's own query set, measured (§12.7) |
| G6 | Near zero-cost extensibility | A new binary in `$PATH` is addressable with no code; a new format needs one adapter, not a schema migration |
| G7 | macOS and Linux, multi-arch, multi-endpoint with per-machine defaults | One binary per platform; `shell.default` and `pkg.default` resolve correctly on both |
| G8 | Per-user and per-agent consolidation, grounded to the machine | Each agent has its own grants and audit trail over one shared graph; every node still reports where its value came from |

### Non-goals

| ID  | Non-goal                                                 | Why                                                                                                                                                                                                                  |
| --- | -------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| NG1 | Kernel module, FUSE mount, system extension              | T2's "systems level sense" describes a userspace process over the same sources. A FUSE layer would add a failure mode (the graph disappears when the mount drops) and buy nothing the resolver does not already give |
| NG2 | A package manager or installer                           | T6 says leverage brew/apt/nix. Codex Engine reads their state and routes to them; it never installs                                                                                                                  |
| NG3 | A general-purpose scripting language or bash replacement | T4 asks for a manipulation grammar. §D2 keeps computation out of v1                                                                                                                                                  |
| NG4 | A cloud service, telemetry, or remote index              | The corpus is a user's local configuration; NFR4/NFR7                                                                                                                                                                |
| NG5 | A multi-gigabyte model at runtime                        | T7: "I would avoid running a fully blown 8gb+ local model"                                                                                                                                                           |
| NG6 | Multi-user or multi-tenant daemon                        | T5 "per-user/and per-agent". One daemon per user, owned by that user, never root                                                                                                                                     |

## 5. Users and surfaces

Four surfaces, one graph. The agent is **not** a lesser client in capability — the same fields, the
same operations — but it is narrower in *authority*: a grant decides what it may touch (§14.2).

| Surface | What it is | Transport | Sees | May |
|---|---|---|---|---|
| **TUI** | Full-screen terminal app (ratatui): viewport, inspector, jobs/IO, status bar (R24) | UDS to daemon | everything | read; write with the user's own authority (still validated, still snapshotted) |
| **REPL / CLI** | `codex get|set|recall|plan|apply|rollback|jobs|pkg|daemon` | UDS to daemon, or embedded engine for one-shot reads | everything | read; write (same path as TUI) |
| **Agent** | MCP client — Hermes Agent or any other MCP host | stdio bridge → UDS | everything readable | read; write within grant; exec within grant; never outside a root |
| **Library** | `codex-graph` / `codex-write` as crates | in-process | as embedded by the caller | as embedded |

The bridge being a separate process per client is what makes "the same program at the same time"
work under the current MCP revision: MCP 2026-07-28 is stateless (V40) — there is no session to hang
graph state on — while the daemon holds the state and the epoch. The bridge is a translator with no
memory of its own.

## 6. Functional requirements

Restated in testable form; the register carries the raw wording and the source turn. Priority in
brackets.

### Capture, tiers and endpoints

| ID | The specification commits to | Status |
|---|---|---|
| R1 [P0] | Seven domains mount as roots: `env`, `fs`, `bin`, `config`, `shell`, `pkg`, `fn` (plus `jobs`, R23). Each has a resolver; a domain with no provider on this machine exists and reports `@status = "absent"` rather than failing | binding T2/T3/T6 |
| R13 [P0] | Every node carries `@tier` ∈ {0,1,2}. T1 content is *additive*: a Homebrew binary appears as `bin.pkg.brew.<name>` and as a `$PATH` entry, both present, distinguished by tier and `@manager` | binding T5 |
| R14 [P0] | At daemon start only skeletons are built: directory listings of the mount roots, `$PATH` entries, `/etc/shells`, `$SHELL`, process env. No file content is parsed, no package manager is spawned | binding T5 + NFR1 |
| R15 [P0] | Installed shells are enumerated from `/etc/shells` and `$PATH`; the active login shell is resolved from `$SHELL`, then `dscl . -read /Users/$USER UserShell` on macOS, then `getent passwd $USER` on Linux (V37). `pkg.managers` lists the managers whose metadata is readable; `pkg.default` is the first of {nix, brew, apt} present | binding T5 |
| R16 [P0] | A plist, a JSON/TOML/YAML/INI/ENV file, a binary, and a shell are all capturable; shells are *embeddable* in the sense that their adapter exposes their functions, variables and rc order as nodes | binding T5 |
| R22 [P1] | Nix is a first-class manager, not a fallback: `pkg.nix` exposes profile elements (`nix profile list --json`, both profile paths of V31), the store root, and the ephemeral-run capability (R29) | binding T6 |

### Addressing, typing, evaluation

| ID | The specification commits to | Status |
|---|---|---|
| R2 [P0] | Any node is reachable by a cell path (§9.2). The address is stable within an epoch and is the same string in the TUI, the CLI, the MCP tool and the error message | binding T2 |
| R3 [P0] | Files are opaque until a field or element is requested; the first such request parses the whole document once and caches the parse under the file's content hash. A CSV supports `[i]`, `.col`, `[i].col`; a JSON file keeps key order as written | binding T2 |
| R10 [P0] | Nodes expose the facets of §9.4. A facet that cannot be computed for a kind returns null with `@desc` saying why, never an error that hides the value | binding T4 |
| R11 [P1] | When no authored description exists, `@desc` is generated from (domain, kind, type, source comments, adapter) — e.g. "config value: integer, 1–128, NGINX worker process count" — and marked `@desc_origin = "generated"`. Authored descriptions override and are marked `"authored"` | binding T4 |
| R4 [P0] | A node may be a routine and evaluate with arguments: `fn.math.add a b`, `dir.sort folder --by name`. Evaluation is a pure function of its arguments plus the epoch | binding T3 |
| R5 [P0] | A binary found in `$PATH` is addressable, invokable and wrappable: `bin.sort` evaluates with argv mapping and returns stdout as a value (lines by default, table where a codec exists) | binding T3/T5 |
| R29 [P2] | If a routine is missing and Nix is present, the resolver *may* offer ephemeral execution (`nix run nixpkgs#<tool> -- …`), marked `@ephemeral = true` and never cached as installed | adopted (V27, V31) |

### Mutation and history

| ID | The specification commits to | Status |
|---|---|---|
| R6 [P0] | A write resolves the specific block — a `set -gx PATH` statement, a `function` body, a TOML key, a plist key — replaces only that byte range, and leaves comments, whitespace and ordering untouched | binding T3 |
| R8 [P0] | Reads are synchronous. A write is acknowledged before it is on disk (≤ 5 ms) and commits within a bounded delay (§11.7). After acknowledgement the writing client reads its own write | binding T4 |
| R9 [P1] | `@prev` returns the previous value of a cell (a ring of depth 8 in memory, spilled to the history file); `rollback` restores a value. Rollback is *re-application*, not byte reversion (D20) | binding T4 |
| R12 [P1] | Adding a binary to `$PATH` makes it addressable with no code. Adding a format means adding one adapter implementing the trait in §9.3; nothing else changes | binding T4 |
| R28 [P0] | The expression surface is the cell-path grammar plus a fixed verb set plus `|>` pipelines (§9.2). No user-defined control flow in v1 | binding T4, adopted shape |

### Discovery

| ID | The specification commits to | Status |
|---|---|---|
| R18 [P1] | `pkg.search "terminal file manager"` searches what is locally present — package names from manager metadata, descriptions when acquired, and the captured corpus (man one-liners, `--help` text) — and says which sources answered | binding T5 |
| R20 [P1] | Descriptions, doc comments and package summaries are indexed as text, in the user's language, retrievable by either client | binding T5 |
| R25 [P1] | Semantic retrieval is hybrid: fuzzy (nucleo) + BM25 (tantivy) + dense vectors (jina code family) fused by rank, optionally reranked (§12) | binding T6 |
| R27 [P0] | Both surfaces get the same cards: rank, match kind, cell path, tier, value preview, type, source location, description, available ops, invocation hint (§12.1) | binding T8 |
| R30 [P1] | The dense model is a jina code model, quantised, loaded lazily and unloaded when idle | binding T8 |

### Presentation

| ID | The specification commits to | Status |
|---|---|---|
| R17 [P1] | Completion and ghost hints over live cell paths and facet names; one view of system and package definitions | binding T5 |
| R19 [P0] | The agent surface covers resolve, children, recall, mutate, exec (§13.2) with structured output | binding T5 |
| R21 [P1] | Per-agent identity, grants and audit; one shared graph | binding T5 + spec |
| R23 [P2] | Jobs are nodes: cron schedule in six fields, `@last_run`, `@next_run`, `@status`, `@last_result`; body is a verb sequence | binding T6 (crate: V24) |
| R24 [P1] | TUI: viewport, inspector following the typed path, jobs/IO pane, status bar (host, shell, path, command, job, IO dispatch count, load) | binding T6 |
| R26 [P1] | Modern utilities are routable, not replaced: standard verbs map to `eza`/`bat`/`fd`/`rg`/`dust`/`duf`/`zoxide`/`atuin` when present, via a persistent provider table; `bin.sys.*` remains the raw binary | binding T6 |

## 7. Non-functional requirements

Budgets are stated with the point at which they are measured, because a latency number without a
measurement point is decoration.

| ID | Requirement | Target | Measured at |
|---|---|---|---|
| NFR1 | Cold start | daemon: skeleton answering `resolve env.PATH` in ≤ 80 ms p50 · CLI one-shot `get env.PATH` ≤ 25 ms wall | process start → first response |
| NFR2 | Read latency | cached `@value` ≤ 1 ms p50 · first parse of a 50-line config ≤ 5 ms | inside daemon, after warm-up |
| NFR3 | Write latency | ack ≤ 5 ms p99 · disk commit ≤ 250 ms p99 (typical 30–60 ms) | ack = tool reply; commit = rename complete |
| NFR4 | Offline | every feature works with no network except the opt-in package-description fetch (D9), which is off by default in a sandboxed config | air-gapped run of the test suite |
| NFR5 | Footprint at idle | private RSS ≤ 60 MB (index pages mapped, not resident); no model session held when idle > 30 s | 5 min after last query |
| NFR6 | Disk | model ≤ 200 MB (jina code q ≈ 162 MB, V22); reranker optional and separate (≈ 1.1 GB fp32 — hence optional); index ≤ 250 MB at 300k nodes | `du` of the cache dir |
| NFR7 | Privacy | no config value, env value or path leaves the machine unless the user enables the description fetch; secrets never enter the index, the audit log or a preview (V56, §14.5) | grep of index/audit artefacts for planted secrets |
| NFR8 | Portability | macOS arm64/x86_64, Linux x86_64/aarch64; one static binary per platform; no Python/JVM/Node at runtime | CI matrix |
| NFR9 | Distribution | single binary; subcommands `daemon`, `mcp`, `tui`; no config file required to start | fresh-machine run |
| NFR10 | Safety | no write that corrupts a file, no write we could not parse, no blind overwrite, refusal instead of guessing | property tests P1–P5 (§16) |
| NFR11 | Bounded work | every enumeration has a depth and entry cap (default depth 6, 5,000 entries per directory) and reports truncation; no unbounded recursive scan of `$HOME` | code review + a synthetic 1M-entry tree |
| NFR12 | Determinism | same query + same epoch → same answer bytes; wildcard fan-out ordered by path; recall ordered by fused rank then path | repeat-run equality test |

## 8. Architecture

### 8.1 Components

A cargo workspace; dependency direction strict, `codex-proto` depends on nothing but serde.

```
crates/
  codex-proto     values, cell-path grammar + parser, facets, error taxonomy, wire types
  codex-graph     node store, mount resolver trait, resolvers, epoch, overlay, invalidation
  codex-formats   adapters: fish, zsh, bash, toml, json, yaml, plist, ini, csv, env, help, generic
  codex-write     planner, validator, committer (metadata-preserving), snapshots, history, journal
  codex-run       CommandProxy, argv allowlist, timeout, output capture
  codex-pkg       brew, apt, nix managers; metadata ingestion; description acquisition (D9)
  codex-index     tantivy schema, vector sidecar, path dictionary, embedder runtime, redaction, recall
  codex-jobs      tokio-cron-scheduler; job nodes
  codex-daemon    the process: mounts, watchers, write queue, UDS server, epoch
  codex-mcp       stdio bridge (rmcp) → daemon RPC
  codex-tui       ratatui client
  codex-cli       argv front end
```

Dependency rules that keep this from recombining into a ball of mud:

- `codex-proto` is pure data + parser. No I/O, no async, no platform code. Both the MCP bridge and
  the TUI speak it, so a field added there appears on both surfaces by construction.
- Adapters depend on `codex-proto` and `codex-graph` only. An adapter never touches the filesystem
  except through the buffer it was handed; that is what makes the round-trip property test (P1–P3)
  possible.
- `codex-write` is the only crate that calls `rename(2)`. Nothing else in the workspace may write.
- `codex-daemon` is the only crate that spawns threads for watchers or holds long-lived state.

### 8.2 Process model

1. **One daemon per user.** It owns the graph, the watchers, the write queue, the index and the
   epoch. Socket in the per-user runtime dir, directory mode `0700`, socket mode `0600`. (macOS
   caps `sun_path` at 104 bytes, so the socket lives under `$TMPDIR` or a short alias, not under a
   deep home path — a real constraint on real machines.)
2. **Auto-spawn.** A client that finds no socket spawns `codex daemon --detach` and retries with
   backoff for up to 2 s. A launchd agent / `systemd --user` unit may start it at login for jobs;
   not required.
3. **MCP bridge per client.** One process per MCP client, stdio on the client side, RPC over UDS on
   the other. Stateless (V40 designates MCP 2026-07-28, which has no handshake and no sessions), so
   the bridge can be killed and restarted without losing anything.
4. **CLI fallback.** With no daemon, one-shot reads run an embedded engine (no watchers, no index).
   A write with no daemon takes an advisory `flock` on the target file and runs the full
   plan/commit/verify path in-process; the flock plus the content-hash guard is the same guarantee,
   minus the queue.
5. **Never privileged.** The daemon runs as the user. Paths needing root yield `E_FORBIDDEN` with a
   hint naming the exact `sudo codex-elevated …` command the user could run (D17, §14.7).

### 8.3 Where state lives

One resolver (the `directories`/`dirs` convention), stated per platform because macOS users expect
`~/.config` for CLI tools anyway:

| Kind | Linux | macOS | Contents |
|---|---|---|---|
| config | `$XDG_CONFIG_HOME/codex` | `~/.config/codex` | `config.toml`, `providers.toml`, `agents/<id>.toml` |
| cache | `$XDG_CACHE_HOME/codex` | `~/Library/Caches/codex` | models, index, package-description corpus, eval sets |
| state | `$XDG_STATE_HOME/codex` | `~/.local/state/codex` | audit log, snapshots, history, jobs db |
| runtime | `$XDG_RUNTIME_DIR/codex` | `$TMPDIR/codex` | socket, lock files |
| data | `$XDG_DATA_HOME/codex` | `~/.local/share/codex` | built-in provider tables, authored descriptions |

### 8.4 Read path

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

### 8.5 Write path (summary; §11 is the normative text)

```
mutate(path, op, value)
   → resolve → authorize(grant) → adapter.plan (anchor, not offsets) → adapter.validate
   → overlay update (readable immediately)  ──ack──▶ client
   → queue (coalesce ≤ 25 ms) → committer: CAS on content hash, copy metadata, write temp,
     fsync, rename, fsync dir, re-read + verify, snapshot, epoch++, index delta, resume
```

## 9. Data model and addressing

### 9.1 Values and nodes

Two layers, deliberately: `Value` is data and can cross a process boundary; `Node` is a position in
the graph and carries history, provenance and liveness.

```rust
enum Value {
    Null,
    Bool(bool), Int(i64), Float(f64), Str(String),
    Bytes(Arc<[u8]>), Path(PathBuf),
    List(Vec<Value>),
    Map(IndexMap<String, Value>),        // insertion order preserved, as written in the file
    Table(Table),                         // typed columns + rows; "leaf extension" of T2
    Ref(CellPath),                        // alias to another cell (a symlink, an env indirection)
    Opaque(OpaqueHandle),                 // bytes with an adapter hint, unparsed
    Routine(RoutineRef),                  // native fn, captured binary, codec op
    Stream(StreamId),                     // lazy fan-out: [*] projections
    Error(NodeError),                     // a per-node error, so reading a tree never fails whole
}
```

`Table` is separate from list-of-maps because the source asks for "file lists, variable lists,
executable lists" as leaf extensions (T2) — a listing has a schema (name, kind, size, mtime, mode)
and a `ps` listing has another (pid, cpu, rss, tty, cmd). Keeping the schema is what lets a codec
answer `folder.files[0].size` without re-parsing text.

```rust
struct Node {
    path: CellPath,
    value: ValueSlot,          // Unloaded | Loading | Loaded(Value)
    facets: FacetMap,          // sparse: computed on demand, cached per epoch
    source: Option<Source>,    // file + byte span + line:col
    state: NodeState,          // Fresh { epoch } | Stale | Dirty { patch } | Conflicted { .. } | Failed { .. }
}
```

Per-node errors are a design commitment, not a convenience: an unreadable `/etc/security/audit_control`
must not break `fs.*`. A failed node yields `Value::Error` with a code (§13.3) and keeps its
siblings readable.

### 9.2 Grammar

```
proto     := pipeline
pipeline  := command { "|>" command }
command   := mutation | call | expr
expr      := cellpath { facet } [ "?" ]
cellpath  := domain { "." segment }
domain    := "env" | "fs" | "bin" | "config" | "shell" | "pkg" | "fn" | "jobs"
segment   := ident | string | "[" index "]" | "[" "*" "]" | "[" lo ".." hi "]"
ident     := ( ALPHA | "_" ) { ALNUM | "_" | "-" }
facet     := "@" ident
mutation  := "set" cellpath ( "=" | "+=" | "-=" ) value
call      := "rollback" cellpath
           | "exec" cellpath { arg }
           | "recall" string [ "limit" int ]
value     := int | float | string | "true" | "false"
           | "[" [ value { "," value } ] "]"
           | "{" [ key ":" value { "," key ":" value } ] "}"
           | cellpath
arg       := "--" ident [ "=" value ] | value
workspace := { command NEWLINE }                    // job bodies only (R23)
```

Rules that are part of the contract:

- **`.` separates children only; `@` introduces a facet only.** If a file or key literally begins
  with `@`, or contains a dot or a space, it is written quoted: `fs."/etc/@weird.conf"`. The token
  stream is what makes `folder.prev` (a child) and `folder@prev` (a facet) unambiguous — the
  reason the sigil exists in the first place (T4).
- **`?` marks an optional segment** (`shell.default.config?`), borrowed from Nushell's
  `PathMember::optional` (V50): a missing child yields null, not an error. Errors are the default;
  null is opt-in.
- **Fan-out is ordered**, byte-lexicographic by path, and `[lo..hi]` is half-open. Determinism is a
  requirement (NFR12), so nothing depends on hash or directory-iteration order.
- **Pipelines pass the left value as the first argument** of the right command. `folder.logs.files |>
  bin.sort --reverse --numeric |> fn.take 10` reads left to right (T4's example, kept).
- **Case**: identifiers match exactly, with an opt-in case-insensitive mode per config
  (`@value`-level `make_insensitive` in Nushell's terms). Exact by default because `PATH` and `Path`
  are different variables.
- **Proposals, not grammar**: a `where` clause, arithmetic, and variables are deliberately absent
  from v1 (D2). The moment a job body needs a loop, the answer is to embed Rhai (V25) rather than
  grow this grammar.

### 9.3 Adapters and the format contract

```rust
trait Adapter {
    fn id(&self) -> &str;                              // "fish", "toml", "plist", …
    fn sniff(&self, bytes: &[u8], hint: Option<&str>) -> Confidence;
    fn parse(&self, bytes: &[u8]) -> Result<Document>; // Document = Value + CST handle
    fn plan(&self, doc: &Document, target: &CellPath, op: Op, value: &Value) -> Result<Patch>;
    fn validate(&self, old: &[u8], new: &[u8], patch: &Patch) -> Result<()>;
    fn capabilities(&self) -> Caps { writable, comment_preserving, block_granular, needs_cst }
}
```

The `plan` contract is the important one: it returns a **Patch**, and a Patch is expressed against an
**anchor** — a structural description ("the `variable_assignment` whose name is `PATH` in the
top-level scope", "the `pair` whose dotted key is `daemon.workers`") — not a byte offset computed
earlier. Offsets are derived at commit time from a fresh parse, then verified against the
`base_hash`. That is what lets a queued write survive another write to a different key of the same
file (P5), and what turns a concurrent third-party edit into a *re-plan* rather than a clobber.

Capability flags matter because they are honest about what we cannot do:

| Format | Read | Write | Comment-preserving | Block granular | Note |
|---|---|---|---|---|---|
| fish | tree-sitter-fish | yes | yes | yes (`set`, `function`, `abbr`) | community grammar, 3.6.0 (V38) |
| zsh / bash | tree-sitter-zsh / -bash | yes, wave 2 | yes | partial | bash config is a *precedence list* (V37), not a file |
| TOML | `toml_edit` | yes | yes | key/table | two known non-preservations: dotted-key order, missing trailing newline (V19) |
| JSON | serde_json (order-preserving) | yes | n/a | key | a JSONC file with comments is refused, not "fixed" (V56) |
| YAML | `serde-saphyr` / `saphyr` | read in wave 2; write refused in v1 | — | — | no format-preserving YAML writer of toml_edit's quality exists; a write would reformat the file. Refuse, don't rewrite (D19) |
| plist (XML) | `plist` | no — route to `defaults` (D8) | n/a | key | preferences domains are owned by cfprefsd (V34) |
| plist (binary) | `plist` | no | n/a | — | read works for any encoding |
| INI | own (trivial) | yes | yes — line-preserving | section/key | — |
| CSV | `csv` | read only (wave 1) | n/a | — | writing a CSV reserialises it; out of scope |
| dotenv | own | yes | yes | key | — |
| registry (env) | — | n/a | n/a | — | `env.PATH` is a view of the process env of the *daemon*, see §10.6 |
| nix expressions | tree-sitter-nix | **never** | — | — | source files are the user's; the store is immutable (V33) |
| unknown text | — | refused | — | — | `Opaque`, with `@desc` naming the magic bytes |

### 9.4 Facets

| Facet | Type | Meaning |
|---|---|---|
| `@value` | Value | the value itself (default facet when omitted) |
| `@type` | string | declared or inferred type (`Int(1..128)`, `Path`, `Table[name,kind,size]`) |
| `@desc` | string | authored or generated description; `@desc_origin` says which |
| `@prev` | Value | previous value (ring depth 8) |
| `@history` | list | `[{epoch, value, agent, ts}]` from snapshots/history |
| `@source` | string | `path:line:col` of the value in its file |
| `@tier` | 0·1·2 | provenance class (§3) |
| `@kind` | enum | directory, file, env, binary, configuration, block, shell, package, job, routine |
| `@ext` | string | extension or format id |
| `@hash` | string | blake3 of the source bytes, first 16 hex chars |
| `@mtime` / `@size` | int | stat data |
| `@ops` | list | operations this node supports (`set`, `append`, `remove`, `exec`, `rollback`) |
| `@writable` | enum | `yes` · `elevated` · `managed:<owner>` · `readonly_store` · `protected` (SIP) |
| `@managed_by` | string | `home-manager`, `brew`, `nix`, `apt`, `cfprefsd`, `systemd`, `sip` — when not the user |
| `@secret` | bool | value is a credential; masks the value, excludes it from index and audit (V56) |
| `@children` | int | child count, when cheap; `@truncated` if capped (NFR11) |
| `@epoch` | int | epoch at which the node was materialised |
| `@stale` | bool | the index or cache behind this node is behind the disk |
| `@schedule` `@last_run` `@next_run` `@status` `@last_result` | — | job nodes only (R23) |

Facets used later in this document that are not worth a row of their own: `@desc_origin`
(`generated` · `authored` · `derived` · `tool_output`), `@manager` (owning package manager),
`@adapter` (format id), `@semantic` (vector present), `@semantic_scope`, `@corpus_fetched_at`
(package description corpus), `@stale_after` (env nodes), `@ephemeral` (R29), `@truncated`
(listing cap hit), `@status` on a domain (`absent` when no provider).

### 9.5 Domains

| Domain | Root of | Resolver | Tier | Typical node |
|---|---|---|---|---|
| `env` | the process environment | process env + `~/.config/environment.d` + shell rc exports as derived sources | 2 (plus T0 for system env) | `env.PATH` (list, split on `:`), `env.HOME` |
| `fs` | the filesystem | stat + directory listings, bounded | by path | `fs."~/.config".files[3].size` |
| `bin` | executables | `$PATH` scan, plus `/opt/homebrew/bin`, `/usr/local/bin` | 0/1 | `bin.sort` (binary), `bin.sort@version` |
| `config` | parsed configuration | adapter dispatch by sniff | by ownership | `config."~/.config/fish/config.fish".functions.greet` |
| `shell` | shells and their views | `/etc/shells` + `$SHELL` + rc order | 2 | `shell.default.config`, `shell.installed.zsh` |
| `pkg` | package managers | manager metadata | 1 | `pkg.brew.installed.eza`, `pkg.nix.profile.elements` |
| `fn` | built-in routines | static table | — | `fn.take`, `fn.sort_text` |
| `jobs` | scheduled routines | jobs db + scheduler | 2 | `jobs.refresh_indexes@next_run` |

Note the deliberate split between `fs` and `config`: the same file is a byte stream in `fs` and a
structure in `config`. `shell.fish.config.functions.greet` is a *view* over
`config."…/config.fish".functions.greet`; both addresses resolve, and `@source` is identical. This
keeps the raw layer honest (nothing is hidden by a parser) while the structured layer stays the one
people and agents would rather write against.

### 9.6 Routines, captured binaries, and the two-branch question (Q1)

Turn 3 left one question deliberately open: capture the existing binary and pipe through it, or
reimplement the capability natively ("perhaps more efficient, but that's a secondary objective").
The specification does not choose globally; it chooses **per item**, because the trade-off is
different for a flag parser and for a filesystem walk (D6).

**Evaluation.** `expr |> cmd arg…` evaluates `cmd` with the left value as its first argument. Three
kinds of callee:

| Kind | Example | Semantics |
|---|---|---|
| Native routine (`fn.*`) | `fn.take 10`, `fn.sort_text --by name --reverse` | in-process, pure, no subprocess; used by the TUI and by pipelines; cacheable by (args, epoch) |
| Codec operation (`ops.*`) | `ops.list`, `ops.view`, `ops.disk`, `ops.ports` | routed through the provider table (§9.7); picks a modern provider when configured (R26), else the native implementation |
| Captured binary (`bin.*`) | `bin.sort`, `bin.uniq`, `bin.ps` | `CommandProxy`: argv assembled, stdin fed, stdout captured into a value |

**The generic wrapper.** For any binary in `$PATH` with no codec, the mapping is fixed and
documented so that it can be predicted without reading code:

- a named argument becomes `--name` or `--name=value` (the adapter records which spelling each
  binary wants only when a codec exists; without one, `--name=value` for scalars and repeated
  `--name value` pairs are tried in that order, and the failure is reported, not retried forever);
- a list argument becomes one argv element per item;
- the piped value becomes stdin: lines for a list, the serialised form for a map/table, raw bytes
  for bytes;
- stdout becomes a `List<Str>` split on newlines by default, `Bytes` with `--raw`, and a `Table`
  when a codec exists to parse it.

**Codecs beat parsing.** For `ps`, `ls`, `find`, `jq`, `git` and the dozen commands whose output
is actually a table, a codec (bidirectional — the `jc` / Nushell `from` pattern) gives
`bin.ps[0].cpu` directly. The rule for writing one: parse the *native structured output* if the
tool has it (`ps -o pid,pcpu,rss,comm`, `ls --json`, `git -z`), and fall back to text only where it
does not. A codec must round-trip enough to answer field access, and must declare its fields; it
never rewrites the tool's output.

**When native is the right answer.** Anywhere the binary's cost is process spawn + text parse and
the result is already available in-process: directory listing, sorting a list of nodes, `which`,
env lookup, `sort`/`uniq` over a value we already hold. These are `fn.*`, not `bin.*`. Capture is
for what the OS actually owns: `ps`, `id`, `mdfind`, `defaults`, `system_profiler`, package
managers. This split keeps the common paths sub-millisecond (NFR2) while keeping `bin.*` honest as
"whatever is on this machine".

**Safety.** `exec` and `bin.*` are argv-only: no shell, no interpolation of graph values into a
command string, `PATH` and a minimal env passed explicitly, a timeout and an output cap. A value
that came from a config file is never executed as argv unless the caller spells it out as an
argument (prompt-injection containment, §14.3).

### 9.7 Provider table (R26)

`~/.config/codex/providers.toml`:

```toml
[ops.list]
prefer = ["eza", "ls"]
args   = { eza = ["--long", "--git"], ls = ["-l"] }
fallback = "native"

[ops.view]
prefer = ["bat", "cat"]
args   = { bat = ["--style=plain", "--paging=never"] }

[ops.find]
prefer = ["fd"], args = { fd = ["--hidden"] }

[ops.disk]
prefer = ["dua", "dust", "gdu"]

[ops.jump]
prefer = ["zoxide"]
```

Resolution order per operation: explicit `prefer` list ∩ `$PATH` → native implementation →
`E_UNSUPPORTED`. The table is read-write like any other config, so "set the modern equivalents" is
itself a `set providers.ops.list.prefer` call — the program's own configuration is inside its own
graph, which is the cheapest possible consistency check for the design.

Proposed default the first time a machine is seen (R26): `eza`, `bat`, `fd`, `rg`, `dust`/`dua`,
`zoxide`, `atuin` when present. This is the "re-associate" behaviour of T6 implemented as data, not
as a shell alias.

## 10. Subsystem: coherence

Three copies of the truth exist at once (four with the index), and the source assumed they agree.
They will not. This section is the model that keeps them orderable.

### 10.1 The copies

| Copy | Authority | Updated by | Fails how | Repaired by |
|---|---|---|---|---|
| **Disk** | authoritative | anything on the machine | — | — |
| **Graph cache** (parsed values, facets) | derived | read on demand; invalidated by watcher | stale value served after an external edit | hash re-check on stale hit; epoch bump |
| **Overlay** (pending writes) | intention, not truth | `set`, `append`, `remove` | applied to a base that has since changed | CAS — never rebase silently |
| **Index** (tantivy + vectors) | derived, lagging | after commit; background pass | misses new content, serves deleted content | tombstone + content hash; `@stale`, `ttlMs` |

### 10.2 Epochs and the six rules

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
   anchored structurally (D5, §11).

### 10.3 Watchers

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

### 10.4 Conflict: every write is a compare-and-swap

A patch carries `base_hash` — the hash of the file **at plan time**. At commit the committer
re-reads and hashes the file. If `hash(disk_now) != base_hash`, the write is refused with
`E_CONFLICT`, carrying both hashes and, when the adapter can produce it, a diff between the planned
result and the current content. Three outcomes, chosen by the caller:

| Option | What it does |
|---|---|
| `retry: re-plan` (default for `mutate` with `expect_hash` omitted) | re-resolve the anchor in the new content and re-plan **once**; if the anchor no longer exists or the value at the anchor already equals the target, return `E_ANCHOR_GONE` / `ok: unchanged` rather than forcing |
| `expect_hash = <h>` | no retry: the caller asserts the version it saw; mismatch is an error to the caller, which is what the agent surface uses (a card carries the hash) |
| third party changed the file *after* our rename | undetectable at commit. Detected at the next hash-check; recorded as an `overwritten_by_other` warning in the next read's facets for that cell (kept for one epoch). This is the true last-writer-wins residual (§10.6) |

### 10.5 Index lag is visible

`status()` reports `index_epoch`, `index_lag` (nodes whose content hash differs from the indexed
one) and `semantic_coverage` (share of nodes with a vector). Recall responses include
`{"ttlMs": …, "stale": bool, "coverage": …}`. The point is not to hide the lag but to make it
impossible to mistake the index for the graph.

### 10.6 Process-local things that are not files

`env.PATH` is the environment of the **daemon**, which was started at login-ish and will drift from
a shell that ran `set -gx PATH` since. This is not a bug to be papered over:

- `env.*` reports `@source = "daemon"` and `@stale_after` (the epoch of daemon start);
- a shell-derived view is a *different* node: `shell.fish.env` is computed from `config.fish` and
  `/etc/fish/conf.d/*` with a documented approximation (no command substitution, no `eval`), and
  carries `@desc_origin = "derived"` plus the list of files it read;
- writes to `env.*` do not exist in v1. Setting an environment variable for a future process is a
  shell-config write; the spec refuses `env.X = …` with `E_NOT_WRITABLE` and a hint naming the
  shell config that owns it. This is the honest answer and it keeps the graph from lying about
  process state.

### 10.7 Residual risks (stated, not solved)

- A foreign process holding an open fd across our rename writes to an unlinked inode; its next save
  clobbers ours (V39). Mitigation: hash verification on read, the `overwritten_by_other` warning,
  snapshots. No lock protocol is shared with editors.
- `defaults`/cfprefsd: never written by us directly (V34), so the class is avoided rather than
  managed.
- Nix: home-manager re-links on the next activation and moves the user's file aside (V33). We
  refuse the write; a user who insists uses `--detach` (P2) and is told what will happen.

## 11. Subsystem: write path

This is the only subsystem that can destroy user data, and the only one the source called
"complexity" (T3). It is specified as an ordered gate: each step either produces the next artifact
or refuses with a reason.

### 11.1 Operations

| Op | Meaning | Example | Refusals specific to it |
|---|---|---|---|
| `set path = value` | replace the value at the cell | `set shell.fish.config.paths = [...]` | value fails the node's declared type |
| `set path += value` | append to a list value (or add a key to a map) | `set shell.fish.config.paths += "/opt/homebrew/bin"` | value not a list/map; key already present (map: use `=`); duplicate element (warning, no write) |
| `set path -= value` | remove from a list / delete a key | `set shell.fish.config.paths -= "/usr/local/bin"` | element absent (warning, no write) |
| `rollback path` | re-apply the previous value (`-n` steps) | `rollback shell.fish.config.paths` | no history; file changed since (conflict) |

Not in v1: creating a new file (`fs.x = …` → `E_NOT_WRITABLE` with hint: `codex new`), renaming,
chmod/chown (hint: `bin.chmod` through `exec`), writing to binary plists, deleting files.

### 11.2 The gate

```
1 resolve      cell path → node, source file, adapter, anchor            or E_NOT_FOUND
2 recognize    op supported by the adapter for this node kind            or E_UNSUPPORTED_FORMAT
3 authorize    grant covers root + op + value size (+ confirm if asked)   or E_GRANT_DENIED
4 plan         adapter.plan → Patch{anchor, base_hash, replacement, warnings}  or E_ANCHOR_GONE
5 validate     adapter.validate(old, new, patch) — see 11.4             or E_VALIDATION
6 overlay      value visible to reads immediately; state = Dirty          (ack returns here)
7 commit       §11.5, serialised per file, coalesced
8 publish      snapshot, history, epoch++, index delta, audit line
```

Steps 1–5 are synchronous and must fit in the ≤ 5 ms ack (NFR3) for config files under 1 MB. A
file above the parse cap (default 4 MB, configurable) is refused with `E_TOO_LARGE`; the cap is a
performance boundary, not a correctness one.

### 11.3 Plans are anchored, not positional

A `Patch` is:

```
Patch {
  file:        PathBuf,
  base_hash:   Blake3,            // of the whole file at plan time
  anchor:      Anchor,            // structural: (kind, selector), e.g. ("variable_assignment", "PATH")
  replace:     ByteRange,         // derived at commit from a fresh parse, then verified
  replacement: String,            // the exact bytes to splice, including indentation
  warnings:    Vec<Warning>,      // multiple writers, ambiguity, deprecated form
  result_hash: Blake3,            // computed during validation
}
```

Why anchored: a queued patch must survive another patch to a different key of the same file, and
must fail cleanly (not write at a stale offset) when a third party edited above it. Offsets are a
*derived* property of (anchor, current content) — never stored across an await.

**Multiple writers.** `PATH` in fish is frequently set by `fish_add_path` lines, a `set -gx PATH`
and possibly `conf.d/` files. The planner returns all anchors it finds, picks the one that is
effective last, and emits a `multi_writer` warning naming the others. It does not silently pick
one. Where the value is genuinely ambiguous, `E_AMBIGUOUS` with candidates is the answer.

**Creating a missing key.** Defined once, per format, so that no adapter invents a house style:
JSON/TOML — insert as the last member of the enclosing object/table, copying the indentation and
separator style of its last member; fish — append a `set -gx NAME value` line after the last
top-level statement; INI/dotenv — append `key = value` at end of section/file, with the file's
existing `=` spacing; YAML — refused in v1 (§9.3).

### 11.4 Validation before any byte reaches disk

`validate(old_bytes, new_bytes, patch)` must pass all of:

| Check | Rule | Failure |
|---|---|---|
| W1 reparse | the adapter parses `new_bytes` with zero errors | `E_VALIDATION`, with the span |
| W2 semantic | `resolve(new_doc, target) == requested value` (type-strict; `"4"` ≠ `4`) | `E_VALIDATION` |
| W3 untouched region | token-level diff of everything outside `replace` is empty; reparse gives the same node shapes there | `E_VALIDATION` — this is the guard against "the writer reformatted my file" (V56) |
| W4 line endings | per-line endings preserved; mixed endings stay mixed (the reference implementation's behaviour, V54) | refuse rather than normalise |
| W5 BOM / encoding | a leading BOM is preserved; non-UTF-8 is refused, not transcoded | `E_ENCODING` |
| W6 size | result ≤ parse cap, file ≤ 4 MB | `E_TOO_LARGE` |
| W7 mode | the target is a regular file, not a device/fifo/socket, nlink ≤ 1 unless the user confirms (hardlink: writing would break the link) | `E_UNSAFE_PATH` |

### 11.5 Commit: the exact sequence

1. **Take the file lock** for this path (`flock` on the target fd; non-blocking retry for 250 ms).
2. **Re-read and hash.** If `!= base_hash` → `E_CONFLICT` (§10.4).
3. **Create the temp file in the same directory**: name `.codex.<pid>.<rand>.tmp`, mode `0600`.
4. **Copy metadata from the original to the temp** — before the rename, because the rename
   replaces the inode and everything not copied is lost. This is not optional ceremony: an
   un-copied `com.apple.quarantine` or ACL disappears silently (V36).
   - macOS: `fcopyfile(orig_fd, tmp_fd, NULL, COPYFILE_METADATA | COPYFILE_XATTR | COPYFILE_ACL)`.
   - Linux: `fchmod`, `fchown` (if permitted), then `listxattr`/`getxattr`/`setxattr` for all
     namespaces the process may write; `system.posix_acl_access` is copied as an xattr when readable.
   - Then `fchmod` again to the original mode, so a `0600` creation mode never wins.
5. **Write the new bytes**, `fsync` the temp fd.
6. **Snapshot the pre-commit bytes** to `state/snapshots/<blake3>.zst` (deduplicated by hash,
   LRU-capped) — taken here because step 8 may need to restore from it.
7. **`rename(tmp, target)`** — atomic within the directory; then `fsync` the directory (a rename is
   not durable until the directory entry is).
8. **Verify**: re-read, hash, compare to `result_hash`; on mismatch `E_VERIFY` and restore the
   snapshot through this same sequence (a second pass, not a special case).
9. **Publish**: record the history entry `{epoch, old_hash, new_hash, agent, ts, op}`;
   `epoch += 1`; add `(path, new_hash)` to `own_writes`; invalidate the node and its ancestors'
   cached facets; enqueue the index delta (re-embed just this node, ~ms, §12.6); append to the
   audit log; emit a change event.

A crash between step 7 and step 9 leaves the file correct and the history short one entry — the
next read re-hashes and the node is consistent either way. Accepted for v1 (Q9: no journal).

**Coalescing.** Writes to the same file within a 25 ms window are folded into one plan-commit
sequence where the ops compose (list append + list append), and never where they conflict (set +
set). The maximum delay from ack to commit is bounded at 250 ms (NFR3) so "async in the filesystem
sense, but sort of immediately" (T4) has a number.

### 11.6 History and rollback

- `@history` is per cell: `[{epoch, value, agent, ts}]`, ring depth 8 in memory, older entries
  read from the snapshot log on demand.
- `rollback path` computes a patch that sets the cell back to the previous value — a *re-application
  intent*, planned against current content (D20). If the previous value no longer fits the file's
  current shape, it fails with `E_CONFLICT` rather than writing.
- `rollback --file path@hash` restores whole-file bytes from a snapshot, itself through steps 4–9
  so that the restore is as safe as any other write.
- Rollback does not undo *side effects* (a `brew` install, an `exec`). It is stated in the CLI help
  because the word "rollback" carries an expectation the graph cannot meet for commands.

### 11.7 Coalescing, ordering, and what the ack means

The reply to `mutate` is:

```json
{"ok": true, "status": "accepted", "patch_id": "p_7f3", "path": "shell.fish.config.paths",
 "new_value_preview": ["./local/bin", "/opt/homebrew/bin"], "commit_by": 1734700000,
 "warnings": []}
```

`status` ∈ `accepted` (acked, not yet on disk) · `committed` (on disk and verified) · `unchanged`
(target already had this value; no write) · `conflict` · `rejected`. `mutate` waits up to 1 s for
`committed` before returning `accepted`, so the common case reports the stronger state without a
second call.

### 11.8 Refusals, and what the caller is told instead

| Condition | Code | Hint the caller gets |
|---|---|---|
| Target resolves into `/nix/store` (symlinked dotfile) | `E_MANAGED` | "managed by home-manager: the value comes from <flake path>; edit the module, or `set --detach` to break the link (next activation will move your file to *.backup)" (V33) |
| Target is a macOS preferences domain | `E_MANAGED` | "owned by cfprefsd; use `defaults write <domain> <key> -<type> <value>`" (V34) |
| `/usr/bin/...`, SIP-protected | `E_FORBIDDEN` | "protected by SIP; not writable even as root" (V35) |
| Under `/etc`, `/Library`, `/usr/local/etc` and not ours | `E_NEEDS_ELEVATION` | exact `sudo codex-elevated set …` command line (D17) |
| Homebrew keg file (`/opt/homebrew/...`, `@managed_by=brew`) | `E_MANAGED` | "package-owned; the owning config is <path>; this file will be replaced on upgrade" |
| T0 file whose owner is `root` and mode `0444` | `E_NOT_WRITABLE` | the owner/mode and the elevation hint |
| File has a pre-existing parse error in the adapter | `E_PARSE` | span + "refusing to edit a file that does not parse; quoting this range would lose text" (V56) |
| Format has no writable adapter (YAML, binary plist, CSV) | `E_UNSUPPORTED_FORMAT` | the format and the read-only status |
| Path escapes its root after symlink resolution | `E_UNSAFE_PATH` | the resolved target and the root (V45) |
| Value fails the node's declared type | `E_VALIDATION` | expected type and the declaring schema |
| Node is `@secret` | `E_SECRET_MASKED` | "value is a credential; plaintext read/write requires an explicit `--reveal` in the TUI" |
| Target is a hard link (nlink > 1) | `E_UNSAFE_PATH` | "nlink=2; replacing breaks the link; pass `--break-link` to proceed" |
| Another process holds the lock | `E_BUSY` | retry after n ms |
| Value would exceed cap | `E_TOO_LARGE` | the cap and the actual size |

## 12. Subsystem: discovery (recall)

### 12.1 What a card is

Every hit on both surfaces is the same structure, complete enough that the reader does not need a
second discovery call (R27, T8's "pick and choose"):

```json
{
  "rank": 1,
  "match": "semantic",            
  "cell_path": "shell.fish.config.paths",
  "tier": 2, "kind": "block",
  "value_preview": "[./local/bin, /opt/homebrew/bin]",
  "value_type": "List<Path>",
  "source": "~/.config/fish/config.fish:12",
  "hash": "5c1d0e8a7f0b1234",
  "desc": "PATH assignment (set -gx); 2 entries; effective after conf.d",
  "desc_origin": "generated",
  "ops": ["set", "append", "remove", "rollback"],
  "hint": "set shell.fish.config.paths += \"/opt/homebrew/bin\"",
  "stale": false, "epoch": 8412
}
```

`match` ∈ `fuzzy` · `lexical` · `semantic` · `hybrid` (i.e. found by more than one). `hint` is a
*string for a human or a model to read*, not an instruction the engine will execute — the agent
surface takes structured arguments (this is the prompt-injection boundary, §14.3).

### 12.2 Retrieval stages

```
intent ─┬─▶ fuzzy      nucleo over the path dictionary            (O(paths), no index)
        ├─▶ lexical    tantivy BM25F over path/key/value/desc    (inverted index)
        └─▶ semantic   query embed → vector scan                 (sidecar, see 12.5)
                          └─▶ RRF fuse (k=60) ─▶ [optional cross-encoder rerank] ─▶ top-k cards
```

- **Fuzzy first when the query looks like a path** (contains a dot, a slash or a bracket):
  nucleo over the dictionary of all known cell paths, which is a plain sorted `Vec<String>` rebuilt
  incrementally. At 300k paths a scan is single-digit ms (V23's claims apply to skim, not fzf, and
  we benchmark our own). This is the tier that answers "I know roughly what it's called".
- **Lexical** with `tantivy` 0.27 (V21). Schema: `path` (as a tokenised field with the segments
  also indexed separately), `key`, `value_text`, `desc`, `source_comment`, `package_desc`, plus
  `tier`, `kind`, `domain`, `epoch`, `hash` as fast fields. Boosts: key-name match > path-segment
  match > value match > desc match. BM25 wins where the user knows a word from the file ("nf"),
  and it also carries exact-flag lookups (`--cask`, `-prune`).
- **Semantic** with one dense model (R30): `jina-embeddings-v2-base-code` via fastembed (V22 —
  available there; the newer 0.5b variant is not), 768-dim, quantised to 162 MB on disk. Chunks are
  per node: `path + " " + desc + " " + value_text` truncated to 512 tokens; config files that have
  no parseable nodes get file-level chunks of ~40 lines. Large files, binaries, `@secret` values
  and anything > 64 KB are not embedded.
- **Fusion** by rank, not by score (V46): `score = Σ 1/(k + rank_i)`, `k = 60` by default,
  per-source weights in config. Qdrant's default of 2 and Weaviate's `alpha` blending are noted
  (V46 adjacent) — both are knobs, not a reason to deviate from RRF in the first version.
- **Rerank** (optional, off by default): a cross-encoder over the top 25 (`bge-reranker-base` is
  1.1 GB fp32 — the reason it is optional and lazy, V22). The decision to turn it on belongs to a
  measurement (§12.7), not to taste.
- **Dedupe and group** by cell path, then by file; a file that contributes more than 3 hits is
  collapsed to one card with `more: 4`.

### 12.3 Query shapes the router recognises

| Shape | Example | Route |
|---|---|---|
| literal path | `shell.fish.config.paths` | resolve, no search |
| path prefix / partial | `shell.fish.config` | fuzzy over dictionary, filtered by prefix |
| name-ish query | `worker_processes` | lexical + fuzzy |
| natural language | "where does my PATH get set" | semantic + lexical, RRF |
| package intent | "terminal file manager" | `pkg.search` over manager metadata + corpus, then semantic if enabled |
| flag lookup | "sort by numeric reverse" | authored command/flag corpus (seed, D9) |

### 12.4 Index layout and versioning

```
~/.cache/codex/index/
  meta.json                 schema_version, chunker_version, embed_model{id,dim,quant}, built_at
  tantivy/                  tantivy index directory
  vec/<model_id>-<dim>-<quant>.bin   mmap: header + count + [id:u32, code] records
  paths.dict                newline-delimited cell paths, sorted
  seed.tidx.zst             optional packed seed (D10): our authored corpus only
```

- A vector namespace is keyed by `(model_id, dim, quant, chunker_version)`; a change builds a
  second namespace and swaps `meta.json` atomically when the rebuild completes (blue-green, V55).
  Queries read `meta.json` once per call and refuse to embed with a different model than the index
  was built with (`E_INDEX_VERSION`), which is the half-migrated-geometry guard.
- Rebuild triggers: schema change, model change, chunker change, or `codex index rebuild`. A full
  rebuild is a background job and reports progress through `status()`.
- Deletion: tombstone by `hash`; compaction when tombstones > 20%.

### 12.5 The vector store is ours (V21)

tantivy has no vector field (V21), so the dense half is a sidecar file we own, mmapped:

- **Default: 1-bit binary codes.** 768 bits = 96 bytes per vector; 300k nodes ≈ 28.8 MB. A query
  scans every code in a single pass by Hamming distance and keeps the top 256.
- **Rescore tier.** Those 256 are rescored against int8 vectors (768 B each, 230 MB at 300k), which
  is what keeps ordering at rank boundaries from being decided by a 1-bit approximation. Practical
  choice for v1: store int8 (230 MB) + 1-bit (29 MB) = 259 MB at 300k nodes, rescore the top 256
  from int8. If NFR6's 250 MB binds, drop the int8 tier and rescore only the top 64 — or hold no
  int8 at all and accept Hamming-only ordering, with the recall loss measured.
- **Sizing sanity (V48, V49):** 768-dim f32 is 3,072 B/vector — 921 MB at 300k, which is why f32 is
  not stored. Exact scan measured on an M1: 10k 0.93 ms, 100k 10.5 ms, 200k 20.9 ms (f32). With
  1-bit the byte volume falls 32×, so an exact scan stays in single-digit ms at these sizes — the
  reason there is **no ANN/HNSW in v1** (D13). ANN is added when the corpus or the latency demands
  it, with the measured number as the trigger.

### 12.6 Index maintenance and the embedding budget

Embedding throughput on CPU for a 161 M-parameter encoder is on the order of tens of chunks per
second — which makes "embed everything" untrue at first run. Three consequences, all specified:

1. **Priority order for vectors**: tier-2 config files and `bin.*`/flag corpus first, then package
   metadata, then T0 files, then the rest. `@semantic = true|false` on a node, and
   `semantic_coverage` in `status()`.
2. **Delta only**: `notify` → re-hash → if changed, re-chunk that node and re-embed it (~one node,
   tens of ms); queued behind an idle gate so a burst of writes does not thrash.
3. **Seed** (D9/D10): the shipped seed contains only material we author or may redistribute — the
   command/flag semantics table, format schemas, our own descriptions. It is *not* a corpus of
   Homebrew or nixpkgs descriptions, for three independent reasons: Homebrew 7.x no longer keeps
   `formula.jws.json` on disk (V28 — only `formula_names.txt`), nixpkgs has no local description
   store at all (V32), and redistributing 50k descriptions into a binary has a licence question
   nobody in the conversation answered. The "15 MB seed with 50k packages" from Turn 7 is therefore
   withdrawn.

### 12.7 Package descriptions: an explicit, freshness-stamped acquisition (D9)

The consequence of V28/V32 for `pkg.search` (R18) must be faced rather than designed around:

| Manager | Names | Descriptions | Source |
|---|---|---|---|
| Homebrew | local, free (`formula_names.txt`, `cask_names.txt`) | not local in 7.x; `brew search --desc` is a subprocess (use `--formula --cask`, not `--formulas`, V29); a JSON API endpoint exists | cache dir + opt-in fetch |
| apt | local (`/var/lib/apt/lists/*_Packages`, possibly `.lz4`, V30) | **local**, includes Description | direct parse |
| Nix | profile manifest (V31) | **not local**; `nix search` evaluates a flake and fills an eval cache; `packages.json.br` is remote (V32) | opt-in fetch, or eval cache if the user already ran `nix search` |
| Corpus | — | man one-liners, `--help` first lines | lazy, per binary |

Design: `pkg.describe` is a separate, explicit operation with three modes — `local` (default:
whatever is on disk), `cache` (use a previously fetched corpus, timestamped), `fetch` (network, one
documented source per manager, records `@corpus_fetched_at`, refuses in a sandboxed config). A
`pkg.search` result card carries `@source` of the description: `apt:list`, `brew:cache`,
`corpus:fetched 2026-12-18`, or `none`. Searches never silently spawn a package manager.

### 12.8 Evaluation, so "no compromises" (T6) is measurable

- A 250-query set, versioned in the repo: 100 "I know the name" (fuzzy), 80 "I know a word in the
  file" (lexical), 70 "I know what I want" (semantic), each with the expected cell path(s). Built
  from the fixture corpus (§16), so it is reproducible on any machine.
- Metrics: recall@5, recall@10, MRR, and median latency per route. Gates: hybrid must beat
  BM25-only by a margin stated *before* the model is shipped (proposed: +8 points recall@10 on the
  semantic subset); a route that does not clear its gate is not enabled by default.
- Hybrid weighting is tuned on this set only, and the numbers are recorded with the index version.

## 13. Interfaces

### 13.1 One schema, two front ends

`codex-proto` defines the request/response types once. The MCP bridge serialises them to MCP tool
results; the CLI to JSON on stdout; the TUI to widgets. Any field added there appears everywhere.
This is what keeps R17 and R19 from drifting apart over time.

### 13.2 MCP tool surface

Targets MCP **2026-07-28** (V40): no handshake, no session, client capabilities in `_meta`. Tool
names are unprefixed; the transcript's `sys_resolve`/`sys_search`/`sys_mutate`/`sys_exec` map 1:1 to
`resolve`/`recall`/`mutate`/`exec` (D12 merges the two discovery names into one).

| Tool | Arguments | Annotations | Behaviour |
|---|---|---|---|
| `resolve` | `path`, `facets?=["@value"]`, `depth?=0` | readOnly, idempotent | one cell; `depth>0` expands children to that depth with their requested facets |
| `children` | `path`, `kinds?`, `cursor?`, `limit?=200` | readOnly, idempotent | paginated listing; reports `truncated` and `total?` |
| `recall` | `intent`, `scope?`, `limit?=8`, `mode?="auto"` | readOnly, idempotent | cards (§12.1); never a bare string |
| `mutate` | `path`, `op` ∈ {set, append, remove, rollback}, `value?`, `expect_hash?`, `dry_run?=false`, `confirm_token?` | destructiveHint true, idempotentHint false | dry run returns the diff and a token; otherwise commits per §11 |
| `exec` | `binary`, `argv?=[]`, `stdin_path?`, `timeout_ms?=10000` | destructiveHint true, openWorldHint true | argv only, allowlisted binary, captured stdout as value |
| `status` | — | readOnly | epoch, uptime, index lag, semantic coverage, model state, queue depth |
| `jobs` | `op` ∈ {list, run}, `name?` | readOnly for list | job nodes and their schedule (P2) |

Every tool returns structured content (`outputSchema` + `structuredContent`) with a text mirror
for older clients, per the 2026-07-28 tool guidance. Nothing returns only prose.

**`mutate` confirmation.** Grants decide whether a write is allowed at all (§14.2). When a write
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

### 13.3 Result envelope and error taxonomy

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

### 13.4 Pagination

`children` returns `{items, next_cursor?, truncated}`. A cursor is an opaque base64 of
`(path, last_key, epoch)`; if the epoch has moved, the cursor is refused with `E_STALE_CURSOR` and
the client re-lists. Rationale: a paginated listing over live state that silently resumes on a
shifted ordering is a data-loss bug waiting to happen.

### 13.5 Resources and subscriptions

- `codex://node/<percent-encoded cell path>` → the node as JSON; `codex://node/<path>@<facet>` for
  a facet. Reading a resource is equivalent to `resolve` with text output.
- Change notification over the 2026-07-28 `subscriptions/listen` stream with `resourceSubscriptions`
  (V42); the TUI's inspector and an agent that wants to watch a file both use it.
- Every read result carries `ttlMs` and `cacheScope`: `env.*` 0 (never cache), config 1000,
  file listings 5000, search results 5000, package metadata 3 600 000. `cacheScope` is `private`
  for anything under `$HOME` and `public` for package metadata. This forces the freshness contract
  the live graph needs anyway (V42).

### 13.6 CLI

`codex get <path> [--facet f]… [--json]` · `codex tree <path> --depth n` ·
`codex recall "<intent>" [--limit n] [--json]` · `codex set <path> (=|+=|-=) <value> [--dry-run]` ·
`codex rollback <path> [-n k]` · `codex plan …` (alias for `--dry-run`) · `codex exec <bin> -- <argv…>` ·
`codex pkg search|describe|installed` · `codex jobs list|run|logs` · `codex index rebuild|status` ·
`codex audit [--since]` · `codex daemon [--detach]` · `codex mcp` (stdio bridge) · `codex tui`.

Exit codes: `0` ok, `1` generic error, `2` usage, `3` not found, `4` refused (`E_NOT_WRITABLE`,
`E_MANAGED`, `E_FORBIDDEN`, `E_GRANT_DENIED`), `5` conflict, `6` validation, `7` needs elevation,
`8` daemon unreachable. A script can branch on refusal versus failure without parsing text.

### 13.7 TUI and REPL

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

## 14. Security and privacy

### 14.1 Trust boundary

The daemon is a same-user process. That is a *convenience* boundary, not a security one: any process
running as the user can read the files directly. The boundary that matters is between the **agent**
(an untrusted client by default, because its instructions come from a model and from content it
reads) and the **user's files**. Everything below is about that boundary.

| Asset | Threat | Control |
|---|---|---|
| Config files | an over-eager agent edits the wrong key, or clobbers the file | grants, dry-run, anchored patches, CAS, snapshots, undo, audit (V56 is the failure record: a 1.9 KB settings file replaced by `{"env":{}}`, 15 bytes, valid JSON, silent) |
| Secrets in configs | leaked into the index, a preview, a log, or an embedding | `@secret` classification before indexing (§14.5) |
| The machine's execution surface | `exec` used as a shell | argv-only, allowlist, no interpolation, timeout, cap (§14.4) |
| Path containment | `..`, absolute paths, symlinks out of a root | canonicalise then prefix-check, directory-anchored open (V45), `E_UNSAFE_PATH` |
| The user's attention | confirmation fatigue | confirm only where a grant requires it; everything else is audited and reversible |
| Untrusted file content | prompt injection via file text | content is data: returned masked or as strings, never executed, never interpreted as an instruction (§14.3) |

### 14.2 Agent identity and grants

```toml
# ~/.config/codex/agents/hermes.toml
id = "hermes"
token_file = "~/.config/codex/agents/hermes.token"    # 0600, one random 32-byte token
roots = ["~/.config/fish", "~/.config/zsh", "~/Library/Application Support/Codex"]
write = true
exec = { allow = ["git", "jq"], max_output = "1MB", timeout_ms = 10000 }
network = false
confirm = "outside_roots"      # never | outside_roots | always
```

- Identity is *the token presented by the bridge*, not `clientInfo.name`, which any client can
  claim. One bridge process per agent config, launched with that config.
- Defaults for an unknown agent: `write = false, exec = false, network = false`, roots = none
  (nothing readable outside `fn.*`). A first-time client gets a refusal naming the file to create.
- `write = true` grants writes **inside** the roots only; a write outside is `E_GRANT_DENIED`, and
  `confirm = "outside_roots"` is what turns a refusal into a confirmation request for a specific
  path instead.
- The user's own TUI/CLI is not grant-limited (it is the user), but still goes through validation
  and snapshotting — the safety is in the write path, not in the caller.

### 14.3 Path containment

```
1 reject if the path is not under one of the granted roots, lexically.
2 canonicalise: resolve every symlink component (realpath).
3 reject if the canonical path is not under canonical(root).  (V45: escapes via symlink are refused)
4 open the parent directory, then the final component with O_NOFOLLOW | O_CLOEXEC (no TOCTOU).
5 fstat: reject non-regular files, nlink > 1 without --break-link, size over cap.
6 classify the target against the managed rules (§11.8) before touching it.
```

The ordering matters: canonicalising after opening is a TOCTOU hole, lexically checking before
canonicalising lets `~/link → /nix/store` through. Both mistakes are common; both are in the tests.

### 14.4 Execution

- `exec` and `bin.*` take argv, never a shell string. There is no `sh -c`, no `eval`, no globbing by
  us.
- The child gets an environment built from a fixed list (`PATH` from the daemon's own, `HOME`,
  `LANG`, `TERM` when a TTY is requested) — not the caller's, not the graph's.
- Binary allowlist per grant; `max_output` (default 256 KB) truncates with a marker; timeout kills
  the process group.
- Output that is returned to the model is labelled as untrusted text in the card (`@desc_origin =
  "tool_output"`), because a tool's stdout is a classic injection vector.

### 14.5 Secrets

- Classification at parse time, per key name (`*_KEY`, `*_TOKEN`, `*_SECRET`, `PASSWORD`,
  `PRIVATE_KEY`, `AUTH`) and per value shape (PEM blocks, `sk-…`, `ghp_…`, `AKIA…`, long
  base64/hex runs). The node gets `@secret = true`.
- Effects: `@value` previews are masked (`sk-…` → `••••••`), the value is excluded from tantivy
  text and from vectors — *before* embedding, not after, because a secret's embedding is a
  fingerprint that survives redaction — audit lines record a hash, never the value, and `resolve`
  returns the mask unless the caller is the user's own CLI with `--reveal`.
- No secret is ever requested through elicitation form mode; that is forbidden by the current MCP
  revision (V43) and the rule is the same.
- `recall` must not be a oracle for secret values: a query that matches a masked node returns the
  card with a mask and `@secret`.

### 14.6 Audit and reversibility

Append-only JSONL at `state/audit.jsonl`, one line per attempt (allowed or refused):
`{ts, agent, op, path, base_hash, new_hash, result, code, duration_ms, warnings}`. Rotated at 16 MB,
five kept. `codex audit --since 1h --path config` reads it. Combined with snapshots (§11.6), every
successful write is undoable and every refused one is explainable after the fact. This is the
answer to "why did my config change at 3am" — a question the source never asks but which the
agent-facing design makes inevitable.

### 14.7 Elevation

Never a root daemon (D17). `codex-elevated` is a separate small binary invoked through `sudo` with
an argv allowlist (a fixed set of subcommands: `set`, `append`, `remove`, `file-replace`), no shell,
no path wildcards, every argument validated by the same `codex-write` gate. It writes the audit
line through the user's daemon when it can (identifying itself as `agent="elevated"`). This gives
`/etc` writes a path that is auditable and still refuses blindly following symlinks.

### 14.8 Out of scope

No network listener in v1 (stdio + UDS only, V44). No sandboxing of the daemon itself. No protection
against a same-user process that reads the files directly — it does not need us for that.

## 15. Performance budgets

### 15.1 What is eager, what is lazy, what is background

| Phase | Work | Budget |
|---|---|---|
| **Boot (eager)** | read env, `$PATH` entries, directory listings of mount roots, `/etc/shells`, `$SHELL` | ≤ 50 ms; never parse a file, never spawn a manager |
| **On touch (lazy)** | adapter parse of one file; a facet that needs the parse; `--help`/man one-liner for one binary | single-digit ms to ~50 ms |
| **Background** | package metadata scan; index build; embedding of the priority queue; stat-cache refresh | must not block a read; yields to foreground |

The transcript's shortest summary of this is "lazy load lots of things … captured by default upon
program initiation" (T3/T5) — the resolution is: the *skeleton* is default and eager, the *content*
is not.

### 15.2 Targets by operation

| Operation | p50 | p99 | Notes |
|---|---|---|---|
| daemon cold → first `resolve env.PATH` | ≤ 80 ms | ≤ 250 ms | includes process start and skeleton |
| CLI `get env.PATH` | ≤ 25 ms | ≤ 60 ms | process start → exit |
| cached `@value` inside daemon | ≤ 1 ms | ≤ 5 ms | no parse |
| first parse, 50-line fish/TOML | ≤ 5 ms | ≤ 15 ms | adapter + AST |
| `children` of a 5,000-entry dir | ≤ 20 ms | ≤ 60 ms | listing only, no stat spam |
| mutate ack | ≤ 5 ms | ≤ 15 ms | validation included |
| commit (ack → verified) | 30–60 ms | ≤ 250 ms | coalescing window 25 ms |
| `recall` fuzzy-only | ≤ 5 ms | ≤ 15 ms | 300k paths |
| `recall` lexical | ≤ 15 ms | ≤ 40 ms | tantivy |
| `recall` hybrid (warm model) | ≤ 90 ms | ≤ 200 ms | one query embed + scan + RRF |
| `recall` hybrid (cold model) | — | ≤ 2.5 s | first load of the ONNX session |
| rerank 25 docs | ≤ 120 ms | ≤ 300 ms | optional, off by default |
| index build, 300k nodes | background, hours | — | why §12.6 prioritises |

These are **targets to be demonstrated**, not measurements: the first milestone carries a
`benches/` harness and the numbers are replaced by readings at M1 (criterion, M1 mac + an x86
Linux box). Where a target is missed, the target is amended with the measurement next to it, not
quietly relaxed.

### 15.3 Footprint arithmetic

| Item | Size | Basis |
|---|---|---|
| 1-bit vector tier, 300k × 768 | 28.8 MB | 96 B/vector (V48) |
| int8 archive tier (optional), same | 230 MB | 768 B/vector |
| tantivy index, 300k short docs | ~60–120 MB | measured at M2 |
| path dictionary, 300k paths | ~15 MB | 50 B/path |
| embedding model (jina code q) | ≈ 162 MB on disk | V22 |
| reranker (optional) | ≈ 1.1 GB fp32 | V22 |
| idle private RSS | ≤ 60 MB | mmapped index pages excluded |
| snapshot store | ≤ 200 MB, LRU | configurable |

## 16. Testing

The write path is tested as a set of invariants over properties, because example-based tests will
not find the case where a comment shifts by one byte. Every invariant below is a `proptest`
property over the fixture corpus plus generated mutants.

### 16.1 Invariants

| # | Invariant | Test |
|---|---|---|
| P1 | A write whose value equals the current value produces a byte-identical file, and reports `unchanged` | property + every fixture |
| P2 | After any `set`, re-parsing yields exactly the requested value at the cell (type-strict) | property |
| P3 | No byte outside the patch range differs; a reparse gives the same node shapes outside it | property, token-level diff |
| P4 | `rollback` after `set` restores the prior value and leaves a file that still parses | property |
| P5 | Two concurrent `set`s to two keys of one file both land; neither overwrites the other's key | interleaving test with a barrier |
| P6 | An external edit between plan and commit yields `E_CONFLICT`, file unchanged (or one re-plan, per §10.4) | injected race |
| P7 | Paths with `..`, an absolute path, a symlink out of the root, a device node, a hardlink are each refused with `E_UNSAFE_PATH`/`E_MANAGED` and no file is opened for write | table of adversarial paths |
| P8 | A planted secret (AWS key, PEM block, `sk-…`, `ghp_…`) appears in no index file, no audit line, no preview; a grep of the cache/state directories returns zero hits | fixture + filesystem grep |
| P9 | `recall` with a fixed index and epoch returns identical ordering across runs and across threads | repeat-run equality |
| P10 | `set x v` twice equals `set x v` once (idempotent commit; second is `unchanged`) | property |

### 16.2 Fixture corpus

Real files, checked in with their licences: fish/zsh/bash rc files (fish functions, `fish_add_path`
chains, abbrs, multi-line strings, comments inside blocks), TOML (dotted keys, arrays of tables,
inline tables), JSON (nested, unicode, escapes), JSONC (must be refused), plist XML and binary,
INI with repeated sections, dotenv with quotes and `export`, YAML with anchors. Plus generated
edge cases: CRLF, mixed endings, BOM, no trailing newline, 1 MB file, 10,000-line file, a key
appearing twice, a file with a syntax error at byte 400, a 300-byte single line, and paths with
spaces, `@`, `"` and non-ASCII in the name.

The corpus is the evaluation set's source (§12.8) — the same files answer "does the parser handle
it" and "does recall find it", which keeps the two honest about each other.

### 16.3 Fuzzing and conformance

- `cargo-fuzz` targets: the cell-path grammar (must never panic on arbitrary bytes), each adapter's
  `parse`, each adapter's `plan`+`validate` (must never produce bytes that fail validation), the
  MCP JSON layer.
- Conformance per adapter: for every fixture, `parse → plan(no-op) → validate` succeeds and the
  bytes are identical (P1). A fixture whose adapter cannot round-trip is either fixed or marked
  `read_only`, never silently skipped.
- Platform behaviour is tested where it can be: cfprefsd and the Nix store cases are simulated with
  a temp tree and a read-only bind file; macOS-only tests are gated on `cfg(target_os)` and run in
  CI on both platforms (V33, V34).

## 17. Milestones

Weeks are relative, assume one experienced Rust developer, and are proposals — the exit criterion
is the real gate, the week is the estimate.

| M | Name | Work | Exit criterion | Weeks | Requirements closed |
|---|---|---|---|---|---|
| M0 | Addressable core | `codex-proto`, `codex-graph`, resolvers for `env`/`fs`/`bin`, CLI `get`/`tree` | `codex get env.PATH --json` and `codex tree fs.~ --depth 2` on macOS and Linux in ≤ 80 ms cold; grammar parser fuzzed | 2 | R1, R2, R3 (files only), R10, R14, R28 |
| M1 | Write path | fish/JSON/TOML adapters, planner with anchors, committer (metadata copy, CAS), snapshots, `@prev`, rollback, `--dry-run` | P1–P6, P10 pass on the fixture corpus; bench numbers in `benches/`; a fish `PATH` edit preserves every comment | 3 | R6, R8, R9, R12 (file side) |
| M2 | Discovery (lexical + fuzzy) | tantivy schema + index, path dictionary + nucleo, `recall` CLI, redaction pass, card shape | 250-query set: lexical ≥ its gate, fuzzy ≥ its gate; planted secrets absent (P8) | 3 | R18 (names), R25 (two of three tiers), R27 |
| M3 | Semantic tier | embedder runtime (jina v2 base code, lazy load/unload), 1-bit sidecar + int8 rescore, RRF, `E_INDEX_VERSION` gate, blue-green rebuild | hybrid beats BM25-only by the pre-stated margin on the semantic subset; hybrid p50 ≤ 90 ms warm; idle RSS ≤ 60 MB | 3 | R20, R25, R30 |
| M4 | Agent surface | `rmcp` stdio bridge, grants, audit, `dry_run`+confirm tokens, subscriptions, `status` | Hermes Agent can resolve, recall and mutate a fish path end-to-end with one call each; a write outside the grant is refused with `E_GRANT_DENIED` | 2 | R19, R21, G2 |
| M5 | Machine coverage | zsh/bash adapters, `pkg` (brew/apt/nix) with metadata ingestion, shells + endpoints, provider table, TUI 3-pane | `shell.default`/`pkg.default` correct on this Mac and a Debian box; `pkg.search` answers with a named source; TUI usable for a real edit session | 4 | R13, R15, R16, R17, R22, R24, R26 |
| M6 | Routines and polish | jobs as nodes, cron, reranker behind a flag, seed build, `codex-elevated` | a job fires, updates `@last_run`, and its result is in the audit log; seed builds reproducibly in CI | 3 | R23, R29 |

Why this order, in one paragraph: the write path (M1) is ordered early even though its visible
payoff is smaller than discovery, because it is the only subsystem that can destroy data *and*
because it constrains the node model (anchors, base hashes, provenance, per-node history) that
M2–M4 would otherwise hard-code without it. The agent surface (M4) comes after discovery's two
cheap tiers because an agent with no recall is back to guessing names; the semantic tier (M3) comes
before it because "pick and choose" is the stated requirement. **What would change the order:** if
the first user of the system is a human exploring (not an agent editing), M4 can move behind M5 and
M1 can wait; the node model only needs `base_hash` from M0 regardless.

## 18. Decisions

Status is `pending` for every row: none of these has been confirmed by the user in writing since the
conversation, and v0.1 exists to get that confirmation. `Reversal` states what would change the
decision — if the listed condition holds, the decision is revisited, not argued about.

| ID | Decision | Reason | Reversal | Status |
|---|---|---|---|---|
| D1 | Rust; a cargo workspace with a library core, one per-user daemon, thin clients (CLI, TUI, MCP bridge) | Dual frontends over one live state; watchers/index/jobs need a long-lived owner; the daemon is optional for one-shot reads | If in-process-only embedding proves sufficient, drop the daemon; cost is a watcher per client and no shared cache | pending |
| D2 | The expression surface is the cell-path grammar + fixed verbs + `|>`; no control flow in v1; embed Rhai if computation is ever needed | The primary consumer (MCP) uses no syntax; the user said he was "a bit clueless" about the language; every feature is permanent surface; V25 shows the embeddable option exists and is settled | A job body needs loops or conditionals → embed Rhai rather than extend the grammar | pending |
| D3 | `@facet` sigil; `.` for children only; quoted segments for names with dots, `@`, spaces | `folder.prev` (a child) vs `folder@prev` (metadata) must be distinguishable without lookahead; quoting covers files that contain the sigils | If completion makes quoting confusing, switch to a reserved `.meta.` namespace — cheap, the grammar is ours | pending |
| D4 | Disk is the source of truth; memory is cache + overlay; every write is a CAS on the file's content hash | V56 is the failure record of the alternative (a stale in-memory config re-persisted over a 1.9 KB file); the overlay makes read-your-writes possible without pretending to be the truth | None foreseeable; a journal only strengthens it | pending |
| D5 | Write-behind: 25 ms coalescing window, ≤ 250 ms bounded commit; atomic replace after copying metadata; verify-after-write; self-suppression by content hash | T4's "async … but sort of immediately" becomes a number; V36 shows metadata must be copied before rename; mtime-based suppression fails under event coalescing | If commit p99 exceeds budget under load, drop coalescing to per-op (more renames, simpler) | pending |
| D6 | Per-binary choice between native routine, codec, and generic CommandProxy — never a global choice (resolves Q1) | The two branches in T3 have opposite costs: a flag parser benefits from capture, a directory walk does not | If the generic proxy becomes the bottleneck, invert to native-first | pending |
| D7 | Refuse to write through a symlink into a read-only store; hint the owning source; `--detach` is an explicit P2 escape hatch | V33: store files are `r--r--r--` on a protect mount and the rename replaces the symlink — home-manager then moves the user's file to `*.backup` | If home-manager (or nix-darwin) exposes a supported edit-the-source API, call it directly | pending |
| D8 | macOS preferences: read the plist file; write via `defaults` | V34: cfprefsd caches and overwrites; `defaults` is the supported route | None; a bulk import could use `defaults import` | pending |
| D9 | No third-party package corpus in the binary; descriptions are an explicit, timestamped fetch; the seed covers only material we author | V28/V32: brew 7.x keeps only name lists locally, nixpkgs has no local description store; plus a licence question for 50k descriptions | If a licensed, versioned, redistributable export of brew/nixpkgs metadata appears | pending |
| D10 | Two-phase index: authored seed at build time; runtime delta on change; idle unload of the model | T7's pre-release seeding instinct, and CPU embedding throughput makes "everything at first run" untrue (§12.6) | If a model under 100 MB loads in <200 ms, the seed matters less | pending |
| D11 | jina code embedding family, quantised (≈162 MB), lazy, optional reranker | T8 preference; V22 confirms the model is in fastembed at 162 MB quantised and that the reranker is 1.1 GB — hence optional | If the eval shows BM25+fuzzy enough for the query set, drop the embedder | pending |
| D12 | One discovery tool (`recall`), merging the transcript's `sys_search` and `sys_recall` | Two names for one mechanism in T5/T8; two similar tools make an agent choose by guessing | None; splitting would only be justified by very different latency classes | pending |
| D13 | Exact vector scan with 1-bit codes + int8 rescore; no ANN/HNSW in v1 | V49: 100k f32 scan is 10.5 ms on an M1; 1-bit cuts bytes 32×; ANN adds tuning and drift for a corpus this size | Corpus > 500k chunks, or p95 > 100 ms → add HNSW | pending |
| D14 | Vector namespace keyed by (model, dim, quant, chunker); blue-green rebuild; query refuses on model mismatch | V55: both Qdrant and Meilisearch treat a model change as a full re-embed; a half-migrated index serves geometry that means nothing | None | pending |
| D15 | Agent identity is a token in a per-agent file; grants per root/op; read-only default; confirm tokens bound to (agent, path, base hash, plan hash, ≤10 min), one-shot; audit every attempt; confirmation requested through elicitation, never form-mode secrets | V41/V43/V57: MCP annotations are untrusted hints and consent is the host's; the server must enforce; V45's filesystem server shows one-shot confirmation that "counts once, and only for the entry the question named" | None foreseeable | pending |
| D16 | Secrets detected by key name and value shape, masked in previews, excluded from index and audit before embedding, denied by default on read | A secret's embedding is a fingerprint that outlives redaction; V56 shows how silently config content is lost, V43 forbids secrets in form-mode elicitation | None | pending |
| D17 | Never a root daemon; `codex-elevated` through sudo with an argv allowlist | Least privilege; SIP blocks even root for some paths (V35), so a root daemon would still face refusals | If a distribution requires a system service, a separate opt-in unit with the same allowlist | pending |
| D18 | Target MCP 2026-07-28 (stateless, handles as arguments, no sampling, `subscriptions/listen`, `ttlMs`/`cacheScope`) | V40–V44: it is the stable revision and rmcp 3.16 implements it; the session-based design the transcript implied no longer exists | A client population stuck on 2025-11-25 → rmcp keeps compatibility; keep the bridge tolerant, the daemon unchanged | pending |
| D19 | Never re-serialise a file we did not fully parse; refuse on a pre-existing parse error | V56: two documented cases of a whole config discarded because of a comment or a bad byte | None | pending |
| D20 | History = content-addressed snapshots + per-cell re-application intents; `rollback` re-applies, it does not byte-revert | A byte revert would discard legitimate edits made after the write; re-application through the same gate keeps every write validated | None | pending |

## 19. Open questions

Each carries a default so the document is usable while the question is open. "Decides" is who can
close it.

| ID | Question | Default in v0.1 | Decides |
|---|---|---|---|
| Q1 | Captured binary or native implementation? (raised T3, never answered) | both, chosen per item (D6) | user |
| Q2 | Is the invented surface acceptable, or should it stay path-only and embed an engine? | path + verbs; Rhai later (D2) | user |
| Q3 | Which formats are in v0.1? (asked twice in T4, never answered) | wave 1: fish, JSON, TOML, plist (read), CSV (read), dotenv, INI; wave 2: zsh/bash, YAML (read) | user |
| Q4 | On-the-fly vs lazy capture of package descriptions (his own hedge, T5) | two-stage; descriptions are an explicit fetch (D9) | user |
| Q5 | Naming. `codex` is taken on crates.io (Typst's Unicode-notation crate) and `openai/codex` exists; `codex-engine` is free | working name `codex-engine`, no rename now; settle before any public release | user |
| Q6 | Auto-generated `@desc` as default, or authored only? | generated, marked `@desc_origin = "generated"`, authored overrides | user |
| Q7 | Does an agent write need confirmation each time, or is a write-scoped grant enough? | grant = write inside roots; confirm only outside roots / `--detach` | user |
| Q8 | Reranker: on, off, or optional? (it costs 1.1 GB, V22) | optional, off by default, behind a flag and a measured gate | user + measurement |
| Q9 | Journal pending writes for crash durability? | no journal in v1; flush on idle and on shutdown | user |
| Q10 | Expose `exec` at all in v1? (widest surface) | yes, per-grant allowlist, argv only (D15) | user |
| Q11 | Job body syntax | verb sequences, no control flow (D2) | user |
| Q12 | TUI at v0.1 or REPL first? | REPL/CLI first; TUI at M5 | user |
| Q13 | What is the cap on `semantic_coverage` before recall answers "semantic not ready"? | 60% of tier-2 nodes, configurable | implementer |
| Q14 | Does the daemon ever index `/etc` by default, or only on request? | read lazily, embed only on request (privacy of system config is lower, but volume is high) | user |

## 20. Traceability

### 20.1 Requirement → section

| Requirement | Section(s) |
|---|---|
| R1, R13, R14, R15, R16, R22 | §6 capture, §9.5 domains, §12.7 package sources |
| R2, R3, R10, R11 | §9.1 values, §9.2 grammar, §9.4 facets |
| R4, R5, R29 | §9.6 routines and binaries |
| R6, R8, R9 | §11 write path (whole), §11.6 history |
| R12 | §9.3 adapters, §8.1 dependency rules |
| R17, R24, R26 | §13.7 TUI, §9.7 provider table |
| R18, R20, R25, R27, R30 | §12 discovery (whole), §12.7, §12.8 |
| R19, R21 | §13.2 MCP tools, §14.2 grants |
| R23 | §13.2 `jobs`, §6 presentation |
| R28 | §9.2 grammar, §D2 |
| NFR1–NFR3, NFR11, NFR12 | §15 budgets, §10.2 rules |
| NFR4, NFR7 | §14.5 secrets, §12.7 fetch modes |
| NFR5, NFR6 | §15.3 footprint |
| NFR8, NFR9 | §8.2 process model, §17 CI |
| NFR10 | §11.4 validation, §16 invariants |

### 20.2 Turn → what it contributed

| Turn | Contributed |
|---|---|
| T1 | Taste profile (checkable, zero-cost, small surface); no requirement |
| T2 | G1, R1, R2, R3, language = Rust, ecosystem-first criterion |
| T3 | R4, R5, R6, R7, the two-branch question (Q1), the `functions.*`/`dir.*` naming |
| T4 | R8, R9, R10, R11, R12, R28; the `@facet`/`|>`/`set`/`rollback` shape (adopted) |
| T5 | R13–R21, "the most important aspect" (agents), per-user/per-agent consolidation |
| T6 | R22–R26, graph agreement, no-compromise search |
| T7 | NFR6/NFR7, D10, the refusal of multi-GB models |
| T8 | R27, R30, the jina preference |

### 20.3 Sections with no requirement behind them (spec-originated)

§10 coherence, §11.3 anchors, §11.4 validation, §11.5 commit sequence, §11.8 refusals, §13.3 error
taxonomy, §13.4 pagination, §14 security (except R21), §16 testing, §17 milestones. These are the
gap list: the parts the conversation did not address and that a system of this kind cannot do
without.

## Appendix A — Where verification changed the design

Full evidence in `../02-research/verification-log.md`. Fifteen claims were corrected; five changed a
decision:

1. **Homebrew keeps only names locally** (V28) and **nixpkgs has no local descriptions at all**
   (V32) → the "50k-description seed" is withdrawn; descriptions become an explicit, timestamped
   fetch (D9, §12.7).
2. **`brew search --formulas` is not a valid flag** (V29) → the example command is fixed to
   `--formula --cask`, and the cache is preferred over a subprocess.
3. **The reranker is 1.1 GB fp32, jina base code is 162 MB quantised** (V22) → the earlier "450 MB
   total" budget was wrong; the reranker is optional (D11, NFR6).
4. **tantivy has no vector field** (V21) → the vector store is our own sidecar, with 1-bit codes
   and an exact scan (D13, §12.5).
5. **MCP's stable revision is stateless 2026-07-28** (V40–V44) → tools take handles as arguments,
   confirmation is a bound one-shot token, subscriptions go through `subscriptions/listen`, and
   `ttlMs`/`cacheScope` are mandatory (D18).

Also corrected without changing a decision: Nim's YRC has no Lean proof (V2); "Nushell 0.117 made
cell paths first-class" is false (V8 — the model predates it); the nu crates are not practical to
embed (V16); `serde_yaml` is archived (V18); fastembed has no `jina-code-embeddings-0.5b` and no
binary quantisation (V22); nucleo's 6× is against skim, not fzf (V23); `tui-textarea` is
unmaintained (V26); `atomic-write-file` does not carry xattrs (V27, V36); JDK 27's structured
concurrency is a preview (V7); `codex` is taken on crates.io and GitHub (V58).

---

*End of v0.1. Review comments against IDs (R-, NFR-, D-, Q-) are the intended input for iteration 2.*

