## Annex A — Definitions (glossary)

> **In brief** — *Concept:* one meaning per term: graph, node, cell, facet, tier, adapter, resolver, epoch, patch, snapshot, card, grant, component, broker, plane, toolchain, contract · *Basis:* the source used several words loosely; borrowed terms are marked with their origin (Nushell's cell path, Ansible's card) · *Stance:* "tier" is single-valued — the two other uses in the source were dropped · *Implementation:* definitions are the reference for ID citations and for matching code names to spec names · *Edges:* new rounds add terms (toolchain, plane, contract, slot); the glossary is kept in step with the chapters

Terms the source used loosely, fixed here. Where a term is borrowed, the source is named — it
matters for what the semantics are.

| Term | Definition |
|---|---|
| **Graph** | The whole addressable model. A tree whose nodes are reached through *mount resolvers*; not a copy of the filesystem, a lazily populated view over it. |
| **Node** | One position in the graph: an identity (cell path), a value, facets, provenance, and a liveness state. A node is the unit of reading, mutating and recalling. |
| **Value** | Pure data held by a node: null, bool, int, float, string, bytes, path, list, map, table, ref, opaque, routine, stream, error (§7.1). Values are serde-serialisable and carry no graph identity. |
| **Cell** | A node considered as a *slot* — something `set` can target. "Cell path" is the address of a cell. The term is Nushell's: `CellPath { members: Vec<PathMember> }`, with optional segments, casing control and source spans (V50). Borrowed from Nushell; the model is ours, because nu crates are neither embeddable nor stable (V16). |
| **Cell path** | A dotted address: `shell.fish.config.functions.greet`. Grammar in §7.2. |
| **Domain** | A top-level namespace with its own resolver: the registered root domains `sys`, `env`, `fs`, `bin`, `config`, `shell`, `pkg`, `comp`, `ctx`, `fn`, `jobs`, `dev`, `container`, `net` (§7.5, §7.12, §7.14), plus the engine meta-domains (`session`, `type`, `tool`, `capability`, `toolchain`, `intent`, `txn`, `chain`, `eng`). Extensible — §7.12. |
| **Facet** | Metadata attached to a node and addressed with `@`: `@value`, `@desc`, `@prev`, `@source`, `@tier`, `@hash`, `@writable`, `@secret`. Facets are first-class, not comments: the interpreter can branch on them and the JSON schema describes them. |
| **Tier** | The *provenance class* of content: **T0** system core, **T1** package-manager-owned, **T2** user/runtime. A property of a node, not a priority and not a search order. The transcript's "tier 1 on top of tier 0" (T5) is exactly this: additive provenance, not precedence. |
| **Endpoint** | One of several objects of the same kind on the machine — `shell.installed.fish`, `shell.installed.zsh`, `pkg.managers.brew`, `pkg.managers.nix`. `shell.default` and `pkg.default` are pointers to the endpoint the machine actually uses (R15). |
| **Adapter** | A per-format module with four jobs: sniff, parse, plan an edit, validate an edit (§7.3). "Codec" and "node adapter" in the transcript mean this. |
| **Mount resolver** | A trait that produces children for a path on demand: `trait MountResolver { fn children(&self, path: &[Segment]) -> Result<Vec<Node>> }`. Nothing below a resolver exists until asked for. |
| **Routine** | A callable node: a built-in function (`fn.*`), a captured binary (`bin.*`), or a codec-provided operation (`ops.list`). |
| **CommandProxy** | The generic wrapper for any binary found in `$PATH` (§7.3, D6): maps structured arguments to argv, pipes stdin, captures stdout into a value. |
| **Epoch** | A monotonically increasing counter owned by the daemon and bumped on every graph mutation. Every cached node records the epoch it was loaded at; every patch records the epoch it was planned in. |
| **Overlay** | In-memory pending writes layered over disk state. Reads see the overlay before disk, so a caller reads its own writes (R8). |
| **Patch** | A validated, not-yet-committed edit: target file, byte range, replacement bytes, the content hash it was computed against, and the resulting hash. |
| **Snapshot** | The content-addressed copy of a file taken immediately before a commit. History is snapshots plus re-application intents (D20). |
| **Entry** | One index record: an id (cell path + chunk), text to search (redacted), a content hash, and a vector under a named model namespace (§25). |
| **Card** | An `AnnotatedCandidate` — one recall result, self-sufficient enough that the reader can act on it without another call (R27). |
| **Recall** | The single discovery operation combining fuzzy, lexical and semantic retrieval, fused and annotated (§25). "Search" in the transcript means this. |
| **Seed** | A prebuilt index that ships with a release. It covers material *we* authored, not third-party corpora (D9). |
| **Grant** | The capability record of one agent: allowed roots, allowed operations, whether exec and network are allowed (§19.2). |
| **Managed file** | A file whose content is owned by something else — home-manager's symlink into `/nix/store`, a Homebrew keg, cfprefsd's plist, an `apt`-installed unit (§24.8). |
| **Language** | The scripting surface of §8: expressions, bindings, functions, control flow, pipelines over the graph. From v0.2 a first-class part of the product (C3), not a query shorthand. |
| **Layer** | One source of a configuration value in a precedence stack — `os_default`, `declaration`, `admin`, `package`, `user`, `env` (§7.8). A value's `@layers` facet shows the stack and which entry won. |
| **Component** | A named thing on the machine (a shell, a binary, a service) together with *every* surface it reads or writes — files, directories, configs, caches, completions, plists, variables — gathered under `comp.<name>` (§7.9). The consolidation is a view; nothing on disk moves. |
| **Session** | The execution context of one user: their mounts, overlay, queue, ctx, grants. In `machine` mode one worker process per user; on a personal machine the daemon is a session with one user. (§6.2) |
| **Broker** | The unprivileged machine-wide process that holds what is genuinely heavy and shareable — the embedding model(s), the tier-0 cache and index — and answers embed/rerank requests from session workers. (§6.2) |
| **Context (`ctx`)** | Per-user session state: `ctx.cwd`, `ctx.aliases`, `ctx.history` (§7.10). Shared by the TUI, the CLI and agents acting as that user, with attribution. |
| **Stream handle** | An opaque id for a lazy sequence of nodes; the endpoint pulls pages from it and applies value operators locally, so a large set is not materialised through the IPC boundary (§4.2). |
| **Plane** | One layer of the environment chain: `system`, `user-login`, `user-shell`, `program`, `daemon`, `agent`, `shell`, `session` (§10.1). A variable's value is a fact per plane, not one fact. |
| **Toolchain** | A named, ordered set of enablement layers — OS userland, package managers, the curated baseline, extension families — written `darwin-arm64-brew+nix-ext[data]` (§11.1–§11.2). |
| **Tool card** | The grounded description of one binary: summary, synopsis, options, env, files, exit codes, examples, dry-run, licence — each field with provenance and confidence (§11.4). |
| **Toolset** | The curated package set of a subdomain, split into `default` (installed whole on first need) and `optional` (§12.1). |
| **Contract** | The unit a frontend sends the daemon: envelope + nodes (§16.2). The intent plan is a contract. |
| **Intent** | A natural-language request compiled into a contract (§15.1). |
| **Slot** | A hole in a chain skeleton that the request leaves open; filled from the graph or offered as a candidate (§14.3). |
| **Result chain** | The daemon's reply: a tree shaped like the contract, per-node state, evidence, postconditions, undo handle (§16.8). |
| **Transaction (`txn`)** | The record linking intent, contract, jobs, commits, audit and journal entries (§15.9). |
| **Switch schema** | The typed description of a callable's arguments: name, type, arity, default, help text (§8.6). Derived from a recipe, parsed `--help`, or observed use; `@switches` on the node. |

Two uses of "tier" in the transcript not carried over: the language-maturity tiers of Turn 1 (a
evaluation table, not an architectural term), and the three-priority-tier ordering of package
managers. Both are dropped to keep this term single-valued.
