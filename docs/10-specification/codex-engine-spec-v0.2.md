# Codex Engine — Specification v0.2

| | |
|---|---|
| **Version** | 0.2 (iteration 2, for review) |
| **Date** | 2026-12-20 (v0.1) / 2026-12-20 r2 |
| **Working name** | `codex-engine` — see Q5, the name is not settled |
| **Source of truth** | design intent: this file · requirement wording: `../01-analysis/requirements-register.md` · external facts: `../02-research/verification-log.md` |
| **Derived from** | the 8-turn conversation in `../00-source/codex-ai-specification.transcript.md` |

## 1. Status and how to read this document

This is **v0.2**, the second synthesis: v0.1 plus the review round 1 comments on §1–§6 (C1–C15 in
`../01-analysis/review-round-1.md`). It is written for review, not for implementation sign-off.
Read §4, then §19 (decisions) and §20 (open questions); the rest is the body that those two
sections govern. §7 onwards has not been reviewed yet.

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
| `../02-research/modern-cli-landscape.md` | the "modern CLI class" survey asked for in C15, and the provider defaults derived from it |
| `../01-analysis/review-round-1.md` | every round-1 comment, verbatim in short, and where it landed |

### What changed in v0.2 (review round 1)

Round 1 covered §1–§6 only (NFRs and later are unreviewed). Deltas, by comment:

| # | Comment | Change |
|---|---|---|
| C1 | NG1 non-goal but must stay extensible | NG1 reworded; `MountResolver` / `ChangeSource` kept object-safe so a kernel/FUSE projection is a later drop-in (§4, §9.12) |
| C2 | NG2 semi-agreed: defaults exist per platform, "any system + nix" as reference target | NG2 reworded; "supported configurations" table added (§16.4) |
| C3 | NG3 disagreed: a general scripting language, first-class | NG3 reversed; **new §10** (language); D2 superseded by D23 |
| C4 | NG6: one daemon per machine, many users and agents | §8.2 rewritten: controller + broker + per-user workers; D21 |
| C5 | §5: where the front-end/core split lies | §5 rewritten: daemon owns facts, endpoint owns composition; streaming handles; §5.2 placement rule (D22) |
| C6 | tiered configuration: OS default → user, declarations, `/X → ~/X` pairs | **new §9.8** layers and precedence, with the user's own shell example |
| C7 | per-component consolidation (marked important) | **new §9.9**, `comp.*`, `@component`, recipes; D25 |
| C8 | shortened / imported paths, cwd, history | **new §9.10** `ctx.*` (aliases, cwd, history) |
| C9 | order-free postfix composition, `ps.sort.top(10)` | §10.4 |
| C10 | switches as first-class, typed arguments, help as data | §10.6 |
| C11 | math and regex first-class | §9.11 |
| C12 | every config format readable, incl. JSONL | §9.3 (registry, jsonl), R38 |
| C13 | more domains later: dev toolchains, libraries | §9.12, R39 |
| C14 | latest best model + 200–300 MB fallback | §16.5, NFR6/14, D27 |
| C15 | deep research on the modern CLI class | new annex `../02-research/modern-cli-landscape.md`, §9.7 defaults |

Structural note: inserting §10 shifted the old §10–§20 down by one (§11 coherence … §21
traceability). All internal cross-references were renumbered.

## 2. Purpose

Codex Engine is a local, per-machine, Rust-hosted runtime that turns a machine's live configuration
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
| **Domain** | A top-level namespace with its own resolver: `env`, `fs`, `bin`, `config`, `shell`, `pkg`, `comp`, `ctx`, `fn`, `jobs` (extensible — §9.12). |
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
| **Entry** | One index record: an id (cell path + chunk), text to search (redacted), a content hash, and a vector under a named model namespace (§13). |
| **Card** | An `AnnotatedCandidate` — one recall result, self-sufficient enough that the reader can act on it without another call (R27). |
| **Recall** | The single discovery operation combining fuzzy, lexical and semantic retrieval, fused and annotated (§13). "Search" in the transcript means this. |
| **Seed** | A prebuilt index that ships with a release. It covers material *we* authored, not third-party corpora (D9). |
| **Grant** | The capability record of one agent: allowed roots, allowed operations, whether exec and network are allowed (§15.2). |
| **Managed file** | A file whose content is owned by something else — home-manager's symlink into `/nix/store`, a Homebrew keg, cfprefsd's plist, an `apt`-installed unit (§12.8). |
| **Language** | The scripting surface of §10: expressions, bindings, functions, control flow, pipelines over the graph. From v0.2 a first-class part of the product (C3), not a query shorthand. |
| **Layer** | One source of a configuration value in a precedence stack — `os_default`, `declaration`, `admin`, `package`, `user`, `env` (§9.8). A value's `@layers` facet shows the stack and which entry won. |
| **Component** | A named thing on the machine (a shell, a binary, a service) together with *every* surface it reads or writes — files, directories, configs, caches, completions, plists, variables — gathered under `comp.<name>` (§9.9). The consolidation is a view; nothing on disk moves. |
| **Session** | The execution context of one user: their mounts, overlay, queue, ctx, grants. In `machine` mode one worker process per user; on a personal machine the daemon is a session with one user. (§8.2) |
| **Broker** | The unprivileged machine-wide process that holds what is genuinely heavy and shareable — the embedding model(s), the tier-0 cache and index — and answers embed/rerank requests from session workers. (§8.2) |
| **Context (`ctx`)** | Per-user session state: `ctx.cwd`, `ctx.aliases`, `ctx.history` (§9.10). Shared by the TUI, the CLI and agents acting as that user, with attribution. |
| **Stream handle** | An opaque id for a lazy sequence of nodes; the endpoint pulls pages from it and applies value operators locally, so a large set is not materialised through the IPC boundary (§5.2). |
| **Switch schema** | The typed description of a callable's arguments: name, type, arity, default, help text (§10.6). Derived from a recipe, parsed `--help`, or observed use; `@switches` on the node. |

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
| G5 | Discovery is at the quality ceiling available locally | Hybrid recall beats BM25-only on the project's own query set, measured (§13.7) |
| G6 | Near zero-cost extensibility | A new binary in `$PATH` is addressable with no code; a new format needs one adapter, not a schema migration |
| G7 | macOS and Linux, multi-arch, multi-endpoint with per-machine defaults | One binary per platform; `shell.default` and `pkg.default` resolve correctly on both |
| G8 | Per-user and per-agent consolidation, grounded to the machine | Each agent has its own grants and audit trail over one shared graph; every node still reports where its value came from |

### Non-goals

| ID | Non-goal | Why |
|---|---|---|
| NG1 | Kernel module, FUSE mount, OS system extension — **for now** (C1) | T2's "systems level sense" describes a userspace process over the same sources; a FUSE layer adds a failure mode (the graph vanishes when the mount drops) and buys nothing the resolver does not already give. It stays a **not-goal, not a closed door**: the resolver and change-source boundaries are traits (`MountResolver`, `ChangeSource`) and stay object-safe so an OS-level projection (FUSE view, EndpointSecurity/kevent sensor, kext) can be added later without touching the model (§9.12, D28). Nothing in v0.2 ships, depends on, or is shaped around one |
| NG2 | A package manager or installer | T6 says leverage brew/apt/nix; Codex Engine reads their state and routes to them, it never installs. Refined by C2: support is *declared* (a default target set, §16.4) but never *demanded* — a machine that lacks the default still works with what it has |
| NG3 | A POSIX-complete shell replacement — **reversed in v0.2** (C3) | v0.1 treated the expression surface as a query grammar (D2). Round 1 rejected that: scripts, user functions and evaluated expressions are first-class. The language now lives in §10 (D23); what remains a non-goal is *POSIX compliance*, not scripting. Shell compatibility grows by declared levels L0–L3 (§10.7) |
| NG4 | A cloud service, telemetry, or remote index | The corpus is a user's local configuration; NFR4/NFR7 |
| NG5 | A multi-gigabyte model at runtime | T7: "I would avoid running a fully blown 8gb+ local model". Refined by C14: the ceiling is a *tier*, not a flat ban — `full` (best available jina, unbounded) or `lite` (≤ 300 MB RAM), (§16.5) |
| NG6 | Multi-user isolation by separate daemons — **revised in v0.2** (C4) | v0.1 said "one daemon per user". Round 1: one core daemon **per machine**, serving many users and many agents through isolated sessions; the per-user cost is a light worker that holds no model (§8.2, D21). Multi-tenancy across machines, and any cross-user visibility, remain out of scope |

## 5. Users and surfaces

Four surfaces, one graph, and a placement rule that says where work happens. The agent is **not** a
lesser client in capability — the same fields, the same operations — but it is narrower in
*authority*: a grant decides what it may touch (§15.2). This section answers C5 (where the
front-end/core split lies) and C4 (who a "user" is when the daemon is shared).

### 5.1 Surfaces

| Surface | What it is | Attaches as | Transport | Sees | May |
|---|---|---|---|---|---|
| **TUI** | Full-screen terminal app (ratatui): viewport, inspector, jobs/IO, status bar (R24) | the user (uid) | UDS to session worker | that user's session | read; write with the user's own authority (still validated, still snapshotted) |
| **REPL / CLI** | `codex get|set|recall|run|plan|apply|rollback|jobs|pkg|daemon` | the user (uid) | UDS, or embedded engine for one-shot reads | that user's session | read; write (same path as TUI) |
| **Agent** | MCP client — Hermes Agent or any other MCP host | (uid, agent id) | stdio bridge → UDS | that user's session, with the extra annotations of §5.3 | read; write within grant; exec within grant; never outside a root |
| **Library** | `codex-graph`, `codex-write`, `codex-lang` as crates | whatever the embedder is | in-process `Session` impl | as embedded | as embedded |

The bridge being a separate process per client is what makes "the same program at the same time"
work under the current MCP revision: MCP 2026-07-28 is stateless (V40) — there is no session to hang
graph state on — while the daemon holds the state and the epoch. The bridge is a translator with no
memory of its own. (MCP's statelessness is at the protocol layer; a *session* here is a daemon
concept, keyed by token and uid, not an MCP session.)

### 5.2 Where the work happens (C5)

Round 1 asked whether the daemon should hold everything and the front ends only send commands, and
objected, with reason, that such a split would add latency and incompatibility for large sets and
would take scripting away from the endpoints. The rule adopted is a data-flow line, not a feature
line:

| Operator class | Examples | Runs | Why |
|---|---|---|---|
| **Source op** | resolve, children, recall, mutate, exec, watch, index query | daemon (session worker) | it touches state that must have exactly one owner: caches, epoch, queue, index, writer |
| **Value op** | sort, uniq, take, filter, map, group, join, regex, math, format | **endpoint** | the data is already there; a round trip per element is exactly the cost C5 predicted |
| **Display op** | layout, colour, fzf, completion, pager, preview | endpoint | this is why the endpoint exists |

- The evaluator (`codex-lang`) is **one crate linked into both**. A program is parsed once and
  evaluated against a `Session` trait with two implementations: `Local` (in-process engine, used by
  one-shot CLI reads and the test suite) and `Remote` (UDS to the session worker). The endpoint does
  not reimplement the language; it runs the same evaluator, and only source ops become calls.
- **Large sets are streamed, not shipped.** `children` and globs return a `StreamHandle`; the
  endpoint pulls pages (500 nodes each) and applies value operators to each page as it arrives; only
  the reduced result crosses the boundary again (e.g. the handful of paths it will mutate). A
  100k-entry listing is therefore one stream plus local filtering, not 100k IPC messages (NFR13).
- **What an endpoint must never do** is decide facts: no cached values, no optimistic writes, no
  direct file reads. Values carry `@epoch`, so the age of anything shown is known.
- **Glue lives at the endpoint** (C5's "glueing should be parts of the endpoints"): the mapping from
  a user verb to a provider (`providers.toml`, §9.7), the fzf palette, the preview formatting and
  the per-surface hints are endpoint-side policy over core ops. What is *not* endpoint policy: the
  graph, precedence, adapters, validation, grants, audit.

The consequence for the agent: it sees a *superset* of what the TUI shows for the same node, not a
smaller one — the card fields of §13.1 (`hint`, `ops`, `desc_origin`, `match`, `@stale`) are
attached on the MCP side from the same node. C5's "larger attack surface for the agent" is a
property of the interface, not of a second API.

### 5.3 Users, sessions, agents (C4)

- A **session** belongs to one user (uid). It owns that user's mounts, overlay, write queue, ctx
  (cwd, aliases, history), grants and audit. On a personal machine there is exactly one; on a shared
  machine there is one per logged-in user, all inside the single machine daemon (§8.2).
- **Identity is kernel-verified.** The daemon reads the peer uid from the socket (`getpeereid` on
  macOS, `SO_PEERCRED` on Linux). An agent token subdivides authority *within* a uid; it can never
  move a session to another user. A client cannot claim to be someone else by protocol.
- **No cross-user visibility.** A session sees its own uid's roots plus T0 (§15.9). Another
  account's home is `E_FORBIDDEN` even when the file mode would permit reading it.
- **Agents are equal clients, narrower authorities.** Same fields, same ops, grants decide. What
  differs is what is attached: cards, hints, `@stale`, `ops`. If a future surface wants a different
  projection of the same node, it is a formatter, not a new API.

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
| R8 [P0] | Reads are synchronous. A write is acknowledged before it is on disk (≤ 5 ms) and commits within a bounded delay (§12.7). After acknowledgement the writing client reads its own write | binding T4 |
| R9 [P1] | `@prev` returns the previous value of a cell (a ring of depth 8 in memory, spilled to the history file); `rollback` restores a value. Rollback is *re-application*, not byte reversion (D20) | binding T4 |
| R12 [P1] | Adding a binary to `$PATH` makes it addressable with no code. Adding a format means adding one adapter implementing the trait in §9.3; nothing else changes | binding T4 |
| R28 [P0] | The expression surface is the cell-path grammar plus the language of §10. (v0.1's "fixed verb set, no control flow" is superseded by R31 / D23) | binding T4, adopted shape |

### Discovery

| ID | The specification commits to | Status |
|---|---|---|
| R18 [P1] | `pkg.search "terminal file manager"` searches what is locally present — package names from manager metadata, descriptions when acquired, and the captured corpus (man one-liners, `--help` text) — and says which sources answered | binding T5 |
| R20 [P1] | Descriptions, doc comments and package summaries are indexed as text, in the user's language, retrievable by either client | binding T5 |
| R25 [P1] | Semantic retrieval is hybrid: fuzzy (nucleo) + BM25 (tantivy) + dense vectors (jina code family) fused by rank, optionally reranked (§13) | binding T6 |
| R27 [P0] | Both surfaces get the same cards: rank, match kind, cell path, tier, value preview, type, source location, description, available ops, invocation hint (§13.1) | binding T8 |
| R30 [P1] | The dense model is a jina code model, quantised, loaded lazily and unloaded when idle | binding T8 |

### Presentation

| ID | The specification commits to | Status |
|---|---|---|
| R17 [P1] | Completion and ghost hints over live cell paths and facet names; one view of system and package definitions | binding T5 |
| R19 [P0] | The agent surface covers resolve, children, recall, mutate, exec (§14.2) with structured output | binding T5 |
| R21 [P1] | Per-agent identity, grants and audit; one shared graph | binding T5 + spec |
| R23 [P2] | Jobs are nodes: cron schedule in six fields, `@last_run`, `@next_run`, `@status`, `@last_result`; body is a verb sequence | binding T6 (crate: V24) |
| R24 [P1] | TUI: viewport, inspector following the typed path, jobs/IO pane, status bar (host, shell, path, command, job, IO dispatch count, load) | binding T6 |
| R26 [P1] | Modern utilities are routable, not replaced: standard verbs map to `eza`/`bat`/`fd`/`rg`/`dust`/`duf`/`zoxide`/`atuin` when present, via a persistent provider table; `bin.sys.*` remains the raw binary | binding T6 |

### Added in v0.2 (review round 1)

| ID | The specification commits to | Source |
|---|---|---|
| R31 [P0] | The language is a first-class part of the product: expressions, `let`, `fn`, `if`, `for`, `while`, `match`, blocks, closures, imports (§10). User functions are nodes (`fn.user.*`), stored as source, visible to recall | C3 |
| R32 [P1] | Postfix application and `|>` are the same call: `v.name`, `v.name(args)` and `v |> name args` are interchangeable; composition order is whatever the author writes (§10.4) | C9 |
| R33 [P0] | Every callable exposes a typed switch schema (`@switches` + `@help`): name, type, arity, default, help string. Arguments are type-checked at call time. Tools with no recipe are usable without the user or agent ever reading `--help` (§10.6) | C10 |
| R34 [P0] | Math, units (size, duration, percent) and regex are first-class values with operators and builtins; regex is a value type with named captures (§9.11) | C11 |
| R35 [P0] | Every configuration value exposes its precedence stack: `@layers`, `@layer`, and sets derived from declarations such as `/etc/shells`. A write names the layer it targets (user by default) (§9.8) | C6 |
| R36 [P0] | Per-component consolidation: `comp.<name>` gathers binaries, configs, functions, completions, caches, man pages, plists and variables of one component, from wherever they live; `@component` on every member node (§9.9) | C7 (core idea) |
| R37 [P0] | Session context is first class: `ctx.cwd`, `ctx.aliases` (imports), `ctx.history`; relative paths resolve deterministically through them (§9.10) | C8 |
| R38 [P1] | Read coverage is a registry, not a list: JSON, JSONL, YAML, TOML, XML, plist (XML+binary), INI, dotenv, CSV/TSV at v0.2; an adapter can be added without touching the model. Write coverage stays as §9.3 | C12 |
| R39 [P2] | Domains are a registry and extensible: `dev.*` (toolchains, compilers) and `lib.*` (libraries, `@libs`) are the named phase-2 domains (§9.12) | C13 |
| R40 [P1] | One daemon per machine; sessions per user inside it; identity verified from the socket; no cross-user visibility (§8.2, §5.3) | C4 |
| R41 [P1] | Two model tiers — `full` (best available jina, unbounded) and `lite` (≤ 300 MB RAM): both indexed, selectable per user, the lite one the default on constrained machines (§16.5) | C14 |
| R42 [P2] | Shell compatibility by declared levels L0–L3 (§10.7): L0 typed invocation and value pipelines, L1 text pipelines, L2 redirection/globs, L3 POSIX-ish cases. Not a compliance claim | C3 |
| R43 [P1] | Each component surface carries a `surface_kind` (config, data, cache, state, history, completions, functions, man, plist, env); membership is not inferred from one directory | C15 + C7 |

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
| NFR7 | Privacy | no config value, env value or path leaves the machine unless the user enables the description fetch; secrets never enter the index, the audit log or a preview (V56, §15.5) | grep of index/audit artefacts for planted secrets |
| NFR8 | Portability | macOS arm64/x86_64, Linux x86_64/aarch64; one static binary per platform; no Python/JVM/Node at runtime | CI matrix |
| NFR9 | Distribution | single binary; subcommands `daemon`, `mcp`, `tui`; no config file required to start | fresh-machine run |
| NFR10 | Safety | no write that corrupts a file, no write we could not parse, no blind overwrite, refusal instead of guessing | property tests P1–P5 (§17) |
| NFR11 | Bounded work | every enumeration has a depth and entry cap (default depth 6, 5,000 entries per directory) and reports truncation; no unbounded recursive scan of `$HOME` | code review + a synthetic 1M-entry tree |
| NFR12 | Determinism | same query + same epoch → same answer bytes; wildcard fan-out ordered by path; recall ordered by fused rank then path | repeat-run equality test |
| NFR13 | Endpoint-side composition (C5) | a value op over a 100k-item set costs no per-item round trip: filter/sort/take on 100k rows at the endpoint ≤ 100 ms p50, after one stream; pages of 500 | endpoint bench against a 100k listing |
| NFR14 | Lite model (C14) | `lite` tier RSS ≤ 300 MB and disk ≤ 300 MB; `full` tier is uncapped by policy but must still load lazily | RSS after first query, per tier |
| NFR15 | Session isolation (C4) | a session of uid A cannot read, list, recall or mutate any path of uid B: 0 leaks over the adversarial suite | test: two uids, planted file in B's home |
| NFR16 | Supported configurations | the matrix of §16.4 is what CI runs; a configuration not in the matrix is "works if it works", not supported | CI matrix |

## 8. Architecture

### 8.1 Components

A cargo workspace; dependency direction strict, `codex-proto` depends on nothing but serde.

```
crates/
  codex-proto     values, cell-path grammar, facets, error taxonomy, wire types
  codex-lang      parser + evaluator for §10, value operators, Session trait, builtins (no I/O)
  codex-graph     node store, MountResolver + ChangeSource traits, resolvers, epoch, overlay, layers
  codex-recipe    component recipes, switch schemas, flag help derivation, provider table
  codex-formats   adapters: fish, zsh, bash, toml, json, jsonl, yaml, xml, plist, ini, csv, env, help, generic
  codex-write     planner, validator, committer (metadata-preserving), snapshots, history, journal
  codex-run       CommandProxy, argv allowlist, timeout, output capture
  codex-pkg       brew, apt, nix managers; metadata ingestion; description acquisition (D9)
  codex-index     tantivy schema, vector sidecar, path dictionary, embedder client, redaction, recall
  codex-jobs      tokio-cron-scheduler; job nodes
  codex-daemon    the process(es) of §8.2: session worker, machine daemon, broker role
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
  except through the buffer it was handed; that is what makes the round-trip property test (P1–P3)
  possible.
- `codex-write` is the only crate that calls `rename(2)`. Nothing else in the workspace may write.
- `codex-daemon` is the only crate that spawns watchers or holds long-lived state.

### 8.2 Process model (C4 revision)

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
  naming the exact `sudo codex-elevated …` command (D17, §15.7). The machine daemon's authority is
  strictly smaller than any user's: it reads T0 and writes its own cache, nothing else.
- **Socket path length.** macOS caps `sun_path` at 104 bytes; the per-user socket lives under
  `$TMPDIR` or a short alias, never under a deep home path.
- **Shared tier-0, per-user tier-2.** T0 nodes (system configs, `/usr` binaries, package metadata)
  are identical for every session: cached and indexed once in `codexd`, read-only to workers. T2
  (the user's own files) is per worker and never leaves it. The split is by tier, which is exactly
  what `@tier` already records (§9.4).

D21 records this decision; §20 keeps Q18 open on whether the machine mode ships in v1 or lands
after the personal mode is usable.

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
| machine (only in `machine` mode) | `/var/lib/codex` · socket `/var/run/codex/codexd.sock` | `/usr/local/var/codex` · socket `/usr/local/var/run/codex/codexd.sock` | `_codex`-owned: model cache, T0 index, package metadata, shared sockets |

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

### 8.5 Write path (summary; §12 is the normative text)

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
must not break `fs.*`. A failed node yields `Value::Error` with a code (§14.3) and keeps its
siblings readable.

### 9.2 Grammar

This is the **path and facet surface** — the part a single expression needs. From v0.2 the full
language (statements, calls, blocks, postfix application, imports) is §10; the productions below
are a strict subset of it. `lowercase.dotted.path` still means what it meant in v0.1, with two
additions: a segment may be followed by `(args)` (call, §10.4) and a leading name may be an alias
from `ctx` (§9.10).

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
| JSONL | own (line-wise JSON, span-preserving) | read | n/a | line | read-only at v0.2; a rewrite would touch every line's formatting (C12 added JSONL to the read set) |
| XML | own (or `roxmltree` for read, span map for write) | read; write refused | n/a | element | generic XML is not a config format we can edit safely; read only, with spans for `@source` |
| dotenv | own | yes | yes | key | — |
| registry (env) | — | n/a | n/a | — | `env.PATH` is a view of the process env of the *daemon*, see §11.6 |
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

Added in v0.2 (review round 1), and normative in the sections named: `@layer` / `@layers`
(`@shadowed`, `@derived_conf`) §9.8; `@allowed` (the set a `declaration` confers) §9.8;
`@component` / `@component_src` / `@coverage` / `@incomplete` §9.9; `@scope` / `@by` on ctx entries
§9.10; `@switches` / `@switches_origin` / `@switches_conf` / `@positional` / `@help` §10.6;
`@recent` §9.10; `@libs` §9.12; `@support` (a node on an untested platform) §16.4; `@tier` of a model
in `status`, not a facet.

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
| `comp` | one component, all its surfaces (v0.2, C7) | facet `@component` + recipe + convention + package list, computed | mixed | `comp.fish.completions`, `comp.fish.config@layers` |
| `ctx` | session context (v0.2, C8) | session state: cwd, aliases, history | 2 | `ctx.cwd`, `ctx.aliases.fish`, `ctx.history[0]` |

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
argument (prompt-injection containment, §15.3).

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

[ops.du]
prefer = ["gdu"], args = { gdu = ["-o", "-", "-n"] }, fallback = "dust|ncdu"

[ops.df]
prefer = ["duf"], args = { duf = ["--json"] }

[ops.ps]
prefer = ["procs"], args = { procs = ["--json"] }, fallback = "native"

[ops.ports]
prefer = ["lsof"], args = { lsof = ["-J"] }, fallback = "ss"

[ops.diff]
prefer = ["delta"], args = { delta = ["--no-git-config", "--paging=never"] }

[ops.preview.md]
prefer = ["glow"]

[ops.history]
prefer = ["atuin"], args = { atuin = ["search", "--style", "json"] }, fallback = "native"

[ops.jump]
prefer = ["zoxide"], fallback = "native"
```

Resolution order per operation: explicit `prefer` list ∩ `$PATH` → native implementation →
`E_UNSUPPORTED`. The table is read-write like any other config, so "set the modern equivalents" is
itself a `set providers.ops.list.prefer` call — the program's own configuration is inside its own
graph, which is the cheapest possible consistency check for the design.

**Defaults come from the survey, not from taste** (D29, `../02-research/modern-cli-landscape.md`
§5.1): `fd` for find, `rg --json` for content search, `ast-grep` for structural search, `eza` for
display listings (records come from our own resolver — never from a listing tool), `gdu -o` for
disk trees with `ncdu`'s JSON as the interchange format, `duf --json` for mounts, `procs --json`
for processes, `lsof -J` for ports, `bat` for text previews, `delta --no-git-config` for diffs,
`glow` for markdown, `chafa` for images, `atuin` for history, `carapace` specs for completion and
flag metadata, `fastfetch --format json` and `macmon` for facts, `pueue` optionally behind
`jobs.*`, `zoxide` for jumps. `dua` is deliberately **not** a default (interactive-first, no JSON
contract); `yazi`, `broot`, `lazygit`, `btop`, `bottom`, `gping`, `termshark` are **display-only**
and never parsed.

Two rules that fall out of the survey and are normative:

1. **The output class decides the wrapper.** A *schema-native* tool (`rg --json`, `procs --json`,
   `duf --json`, `lsof -J`, `difft --display json`, `gdu -o`, `trippy --mode json`,
   `hyperfine --export-json`, `just --dump --format json`) gets a typed adapter. A *partial* one
   (`eza`, `dust -j`, `zoxide --list --score`, `bandwhich -r`) is parsed best-effort for display
   only and never for facts. A *display-only* one is never parsed at all: it is offered as a TUI
   verb or omitted.
2. **Never spawn a TUI for a value, and pin flags on every preview.** `lazygit`, `yazi`, `broot`,
   `hunk`, `zellij` need a controlling terminal and hang or corrupt a non-TTY capture. And a preview
   must not be shaped by the file it previews: `delta --no-git-config`, `bat --style=plain`,
   explicit `--color`, no user alias — a repo-local `core.pager` or `yazi.toml` must not change what
   `ops.view` returns.

This is the "re-associate" behaviour of T6 implemented as data, not as a shell alias.

### 9.8 Resolution layers and precedence (C6)

This is the mechanism behind the "tiered configuration" note, and it has to hold *globally* — the
same question ("where does this value come from, and what did it override?") answered the same way
for a shell, a PATH, a manpath, a LaunchDaemon or a preference plist.

Every configuration surface is a **stack, not a value**. The layer vocabulary is closed, so a
question can be asked of any node:

| # | Layer | What it is | Examples |
|---|---|---|---|
| 0 | `os_default` | what the OS or vendor ships on a clean install | macOS default shell `zsh`; `/etc/paths`; `/etc/manpath` |
| 1 | `declaration` | a *set* that says what is legal or supported; it constrains, it never supplies | `/etc/shells`; `/etc/paths.d`; `/etc/manpath.d` |
| 2 | `package` | a default installed by a package, owned by it | keg `etc/`, `/opt/homebrew/share/fish/config.fish`, nix store, package `share/` |
| 3 | `admin` | a machine administrator's override | edited `/etc/*`, `/usr/local/etc`, `/Library/LaunchDaemons`, `/Library/Preferences` |
| 4 | `user` | the account's own configuration | `~/.config`, `~/.local/*`, `~/.cache`, `~/Library/Preferences`, `~/Library/Application Support`, `~/Library/LaunchAgents` |
| 5 | `env` | a per-process override | exported variables, a flag on the command line |

Six rules:

1. **Precedence is a total order** — 0 < 2 < 3 < 4 < 5; `declaration` sits outside it. `@value` is
   the winning layer's value, `@layer` names it, `@layers` is the ordered list
   `[{layer, source, value, shadowed}]`. Nothing is merged unless rule 3 says it is.
2. **A declaration constrains, never supplies.** `set shell.default = /bin/ksh` fails
   `E_NOT_ALLOWED` when `/etc/shells` does not list it, and the error names the file that refused
   it and the allowed set.
3. **Merging is defined per domain, not assumed.** Where a real merge exists (fish's `conf.d`
   concatenation, PATH assembly) it is computed and marked `@desc_origin = "derived"`; where there
   is no merge semantics, `@layers` is the honest answer and `@value` follows the owner's
   documented rule (single-valued key: last layer wins). We never invent a merge.
4. **Writes name their layer.** `set shell.default = …` writes the `user` layer; `--layer admin`
   requires elevation (§15.7); `os_default` and `package` are unwritable by design (`E_MANAGED`).
5. **Layer pairs are one table, not code per domain.** "The admin location and the user location
   for the same thing" is recorded once and reused by `layers_of(node)`:

   | admin / vendor | user |
   |---|---|
   | `/etc` | `~/.config` (XDG `SYSTEM_CONFIG_DIRS` ↔ `CONFIG_HOME`) |
   | `/usr/share` | `~/.local/share` |
   | `/usr/share/man` | `~/.local/share/man` |
   | `/Library/LaunchDaemons` | `~/Library/LaunchAgents` |
   | `/Library/Preferences` | `~/Library/Preferences` |
   | `/Library/Application Support` | `~/Library/Application Support` |
   | `$XDG_STATE_HOME`-less `/var/lib` | `~/.local/state` |
   | `/var/cache` | `~/.cache` |

6. **The table is a resolver capability.** `shell`, `env`, `config`, `svc`-style nodes and `comp`
   all ask `codex-graph::layers` for siblings rather than re-deriving the convention.

Worked example — the note's own — a shell:

| cell | layer | source | value |
|---|---|---|---|
| `shell.os_default` | `os_default` | OS default setting | `/bin/zsh` |
| `shell.valid` | `declaration` | `/etc/shells` | `[/bin/bash, /bin/zsh, /opt/homebrew/bin/fish, …]` |
| `shell.default` | `user` | `dscl . -read /Users/$USER UserShell` | `/opt/homebrew/bin/fish` |

so `shell.default@value = /opt/homebrew/bin/fish`, `@layer = "user"`, and `@layers` shows the
declaration that would refuse `/bin/ksh` plus the user choice that beat the OS default. `env.PATH`
is the same shape with different pairs: `/etc/paths` (os_default) → `/etc/paths.d/*` (admin) →
`~/.config/fish/config.fish` (user, derived) → the daemon's environment (`env`, with
`@stale_after`). `manpath` uses `/etc/manpath` + `/etc/manpath.d` (declaration/admin) then
`MANPATH`. OS service units are `config` nodes whose layer falls out of the pair table
(`/Library/LaunchDaemons` = admin, `~/Library/LaunchAgents` = user) — no special code path.

The honest limit, stated because C6's note anticipated it: for a program that reads its config in
its own order (a shell sourcing rc files), we can show the stack and the declared order, but we
cannot always say *which* value wins without simulating the program. In those cases `@value` is
marked `@derived_conf = "low"` and the callers are expected to trust the program, not us.

### 9.9 Components: one thing, all its surfaces (C7)

> **CORE IDEA — round 1, C7.** "For each individual component, all its surrounding and related
> artifacts, configurations, settings, operational primitives — files, folders, whatever belongs to
> it — should be accounted for, in that particular individual entity." Marked important in the
> note; marked the same here. This is the feature that distinguishes the product from a config
> browser: a question about *fish* is answered by `comp.fish`, not by knowing that its pieces live
> in five directories.

A **component** is a named thing on the machine (the `fish` shell, `eza`, `python@3.13`, `brew`,
`tmux`) and `comp.<name>` is the consolidation of every surface it reads, writes or operates on,
wherever those surfaces live.

```
comp.fish
  .binary        bin.fish (candidates in PATH order), .version
  .config        the layer stack of §9.8: package defaults → /etc/fish → ~/.config/fish/config.fish,
                 plus conf.d/ in each layer, in the order fish itself reads them
  .functions     ~/.config/fish/functions/*.fish · /opt/homebrew/share/fish/functions
  .completions   ~/.config/fish/completions · <prefix>/share/fish/completions
  .man           <prefix>/share/man/man1/fish.1, …
  .cache         ~/.cache/fish            (generated completions)
  .state         ~/.local/share/fish      (fish_history, …
  .defaults      the package's shipped default files (layer `package`, read-only)
  .macos         ~/Library/Application Support/<id>, ~/Library/Preferences/<id>.plist (GUI components)
  .env           variables it reads (FISH_CONFIG? XDG_CONFIG_HOME), discovered from recipes
  .libs          @libs — linked libraries, where the platform can tell us (otool -L / ldd)
  .siblings      related packages (fish vs fisher; python3.13 vs python@3.12 …)
```

Every surface also carries a **`surface_kind`** ∈ {`config`, `data`, `cache`, `state`, `history`,
`completions`, `functions`, `man`, `plist`, `env`} — a component's state is not one directory (R43).
The survey's host probes are the evidence (annex §4): fish keeps config in `~/.config/fish`, history
in `~/.local/share/fish`, generated completions in `~/.cache/fish`; atuin collapsed all of it into
one `~/.atuin`; mise splits into four roots; zsh spreads over five rc files plus `fpath`. A
`~/.config/<name>` guess alone would miss three quarters of it.

Membership comes from five sources, in this order of confidence, and is recorded on the node as
`@component` (a node may carry more than one) together with `@component_src` ∈
{`recipe`, `package`, `convention`, `declared`}:

1. **Recipe** — an authored manifest, shipped in the seed for the ~150 most common components, and
   user-editable. Recipes are data, not code:

   ```toml
   [comp.fish]
   bins = ["fish"]
   config_dirs = ["~/.config/fish", "/etc/fish", "{prefix}/etc/fish"]
   functions = ["~/.config/fish/functions", "{prefix}/share/fish/functions"]
   completions = ["~/.config/fish/completions", "{prefix}/share/fish/completions"]
   cache = "~/.cache/fish"
   state = "~/.local/share/fish"
   env = ["FISH_CONFIG"]
   man = ["man1/fish.1"]
   ```

2. **Package file list** — `brew list --json`, the nix store path, `dpkg -L`: every file a package
   installed belongs to it, which is how `comp.python@3.13.libs` or `comp.eza.man` appear without a
   recipe.
3. **Convention** — the XDG and Apple conventions applied to the name: `~/.config/<name>`,
   `~/.cache/<name>`, `~/.local/share/<name>`, `~/.local/state/<name>`,
   `~/Library/Application Support/<name>`, `~/Library/Caches/<name>`,
   `~/Library/Preferences/<bundle-id>.plist`. Cheap, catches the long tail.
4. **Declared** — the user adds a root (`comp.fish.add("~/.fish_plugins")` → written into the user
   recipe); later, a `@declared` marker.
5. **Observed** — (phase 2) files a binary actually opens, if an audit source is added.

What components are **not**:

- not an ownership claim and not a layout change — nothing on disk moves, no binary is asked to
  behave differently (the note's "I don't intend to force each binary to our way of doing things");
- not claimed complete: `comp.fish@coverage` reports the share of its surfaces found by recipe vs
  by convention, and `@incomplete = true` when a recipe declares a root that does not exist;
- not exclusive: `/etc/paths` can belong to `comp.paths` and be a layer of every shell's PATH.

D25: components are a facet plus a recipe plus derived views — never a hand-built subtree, because
a hand-built tree goes stale when the machine changes.

### 9.10 Context: imports, cwd, history (C8)

`ctx` is the per-session namespace the note asked for by example
(`import fish.config` then `config.env[1] = new value`):

| cell | meaning |
|---|---|
| `ctx.cwd` | the session's current directory, when it is inside a root; `cd` changes it |
| `ctx.aliases` | short names bound to cell paths (`fish.config` → `shell.default.config`) |
| `ctx.history` | ordered recent locations `{path, ts, via}` with `@count`; first class |
| `ctx.imports` | same as aliases, kept separate only as the syntactic record of an `import` |

- `import <path> [as <alias>]` binds; the alias may be dotted. Session aliases are tagged
  `@scope = "session"`; aliases declared in `config.toml` are `@scope = "user"` and survive.
- **Resolution order** for a name that is not a domain (deterministic and reported in errors):
  (1) alias; (2) `ctx.cwd` + relative suffix, if the cwd is a node; (3) unique prefix of a known
  cell path (one match binds, and the binding is recorded in history); (4) more than one match →
  `E_AMBIGUOUS` with candidates.
- **History is a suggestion, never a meaning.** It feeds completion, the recall palette and
  `@recent`, but it never silently changes what a path resolves to (NFR12). The note allowed either
  "implied from cwd" or "suggested from history"; cwd is binding, history is suggestion.
- `ctx` is per user session, shared by TUI, CLI and agents acting as that user, and every entry
  carries who put it there (`@by`).

### 9.11 Values: units, math, regex (C11)

Three things the note put first-class, and each is a value type rather than a library call:

**Units.** `Size` (`512kb`, `2MiB`, `1.5GB`), `Duration` (`250ms`, `90s`, `2h`), `Percent` (`40%`).
Arithmetic carries the dimension: `2MiB + 512kb` is a `Size`, `1h / 90s` is a `Float`, and adding a
`Size` to a `Duration` is `E_TYPE` with the two dimensions named. Comparisons work across the same
dimension regardless of suffix. This makes `du | sort by .size` and `files.where(_.size > 10MiB)`
read like sentences instead of byte arithmetic.

**Math.** Operators `+ - * / // % ^`, comparisons, `and or not`, `in`, ranges `1..10`. Builtins
over lists and tables: `sum avg min max median stddev count`, plus `round floor ceil abs sqrt`.
Nothing more (no matrices, no statistics library) — a statistics package is a `lib` domain citizen,
not a language feature.

**Regex as a value.** A literal `/pattern/flags` (or `~"pattern"` when the slash is inconvenient)
has type `Regex`. Operations: `match` (first), `matches` (all), `extract` (named groups as a map),
`replace`, `split`. Named captures are fields: `(/^(\w+)=(?i)…/).match(s).name` — the map, not a
positional array. Engine: Rust `regex` (linear time, no backtracking, no backrefs or lookaround);
a pattern that needs PCRE features fails with `E_REGEX_UNSUPPORTED` naming the construct and the
nearest supported alternative, rather than silently changing meaning. Builders for the common
shapes (`re.ipv4`, `re.quoted`, `re.number`, `re.path`) sit in the seed.
Where it plugs in: `~=` is pattern match (`files.where(_.name ~= /\.fish$/)`), `!~` its negation.

### 9.12 Domain registry and extension (C13)

Domains are registered as data — name, resolver, kinds, facets, ops — and the built-ins use the same
registration path, so adding one is a crate plus an entry, never a change to the model:

```
env  fs  bin  config  shell  pkg  comp  ctx  fn  jobs        (v0.2)
dev  lib                                                     (named phase-2, below)
```

**The extension hook that answers C1.** The resolver chain is `Vec<Box<dyn MountResolver>>` and the
change feed is `Vec<Box<dyn ChangeSource>>` — both object-safe, both registered at start-up. A
kernel-side or out-of-process projection (a FUSE view of the graph, an EndpointSecurity/kevent
sensor, a kext, a remote resolver) can therefore be added later without touching `Node`, the
grammar, or the adapters. Nothing in v0.2 implements or depends on one; the seam is simply kept
where it would have to be cut.

Two domains named for phase 2, so the shape is known before it is built:

- **`dev`** — toolchains and compilers: `dev.toolchain.rust.version`, `dev.python.versions`,
  `dev.sdk.xcode`, and the env managers (`mise`, `asdf`, `direnv`) that decide which one is active.
  It is the domain where the layer model pays off twice (system toolchain < package < user <
  `env`/`PATH` < direnv).
- **`lib`** — shared libraries: `lib.<soname>.paths`, linked from `otool -L`/`ldd`, and
  `comp.<x>.libs`. Libraries are nodes and appear under their component, but they are not offered
  for direct editing by default — the note's "the agent may not need to directly set them to begin
  with" is a requirement, not an accident.

## 10. Language (new in v0.2, from C3)

v0.1 deliberately stopped at a path grammar plus a fixed verb set (D2). Round 1 rejected that: the
system is meant to "actually have a sort of general scripting language that can accommodate scripts,
or functions, or evaluation/evaluated expressions in the leaf nodes if they exist there, or in the
command line through tui". D23 supersedes D2. What does **not** change is the design target from T4:
intuitive, clean, easy to understand and manipulate. The difference is that the language now
*computes*.

### 10.1 What it is

A small, expression-oriented language whose only ambient noun is the graph. Four properties:

- **Everything is a value.** A cell path is an expression; a block's last expression is its value.
- **Functions are nodes.** `fn greet(...)` defines `fn.user.greet`, a node with `@desc`,
  `@switches`, `@source` — callable by path, visible to recall, inspectable in the TUI. This is
  T3's "a leaf may be the program's instructions" taken literally, and it is why the language and
  the graph are one thing rather than two.
- **No classes, no macros, no user-defined types, no implicit coercions** beyond numeric widening.
- **Errors are values** (`Value::Error`), catchable; an uncaught error at top level fails the
  program with the code and a span.

### 10.2 Grammar

The path surface of §9.2 stays; this extends it with statements and calls.

```
program   := { NEWLINE } stmt { ( NEWLINE | ";" ) stmt }
stmt      := let | fn_def | if | for | while | match | assign | expr
let       := "let" ident "=" expr
fn_def    := [ "export" ] "fn" ident "(" params ")" block
if        := "if" expr block [ "else" ( if | block ) ]
for       := "for" ident "in" expr block
while     := "while" expr block
match     := "match" expr "{" { pattern "=>" ( expr | block ) } "}"
assign    := cellpath ( "=" | "+=" | "-=" ) expr          # mutation, gate of §12
expr      := pipeline
pipeline  := postfix { "|>" postfix }
postfix   := primary { "." segment [ "(" args ")" ] | "[" expr "]" }
primary   := literal | cellpath | ident "(" args ")" | "(" expr ")" | block
literal   := number | size | duration | percent | string | "true" | "false" | "null"
           | "[" [ expr { "," expr } ] "]" | "{" [ key ":" expr { "," … } ] "}" | regex
string    := '"' { char | "{" expr "}" } '"'           # interpolation, fish-style
block     := "{" { stmt } "}"
pattern   := literal | ident | "_" | "_" "if" expr
```

Not in the grammar, on purpose: modules/packages (an `import` of a source file is enough in v0.2),
exceptions (`Value::Error` + `try`), generics, operator overloading, macros.

### 10.3 Semantics

- **Truthiness**: `null`, `false`, `0`, `""`, empty list/map are false; everything else true.
- **Equality and comparison** are total and type-strict; numeric comparison widens `Int → Float`;
  comparing different dimensions (a `Size` to a `Str`) is `E_TYPE`, not `false`.
- **Pipelines**: `a |> f` ≡ `f(a)`; `a |> f(x)` ≡ `f(a, x)`. `|>` is left-associative.
- **Scoping** is lexical; blocks introduce scopes; `let` shadows. Closures capture by value
  (immutable); shared state goes through cells, which is where the write gate lives.
- **Recursion** is allowed with a depth cap; **iteration** has a step cap. A script run through
  MCP has a wall-clock budget (default 5 s, `exec.timeout`) so an agent cannot wedge a session; the
  budget is reported as `E_BUDGET`, never a silent kill.
- **Determinism**: no hash-ordered iteration is exposed. Maps preserve insertion order; sorts are
  stable; any nondeterministic builtin must say so in its `@desc`.

### 10.4 Postfix application, and order-free composition (C9)

The note's examples (`ps.sort.top`, `ps.("fish").cpu`) ask for verbs to be applied by name on a
value, in any order the author likes, not only through pipes. Rules:

1. After a `.` on a **value** (a `primary` that is not a domain), a segment first tries a **child**
   of that value; if there is none, it is an **application**: `v.name` ≡ `name(v)` and
   `v.name(args)` ≡ `name(v, args)`.
2. **Parentheses force the verb.** If a value has a child literally named `sort` and you want the
   verb, write `v.sort()`. If you want the child with an argument, quote it: `v."sort"`.
3. `v |> name args` is exactly the same call. There is one call operator, three spellings.
4. Order is the author's. `ps.sort.top(10)` = `top(sort(ps))`; `ps.top(10).sort` is also legal and
   means the other thing. No verb imposes a stage order; a verb declares which kinds it accepts
   (`@switches` includes the input type), so an inapplicable one is `E_TYPE` with the expected kind.
5. `ps.("fish").cpu` is `cpu(ps, "fish")` — shorthand for the common "filter to matching rows, then
   take a field" pattern.

The earlier `|>` pipeline examples stay valid; nothing in §9.2 changes.

### 10.5 Functions as nodes

```
fn greet(name, greeting = "hello") {
  "{greeting}, {name}"
}
```

- On definition the node `fn.user.greet` exists: `@desc`, `@switches` (with types and defaults),
  `@source = "~/.config/codex/fn.codex:3:1"`, `@kind = "routine"`.
- `export fn` writes the definition to `~/.config/codex/fn/<name>.codex`; a plain `fn` lives for the
  session. Editing the file is a normal edit of a `.codex` file (same write path, same snapshots).
- Because it is a node, an agent can find it by recall ("what did I write that greets?") and call
  it by path; the TUI completes it. This is the point of making functions nodes rather than
  bindings.
- Functions carry no ambient authority: calling one that mutates still passes the write gate with
  the caller's identity (a function cannot escalate).

### 10.6 Calls, typed arguments, and switch schemas (C10)

The note's target is that neither the user nor the agent should ever have to type `--flag=value` or
read `--help` repeatedly. That needs three pieces: a schema on every callable, typed arguments, and
help as data.

**Schema.** `@switches` on any callable node is a `Table` of

```
{name, short?, type, arity, default, help, multiple?, negatable?, required?}
```

with types: `Bool | Count | Int(lo..hi) | Float | Enum(a|b|c) | Str | Regex | Size | Duration |
Node{kind} | ExistingPath{file|dir|any, follow?} | CreatablePath | Glob | List<T> | OneOf<…>`.

**Derivation**, first source wins, and the origin is recorded in `@switches_origin`: authored
recipe (shipped in the seed: `rg`, `fd`, `fzf`, `bat`, `git`, `eza`, `ls`, `ps`, `sort`, `uniq`,
`tar` …) → **carapace specs** (~1000 commands' flags with descriptions, MIT, imported at build time
by D30 and mapped onto our types; `"carapace"`) → parsed from `--help`/man (heuristic; `"parsed"`,
with `@switches_conf`) → learned from observed invocations (`"learned"`, bounded — see below). A switch with no schema is `Str` and marked
`@switches_origin = "none"`; the TUI shows it as untyped rather than inventing a type.

**Validation is at call time.** The note's example — `--file` must not accept "any path just
because it exists" — is a type, not a check:

| flag usage | its type |
|---|---|
| `rg --file` (read this file) | `ExistingPath{file, follow=true}` |
| `tail -f` (follow a growing file) | `ExistingPath{file, follow=true}` |
| `sort -o` (write this file) | `CreatablePath` |
| `ls`/`fd` standing in a pipeline | `ExistingPath{dir}` |

So `bin.tail(follow=~/nope)` fails before spawn with `E_ARG_TYPE`, the expected type, and the help
line; `bin.rg(needle, dir, glob="*.fish")` passes a checked dir. Nothing is coerced from a string
unless the schema says `Str`.

**Help as data, not as a subprocess.** `help(bin.rg)` or `bin.rg@help` returns the schema rendered
as a table; a recall card's `hint` field is built from it. `--help` is never invoked on the hot
path (it is only one of the derivation sources). This is what "the user never types
`--switch --arg --config --whatever`" reduces to concretely.

**Named vs positional.** `bin.rg(pattern, path, glob=…, hidden=true)`: the first positional
arguments are the recipe's declared positional parameters (`@positional`: [pattern, path]);
everything else is named. Unknown names are `E_NO_SUCH_SWITCH` with the nearest three names
(edit distance), which is the same "did you mean" surface as cell paths.

**Learning is bounded.** A `learned` switch is only written to the user's cache after *n* (5)
successful uses of the same name, and is always overridable by a recipe. Guessing a flag's meaning
from one successful run is how a wrapper becomes a source of silent misbehaviour.

### 10.7 Scripts, and shell compatibility levels

- `codex run script.codex args…`; `#!/usr/bin/env codex-run` on a `*.codex` file; `codex install
  script.codex` symlinks it as `bin.user.<name>`.
- The standard library (seed, authored): `sort uniq take drop filter map len sum avg min max group
  join split lines`, `parse/json|yaml|toml|plist|csv` and their `render/`, `glob match replace`,
  `which`, `exists`, `read`; writes go through `set` (the gate), never a `write()` call.

**Shell compatibility by level** (C3's "broad surface to start with, then broaden"):
NG3's rejection is language-level; POSIX compatibility is a separate, bounded promise. Levels are
declared so that a user knows what a `.codex` script is allowed to assume:

| Level | Surface | Status |
|---|---|---|
| **L0** | call external binaries with typed argv, value pipelines | **v0.2** |
| **L1** | text pipelines to external commands (`dir \|> bin.grep(pat) \|> bin.wc(-l)`) with line-stream values | **v0.2** |
| **L2** | redirection (`> file`, `>> file`, `< file`), globs, `$var` expansion, `&&`/`||`, `$( )` | v0.4 |
| **L3** | POSIX-ish control flow and function syntax enough to run simple existing scripts unmodified | aspirational, explicitly not a compliance claim |

A `.sh`/`.bash` file is *not* executed by `codex run` at any level below L3; it is a text file that
`bin.bash` can run. Saying that plainly prevents the worst kind of half-compatibility.

### 10.8 What the language is not allowed to do

- No network, no process spawn except through `exec`/`bin.*` (which the grant gates), no
  filesystem access except through the graph. The language has no ambient I/O: that is what makes
  it safe to run from an agent and testable in `Local` mode.
- No eval of a string into code, ever. A config value is data; interpolation happens at compile
  time in our own parser, not at run time on data (§15.1).
- No unbounded loops (step cap), no unbounded recursion (depth cap), no unbounded output (the
  `exec.max_output` cap applies to values coming from processes).

## 11. Subsystem: coherence

Three copies of the truth exist at once (four with the index), and the source assumed they agree.
They will not. This section is the model that keeps them orderable.

### 11.1 The copies

| Copy | Authority | Updated by | Fails how | Repaired by |
|---|---|---|---|---|
| **Disk** | authoritative | anything on the machine | — | — |
| **Graph cache** (parsed values, facets) | derived | read on demand; invalidated by watcher | stale value served after an external edit | hash re-check on stale hit; epoch bump |
| **Overlay** (pending writes) | intention, not truth | `set`, `append`, `remove` | applied to a base that has since changed | CAS — never rebase silently |
| **Index** (tantivy + vectors) | derived, lagging | after commit; background pass | misses new content, serves deleted content | tombstone + content hash; `@stale`, `ttlMs` |

### 11.2 Epochs and the six rules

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
   anchored structurally (D5, §12).

### 11.3 Watchers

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

### 11.4 Conflict: every write is a compare-and-swap

A patch carries `base_hash` — the hash of the file **at plan time**. At commit the committer
re-reads and hashes the file. If `hash(disk_now) != base_hash`, the write is refused with
`E_CONFLICT`, carrying both hashes and, when the adapter can produce it, a diff between the planned
result and the current content. Three outcomes, chosen by the caller:

| Option | What it does |
|---|---|
| `retry: re-plan` (default for `mutate` with `expect_hash` omitted) | re-resolve the anchor in the new content and re-plan **once**; if the anchor no longer exists or the value at the anchor already equals the target, return `E_ANCHOR_GONE` / `ok: unchanged` rather than forcing |
| `expect_hash = <h>` | no retry: the caller asserts the version it saw; mismatch is an error to the caller, which is what the agent surface uses (a card carries the hash) |
| third party changed the file *after* our rename | undetectable at commit. Detected at the next hash-check; recorded as an `overwritten_by_other` warning in the next read's facets for that cell (kept for one epoch). This is the true last-writer-wins residual (§11.6) |

### 11.5 Index lag is visible

`status()` reports `index_epoch`, `index_lag` (nodes whose content hash differs from the indexed
one) and `semantic_coverage` (share of nodes with a vector). Recall responses include
`{"ttlMs": …, "stale": bool, "coverage": …}`. The point is not to hide the lag but to make it
impossible to mistake the index for the graph.

### 11.6 Process-local things that are not files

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

### 11.7 Residual risks (stated, not solved)

- A foreign process holding an open fd across our rename writes to an unlinked inode; its next save
  clobbers ours (V39). Mitigation: hash verification on read, the `overwritten_by_other` warning,
  snapshots. No lock protocol is shared with editors.
- `defaults`/cfprefsd: never written by us directly (V34), so the class is avoided rather than
  managed.
- Nix: home-manager re-links on the next activation and moves the user's file aside (V33). We
  refuse the write; a user who insists uses `--detach` (P2) and is told what will happen.

## 12. Subsystem: write path

This is the only subsystem that can destroy user data, and the only one the source called
"complexity" (T3). It is specified as an ordered gate: each step either produces the next artifact
or refuses with a reason.

### 12.1 Operations

| Op | Meaning | Example | Refusals specific to it |
|---|---|---|---|
| `set path = value` | replace the value at the cell | `set shell.fish.config.paths = [...]` | value fails the node's declared type |
| `set path += value` | append to a list value (or add a key to a map) | `set shell.fish.config.paths += "/opt/homebrew/bin"` | value not a list/map; key already present (map: use `=`); duplicate element (warning, no write) |
| `set path -= value` | remove from a list / delete a key | `set shell.fish.config.paths -= "/usr/local/bin"` | element absent (warning, no write) |
| `rollback path` | re-apply the previous value (`-n` steps) | `rollback shell.fish.config.paths` | no history; file changed since (conflict) |

Not in v1: creating a new file (`fs.x = …` → `E_NOT_WRITABLE` with hint: `codex new`), renaming,
chmod/chown (hint: `bin.chmod` through `exec`), writing to binary plists, deleting files.

### 12.2 The gate

```
1 resolve      cell path → node, source file, adapter, anchor            or E_NOT_FOUND
2 recognize    op supported by the adapter for this node kind            or E_UNSUPPORTED_FORMAT
3 authorize    grant covers root + op + value size (+ confirm if asked)   or E_GRANT_DENIED
4 plan         adapter.plan → Patch{anchor, base_hash, replacement, warnings}  or E_ANCHOR_GONE
5 validate     adapter.validate(old, new, patch) — see 11.4             or E_VALIDATION
6 overlay      value visible to reads immediately; state = Dirty          (ack returns here)
7 commit       §12.5, serialised per file, coalesced
8 publish      snapshot, history, epoch++, index delta, audit line
```

Steps 1–5 are synchronous and must fit in the ≤ 5 ms ack (NFR3) for config files under 1 MB. A
file above the parse cap (default 4 MB, configurable) is refused with `E_TOO_LARGE`; the cap is a
performance boundary, not a correctness one.

### 12.3 Plans are anchored, not positional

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

### 12.4 Validation before any byte reaches disk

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

### 12.5 Commit: the exact sequence

1. **Take the file lock** for this path (`flock` on the target fd; non-blocking retry for 250 ms).
2. **Re-read and hash.** If `!= base_hash` → `E_CONFLICT` (§11.4).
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
   cached facets; enqueue the index delta (re-embed just this node, ~ms, §13.6); append to the
   audit log; emit a change event.

A crash between step 7 and step 9 leaves the file correct and the history short one entry — the
next read re-hashes and the node is consistent either way. Accepted for v1 (Q9: no journal).

**Coalescing.** Writes to the same file within a 25 ms window are folded into one plan-commit
sequence where the ops compose (list append + list append), and never where they conflict (set +
set). The maximum delay from ack to commit is bounded at 250 ms (NFR3) so "async in the filesystem
sense, but sort of immediately" (T4) has a number.

### 12.6 History and rollback

- `@history` is per cell: `[{epoch, value, agent, ts}]`, ring depth 8 in memory, older entries
  read from the snapshot log on demand.
- `rollback path` computes a patch that sets the cell back to the previous value — a *re-application
  intent*, planned against current content (D20). If the previous value no longer fits the file's
  current shape, it fails with `E_CONFLICT` rather than writing.
- `rollback --file path@hash` restores whole-file bytes from a snapshot, itself through steps 4–9
  so that the restore is as safe as any other write.
- Rollback does not undo *side effects* (a `brew` install, an `exec`). It is stated in the CLI help
  because the word "rollback" carries an expectation the graph cannot meet for commands.

### 12.7 Coalescing, ordering, and what the ack means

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

### 12.8 Refusals, and what the caller is told instead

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

## 13. Subsystem: discovery (recall)

### 13.1 What a card is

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
surface takes structured arguments (this is the prompt-injection boundary, §15.3).

### 13.2 Retrieval stages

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
  measurement (§13.7), not to taste.
- **Dedupe and group** by cell path, then by file; a file that contributes more than 3 hits is
  collapsed to one card with `more: 4`.

### 13.3 Query shapes the router recognises

| Shape | Example | Route |
|---|---|---|
| literal path | `shell.fish.config.paths` | resolve, no search |
| path prefix / partial | `shell.fish.config` | fuzzy over dictionary, filtered by prefix |
| name-ish query | `worker_processes` | lexical + fuzzy |
| natural language | "where does my PATH get set" | semantic + lexical, RRF |
| package intent | "terminal file manager" | `pkg.search` over manager metadata + corpus, then semantic if enabled |
| flag lookup | "sort by numeric reverse" | authored command/flag corpus (seed, D9) |

### 13.4 Index layout and versioning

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

### 13.5 The vector store is ours (V21)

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

### 13.6 Index maintenance and the embedding budget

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

### 13.7 Package descriptions: an explicit, freshness-stamped acquisition (D9)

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

### 13.8 Evaluation, so "no compromises" (T6) is measurable

- A 250-query set, versioned in the repo: 100 "I know the name" (fuzzy), 80 "I know a word in the
  file" (lexical), 70 "I know what I want" (semantic), each with the expected cell path(s). Built
  from the fixture corpus (§17), so it is reproducible on any machine.
- Metrics: recall@5, recall@10, MRR, and median latency per route. Gates: hybrid must beat
  BM25-only by a margin stated *before* the model is shipped (proposed: +8 points recall@10 on the
  semantic subset); a route that does not clear its gate is not enabled by default.
- Hybrid weighting is tuned on this set only, and the numbers are recorded with the index version.

## 14. Interfaces

### 14.1 One schema, two front ends

`codex-proto` defines the request/response types once. The MCP bridge serialises them to MCP tool
results; the CLI to JSON on stdout; the TUI to widgets. Any field added there appears everywhere.
This is what keeps R17 and R19 from drifting apart over time.

### 14.2 MCP tool surface

Targets MCP **2026-07-28** (V40): no handshake, no session, client capabilities in `_meta`. Tool
names are unprefixed; the transcript's `sys_resolve`/`sys_search`/`sys_mutate`/`sys_exec` map 1:1 to
`resolve`/`recall`/`mutate`/`exec` (D12 merges the two discovery names into one).

| Tool | Arguments | Annotations | Behaviour |
|---|---|---|---|
| `resolve` | `path`, `facets?=["@value"]`, `depth?=0` | readOnly, idempotent | one cell; `depth>0` expands children to that depth with their requested facets |
| `children` | `path`, `kinds?`, `cursor?`, `limit?=200` | readOnly, idempotent | paginated listing; reports `truncated` and `total?` |
| `recall` | `intent`, `scope?`, `limit?=8`, `mode?="auto"` | readOnly, idempotent | cards (§13.1); never a bare string |
| `mutate` | `path`, `op` ∈ {set, append, remove, rollback}, `value?`, `expect_hash?`, `dry_run?=false`, `confirm_token?` | destructiveHint true, idempotentHint false | dry run returns the diff and a token; otherwise commits per §12 |
| `exec` | `binary`, `argv?=[]`, `stdin_path?`, `timeout_ms?=10000` | destructiveHint true, openWorldHint true | argv only, allowlisted binary, captured stdout as value |
| `status` | — | readOnly | epoch, uptime, index lag, semantic coverage, model state, queue depth |
| `jobs` | `op` ∈ {list, run}, `name?` | readOnly for list | job nodes and their schedule (P2) |

Every tool returns structured content (`outputSchema` + `structuredContent`) with a text mirror
for older clients, per the 2026-07-28 tool guidance. Nothing returns only prose.

**`mutate` confirmation.** Grants decide whether a write is allowed at all (§15.2). When a write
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

### 14.3 Result envelope and error taxonomy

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

### 14.4 Pagination

`children` returns `{items, next_cursor?, truncated}`. A cursor is an opaque base64 of
`(path, last_key, epoch)`; if the epoch has moved, the cursor is refused with `E_STALE_CURSOR` and
the client re-lists. Rationale: a paginated listing over live state that silently resumes on a
shifted ordering is a data-loss bug waiting to happen.

### 14.5 Resources and subscriptions

- `codex://node/<percent-encoded cell path>` → the node as JSON; `codex://node/<path>@<facet>` for
  a facet. Reading a resource is equivalent to `resolve` with text output.
- Change notification over the 2026-07-28 `subscriptions/listen` stream with `resourceSubscriptions`
  (V42); the TUI's inspector and an agent that wants to watch a file both use it.
- Every read result carries `ttlMs` and `cacheScope`: `env.*` 0 (never cache), config 1000,
  file listings 5000, search results 5000, package metadata 3 600 000. `cacheScope` is `private`
  for anything under `$HOME` and `public` for package metadata. This forces the freshness contract
  the live graph needs anyway (V42).

### 14.6 CLI

`codex get <path> [--facet f]… [--json]` · `codex tree <path> --depth n` ·
`codex recall "<intent>" [--limit n] [--json]` · `codex set <path> (=|+=|-=) <value> [--dry-run]` ·
`codex rollback <path> [-n k]` · `codex plan …` (alias for `--dry-run`) · `codex exec <bin> -- <argv…>` ·
`codex pkg search|describe|installed` · `codex jobs list|run|logs` · `codex index rebuild|status` ·
`codex audit [--since]` · `codex daemon [--detach]` · `codex mcp` (stdio bridge) · `codex tui`.

Exit codes: `0` ok, `1` generic error, `2` usage, `3` not found, `4` refused (`E_NOT_WRITABLE`,
`E_MANAGED`, `E_FORBIDDEN`, `E_GRANT_DENIED`), `5` conflict, `6` validation, `7` needs elevation,
`8` daemon unreachable. A script can branch on refusal versus failure without parsing text.

### 14.7 TUI and REPL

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

## 15. Security and privacy

### 15.1 Trust boundary

The daemon is a same-user process. That is a *convenience* boundary, not a security one: any process
running as the user can read the files directly. The boundary that matters is between the **agent**
(an untrusted client by default, because its instructions come from a model and from content it
reads) and the **user's files**. Everything below is about that boundary.

| Asset | Threat | Control |
|---|---|---|
| Config files | an over-eager agent edits the wrong key, or clobbers the file | grants, dry-run, anchored patches, CAS, snapshots, undo, audit (V56 is the failure record: a 1.9 KB settings file replaced by `{"env":{}}`, 15 bytes, valid JSON, silent) |
| Secrets in configs | leaked into the index, a preview, a log, or an embedding | `@secret` classification before indexing (§15.5) |
| The machine's execution surface | `exec` used as a shell | argv-only, allowlist, no interpolation, timeout, cap (§15.4) |
| Path containment | `..`, absolute paths, symlinks out of a root | canonicalise then prefix-check, directory-anchored open (V45), `E_UNSAFE_PATH` |
| The user's attention | confirmation fatigue | confirm only where a grant requires it; everything else is audited and reversible |
| Untrusted file content | prompt injection via file text | content is data: returned masked or as strings, never executed, never interpreted as an instruction (§15.3) |

### 15.2 Agent identity and grants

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

- Identity is *(uid, token)*: the uid the kernel reports for the socket peer, plus the token
  presented by the bridge — never `clientInfo.name`, which any client can claim. One bridge process
  per agent config, launched with that config. In `machine` mode the token file lives in the user's
  own `~/.config/codex/agents/`, so a token can only ever name an agent *of that user* (§15.9).
- Defaults for an unknown agent: `write = false, exec = false, network = false`, roots = none
  (nothing readable outside `fn.*`). A first-time client gets a refusal naming the file to create.
- `write = true` grants writes **inside** the roots only; a write outside is `E_GRANT_DENIED`, and
  `confirm = "outside_roots"` is what turns a refusal into a confirmation request for a specific
  path instead.
- The user's own TUI/CLI is not grant-limited (it is the user), but still goes through validation
  and snapshotting — the safety is in the write path, not in the caller.

### 15.3 Path containment

```
1 reject if the path is not under one of the granted roots, lexically.
2 canonicalise: resolve every symlink component (realpath).
3 reject if the canonical path is not under canonical(root).  (V45: escapes via symlink are refused)
4 open the parent directory, then the final component with O_NOFOLLOW | O_CLOEXEC (no TOCTOU).
5 fstat: reject non-regular files, nlink > 1 without --break-link, size over cap.
6 classify the target against the managed rules (§12.8) before touching it.
```

The ordering matters: canonicalising after opening is a TOCTOU hole, lexically checking before
canonicalising lets `~/link → /nix/store` through. Both mistakes are common; both are in the tests.

### 15.4 Execution

- `exec` and `bin.*` take argv, never a shell string. There is no `sh -c`, no `eval`, no globbing by
  us.
- The child gets an environment built from a fixed list (`PATH` from the daemon's own, `HOME`,
  `LANG`, `TERM` when a TTY is requested) — not the caller's, not the graph's.
- Binary allowlist per grant; `max_output` (default 256 KB) truncates with a marker; timeout kills
  the process group.
- Output that is returned to the model is labelled as untrusted text in the card (`@desc_origin =
  "tool_output"`), because a tool's stdout is a classic injection vector.

### 15.5 Secrets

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

### 15.6 Audit and reversibility

Append-only JSONL at `state/audit.jsonl`, one line per attempt (allowed or refused):
`{ts, agent, op, path, base_hash, new_hash, result, code, duration_ms, warnings}`. Rotated at 16 MB,
five kept. `codex audit --since 1h --path config` reads it. Combined with snapshots (§12.6), every
successful write is undoable and every refused one is explainable after the fact. This is the
answer to "why did my config change at 3am" — a question the source never asks but which the
agent-facing design makes inevitable.

### 15.7 Elevation

Never a root daemon (D17). `codex-elevated` is a separate small binary invoked through `sudo` with
an argv allowlist (a fixed set of subcommands: `set`, `append`, `remove`, `file-replace`), no shell,
no path wildcards, every argument validated by the same `codex-write` gate. It writes the audit
line through the user's daemon when it can (identifying itself as `agent="elevated"`). This gives
`/etc` writes a path that is auditable and still refuses blindly following symlinks.

### 15.8 Out of scope

No network listener in v1 (stdio + UDS only, V44). No sandboxing of the daemon itself. No protection
against a same-user process that reads the files directly — it does not need us for that.

### 15.9 Multi-user sessions (C4)

The isolation rule for the machine daemon, stated so that the `machine` mode of §8.2 is not a hole:

| Between | Rule |
|---|---|
| a worker and its user | the worker runs as that uid, socket `0600` in a `0700` dir; nothing else can connect to it |
| a worker and `codexd` | `codexd` accepts only peers whose uid is not root and matches the worker's declared uid; the check is on every request, from the kernel, not from a header |
| user A's session and user B's files | `E_FORBIDDEN`: a session's roots are its own uid's home plus T0. Another home is outside roots even when the mode bits would allow reading it (§15.3 rule 1) |
| user A's session and user B's index | T2 entries never leave the worker that built them; `codexd` indexes T0 only and holds no user text |
| an agent and its user | grants are stored under that user's config, keyed `(uid, agent_id)`, and cannot be copied to another uid |
| the audit log | per user, in that user's state dir; `codexd`'s own log holds only machine-level events |

The T0 index is shared because it is identical for everyone — and because it contains only system
content, sharing it reveals nothing about any user. That is the whole reason the split is by tier.

No cross-user queries, no "list all users", no shared aliases, no shared history. If a later version
wants a shared component view it is an explicit, opt-in export, not a default.

## 16. Performance budgets

### 16.1 What is eager, what is lazy, what is background

| Phase | Work | Budget |
|---|---|---|
| **Boot (eager)** | read env, `$PATH` entries, directory listings of mount roots, `/etc/shells`, `$SHELL` | ≤ 50 ms; never parse a file, never spawn a manager |
| **On touch (lazy)** | adapter parse of one file; a facet that needs the parse; `--help`/man one-liner for one binary | single-digit ms to ~50 ms |
| **Background** | package metadata scan; index build; embedding of the priority queue; stat-cache refresh | must not block a read; yields to foreground |

The transcript's shortest summary of this is "lazy load lots of things … captured by default upon
program initiation" (T3/T5) — the resolution is: the *skeleton* is default and eager, the *content*
is not.

### 16.2 Targets by operation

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
| index build, 300k nodes | background, hours | — | why §13.6 prioritises |

These are **targets to be demonstrated**, not measurements: the first milestone carries a
`benches/` harness and the numbers are replaced by readings at M1 (criterion, M1 mac + an x86
Linux box). Where a target is missed, the target is amended with the measurement next to it, not
quietly relaxed.

### 16.3 Footprint arithmetic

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

### 16.4 Supported configurations and the default target set (C2)

The note's point: the defaults must exist as *declared targets* — "any system + nix should be the
default option" — while what a given machine has is what we actually work with. Both halves are
written down so neither is a surprise.

**The default target set** (what "the default option" means when nothing is detected):

| Axis | Default target | Fallback when absent |
|---|---|---|
| OS | macOS (arm64) · Linux (x86_64) | other architectures: build-time supported, untested, `@support = "untested"` |
| Package manager | **Nix** (`any system + nix`) | what is present, in order: nix → brew → apt; none present → `pkg.*` still exists, every manager `@status = "absent"` |
| Shell | fish as the *shell adapter* exemplar; `shell.default` always the machine's real one | zsh → bash → whatever `/etc/shells` lists |
| Format set | plist, JSON, JSONL, YAML, TOML, XML, INI, dotenv, CSV/TSV | an unknown format is `Opaque` + text, never an error |

**The support matrix** — CI runs exactly these; anything else is "works if it works" (NFR16):

| Row | macOS 26/27 arm64 | macOS x86_64 | Linux x86_64 | Linux aarch64 |
|---|---|---|---|---|
| nix | supported (reference) | supported | supported (reference) | supported |
| brew | supported | supported | supported (Linuxbrew) | supported |
| apt | — | — | supported | supported |
| no manager | works (degrades) | works | works | works |

So there are two layers of defaults — the *target* (nix, macOS/Linux, fish exemplar) and the
*fallback chain* (detect and degrade) — and a machine logs which one it got in one place: `status()`
reports `support = {os, arch, pkg_manager, mode}`, and every capability query answers against what
was detected. A test for this is cheap and non-negotiable: with `pkg.managers` all absent, every
read path still answers and every `pkg.*` cell is a typed absence rather than an exception.

### 16.5 Model tiers (C14)

The note wants the best available model *and* a fallback that a 200–300 MB machine budget can
carry. Both are policy, and the policy is a tier:

| Tier | Model | RAM target | Disk | When |
|---|---|---|---|---|
| `full` | the latest/best jina embedding model available at build time (v0.2 baseline: `jina-embeddings-v2-base-code`, 768d; upgraded as jina releases) | uncapped by policy; must still load lazily and unload idle | as published | default on a workstation |
| `lite` | the quantised 161M encoder at int8/1-bit (`jina-embeddings-v2-base-code` q, 768d) plus the 1-bit index | **≤ 300 MB RSS** | ≤ 300 MB | default on a laptop under memory pressure, and the CI target |

- A tier is a *named pair* `(model_id, dim, quant)` in the index namespace (D14) — switching tiers
  does not corrupt the other index, and `status()` reports which is loaded and how much it costs.
- `lite` is a hard gate, not an aspiration: if it exceeds 300 MB, the model does not ship as lite
  (it falls back to the next smaller jina encoder, or to BM25-only with `@semantic = "unavailable"`).
- The `full` tier exists so the "no compromises" statement (T6) has a place to live without
  contradicting T7's refusal of an 8 GB model: no compromise *inside the declared budget*, and the
  budget is a tier the user picks.
- Reranker stays optional in both tiers (§16.3's 1.1 GB line is why).

## 17. Testing

The write path is tested as a set of invariants over properties, because example-based tests will
not find the case where a comment shifts by one byte. Every invariant below is a `proptest`
property over the fixture corpus plus generated mutants.

### 17.1 Invariants

| # | Invariant | Test |
|---|---|---|
| P1 | A write whose value equals the current value produces a byte-identical file, and reports `unchanged` | property + every fixture |
| P2 | After any `set`, re-parsing yields exactly the requested value at the cell (type-strict) | property |
| P3 | No byte outside the patch range differs; a reparse gives the same node shapes outside it | property, token-level diff |
| P4 | `rollback` after `set` restores the prior value and leaves a file that still parses | property |
| P5 | Two concurrent `set`s to two keys of one file both land; neither overwrites the other's key | interleaving test with a barrier |
| P6 | An external edit between plan and commit yields `E_CONFLICT`, file unchanged (or one re-plan, per §11.4) | injected race |
| P7 | Paths with `..`, an absolute path, a symlink out of the root, a device node, a hardlink are each refused with `E_UNSAFE_PATH`/`E_MANAGED` and no file is opened for write | table of adversarial paths |
| P8 | A planted secret (AWS key, PEM block, `sk-…`, `ghp_…`) appears in no index file, no audit line, no preview; a grep of the cache/state directories returns zero hits | fixture + filesystem grep |
| P9 | `recall` with a fixed index and epoch returns identical ordering across runs and across threads | repeat-run equality |
| P10 | `set x v` twice equals `set x v` once (idempotent commit; second is `unchanged`) | property |

### 17.2 Fixture corpus

Real files, checked in with their licences: fish/zsh/bash rc files (fish functions, `fish_add_path`
chains, abbrs, multi-line strings, comments inside blocks), TOML (dotted keys, arrays of tables,
inline tables), JSON (nested, unicode, escapes), JSONC (must be refused), plist XML and binary,
INI with repeated sections, dotenv with quotes and `export`, YAML with anchors. Plus generated
edge cases: CRLF, mixed endings, BOM, no trailing newline, 1 MB file, 10,000-line file, a key
appearing twice, a file with a syntax error at byte 400, a 300-byte single line, and paths with
spaces, `@`, `"` and non-ASCII in the name.

The corpus is the evaluation set's source (§13.8) — the same files answer "does the parser handle
it" and "does recall find it", which keeps the two honest about each other.

### 17.3 Fuzzing and conformance

- `cargo-fuzz` targets: the cell-path grammar (must never panic on arbitrary bytes), each adapter's
  `parse`, each adapter's `plan`+`validate` (must never produce bytes that fail validation), the
  MCP JSON layer.
- Conformance per adapter: for every fixture, `parse → plan(no-op) → validate` succeeds and the
  bytes are identical (P1). A fixture whose adapter cannot round-trip is either fixed or marked
  `read_only`, never silently skipped.
- Platform behaviour is tested where it can be: cfprefsd and the Nix store cases are simulated with
  a temp tree and a read-only bind file; macOS-only tests are gated on `cfg(target_os)` and run in
  CI on both platforms (V33, V34).

## 18. Milestones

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

## 19. Decisions

Status is `pending` for every row: none of these has been confirmed by the user in writing since the
conversation, and v0.1 exists to get that confirmation. `Reversal` states what would change the
decision — if the listed condition holds, the decision is revisited, not argued about.

| ID | Decision | Reason | Reversal | Status |
|---|---|---|---|---|
| D1 | Rust; a cargo workspace with a library core, a daemon, thin clients (CLI, TUI, MCP bridge) | Dual frontends over one live state; watchers/index/jobs need a long-lived owner; the daemon is optional for one-shot reads. **Revised v0.2 → D21**: per-machine daemon, not per-user | If in-process-only embedding proves sufficient, drop the daemon; cost is a watcher per client and no shared cache | pending |
| D2 | ~~The expression surface is the cell-path grammar + fixed verbs; no control flow; embed Rhai if computation is ever needed~~ — **reversed in v0.2 by D23** (review round 1, C3) | v0.1 reasoning: the primary consumer (MCP) uses no syntax; the user said he was "a bit clueless" about the language. Round 1 overruled it: the language is first-class (§10) | — | **reversed** |
| D3 | `@facet` sigil; `.` for children only; quoted segments for names with dots, `@`, spaces | `folder.prev` (a child) vs `folder@prev` (metadata) must be distinguishable without lookahead; quoting covers files that contain the sigils | If completion makes quoting confusing, switch to a reserved `.meta.` namespace — cheap, the grammar is ours | pending |
| D4 | Disk is the source of truth; memory is cache + overlay; every write is a CAS on the file's content hash | V56 is the failure record of the alternative (a stale in-memory config re-persisted over a 1.9 KB file); the overlay makes read-your-writes possible without pretending to be the truth | None foreseeable; a journal only strengthens it | pending |
| D5 | Write-behind: 25 ms coalescing window, ≤ 250 ms bounded commit; atomic replace after copying metadata; verify-after-write; self-suppression by content hash | T4's "async … but sort of immediately" becomes a number; V36 shows metadata must be copied before rename; mtime-based suppression fails under event coalescing | If commit p99 exceeds budget under load, drop coalescing to per-op (more renames, simpler) | pending |
| D6 | Per-binary choice between native routine, codec, and generic CommandProxy — never a global choice (resolves Q1) | The two branches in T3 have opposite costs: a flag parser benefits from capture, a directory walk does not | If the generic proxy becomes the bottleneck, invert to native-first | pending |
| D7 | Refuse to write through a symlink into a read-only store; hint the owning source; `--detach` is an explicit P2 escape hatch | V33: store files are `r--r--r--` on a protect mount and the rename replaces the symlink — home-manager then moves the user's file to `*.backup` | If home-manager (or nix-darwin) exposes a supported edit-the-source API, call it directly | pending |
| D8 | macOS preferences: read the plist file; write via `defaults` | V34: cfprefsd caches and overwrites; `defaults` is the supported route | None; a bulk import could use `defaults import` | pending |
| D9 | No third-party package corpus in the binary; descriptions are an explicit, timestamped fetch; the seed covers only material we author | V28/V32: brew 7.x keeps only name lists locally, nixpkgs has no local description store; plus a licence question for 50k descriptions | If a licensed, versioned, redistributable export of brew/nixpkgs metadata appears | pending |
| D10 | Two-phase index: authored seed at build time; runtime delta on change; idle unload of the model | T7's pre-release seeding instinct, and CPU embedding throughput makes "everything at first run" untrue (§13.6) | If a model under 100 MB loads in <200 ms, the seed matters less | pending |
| D11 | jina code embedding family, quantised (≈162 MB), lazy, optional reranker; **extended v0.2 by D27** to a `full`/`lite` tier pair | T8 preference; V22 confirms the model is in fastembed at 162 MB quantised and that the reranker is 1.1 GB — hence optional | If the eval shows BM25+fuzzy enough for the query set, drop the embedder | pending |
| D12 | One discovery tool (`recall`), merging the transcript's `sys_search` and `sys_recall` | Two names for one mechanism in T5/T8; two similar tools make an agent choose by guessing | None; splitting would only be justified by very different latency classes | pending |
| D13 | Exact vector scan with 1-bit codes + int8 rescore; no ANN/HNSW in v1 | V49: 100k f32 scan is 10.5 ms on an M1; 1-bit cuts bytes 32×; ANN adds tuning and drift for a corpus this size | Corpus > 500k chunks, or p95 > 100 ms → add HNSW | pending |
| D14 | Vector namespace keyed by (model, dim, quant, chunker); blue-green rebuild; query refuses on model mismatch | V55: both Qdrant and Meilisearch treat a model change as a full re-embed; a half-migrated index serves geometry that means nothing | None | pending |
| D15 | Agent identity is a token in a per-agent file; grants per root/op; read-only default; confirm tokens bound to (agent, path, base hash, plan hash, ≤10 min), one-shot; audit every attempt; confirmation requested through elicitation, never form-mode secrets | V41/V43/V57: MCP annotations are untrusted hints and consent is the host's; the server must enforce; V45's filesystem server shows one-shot confirmation that "counts once, and only for the entry the question named" | None foreseeable | pending |
| D16 | Secrets detected by key name and value shape, masked in previews, excluded from index and audit before embedding, denied by default on read | A secret's embedding is a fingerprint that outlives redaction; V56 shows how silently config content is lost, V43 forbids secrets in form-mode elicitation | None | pending |
| D17 | Never a root daemon; `codex-elevated` through sudo with an argv allowlist | Least privilege; SIP blocks even root for some paths (V35), so a root daemon would still face refusals | If a distribution requires a system service, a separate opt-in unit with the same allowlist | pending |
| D18 | Target MCP 2026-07-28 (stateless, handles as arguments, no sampling, `subscriptions/listen`, `ttlMs`/`cacheScope`) | V40–V44: it is the stable revision and rmcp 3.16 implements it; the session-based design the transcript implied no longer exists | A client population stuck on 2025-11-25 → rmcp keeps compatibility; keep the bridge tolerant, the daemon unchanged | pending |
| D19 | Never re-serialise a file we did not fully parse; refuse on a pre-existing parse error | V56: two documented cases of a whole config discarded because of a comment or a bad byte | None | pending |
| D20 | History = content-addressed snapshots + per-cell re-application intents; `rollback` re-applies, it does not byte-revert | A byte revert would discard legitimate edits made after the write; re-application through the same gate keeps every write validated | None | pending |

### Added in v0.2 (review round 1)

| ID | Decision | Reason | Reversal | Status |
|---|---|---|---|---|
| D21 | One machine daemon (`codexd`, unprivileged `_codex`) owning the broker, the T0 cache/index and package metadata; one light session worker per active user; a `personal` mode where both collapse into one process | C4's objection: per-user daemons duplicate the only heavy thing (the model and the identical T0 corpus). Chosen over the sshd pattern (root controller forking per-user workers) because root would reintroduce a privileged listener and macOS has no per-thread credential switch | If the broker hop shows up in latency (embed p50 > +5 ms) or the ops cost of two processes outweighs the memory saved on ≤2-user machines | pending |
| D22 | Placement rule: source ops run in the session worker, value ops and display at the endpoint; one `codex-lang` crate in both; large sets move as `StreamHandle` pages; glue/provider policy at the endpoint | C5: a pure client-server split would add latency on large sets and strip scripting from the endpoints. The data-flow line keeps the truth in one place and the computation where the data is | If endpoints prove unable to share the evaluator (a surface in another language), expose a "pipeline in the daemon" mode for that surface only | pending |
| D23 | The language is native to this project: one AST, one evaluator (`codex-lang`), functions as nodes; no embedded engine (Rhai stays available for scripted extensions only) | C3 reversed D2. An embedded engine's value model is not ours (cells, facets, nodes), so every operation would be a conversion; the evaluator is small because the work is in the graph | If the language grows control-flow/typing needs beyond a tree-walker (generics, modules), revisit embedding | pending |
| D24 | Precedence layers (`os_default`, `declaration`, `package`, `admin`, `user`, `env`) with a single layer-pair table shared by every resolver; declarations constrain but never supply; writes name their layer | C6 asked for one global rule (`/etc`→`~/.config`, `/Library/LaunchDaemons`→`~/Library/LaunchAgents`, …) and for declared sets like `/etc/shells` to be first class | If a domain's real merge (shell rc order) cannot be expressed as a layer stack, that domain gets an explicit `@derived` note and no merge claim | pending |
| D25 | Components are `@component` + recipe + convention + package file list, exposed as a computed `comp.<name>` view; nothing on disk moves | C7 ("core idea") but explicitly not "forcing each binary to our way"; a hand-built subtree would go stale | If a component's surface needs an imperative probe (e.g. `--print-config-dir`), add a recipe `probe` field rather than code | pending |
| D26 | Switch schemas (`@switches`, typed args, help as data) derived from recipe → parsed `--help` → bounded learning; unknown flags are `Str` and marked | C10: neither user nor agent should read `--help` or type flags; but an invented type is worse than an untyped one | If `--help` parsing proves reliable enough to drop the authored recipes for long-tail tools | pending |
| D27 | Two model tiers, `full` and `lite` (≤ 300 MB RSS), each an index namespace; `lite` is a hard gate | C14: best model without being limited by it, plus a fallback a laptop can afford | If `full` fits in ~400 MB after quantisation in practice, collapse to one tier | pending |
| D28 | NG1's door left open: `MountResolver` and `ChangeSource` stay object-safe and registered at start-up so a FUSE/kernel/out-of-process projection is a later drop-in | C1: non-goal for now, but "it may actually be extended in the future" | Close the seam if it costs measurable indirection in the hot read path | pending |
| D29 | Provider defaults are taken from the C15 survey: `fd`, `rg --json`, `eza` (display only), `gdu -o`, `duf --json`, `procs --json`, `lsof -J`, `bat`, `delta --no-git-config`, `glow`, `atuin`, `zoxide`; the output class (schema-native / partial / display-only) decides the wrapper; TUIs are never spawned for a value | Survey: schema-native tools are the only ones safe to wrap as facts; several popular tools have no JSON at all; a preview must not be shaped by the file it previews; `dua` has no data contract | If a tool adopted as a default loses its schema mode, or a better schema-native alternative appears | pending |
| D30 | Carapace specs (~1000 commands, MIT) are imported at build time as a switch-schema source, after authored recipes and before `--help` parsing | Survey §5.3: recipes cover only the top ~30; carapace already encodes typed flags with descriptions for most commands, avoiding heuristics | If spec quality is too uneven for type mapping, keep it for completion only | pending |

## 20. Open questions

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
| Q15 | How many components get an authored recipe in the seed, and chosen by what? | top ~150 by install popularity of the manager in use, plus every shell, editor and terminal multiplexer; the long tail is served by convention (§9.9) | user |
| Q16 | Which shell-compatibility level is the v1 promise? | L1 (§10.7); L2 is a roadmap item, L3 is explicitly not promised | user |
| Q17 | Which tier is the default on a machine that could run either? | `full` if the machine has ≥ 16 GB RAM and the model was already cached, else `lite`; always the user's explicit choice in `config.toml` | user |
| Q18 | Does `machine` mode (§8.2) ship in v1 or after `personal` is usable? | `personal` first (it is the whole product for one user); `machine` mode's socket, worker and broker paths are built at M6 but not the default | user |

## 21. Traceability

### 21.1 Requirement → section

| Requirement | Section(s) |
|---|---|
| R1, R13, R14, R15, R16, R22 | §6 capture, §9.5 domains, §13.7 package sources |
| R2, R3, R10, R11 | §9.1 values, §9.2 grammar, §9.4 facets |
| R4, R5, R29 | §9.6 routines and binaries |
| R6, R8, R9 | §12 write path (whole), §12.6 history |
| R12 | §9.3 adapters, §8.1 dependency rules |
| R17, R24, R26 | §14.7 TUI, §9.7 provider table |
| R18, R20, R25, R27, R30 | §13 discovery (whole), §13.7, §13.8 |
| R19, R21 | §14.2 MCP tools, §15.2 grants |
| R23 | §14.2 `jobs`, §6 presentation |
| R28 | §9.2 grammar, §10 |
| R31, R32 | §10.1–10.4 language and postfix composition |
| R33 | §10.6 switch schemas |
| R34 | §9.11 units, math, regex |
| R35 | §9.8 layers and precedence |
| R36 | §9.9 components |
| R37 | §9.10 context |
| R38 | §9.3 adapter contract (registry), §9.3 format table |
| R39 | §9.12 domain registry |
| R40 | §8.2 process model, §5.3, §15.9 |
| R41 | §16.5 model tiers, NFR14 |
| R42 | §10.7 shell levels |
| R43 | §9.9 surface kinds, annex §4 |
| D29, D30 | §9.7 provider defaults, §10.6 schema sources, annex §5 |
| NFR1–NFR3, NFR11, NFR12 | §16 budgets, §11.2 rules |
| NFR4, NFR7 | §15.5 secrets, §13.7 fetch modes |
| NFR5, NFR6 | §16.3 footprint |
| NFR8, NFR9 | §8.2 process model, §18 CI |
| NFR10 | §12.4 validation, §17 invariants |
| NFR13 | §5.2 placement rule, §16.2 bench |
| NFR14 | §16.5 lite tier |
| NFR15 | §15.9 multi-user sessions |
| NFR16 | §16.4 support matrix |

### 21.2 Turn → what it contributed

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

### 21.3 Sections with no requirement behind them (spec-originated)

§11 coherence, §12.3 anchors, §12.4 validation, §12.5 commit sequence, §12.8 refusals, §14.3 error
taxonomy, §14.4 pagination, §15 security (except R21), §17 testing, §18 milestones, and (v0.2)
§9.8–9.12's mechanics (the layer-pair table, the recipe format, the switch-schema types), §10.3,
§10.8, §15.9. These are the gap list: the parts the conversation did not address and that a system
of this kind cannot do without.

## Appendix A — Where verification changed the design

Full evidence in `../02-research/verification-log.md`. Fifteen claims were corrected; five changed a
decision:

1. **Homebrew keeps only names locally** (V28) and **nixpkgs has no local descriptions at all**
   (V32) → the "50k-description seed" is withdrawn; descriptions become an explicit, timestamped
   fetch (D9, §13.7).
2. **`brew search --formulas` is not a valid flag** (V29) → the example command is fixed to
   `--formula --cask`, and the cache is preferred over a subprocess.
3. **The reranker is 1.1 GB fp32, jina base code is 162 MB quantised** (V22) → the earlier "450 MB
   total" budget was wrong; the reranker is optional (D11, NFR6).
4. **tantivy has no vector field** (V21) → the vector store is our own sidecar, with 1-bit codes
   and an exact scan (D13, §13.5).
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

