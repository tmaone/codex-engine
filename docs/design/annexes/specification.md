# Annexes — glossary, requirements, decisions, questions, traceability

*Reading edition — generated from `docs/implementation/spec/` by `tools/docs/build_design.py`. The normative source is the implementation spec; this is the same text grouped for a reader.*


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

## Annex B — Functional requirements

> **In brief** — *Concept:* the functional requirements: R1–R212, each with priority, the comment it came from and the section that answers it · *Basis:* every review round contributes rows; the register is the wording source · *Stance:* requirements are cited by ID in review; each row traces to a turn or a comment · *Implementation:* the table mirrors `docs/1-specification/01-analysis/requirements-register.md` · *Edges:* rows are added, rarely removed; superseded rows say so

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
| R2 [P0] | Any node is reachable by a cell path (§7.2). The address is stable within an epoch and is the same string in the TUI, the CLI, the MCP tool and the error message | binding T2 |
| R3 [P0] | Files are opaque until a field or element is requested; the first such request parses the whole document once and caches the parse under the file's content hash. A CSV supports `[i]`, `.col`, `[i].col`; a JSON file keeps key order as written | binding T2 |
| R10 [P0] | Nodes expose the facets of §7.4. A facet that cannot be computed for a kind returns null with `@desc` saying why, never an error that hides the value | binding T4 |
| R11 [P1] | When no authored description exists, `@desc` is generated from (domain, kind, type, source comments, adapter) — e.g. "config value: integer, 1–128, NGINX worker process count" — and marked `@desc_origin = "generated"`. Authored descriptions override and are marked `"authored"` | binding T4 |
| R4 [P0] | A node may be a routine and evaluate with arguments: `fn.math.add a b`, `dir.sort folder --by name`. Evaluation is a pure function of its arguments plus the epoch | binding T3 |
| R5 [P0] | A binary found in `$PATH` is addressable, invokable and wrappable: `bin.sort` evaluates with argv mapping and returns stdout as a value (lines by default, table where a codec exists) | binding T3/T5 |
| R29 [P2] | If a routine is missing and Nix is present, the resolver *may* offer ephemeral execution (`nix run nixpkgs#<tool> -- …`), marked `@ephemeral = true` and never cached as installed | adopted (V27, V31) |

### Mutation and history

| ID | The specification commits to | Status |
|---|---|---|
| R6 [P0] | A write resolves the specific block — a `set -gx PATH` statement, a `function` body, a TOML key, a plist key — replaces only that byte range, and leaves comments, whitespace and ordering untouched | binding T3 |
| R7 [P0] | Lazy loading of large config corpora (`/etc`, `~/.config`, `/usr/local/etc`, `/opt/homebrew/etc`) — nothing parsed before traversal | binding T3 |
| R8 [P0] | Reads are synchronous. A write is acknowledged before it is on disk (≤ 5 ms) and commits within a bounded delay (§24.7). After acknowledgement the writing client reads its own write | binding T4 |
| R9 [P1] | `@prev` returns the previous value of a cell (a ring of depth 8 in memory, spilled to the history file); `rollback` restores a value. Rollback is *re-application*, not byte reversion (D20) | binding T4 |
| R12 [P1] | Adding a binary to `$PATH` makes it addressable with no code. Adding a format means adding one adapter implementing the trait in §7.3; nothing else changes | binding T4 |
| R28 [P0] | The expression surface is the cell-path grammar plus the language of §8. (v0.1's "fixed verb set, no control flow" is superseded by R31 / D23) | binding T4, adopted shape |

### Discovery

| ID | The specification commits to | Status |
|---|---|---|
| R18 [P1] | `pkg.search "terminal file manager"` searches what is locally present — package names from manager metadata, descriptions when acquired, and the captured corpus (man one-liners, `--help` text) — and says which sources answered | binding T5 |
| R20 [P1] | Descriptions, doc comments and package summaries are indexed as text, in the user's language, retrievable by either client | binding T5 |
| R25 [P1] | Semantic retrieval is hybrid: fuzzy (nucleo) + BM25 (tantivy) + dense vectors (jina code family) fused by rank, optionally reranked (§25) | binding T6 |
| R27 [P0] | Both surfaces get the same cards: rank, match kind, cell path, tier, value preview, type, source location, description, available ops, invocation hint (§25.1) | binding T8 |
| R30 [P1] | The dense model is a jina code model, quantised, loaded lazily and unloaded when idle | binding T8 |

### Presentation

| ID | The specification commits to | Status |
|---|---|---|
| R17 [P1] | Completion and ghost hints over live cell paths and facet names; one view of system and package definitions | binding T5 |
| R19 [P0] | The agent surface covers resolve, children, recall, mutate, exec (§17.2) with structured output | binding T5 |
| R21 [P1] | Per-agent identity, grants and audit; one shared graph | binding T5 + spec |
| R23 [P2] | Jobs are nodes: cron schedule in six fields, `@last_run`, `@next_run`, `@status`, `@last_result`; body is a verb sequence | binding T6 (crate: V24) |
| R24 [P1] | TUI: viewport, inspector following the typed path, jobs/IO pane, status bar (host, shell, path, command, job, IO dispatch count, load) | binding T6 |
| R26 [P1] | Modern utilities are routable, not replaced: standard verbs map to `eza`/`bat`/`fd`/`rg`/`dust`/`duf`/`zoxide`/`atuin` when present, via a persistent provider table; `bin.sys.*` remains the raw binary | binding T6 |

### Added in v0.2 (review round 1)

| ID | The specification commits to | Source |
|---|---|---|
| R31 [P0] | The language is a first-class part of the product: expressions, `let`, `fn`, `if`, `for`, `while`, `match`, blocks, closures, imports (§8). User functions are nodes (`fn.user.*`), stored as source, visible to recall | C3 |
| R32 [P1] | Postfix application and `|>` are the same call: `v.name`, `v.name(args)` and `v |> name args` are interchangeable; composition order is whatever the author writes (§8.4) | C9 |
| R33 [P0] | Every callable exposes a typed switch schema (`@switches` + `@help`): name, type, arity, default, help string. Arguments are type-checked at call time. Tools with no recipe are usable without the user or agent ever reading `--help` (§8.6) | C10 |
| R34 [P0] | Math, units (size, duration, percent) and regex are first-class values with operators and builtins; regex is a value type with named captures (§7.11) | C11 |
| R35 [P0] | Every configuration value exposes its precedence stack: `@layers`, `@layer`, and sets derived from declarations such as `/etc/shells`. A write names the layer it targets (user by default) (§7.8) | C6 |
| R36 [P0] | Per-component consolidation: `comp.<name>` gathers binaries, configs, functions, completions, caches, man pages, plists and variables of one component, from wherever they live; `@component` on every member node (§7.9) | C7 (core idea) |
| R37 [P0] | Session context is first class: `ctx.cwd`, `ctx.aliases` (imports), `ctx.history`; relative paths resolve deterministically through them (§7.10) | C8 |
| R38 [P1] | Read coverage is a registry, not a list: JSON, JSONL, YAML, TOML, XML, plist (XML+binary), INI, dotenv, CSV/TSV at v0.2; an adapter can be added without touching the model. Write coverage stays as §7.3 | C12 |
| R39 [P2] | Domains are a registry and extensible: `dev.*` (toolchains, compilers) and `lib.*` (libraries, `@libs`) are the named phase-2 domains (§7.12) | C13 |
| R40 [P1] | One daemon per machine; sessions per user inside it; identity verified from the socket; no cross-user visibility (§6.2, §4.3) | C4 |
| R41 [P1] | Two model tiers — `full` (best available jina, unbounded) and `lite` (≤ 300 MB RAM): both indexed, selectable per user, the lite one the default on constrained machines (§I.5) | C14 |
| R42 [P2] | Shell compatibility by declared levels L0–L3 (§8.7): L0 typed invocation and value pipelines, L1 text pipelines, L2 redirection/globs, L3 POSIX-ish cases. Not a compliance claim | C3 |
| R43 [P1] | Each component surface carries a `surface_kind` (config, data, cache, state, history, completions, functions, man, plist, env); membership is not inferred from one directory | C15 + C7 |
| R44 [P0] | Three roles for every class-level tool — data, display, host; nothing is sidelined for lacking JSON, exclusion is a recorded decision (§7.7) | C16 |
| R45 [P0] | Host pane, relay mode: the program runs on its own pty with its own dimensions, rendered into a pane; keys, mouse and paste forwarded, resize propagated, exit status reported (§21.5) | C17 |
| R46 [P0] | Full-screen handover: terminal state (modes, alternate screen, cursor, mouse, title) restored after the tool exits or is killed — RAII guard plus signal paths (§21.5) | C17 |
| R47 [P0] | Zero-config multiplexing: `Tab` next pane, `Ctrl+arrows` / `Alt+hjkl` focus by direction, resize; typing and `Ctrl+C` pass through by default; no prefix key required (§21.3) | C18 |
| R48 [P1] | Contextual micro-panes from declarative triggers; built-in rules for new listeners, mount IO, copies, searches, git state, diffs; never take focus (§21.6) | C19 |
| R49 [P1] | Two bars — top: environment, bottom: activity — drawn from a segment registry where each segment declares source, refresh class and cost; layouts by width (§21.7) | C20 |
| R50 [P0] | One find modal: a single query across bins → configs → paths/files in three sections, `Tab` cycles sections, arrows browse, `Enter` dots and narrows, preview pane; `Ctrl+F` (§21.9) | C21 |
| R51 [P1] | Inline typed value editing from the modal — current value, type, allowed options, documentation — staged through the write gate, same calls the agent uses (§21.9) | C21 |
| R52 [P1] | Themes: semantic tokens, built-in palettes with attribution, user TOML themes, live switch, truecolor → 256 → 16 degradation (§21.8) | C22 |
| R53 [P1] | Operations carry progress: job rows and sheets (Finder-like) with byte/item totals or counters, cancel, completion toasts with undo (§21.11) | C22 |
| R54 [P1] | Quiet when idle: refresh classes per source, animation only while something runs, downgraded ticks, no focus stealing (§21.10) | C22 |
| R55 [P2] | Per-pane capability policy: pass through what the terminal can take (mouse, paste, focus, title, hyperlinks, clipboard), refuse what it cannot (graphics) and offer handover (§21.5) | C17 |
| R56 [P2] | Bars and triggers are user data: segments and rules are TOML, driven by cells or `codex-lang` (§21.6, §21.7) | C20 |
| R57 [P0] | Session journal: every REPL and agent interaction recorded as an ordered journal of steps — prompts, evals, calls, plans, refusals, commits, host runs, notes — intermediate steps kept (§22.1–§22.2) | C24 |
| R58 [P0] | One append-only file per session: fixed 8 KiB preamble (card) + one JSON record per line + footer index and digest; human-readable and grep-able (§22.3) | C25 |
| R59 [P0] | The card is self-sufficient: identity, dates, actors, cwd/project, counts, outcome, tags, topics, entities, mutations, summaries, outline with offsets, digests (§22.4) | C26 |
| R60 [P0] | Preamble-first query: filter cards (date, actor, location, tags, topics, counts, text), then load only the chosen sessions — never the contents to filter (§22.7) | C26 |
| R61 [P0] | Sessions are the fourth find section; `session.` namespaces; a session opens from the modal (§21.9, §22) | C27 |
| R62 [P1] | Derived `catalog.jsonl` appended at close; a SQLite/tantivy index is a rebuildable cache, never the source of truth (§22.3, §22.7) | C25 |
| R63 [P0] | Durability: async batched flush (≤ 250 ms or 64 KiB), fsync at commits and close, torn-tail recovery, `codex session check` verifies the digest (§22.5) | C25 |
| R64 [P0] | Redaction: `@secret` never written, shared scrubber for token-shaped strings, capture levels `full`/`meta`/`off`, `--private` sessions, export re-scrubs (§22.6) | C24 |
| R65 [P1] | Namespace-prefix completion in prompt and modal: `bi`→`bin.`, `pa`→`path.`, `confi`→`config.`, `ses`→`session.`, and the modal filters its rows to that context (§21.9) | C27 |
| R66 [P1] | `session.*` cells with facets (started, ended, steps, tags, topics, outcome, path) — the language, recall and the bars address sessions like anything else (§22.1) | C24 |
| R67 [P1] | Bars revised: bottom-left `state` → `dir` → `tree` → `dirsize` → `git`; bottom-right `procs` `queue` `fs` `pkg` `kernel` `session` `clock`; top `project` `shell` `toolchain` `host` + `alerts`; each segment declares `bar`, `zone`, `priority` (§21.7) | C28 |
| R68 [P1] | Tree segment: directory/file/link counts with distinct glyphs, one level from the graph's cached listing; recursive size on demand (§21.7) | C28 |
| R69 [P1] | ~~Glyph policy: monochrome Unicode/ASCII only — no icon fonts, no emoji~~ — **superseded by R86 / D55** | C30 |
| R70 [P1] | Border tokens (`widget`, `focus`, `modal`, `popup`, `notify`, `rule`) with `plain`/`single`/`rounded`/`double` presets; focus = frame weight + title glyph + accent (§21.13) | C31 |
| R71 [P1] | Submission echo: one dim line (`time · cwd · #step · duration · exit`) and output indented two spaces; `compact`/`full`/`off` (§21.15) | C29 |
| R72 [P1] | Metric widgets: attachable docked panes for cpu (total / per core), memory, disk IO, network, gpu, and scoped `procs`; `hist` / `gauge` / `list` views; stays visible until closed (§21.14) | C32 |
| R73 [P2] | `@hist` ring: 120 samples at 1 Hz per series, shared by widget, bars and language; not persisted, not journaled (§21.14.1) | C32 |
| R74 [P2] | Import sessions from other harnesses (Claude Code, Codex CLI, asciinema `.cast`) as read-only with `provenance` (§22.11) | C24 |
| R75 [P2] | `codex session list · show · find · check · gc · export · import` (§22.7) | C25 |
| R76 [P0] | Depth model: layers `bars` › `notify` › `modal` › `popup` › `dock` › `grid`; an open layer puts a scrim over everything below it; the bars are never dimmed or covered (§21.16.1–§21.16.2) | C33, C34 |
| R77 [P0] | Scrim recipe: foreground and background blended toward `theme.ui.bg` (α 0.55 modal, 0.35 popup/dock); 16-colour/`NO_COLOR` uses a theme dim set; SGR 2 never used for a scrim; optional `depth.edge` shadow off by default (§21.16.2) | C33 |
| R78 [P1] | Surface gradients: `bar`, `modal.header`, `focus.ring` tokens `{from, to, dir, max}`; chrome rows only; ΔE ≥ 8 and ≤ 40 cells or flat; no dithering; flat under 256 colours/`NO_COLOR` (§21.16.4) | C33 |
| R79 [P0] | Views and tab strip: `work`, `sessions`, `jobs`, `metrics` as tabs; active marked by fill + bold + `●` (never colour alone); `Alt+1…9`, `Ctrl+Tab`, `:work`, click; per-view state kept (§21.16.5) | C33 |
| R80 [P0] | Foreground job scrim: grid dimmed at `depth.job_alpha` (0.35) once a wait passes 100 ms; bars, prompt/echo pane and the job's own pane never dimmed; not modal (`Ctrl+C` still reaches the job) (§21.16.3) | C34 |
| R81 [P0] | Top-left rolling job indicator: root process plus a one-line summary of its children (`◆ build · ch 3 · node 38% · 12s`), 1 s class, only while a job is watched (§21.11) | C35 |
| R82 [P1] | Floating job pane with the attribute strip in the top-left border region; fields drop right-to-left; movable, resizable; `q` closes watching, not the job (§21.11) | C35 |
| R83 [P0] | Pointer: reporting `?1000h?1002h?1006h` only; click fires on release in the same region; one hit list by layer; click focuses/raises, backdrop click = modal action, drag moves/resizes, wheel scrolls (§21.17) | C36 |
| R84 [P0] | Pointer parity: every pointer action has a key equivalent; a hosted pane's events are forwarded while its program reports, else focus-only (§21.17) | C36 |
| R85 [P1] | Border families catalogue (`rounded` default, `round-heavy`, `double`, `plain`, `heavy`, `block`, `dashed`, `ascii`) with per-token defaults; `dashed` for previews and drop targets only (§21.13.1) | C37 |
| R86 [P0] | Glyph tiers `nerd` → `unicode` (default) → `ascii`, one meaning table with three forms; Nerd codepoints generated from the NF table at build time; `:glyphs test` confirms (§21.13, §21.18.2) | C38, C39 |
| R87 [P1] | Rounded default; fine ramps everywhere: `▏▎▍▌▋▊▉█` fills with `░` tracks, braille sparklines and braille spinner (§21.13.2, §21.14) | C38, C41 |
| R88 [P1] | Curated font set: 15 OFL/MIT families + `Symbols Nerd Font Mono`; unpatched faces shipped compressed; `codex fonts install/uninstall` on request only; NFM widths only (§21.18.1) | C39 |
| R89 [P1] | ~~Theme default set (9 variants)~~ — **superseded by R91 / D59** (25-theme curated set, §21.18.3) | C40 |
| R90 [P1] | Theme importers for other families; WCAG 2.2 AA clamp at import and derivation; `theme check` reports failing pairs; user TOML wins (§21.18.3) | C40 |
| R91 [P1] | Theme set: 25 curated ids (18 dark / 7 light; 6 classic dark, 5 neon, 4 minimal, 7 pastel-touching) chosen on an aesthetic rubric, MIT/Apache only, stars reported not ranked; `muted` derived to ≥ 4.5:1 (§21.18.3) | C42 |
| R92 [P1] | Glyph grammar: a glyph for every datum with a kind or state — timestamps, echo, logs, jobs, processes, session steps, git, results, trees, notifications — one glyph per meaning everywhere (§21.13.3) | C43 |
| R93 [P1] | Glyph safety: no emoji-presentation codepoints, no text-default pictographs that turn emoji, no ZWJ/VS16/keycaps/flags, one codepoint per glyph, EAW-ambiguous assumed narrow; `blocks` tier replaces braille when absent (§21.13.2) | C43 |
| R94 [P0] | Planes: `system`, `user-login` (GUI/session domain), `user-shell` (rc files), `program`, `daemon`, `agent`, `shell`, `session`, and `bin.<name>` definitions (§10.1) | C44, C45 |
| R95 [P0] | Precedence `system → user-login → user-shell → program → daemon → agent|shell → session`; five states (`inherited`, `added`, `amended`, `superseded`, `unset`) each with a source ref; launchd domain and shell shown as separate rows (§10.1–§10.2) | C44 |
| R96 [P0] | Any environment is selectable in the view — system, user, program, daemon, shell, each granted agent, session — to inspect and configure (§10.6) | C45 |
| R97 [P0] | Plane view: sidebar of planes + definitions, grouped tree main pane, state marks and previous plane on each row; `Tab`/↑↓/`Enter` flow (§10.6) | C46, C48 |
| R98 [P1] | Edit modal: centred, before ‖ after columns, `● unchanged` / `~ changed` / `✕ unset`, pick-list when the card has `@values`, validation, staged batch saved through the gate; undo/redo (§10.6) | C46, C48 |
| R99 [P0] | Writes: file plan (shell rc managed block, `environment.d`, codex config, agent profile) or consented API (`launchctl setenv` in the `gui/<uid>` domain, LaunchAgent plist); never `/etc`; effective at next `exec` (§10.4) | C45 |
| R100 [P0] | Env as cells: `env.<NAME>`, `env.<NAME>@<plane>`, `@chain`, `@doc`, `@type`, `@values`, `@secret` (§10.3) | C44 |
| R101 [P0] | Per-binary env definitions as discovery cards: curated seed, man ENVIRONMENT, `--help`, host-verified, runtime-observed, inferred; four tiers with the source on every entry (§10.5) | C47 |
| R102 [P1] | `bin.<name>.env.<VAR>` addressable with doc/default/values; "→ set" stages it into a chosen plane (§10.5) | C47 |
| R103 [P0] | Secrets: `@secret` masked everywhere (view, echo, journal, audit); reveal 10 s and audited; env not recommended as a vault (Keychain/libsecret at spawn) (§10.7) | C44 |
| R104 [P2] | Session plane `:let`/`:unlet`, ephemeral, recorded by name only in the session journal (§10.4, §10.7) | C45 |
| R105 [P0] | Licence policy: the licence is a column, never a filter; every candidate stays in the pool; non-permissive and unknown items are noted with their obligations and a mitigation; only bundled-distribution compatibility is hard (§3.3) | C49 |
| R106 [P0] | NL intent is a §8 verb: `?`, `:ask`, `intent.plan/run`; an intent is a cell (`intent.<id>`) registered before anything runs; not a chat, not the default | C50a |
| R107 [P0] | Pipeline: understand → ground → capabilities → plan → dry-run → confirm → execute → verify → report; feasibility is the first duty ("doable on this host by any means") | C50g |
| R108 [P0] | Grounding dictionary: selectors (recent, downloaded, photos, archive, by day, chunks) answered by the graph before any command; the enumeration is shown in the dry-run; date source and timezone are named; provenance is a disjunction of weak signals | C50b |
| R109 [P0] | Capability registry: verbs independent of tools; candidates carry switches/env/dry-run/undo/verify/licence; three-way resolution present / present-usage-unknown (learn) / absent (ensure) | C50c |
| R110 [P0] | Ensure: present tool → on-demand runner → package manager → cannot; dry-run simulation before install; install is a step with consent and uninstall | C50c |
| R111 [P0] | Typed plan: DAG steps with argv arrays, predicates, `dry_run`, `undo`, `idempotency_key`, `compensable`, `depends_on`, `on_fail`; no implicit shell; anchor + CAS re-validation at run | C50d |
| R112 [P0] | Dry-run is both: tool preview where one exists and the engine's own diff (authoritative); the confirmation shows counts, irreversibles, install cost | C50d |
| R113 [P0] | Undo per step and per plan (reverse DAG); `undo: null` forces confirmation; `compensable:false` named | C50d |
| R114 [P0] | Postconditions evaluated against the graph; verification against authoritative counts (library DB, jq -e + row totals, re-hashes); report states checks and assumptions | C50d |
| R115 [P0] | Ask/assume policy for ambiguity; `on_fail` is a fallback branch; ""if that fails, do that instead"" is a plan shape | C50h |
| R116 [P0] | Agent surface: `intent.plan/run/verify/report`, bounded structured evidence, grants decide; MCP ToolAnnotations published; same schema as the user path | C50e |
| R117 [P1] | Transaction `txn.<id>`: states, links intent/plan/jobs/commits/audit/session, `~undo` | C50h |
| R118 [P1] | The intent verb composes with §8 (`intent.plan("…")`), and the plan is a cell (`intent.<id>.plan`) | C50a |
| R119 [P0] | Toolchain model: named layers — system, package, baseline (curated floor), extension families; a toolchain is a cell `toolchain.<id>` with `@layers`, `@pkg`, `@tools`, `@capabilities`, `@ext`, `@lock` (§11.1) | C51 |
| R120 [P0] | Toolchain id grammar `platform[-arch][-distro]-pkgset[-ext[...]]`; canonical arch; `linux-musl`; docker containers are nested toolchains, not a distro (§11.2) | C51 |
| R121 [P1] | Toolchain id is stored as an event, not recomputed; `@lock` holds resolved versions separately (§11.2) | C51 |
| R122 [P0] | Baseline is a curated floor drawn from the tool catalogue; extensions are TOML families declaring `requires` and `provides` (§11.1, §11.3) | C51b |
| R123 [P1] | Capability providers across layers: `capability.<v>.<o>@providers` and `@toolchains` (§11.3) | C51b |
| R124 [P1] | Enabling an extension runs ensure steps, consent and lock; disabling does not uninstall (§11.3) | C51b |
| R125 [P0] | Grounding pipeline: discover → acquire → probe → extract → assert → annotate; a `tool.<bin>` card with the fixed fields (§11.4) | C52 |
| R126 [P0] | Per-field provenance and confidence (`documented`, `verified`, `observed`, `inferred`); deterministic extraction first (man, `--help`, completions, tldr, examples) (§11.4) | C52 |
| R127 [P1] | Artifact records + `toolchain gc` + `toolchain lock`: only program-installed artifacts are removed (§11.6) | C52b |
| R128 [P0] | Learning layer: system layer probed at first start; everything else grown on demand; cards invalidated by version/mtime and re-probed (§11.5) | C52c |
| R129 [P0] | Model is optional and bounded: parse sentence or propose a field; output is a source range sliced from the document; never composes a command (§11.5) | C52d |
| R130 [P1] | System cards carry the baseline they were measured on (BSD/GNU/BusyBox); a step is not reused across baselines; simulate modes and rootless managers recorded (§11.1, §11.3) | C51 |
| R131 [P1] | The toolchain is per uid and stored with the workspace; a session records the id and lock it ran under (§11.2, §11.6) | C51 |
| R132 [P0] | Attach to the native service manager: launchd on macOS, systemd on Linux, OpenRC on Alpine/Gentoo, foreground fallback; one binary (`codex daemon run`) and one verb set (`codex service …`) (§18.1–§18.2) | C53 |
| R133 [P0] | Operations install/load/start/status/stop/unload/uninstall/restart/upgrade mapped per manager with exact commands; `--print` shows them before running (§18.2) | C53b |
| R134 [P1] | Modern manager interfaces only (`bootstrap`/`bootout`, `systemctl --user`, `rc-update`); stop is a signal, unload removes; plist change = bootout+bootstrap (§18.2) | C53b |
| R135 [P0] | Supervision: `KeepAlive.SuccessfulExit=false` + throttle, `Restart=on-failure` + `WatchdogSec`, `supervise-daemon`; config/toolchain/index changes never restart the daemon (§18.4) | C53b |
| R136 [P1] | User scope default (LaunchAgent, systemd user unit, ~/.local state); system scope opt-in (`--system`); only the unit is written outside user dirs (§18.3) | C53c |
| R137 [P0] | Update protocol: prepare → drain (60 s default, quiesce with RETRY, checkpoint) → hand off (manager-owned socket or SCM_RIGHTS; notify-reload; write-through-rename) → verify (10 s ready, 5 s health) → commit/rollback, two generations kept (§18.5) | C53c |
| R138 [P0] | Client state never lives in daemon memory; reconnect via `session.resume(id, since)`; staged plans re-validated by plan anchor; client retry ≤ 30 s; one-line client notice (§18.5) | C53c |
| R139 [P0] | Updates never shadow the package manager: package-managed installs update through it; self-update only for self-installed generations; artifacts recorded (§18.5) | C53d |
| R140 [P1] | Job adoption after handoff by pid + txn id (output to journal files, not pipes); artifact accounting incl. old generations, units, caches; `uninstall --purge` (§18.5–§18.6) | C53c |
| R141 [P1] | `codex service status --json` object; status line as §21.7.2 | C53b |
| R142 [P0] | Daemon segment in the top bar centre: one line, priority-ordered states over this client's work (blocked, foreground, background, acquiring, queued, others busy, idle) (§21.7.2) | C54 |
| R143 [P1] | Daemon segment counts only our jobs; others appear as `queued (n other)`/`busy` when they delay us; glyph, colour roles, collapse at widths; click/d opens daemon view (§21.7.2) | C54 |
| R144 [P1] | Daemon segment rates: percent 4 Hz, spinner 10 Hz, wait 1 Hz, events otherwise; nothing redraws when idle (§21.7.2) | C54 |
| R145 [P0] | Motion system: what may animate (progress, user-caused transitions, new data); nothing animates at rest; tokens 0/80/120/200/300/600 ms; tick 100 ms (§21.19) | C55 |
| R146 [P1] | Differential rendering mandatory; governor freezes animation on slipped frames; WCAG 2.3.1 flash limits; no full-bar pulses (§21.19) | C55 |
| R147 [P1] | `motion = full | minimal | reduced` with automatic reduced under TERM=dumb/NO_COLOR/non-tty; animations deterministic on a virtual clock in tests (§21.19) | C55 |
| R148 [P0] | `dev` is a registered domain with subdomains (`dev.lang.<id>`, `dev.build`, `dev.db`, `dev.web`, `dev.data`, `dev.docs`, `dev.shell`, `dev.edit`, `dev.files.<type>`, `dev.lsp`, `dev.pkg`) (§12.1–§12.2) | C56 |
| R149 [P0] | Domain tree: domain → subdomain → toolset → extension; toolsets are TOML data with `default` and `optional` lists, same shape as an extension family (§12.1) | C56c |
| R150 [P0] | First-need rule: OS development baseline first (xcode-select / build-essential / @c-development / base-devel / build-base / devel_basis), then the whole default toolset of the subdomain; optionals never unprompted (§12.3) | C56 |
| R151 [P0] | Tiers: core (cc, make, python3, shell, git, pkgconf via the OS baseline), preferred (rust, go, node/ts, sql clients), optional (java, c#, ruby, php, swift, kotlin, dart, r, julia, …) (§12.3) | C56 |
| R152 [P1] | Language subdomains carry a fixed toolchain row (compiler, build, package manager, lint, format, LSP, version manager) and the default package manager per ecosystem (uv, pnpm, cargo, go, …) (§12.4) | C56 |
| R153 [P1] | PEP 668: detect `EXTERNALLY-MANAGED`, never delete; answer `uv venv`/`uv run` or `python3 -m venv` (§12.4) | C56 |
| R154 [P1] | `dev.web` default set: html/css tooling, nginx as the de-facto server; `dev.shell`: shellcheck/shfmt; `dev.docs`: markdown tools; `dev.data`: jupyter tooling (§12.9) | C56b |
| R155 [P1] | `dev.lsp` records installed servers and their commands; first-party/third-party and licence per language (§12.4) | C56e |
| R156 [P1] | `dev.edit.user` (editors) vs `dev.edit.agent` (non-interactive transforms with dry-run + undo); agent path never requires an editor (§12.8) | C57c |
| R157 [P0] | Coverage rule: default sets ≥ 60% of the declared population, catalogue + optionals ≥ 90%; defaults are CLI < 100 MB, permissive, no daemon/login (§12.3, §12.9) | C56c |
| R158 [P0] | `fs` owns bytes; `dev.files.<type>` owns structure as a view over the fs node, offered only when its toolset is enabled; five-line boundary rule (§12.5) | C57 |
| R159 [P0] | `container` is a root domain: runtimes, images, ps, compose, build, limits; its operations go through the write gate (§12.7) | C57b |
| R160 [P1] | `dev.db` first query installs the whole default set (sqlite3, postgres client, duckdb); mysql/redis/mongo are optionals (§12.6) | C57d |
| R161 [P0] | File-type universe: IANA, shared-mime-info, macOS UTIs, libmagic, mime.types tables, mime-db, linguist merged into one `type.<mime>` record with provenance per field (§13.2) | C58 |
| R162 [P0] | Mergebility: union of extension tables with collisions kept; gaps covered by our own rules (Dockerfile by filename, `.db-wal` by magic `377f0682`, Parquet by magic `PAR1`) (§13.2–§13.3) | C58 |
| R163 [P0] | Recognition order magic → UTI/OS type → extension → unknown; each match records its source and confidence; disagreement reported; unknown stays `application/octet-stream` + observed magic (§13.3) | C58 |
| R164 [P1] | `type."<path>"` cell `{mime, uti, language, confidence, by}`; `type.<mime>` joins to language, `dev.files.<type>` view, tools and capabilities (§13.4) | C58 |
| R165 [P0] | Package catalogues ingested per manager: Homebrew formula/cask JSON, nixpkgs meta, Debian Packages/Sources, Arch sync db + AUR, Alpine APKINDEX, Fedora repodata, openSUSE, Gentoo → `pkg.<mgr>.catalog.<name>` with fixed fields (§13.5) | C59b |
| R166 [P0] | Each catalogue record carries provenance, manager, version, summary, description, homepage, licence[], deps[], main_program, files?, deprecated, popularity{}, categories[], tags[] (§13.5) | C59b |
| R167 [P0] | Popularity as a dated, sourced field, normalised within its ecosystem; caveats recorded (brew counts operations, popcon lags, pkgstats opt-in, nix none) (§13.6) | C59c |
| R168 [P0] | Candidate ranking for a capability: fit 0.45, popularity 0.20, maintenance 0.15, licence 0.10, size 0.10; pros/cons shown in the plan; the user need not know the tool exists (§13.6) | C59c |
| R169 [P1] | Classification: each catalogue package annotated with intent categories from the capability vocabulary, specialisation path, evidence kept (§13.7) | C59c |
| R170 [P0] | Nix as declarative resource when present: meta (description, longDescription, licence, mainProgram, outputs, position), `nix eval` sweep as a background job (14.5 s warm), nix-index lazily, options (NixOS/HM/darwin) as config knowledge with a module parser step (§13.8) | C60 |
| R171 [P0] | ~~Nix counter-offer (Determinate receipt + uninstall)~~ — **superseded by R178** (upstream `NixOS/nix-installer`, §13.8) | C60 |
| R172 [P0] | Execution contract between frontends and the daemon: envelope with fixed fields (`id`, `idem_key`, `from`, `on_behalf_of`, `session`, `mode`, `priority`, `deadline`, `wait`, `nodes`, `postconditions`, `rollback`, `satisfiable`, `report`, `secrets`, `annotations`) (§16.2) | C61 |
| R173 [P0] | Modes: `dry-run` · `check` · `apply` × `silent` · `report` · `verbose`; `wait`: `return` · `stream` · `detach`; `schedule` for later (§16.2, §16.5) | C61d |
| R174 [P1] | The client resolves and previews; the daemon arbitrates, executes and records (§16.1) | C61 |
| R175 [P0] | Arbitration: priority classes, write-set leases with TTL, conflict → `queued (blocked by id)`, dedupe on `idem_key`, re-validation (stale), cancellation; presentation fields `blocking_key`, `holder`, `lease_remaining`, `queue_position` (§16.6) | C61b |
| R176 [P0] | Node kinds: `cell`, `tool`, `expr`, `contract` (nested), `condition`, `iterate`, `parallel`, `sequence`, `wait`, `assert`, `report`, `ask`; shared attributes (`id`, `when`, `timeout`, `retries`, `on_fail`, `depends_on`, `evidence`, `postcondition`, `undo`) (§16.3) | C61c |
| R177 [P0] | Result chain: same shape as contract, per-node `state` incl. `uncertain`, `out`, `evidence`, `attempts`, `duration_ms`, `error`, `postcondition`, `undo`, `stdout` when verbose; `child_chains`; streamed when `wait:stream` (§16.8) | C61c |
| R178 [P1] | Nix: upstream NixOS installer (receipted nix-installer preferred, scripted = manual undo); existing install detected, never touched; home-manager/nix-darwin options ingested with `writes[]` (file/default/command/plist) when present; nix-darwin owns Nix when `nix.enable` (§13.8) | C62 |
| R179 [P0] | Top-down grounding: sentence → chain skeleton with slots; kinds (`enum`, `path`, `glob`, `type`, `date`, `filter`, `number/math`, `tool`, `lang`, `chain`, `condition`, `env`, `arg/switch`, `choice`) (§14.2–§14.3) | C63 |
| R180 [P0] | Constraints: specificity per op, deny sets for paths (`/bin`, `/usr/bin`, `/etc`, …), inheritance union from the graph (`TERM`, `ENV`, proxies), uniqueness over parse ∧ type ∧ safety ∧ domain with provenance ≠ inferred and read-only effect (§14.4) | C63 |
| R181 [P0] | Slot UI: ghost text (Enter never accepts it), popup with ≤5 candidates and counter, nested slots, dry-run preview, `Esc` steps back, `?` escape hatch, `Ctrl+E` raw (§14.5) | C63 |
| R182 [P1] | Candidate index from the graph (fs, ctx.history, type.*, capability providers, catalogues, planes, tool cards); pure and cached; ranked `match × provenance × context × fit` (§14.6) | C63 |
| R183 [P1] | Never resolve a denied path, never fill from a catalogue without showing the ensure step, never pick silently between two, never treat grammar as a slot (§14.4, §14.8) | C63 |
| R184 [P0] | `net` root domain: interfaces, links, routes, dns, listeners, conns, proc, proxy, firewall, neigh/dhcp, wifi, host, addr.public (opt-in), probe, reconfig writes; privileges declared; partial cells marked (§14.7, §7.5) | C64 |
| R185 [P1] | Linux sources without JSON (`ss`, `nmcli`; `ip -j route` JSON with text fallback); macOS: lsof primary (netstat has no TCP table on 27.3), `airport -I` absent, SPAirPortDataType off the prompt path (§14.7) | C64 |
| R186 [P0] | Intermediate response: `resolved[]`, `alternatives[]`, `open_slots[]`, `partial`, `next[]`, stable per graph epoch; nothing executed; no open slot filled by the daemon (§16.12) | C66 |
| R187 [P0] | Detached dispatch: `wait: detach` returns `contract_id`; jobs belong to the daemon; exit/reconnect never kills or re-sends; `contract.watch(id, since)` resumes (§16.12) | C65 |
| R188 [P1] | Flag parsing at index time: one-off background pass over installed binaries per toolchain; re-index on install; cards reused (§11.4) | C70 |
| R189 [P1] | Build-time seeding may use capable models (8–12 GB budget) and container images of the main distro families to read their indexes natively (§13.1) | C73 |
| R190 [P1] | Seeds carry curated default sets and extension families; runtime refresh is a delta (§13.1) | C73 |
| R191 [P0] | `sys` root domain: os, kernel, hw (cpu/mem/gpu), displays, storage, volumes, usb, pci, fonts, extensions/kexts, power, thermals, nvram, locale/tz; same shape on both platforms; expensive sources cached with TTL and `@stale` (§7.13) | C75 |
| R192 [P1] | `config.defaults.<domain>.<key>` on macOS: read `defaults export`, write `defaults write`, managed domains read-only, provenance `defaults` vs `file` (§7.13, §10.4) | C72 |
| R193 [P0] | Agent token and grants persist across daemon restart, upgrade, lost connection and client restart; handshake is not repeated on reconnect; re-auth only on unknown/expired/revoked token (§19.2) | C77 |
| R194 [P1] | Three-way rollback: revert our change across the file and keep edits made by others since; conflict on the same hunk → `E_CONFLICT` with the hunk shown (§24.6) | C81 |
| R195 [P0] | nixpkgs is the base catalogue: full attr seed per pinned rev, per-platform mask, refresh on rev change; native overlay for gaps; Repology id as a join hint, not a key (§13.8) | Q93 |
| R196 [P1] | Model stack in three tiers (200 MB / 700 MB / 1.5 GB), models as own ONNX entries where fastembed lacks them; seed embeddings are build-time (§25.6) | V278–V285 |
| R197 [P1] | Build-time classification via fine-tune or embedding-kNN over a labelled seed, not zero-shot (§13.7) | V284 |
| R198 [P0] | `sys` is the root domain; the tree is one taxonomy across macOS and Linux — same id, same shape, platform-only cells marked, missing attributes `unknown` with `@why` (§7.14) | C82 |
| R199 [P0] | `sys` is populated at initialisation: an identity/static snapshot pass, then watchers/pollers for the dynamic half (power, thermals, load, mounts, interfaces) (§7.14) | C82 |
| R200 [P1] | Names are the nouns of the machine, not of the tools; platform extras live in `@extra`; `sys.capabilities` and other derived cells are declared (§7.14 rule 2, 6) | C82 |
| R201 [P1] | Extensions attach below a `sys` branch; renaming or moving a published id is a breaking change with a decision (§7.14 rule 4, 5) | C82 |
| R202 [P1] | The document is organised in four parts (conception, architecture, system end to end, implementation and algorithms) plus Annexes A–K; nothing is dropped in the edition move (Annex G.4) | C83 |
| R203 [P1] | Core-function elaboration: the core-ideas chapter (§5), the twelve-stage chain walk (§20.1), the semantics/fusion/model pipeline (§26), chain synthesis and resolution algorithms (§27), the scheduler (§28), implementation notes (§29) | C84 |
| R204 [P1] | The `sys` leaf list is Annex L (~90 leaves, ~150 cells, ceiling 200); §7.14 names are the published ids, the mapping is in L.5 (§7.14, Annex L) | Q94 |
| R205 [P1] | `recall` reports calibrated score bands (strong ≥0.8, plausible 0.5–0.8, weak <0.5); capability labels are retrieved, reranked and schema-checked before a node exists (§26.13) | C86 |
| R206 [P0] | The parser slices slot values from spans; a value is traceable to characters (§27.15 item 1) | C86 |
| R207 [P0] | A `PlanKey` (intent, normalised slots, card versions) + graph anchor gates a cache hit; mismatch re-grounds (§27.15 item 4) | C86 |
| R208 [P1] | Ambiguity taxonomy with a policy per class (referential, lexical, scope, temporal, tool-choice, value, intent) (§27.15 item 6) | C86 |
| R209 [P0] | Multi-witness verification for destructive actions and a no-undeclared-effects check (§27.15 item 7) | C86 |
| R210 [P1] | Provenance export: PROV-O mapping and OpenLineage RunEvent facets per transaction (§27.15 item 9) | C86 |
| R211 [P1] | Cost model per step with critical path and a pre-confirm budget; `assumed[]` structured (§27.15 item 5) | C86 |
| R212 [P1] | Slot aliases with provenance, order exact → normalised → alias → prefix → fuzzy → embedding → ask (§26, §27.4) | C86 |
| R213 [P0] | Write gate: never-unlinked sidecar lock; `openat(O_CREAT\|O_EXCL\|O_NOFOLLOW)` temp; Linux fchmod-before-ACL; macOS protected-xattr skip; `F_BARRIERFSYNC` temp + `F_FULLFSYNC` parent; post-rename mismatch never auto-restores (§24.5) | C87-1 |
| R214 [P0] | Three-way rollback uses post-commit ancestor bytes, passes `W1–W7`, and runs §24.5 steps 1–9 (§24.6) | C87-1 |
| R215 [P0] | Dirty overlay entries are isolated per writer; synchronous `committed` is the default single-cell reply; `own_writes` is inserted before `renameat` with a 2 s TTL (§9.2–§9.3, §24.2) | C87-2 |
| R216 [P0] | Path containment is descriptor-anchored (`openat`/`openat2`); deny sets and leases key on `(dev, ino)` + case-folded NFC parent; nested-network-FS `flock` fails closed `E_UNSAFE_PATH` (§19.3, §14.4, §28.2) | C87-3, C87-37 |
| R217 [P0] | Agent `exec` grants bind to typed capability profiles with flag allowlists and path-contained arguments; subprocesses run under an OS sandbox; `codex-elevated` has no `file-replace` and never connects to a user socket (§17.2, §19.2, §19.7) | C87-4 |
| R218 [P0] | One `codex-redact` `SecretScrubber` runs before every index chunk, journal record, snapshot and audit line; `@secret` handles are delivered by fd, never argv; state/cache roots are 0700 and files 0600 (§19.5, §29.2) | C87-5 |
| R219 [P0] | Dry-run is the engine's pure diff: `mv`, `cp`, `rm`, `fdupes`, `jdupes` carry `dry_run: null`; `iterate` writes per-item compensation entries; every op has a `CompensationClass` (§15.5, §24.6, §27.5) | C87-6 |
| R220 [P0] | Daemon upgrades: macOS `kickstart -k` under `launchd`; fd handoff held until HEALTHY; jobs behind `codex job-shim`; `state.db` snapshot + expand-and-contract migration (§18.5, §28.4) | C87-7, C87-8 |
| R221 [P0] | One `ResourceCoordinator`: canonical `ResourceKey`s, atomic ordered lease acquisition, RAII guards, fencing tokens; clocks per security/awake semantics (§16.6, §28.2, §28.4) | C87-9 |
| R222 [P0] | Index-time `--help` probes only T0/T1 binaries in a no-net sandbox; completions parsed statically; `dry_run` flags need `documented`/`verified` provenance (§11.4–§11.5, §27.5) | C87-10 |
| R223 [P0] | PTY relay has separate reader/writer tasks with bounded atomic frames; OSC 8 re-emitted only from validated structs; all non-hosted TUI text passes a C0/C1/Bidi sanitizer; `mode: auto` never silently escalates (§19.1, §21.5, §7.7) | C87-11 |
| R224 [P0] | Vector store segments are immutable and swapped atomically; delta lives in an in-memory/WAL buffer; mmapped files are never mutated (§25.5) | C87-12 |
| R225 [P0] | Watchers are demand-driven parent-directory watches with a Linux budget and overflow rescan; no recursive `$HOME` watch (§9.3) | C87-13 |
| R226 [P0] | `PlanKey` includes `(uid, grant_digest, cwd, aliases_digest, toolchain_id, temporal_bucket)` and re-validates a scoped `GraphAnchor`; cursors key per directory (§27.10, §17.4) | C87-14 |
| R227 [P0] | RRF scores are calibrated to `p_relevant` before `0.8/0.5` bands; interactive rerank shortlist K=8; NFR6 ≤ 400 MB; §26.10 uses Annex I.2 (§26.4, §26.13) | C87-15 |
| R228 [P0] | `Epoch { t0, user }`; §21.7.2 shows no other-user counts; StreamHandles capped 16/client; `codex-lang` enforces `EvalBudget` (§4.2, §8.8, §9.2, §21.7.2) | C87-16 |
| R229 [P0] | One `Contract<Skeleton\|Resolved\|Anchored>` ADT; node kind separate from capability; four-class priority enum; one `ErrorCode` enum with class mapping; complete MCP manifest (§15.5, §16.2–§16.3, §17.2–§17.3, §27.1) | C87-19 |
| R230 [P0] | §24A file gate and §24B resource/API gate share one envelope; `container`, `defaults`, `launchctl`, `net`, `pkg` and `dev.edit.agent` route through §24B (§12.7, §24.9) | C87-20 |
| R231 [P0] | Two binaries (`codex` multicall + `codex-elevated`), one workspace manifest, `config.toml` everywhere, short runtime socket, cache/state split (§6.1, §6.3, §29.1–§29.2) | C87-23 |
| R232 [P0] | Four isolated execution planes; detached commit actors; 256-frame subscriber queues; ArcSwap read paths (§29.4) | C87-24 |
| R233 [P1] | macOS TCC: `E_TCC_DENIED`, `codex doctor --tcc`, signed `.app` bundle for the LaunchAgent; cgroup-v2 limits read as `sys.memory.effective_limit_bytes` (§18.3, §7.14) | C87-34, C87-35 |
| R234 [P1] | `eng.metrics.*` read-only telemetry cells; built-in enabler verbs (`sys.diff`, `session~extract-chain`, `chain.check_portability`, `comp@doctor`, `contract.compare`, `txn~bundle`) (§21.14, §7.8) | C87-32, C87-33 |
| R235 [P0] | Runtime memory tiers are soft: `slim` 400–700 MB, `standard` 2.0–2.5 GB, `max` 4–5 GB including a local LLM; degrade order, `model.degraded`, no hard gate (§26.8, §30.6, Annex I.6) | round 15 D134 |
| R236 [P0] | Model and asset store is content-addressed under the app cache dirs with a manifest (id, revision, sha256, quant, dims, licence, source, runtime, params), atomic writes and verification before load (§30.2–§30.4) | round 15 D135 |
| R237 [P0] | The engine owns the runtime: `ort` for embed/rerank/classify and llama.cpp (or ORT GenAI) for the LLM, no package manager, no external daemon, no Python at runtime (§30.1, §30.5) | round 15 D135, D140 |
| R238 [P0] | Parameter registry and embedding-contract version: model revision, dim, pooling, normalisation, prefixes, chunking recorded; index swap blue-green (§30.7, §26.6) | round 15 D135 |
| R239 [P0] | LLM output is grammar/JSON-Schema constrained, semantically validated, repaired deterministically; the LLM never composes argv; every call is journalled with model id, revision, params and digest (§30.5, §30.9) | round 15 D136 |
| R240 [P1] | Asset lifecycle verbs `ensure`, `status`, `ls`, `verify`, `update`, `upgrade`, `gc`, `remove`, `export`, `import`, with pins and N-1 rollback (§30.8) | round 15 D135 |
| R241 [P0] | Learning captures signals (accept, edit, undo, re-run, clarification, correction) from the journal, with explicit consent and redaction before storage (§31.2) | round 15 D137 |
| R242 [P0] | Four learned stores — preferences, cases, recipes, calibrated statistics — each scoped, versioned, provenance-tagged and inspectable (§31.3) | round 15 D137, D138 |
| R243 [P1] | Case retrieval, procedural recipe distillation and contextual-bandit ranking with calibrated scores feed grounding, recall, chain synthesis and scheduling (§31.4–§31.5, §31.7) | round 15 D137 |
| R244 [P1] | Optional LoRA adapters are trained offline, opt-in, eval-gated, never auto-merged, and tracked as derived artifacts with deletion lineage (§31.6) | round 15 D139 |
| R245 [P0] | `learn` can be turned off, inspected (`codex learn show`), exported and deleted with tombstones and receipts; deletion propagates to derived artifacts (§31.8) | round 15 D138 |
| R246 [P0] | Learning is eval-gated: shadow/counterfactual replay, rollback on regression, and untrusted tool output never writes preferences without confirmation or multi-signal corroboration (§31.9) | round 15 D137, D139 |
| R247 [P1] | Memory governor admission control: estimate weights + arenas + KV cache before load; emit `model.degraded`; `eng.metrics.models` reports usage vs target (§30.6) | round 15 D134 |
| R248 [P1] | `max` may be the default tier when NL fidelity warrants; switching tier never re-downloads or re-embeds silently — the embedding contract decides (§30.7, D134) | round 15 D134 |
| R264 [P0] | Call-style invariance: `copy(a, b)`, `a |> copy(b)` and statement-start `copy a b` parse to one `CallExpr` (§8.2, §8.4 rule 6) | R-LANG-5 |
| R265 [P0] | Type-directed completion: the expected type at an argument position is the union of the active methods' parameter kinds; `Method(argpos)` slot kind (§8.6, §14.3, §14.5) | R-LANG-1 |
| R266 [P0] | Generic verbs carry `@methods`: signature → backend → undo class → unit → cost → returns; `@switches` is the one-row case (§8.6, §8.9) | R-LANG-2 |
| R267 [P0] | Dispatch: arity, applicability over the kind lattice, Julia-style specificity; ambiguity → unbound/popup/`alternatives[]`; never first-defined; `E_NO_SUCH_METHOD`; method id recorded on the node (§8.9) | R-LANG-2 |
| R268 [P0] | Namespace elevation: explicit path → prelude → contextual (listed, not guessed) → capability lookup; resolution records the tier; `E_NO_SUCH_VERB` with nearest three (§8.10) | R-LANG-3 |
| R269 [P1] | Shadowing: a mounted method may shadow a prelude verb after one confirmation, recorded in `lang.shadowing`; prelude is read-only (`lang.prelude`) (§8.10) | D-4 |
| R270 [P0] | One canonical `Query<T>{root, predicates[], projection, …}`; all selector spellings converge to it and are tested identical (§8.11) | R-LANG-4, R-LANG-7 |
| R271 [P0] | Single-quoted `'…'` is a glob/selector literal; double-quoted `"…"` is a `Str`, a selector only in selector position (§8.11) | D-3 |
| R272 [P1] | A `Query` is the value a selector slot holds; time phrases are made absolute and echoed in the dry-run (§8.11) | R-LANG-4 |
| R273 [P0] | Environment overlays: a `node` plane between `session` and `program`, immutable for its node, inherited by its sub-DAG only; `ENV=val` args, `[ENV=val]`, `[ENV]`, `@env(…)` (§8.12, §10.1) | R-LANG-6 |
| R274 [P0] | An uppercase binding is an env binding only where the callable has an env card; validated against the card; secrets become handles; txn records names (§8.12) | D-6 |
| R275 [P1] | `job[…].dispatch` projects only the listed variables; `pkg[VAR]` offers the effective value; `pkg[TMPDIR=…]` requires a dir (§8.12) | D-7 |
| R276 [P1] | `fn files.markdowns(…)` defines `fn.files.markdowns` and overlays it on the path; `export fn` → `~/.config/codex/fn/files/markdowns.codex`; built-ins never edited (§8.13) | R-LANG-8 |
| R277 [P1] | Mounted functions carry no ambient authority; unannotated params are `Any` (untyped in completion); recursion bounded (§8.13) | R-LANG-8 |
| R278 [P1] | `Builder` value for fluent chains: member-first `.segment`, immutable, no open handle, not serialisable (§8.13) | D-8 |
| R279 [P1] | Units: decimal and binary size units, duration units, `Percent`; dimensional arithmetic table; cross-dimension `E_TYPE` (§8.14) | R-LANG-9 |
| R280 [P1] | Vector operations: scalar broadcast over `List`/column, pairwise equal lengths, aggregates; `E_SHAPE` on mismatch; no rank > 2 (§8.14) | R-LANG-9 |
| R281 [P1] | Hard boundary restated: no classes/inheritance/operator overloading/FFI/sockets/dynamic import/ambient I/O; budgets apply (§8.8, §8.14) | R-LANG-9 |
| R282 [P1] | `job(callable, [env], …)` constructor and `.dispatch()` returning a job handle; `jobs.*` stays the read side (§8.12) | D-7 |
| R283 [P1] | Alias constructors as data (`lang.aliases`): `files`, `list`, `data`, `process.env`, `pkg`, `job`; existing domain paths unchanged (§8.10, Annex S.2) | D-1 |
| R284 [P1] | Lambda expressions `x => expr` / `(a, b) => expr` in expressions (§8.2) | D-5 |
| R285 [P1] | `~` action names are a closed set (`verify`, `on_fail`, `dry_run`, `undo`); an unknown name is a parse error (§8.2, §16.3) | D-5 |
| R286 [P0] | Method-table ambiguities are detected at load time (`codex lang check`) and at call time; the diagnostic names the missing tie-breaker; definition order never matters (Julia's rule) (§8.9) | V313–V314 |
| R287 [P1] | No `where` clauses, no diagonal rule, no invariance: a kind is the union of its subtypes; a union beats a supertype, crossing unions are ambiguous; signatures with non-comparable kinds pass the load-time scan (§8.9) | V315 |
| R288 [P1] | The method table carries an epoch recorded on the contract node (`table_epoch`); the built-in table is structurally immutable — redefining a prelude method is refused at definition (§8.9, §16.2) | V316–V317 |
| R289 [P0] | Elevation is a six-tier total order: T0 alias (reserved) → T1 qualifier → T2 cell at path → T3 mounted method (session > user > exported; duplicate = parse error; prelude shadow needs one confirmation, both candidates shown) → T4 prelude + contextual → T5 capability (§8.10) | V318 |
| R290 [P0] | One glob dialect: `**` recurses, `*` does not cross `/`, `?`/`[]` stay, `\` escapes, no match = empty set; regex only by explicit constructor (§8.11) | V320–V321 |
| R291 [P0] | `type ==` is the entry kind; `mime ==` is content type (expensive, cached from §13.2); `files("md")` is the cheap extension form matching files (directories only with `include_dirs`) (§8.11) | V322 |
| R292 [P0] | `@unset(NAME)` applied last and `@clear`; precedence node overlay < dispatch args < job declared env; a job's environment is fixed at dispatch and never re-resolved (§8.12) | V323–V324 |
| R293 [P1] | `job(…)` is a pure value; `.dispatch()` returns `Handle{id, unit, submitted_at}` with `status`, `wait`, `cancel`, `logs`; re-dispatch = new handle, old kept (§8.12) | V325 |
| R294 [P1] | A builder's equality and serialisation key is its canonical AST; captured env values and glob literals are data in the node, never closures (§8.13) | V326 |
| R295 [P1] | Expected-type completion dispatches on the static kind of the receiver; a member valid only for a runtime subtype is never offered (§8.13, §14.5) | V327 |
| R296 [P0] | The decoder engine is pinned: `llama-cpp-2 =0.1.161` (features `common`, `metal`, `llguidance`; `+openmp` on Linux hosts) with `llguidance 1.11.0` / `toktrie 1.11.0`; the grammar asset is the Contract JSON Schema compiled per turn and cached by `schema_hash`; `maxLength`/`pattern` are grammar-enforced and the semantic validator stays as defence (§30.5) | 2-R33 |
| R297 [P0] | The runtime profile: `n_ctx` 8192 extraction / 4096 runtime, 4 threads, `n_batch` 4096, default `n_ubatch`, flash attention auto, KV f16, mmap on, mlock off, `-ngl 99`, one `LlamaContext` per process reused (§30.7) | 2-R37 |
| R298 [P0] | Prefix state reuse by `state_seq_get`/`state_seq_set` on the one long-lived context is mandatory on the runtime path; the state is cached with `state_seq_save_file` keyed by prefix hash + KV type + `n_ctx`; `kv_cache_seq_rm` is not usable on the Qwen3.5 hybrid (§30.7, NFR82) | 2-R37 |
| R299 [P0] | A `ProgramCard` is thirteen field records plus `undocumented_candidates[]`, each an envelope `{value, provenance}` with `record_id` = sha256 of `{field, depends_on, versions, value}` and an append-only `provenance.jsonl`; the schema is additive within 1.x (§32.7) | 23 §3 |
| R300 [P0] | Stages 0–6 (discovery → doc bundle → deterministic parsers → model pass on residue → merge/adjudicate → gates → graph materialisation); missing doc = coverage-absent, bad meta = quarantine + log, rejected field = last accepted value or `pending` (§32.7) | 23 §4 |
| R301 [P0] | Stage 5 applies gates G1–G8 (name in the decoded full document, dash retained, label kebab-case/unique, kind in enum, no invented subcommand, required fields, provenance, description contract); every rejection is logged with its gate (§32.7) | 23, stage-5 gates |
| R302 [P0] | The model fills residue only; option names are never model-only; the closed-world gate runs over the decoded, roff-unescaped full document; whitespace bounded ≤ 8; documents over 12,000 characters chunked at 6,000; fill flag; truncation doubles the cap once (§32.7) | V310, V312 |
| R303 [P0] | Confidence is `{score, bucket, basis[], calibration, profile}` with the score authoritative and the bucket read from it, calibrated per platform and field class (§32.9) | 2-R31 |
| R304 [P0] | `description` is the expanded extractive floor, span-exact, filled to `min(target, available_words)` and flagged `short_of_target`; `description_synth` exists on every card but is populated only where grounded (available ≥ 400 words, mean sentence support ≥ 0.5) and passes the sentence-support gate (§32.3, §32.4) | 2-R30 |
| R305 [P0] | Cross-family consensus is an annotation only, never an adoption rule; the per-snapshot card is authoritative and a canonical overlay is derived per (name, implementation class) (§32.8, §32.9) | 2-R29 |
| R306 [P0] | The graph is protocol `24`: node types host, program, option, value, positional, doc, reference, operation, class, kind, capability; edge types `in_host`, `in_class`, `has_option`, `takes_value`, `has_positional`, `equivalent_to`, `resolves_to`, `sees_also`, `documented_by`, `provides`, `consumes`, `requires`; every edge carries method, confidence and `record_id` (§32.4) | 24 §2–§3 |
| R307 [P0] | Operations are keyed `(name, label)` for labels held by ≥ 2 hosts; the label is the only cross-host join key, from a versioned `label-map`; `resolves_to` carries the host's class; the resolver returns the host's argv fragment or an explicit `program_not_installed` / `behaviour_unavailable_on_host` error — no substitution (§32.8) | 2-R34 |
| R308 [P1] | The semantic surface: units are program chunks and per-option `label (forms): description`, embedded with bge-small-en-v1.5 int8 ONNX (TF-IDF fallback); a hit is a node id + score that resolves to a record and its spans, never an answer (§32.4) | 2-R34 |
| R309 [P0] | The runtime contract is a per-turn llguidance schema compiled from the retrieved host-valid candidates plus an error branch; `args` typed per operation, properties declared in fill order; `grammacheck` validates the gold answer through the mask in CI (§30.5) | 2-R35 |
| R310 [P1] | Short-only options carry a `short-<letter>` placeholder; a curated short-label map is built from the 665 evidence-backed proposals (653 unanimous, 12 conflicts) under owner review and is a mapping version, not an in-place edit (§32.8) | 2-R35 |
| R311 [P1] | Adapters are adopted only at +5 pp on the held-out task with latency ≤ 1.25×, parity on false-ok and after-gate invented names, and survival of the family and doc-kind holdouts (NFR85); neither the extraction nor the runtime adapter is shipped | 2-R32, 2-R38 |
| R312 [P1] | The deferred register is restated with status per hook and the remaining open items are named (§T.10) | 23 §6 |
| R313 [P0] | The claim ledger is the root: one append-only JSONL per source and release (`data/claims/<source_id>/<release>.jsonl`) plus a rebuildable SQLite index (`claims.db`) holding each claim's metadata and byte offset; `claim_id` = sha256(subject, predicate, value_hash, source_hash); `add`/`query`/`stats`/`validate` read through the index (§33.4) | 28 §4 |
| R314 [P0] | The claim record carries subject, predicate, typed value (`absent` is a value), qualifiers, source (tier + record), method, confidence, status (`active`/`superseded_by`/`conflict(group)`/`proposed`); a change is a new claim plus a status change, never a delete; a re-run adds 0 (§33.4) | 2-R63 |
| R315 [P0] | Six subject classes — program, system, package, doc, construct, context — and the id grammar `program:<family>:<name>` (subcommand `#<subcmd>`), `option:`, `env:`, `config:`, `knob:`, `package:`, `doc:`, `intent:`, `verb:`, `err:`, `edge:`, `node:`, `ctx:`; an alias is a claim, an equivalence is a claim, an id is never merged (§33.2) | 28 §8 |
| R316 [P0] | Nine source tiers T1 corpus, T2 enumerator, T3 observed-state, T4 package manifest, T5 curated, T6 authored, T7 external metadata, T8 upstream corpus, T9 derived; every claim names exactly one, with `source_record`, `licence`, `retrieved_at`, `confidence` (§33.3) | 28 §3 |
| R317 [P0] | Authority is a predicate × tier matrix, not a global order: declared facts T1 > T8 > T7 > T5; declared text T6 (gated on T1 anchors) > T1 extractive > T7; state T3 > T2 > T4; packaging T4 > T7; our constructs T6 > repo source; conflicts keep every claim (§33.5) | 2-R63 |
| R318 [P0] | Admission: every claim is anchored to a re-resolvable pointer and carries its licence (unlicensed or unretrievable text is a `ref` claim only); an external record maps to existing subject ids or becomes `proposed` + `candidate_match`; no silent overwrite; provenance closure view field → claim → source record (§33.6) | 28 §6 |
| R319 [P0] | The licence ledger `data/sources/LICENCES.json` (`source-licences/v1`) records per source the licence, the claim licence, the redistribution note, attribution, claim count, ledger file and sha256, snapshot sha256; licence gates shipping, never evaluation (§33.6) | 2-R66a–d |
| R320 [P0] | The ingestion contract per external source: adapter (fetch, normalise, snapshot hash, licence) → mapper (candidate claims, entity resolution) → validator (schema, anchor resolvable, licence, no invented subject) → ledger (append-only) → views; re-ingest by release, idempotent on `claim_id`; unmapped records kept in `_unmapped.jsonl` (§33.7) | 28 §7 |
| R321 [P0] | T7 external metadata enters as claims on existing subjects, never as card-schema fields: 17 sources, 797,940 claims (tldr 59,454 · homebrew 64,421 · nix 93,532 · ubuntu-cnf 4,007 · carapace 42,268 · fig 20,161 · debian-contents 71,970 · ubuntu-contents 87,211 · arch-files 16,311 · appstream-dep11 4,284 · sysctl-db 2,539 · kconfig-db 68,297 · udev-modules 7,131 · nl2bash 205,030 · cheat-sheets 17,816 · navi-cheats 4,090 · unixman 29,418) (§33.9) | 2-R66d |
| R322 [P0] | Every manual page and documentation file present on a family is a `doc` subject with `level` (program/system/development) and `section`, whether or not a card owns it; the corpus is 46,548 records (6,387 program / 9,209 system / 30,952 development), 40,248 unattached pages queued (§33.10) | 2-R45, 27 |
| R323 [P0] | A capture failure is recorded as a failure (`help_capture_failed`), never stored as a string in a field; a card is re-derived from a clean source or left empty pending (§33.11) | 2-R76 |
| R324 [P0] | A capability is a function, not a name or a version: satisfied on a family by any function-equivalent implementation; four outcomes — as-shipped, by equivalent (curated T5 bridge, `full|partial`), gap → package, `no_equivalent`; normalization installs only where a gap exists (§34.1) | 31 §3 |
| R325 [P0] | The capability record: `capability:<verb>-<object>` global, verb and object, domain (program|development|system|packages|engine), definition, preconditions, effects, configuration surface, level, equivalents, evidence tier, routine binding, member ops; every field a claim with the predicates `provides_op`, `via_subcommand`, `uses_option`, `configured_by`, `acts_on`, `requires_privilege`, `has_effect`, `level_of`, `equivalent_to`, `no_equivalent`, `requires` (§34.2) | 34 §1–§2 |
| R326 [P0] | The level facet L0 absent, L1 unlocked, L2 configurable (the knobs listed), L3 configured (observed on the host) — monotone, evidence-backed, per family×host, tied to the state planes; the level is not a quality judgement (§34.3) | 34 §3 |
| R327 [P0] | Configuration state is three planes — declared (the card), observed (the state store, versioned), effective (derived cache) — over eight layers L0 built-in, L1 system defaults, L2 package-vendored, L3 site/admin, L4 user, L5 session, L6 invocation, L7 context overlay; precedence per knob family; a deviation is a relation (§34.4) | 25 §1–§2 |
| R328 [P0] | Derivation per landscape is deterministic: evidence → candidates → confirmation of the token → resolved options → configuration surface → level → equivalence → matrix JSON + claims; curated knowledge enters only as a candidate; prose alone confirms no subcommand (§34.5) | 34 §4 |
| R329 [P0] | A landscape is claimed only when its census closes: universe, designed ids, covered cells, residue, negatives with reasons, level census, field completeness — produced by code from the store; an open census is reported as designed (§34.6) | 34 §5 |
| R330 [P0] | The package-manager operation matrix is built: 20 operations × 10 manager families = 200 cells (129 present / 49 partial / 22 absent / 8 unconfirmed), 2,288/2,800 field slots, 1,532 claims (T5), residue 8 + 8 (§34.7) | 2-R73 |
| R331 [P0] | The program capability census is built: 53 verb×object classes (26 reuse the curated 89, 27 new), 16,881 candidates, 10,135 mapped (60.0 %), 5,094 member records over 1,792 programs, 9 families, L1 4,020 / L2 1,074 / L0 19, residue 6,746 occurrences / 382 pairs, 8,231 claims (§34.7) | 2-R75 |
| R332 [P0] | The system action matrices are built: service 10 actions × 3 init families = 30 cells (22 / 3 / 4 / 1), knob 4 ops × 7 families = 28 cells (25 / 1 / 2; L2 23, L1 3, L0 2), 8 correspondence domains from 30 candidates (9 / 20 / 1), 283 claims; development (16 verbs) and engine (9 verbs) are plans (§34.7) | 2-R75 |
| R333 [P0] | The system surface is the full acquisition surface: 51 classes in 20 groups, 452 enumerators (89 root-gated, 57 conditional), a discovery mode per class per family (enumerable, attributable, observable, derived, absent), cross-OS correspondence as claims (§34.8) | 2-R64 |
| R334 [P0] | Exhaustiveness is proved: the probe fails the build unless every class has a universe census, a coverage diff, its negative claims and a declared mode; the probe ran in all nine families — 357 class records, 304 with capture, 220 universes, 1,416/1,967 pairs, 662 residue (109 gaps), 844 negatives, 4,631 claims (§34.8) | 2-R65a–c |
| R335 [P0] | The harvest is one native VM per family (Lima/Apple Virtualization, aarch64) from a pinned cloud image (URL + sha256), no host mounts, no GUI, captured booted, verify (six checks incl. superset of the container snapshot) fails the build on any loss, trimmed after capture, the container image retired after the cutover audit (§34.9) | 32 §2–§7 |
| R336 [P0] | Snapshots keep their layout across the container → VM move (`data/programs/`, `data/system/`, `data/packages/`), with `_snapshot.json` gaining `source: vm`, `pin`, `capture_date`, so cards, docs parser, graph builder and claims read them unchanged (§34.9) | 32 §4 |
| R337 [P0] | The card schema v1.2 is additive: `subcommands[]` is an envelope of captured sub-command nodes (`name`, `short`, `options[]`, `depth`, `parent`, `source`, `confirmed`, `has_help`, provenance); 8,381 nodes on 716 cards, 65,371 options, 79,288 claims on 5,498 subjects; a card without a capture keeps `[]` + `pending` (§34.10) | 2-R74 |
| R338 [P0] | Lingual vendoring: every text the graph ships is produced and gated; the gate is `ling-gate-v1.1` for span-anchored kinds and `ling-gate-v1.2` where the anchor is < 200 words (short-anchor leniency, the evidence vocabulary, P4 aspects, G-L6 tightened); a `system_knob` asset declares `fields.layer` and `fields.volatility` (§32.12) | 26 §14–§15 |
| R339 [P0] | The extraction design is a context plan per kind (`ctxplan-v1/<kind>`): a main block plus named additional blocks with a role (main, evidence, pointers), a feed (feed, on-demand), a source, a budget and the selecting rule; assembled at dispatch; auxiliaries stay in the store (§32.12) | 26 §4b |
| R340 [P0] | The mappable-field inventory per subject class names which captured fields have a prose kind, which are structured-only, which are auxiliaries, and the field → predicate map; the sectioning is segmentation of the input, never a per-field prose template (§32.12) | 26 §4c–§4d |
| R341 [P0] | The design is verified on a stratified holdout before any long produce: `LINGUAL-cases-v2` (599 cases, 420 dev / 179 holdout); the plan is adopted where the holdout gains (env_var 4B 36.7 → 53.3 %, option 2B 17.9 → 32.1 %) and kept main-only where it does not (config 60 → 26.7 %, knob 51.7 → 48.3 %) (§32.12) | 2-R71 |
| R342 [P0] | The produce model is 4B `card.description` with a sentence-boundary cut at the cap (cards 30 % → 60 %); the ultra card driver measures 106.4 s/card for 3,539 eligible cards (≈ 104.6 h) and passes 9/10 with an extractive fallback; option texts are not produced (§32.12) | 2-R68, 2-R70 |

## Annex E — Decisions

> **In brief** — *Concept:* the decisions, D1–D133: what was chosen, why, and whether it still holds · *Basis:* every round; marked `superseded` when replaced · *Stance:* a decision is a dated record with its argument; superseding it means a new row, not an edit · *Implementation:* the register mirrors these rows; the status column is the review's to change · *Edges:* D108 (Nix installer) was revised in v0.12 to the upstream installer

Status reflects user review per round (`pending` / `agreed` / `explained` / `reversed` / `superseded`). Round-14 decisions are `C87-1`–`C87-37` (all Option A accepted, see Annex M); D21 is amended by C87-18, D108 is superseded by D133, and D27/R41/§I.5 are superseded by D125. `Reversal` states what would change the
decision — if the listed condition holds, the decision is revisited, not argued about.

| ID | Decision | Reason | Reversal | Status |
|---|---|---|---|---|
| D1 | Rust; a cargo workspace with a library core, a daemon, thin clients (CLI, TUI, MCP bridge) | Dual frontends over one live state; watchers/index/jobs need a long-lived owner; the daemon is optional for one-shot reads. **Revised v0.2 → D21**: per-machine daemon, not per-user | If in-process-only embedding proves sufficient, drop the daemon; cost is a watcher per client and no shared cache | agreed (r12) |
| D2 | ~~The expression surface is the cell-path grammar + fixed verbs; no control flow; embed Rhai if computation is ever needed~~ — **reversed in v0.2 by D23** (review round 1, C3) | v0.1 reasoning: the primary consumer (MCP) uses no syntax; the user said he was "a bit clueless" about the language. Round 1 overruled it: the language is first-class (§8) | — | **reversed** |
| D3 | `@facet` sigil; `.` for children only; quoted segments for names with dots, `@`, spaces | `folder.prev` (a child) vs `folder@prev` (metadata) must be distinguishable without lookahead; quoting covers files that contain the sigils | If completion makes quoting confusing, switch to a reserved `.meta.` namespace — cheap, the grammar is ours | agreed (r12) |
| D4 | Disk is the source of truth; memory is cache + overlay; every write is a CAS on the file's content hash | V56 is the failure record of the alternative (a stale in-memory config re-persisted over a 1.9 KB file); the overlay makes read-your-writes possible without pretending to be the truth | None foreseeable; a journal only strengthens it | agreed (r12) |
| D5 | Write-behind: 25 ms coalescing window, ≤ 250 ms bounded commit; atomic replace after copying metadata; verify-after-write; self-suppression by content hash | T4's "async … but sort of immediately" becomes a number; V36 shows metadata must be copied before rename; mtime-based suppression fails under event coalescing | If commit p99 exceeds budget under load, drop coalescing to per-op (more renames, simpler) | agreed, flexible (r12) |
| D6 | Per-binary choice between native routine, codec, and generic CommandProxy — never a global choice (resolves Q1) | The two branches in T3 have opposite costs: a flag parser benefits from capture, a directory walk does not | If the generic proxy becomes the bottleneck, invert to native-first | agreed (r12) |
| D7 | Refuse to write through a symlink into a read-only store; hint the owning source; `--detach` is an explicit P2 escape hatch | V33: store files are `r--r--r--` on a protect mount and the rename replaces the symlink — home-manager then moves the user's file to `*.backup` | If home-manager (or nix-darwin) exposes a supported edit-the-source API, call it directly | agreed (r12) |
| D8 | macOS preferences: read the plist file; write via `defaults` | V34: cfprefsd caches and overwrites; `defaults` is the supported route | None; a bulk import could use `defaults import` | agreed (r12) |
| D9 | No third-party package corpus in the binary; descriptions are an explicit, timestamped fetch; the seed covers only material we author | V28/V32: brew 7.x keeps only name lists locally, nixpkgs has no local description store; plus a licence question for 50k descriptions | If a licensed, versioned, redistributable export of brew/nixpkgs metadata appears | pending |
| D10 | Two-phase index: authored seed at build time; runtime delta on change; idle unload of the model | T7's pre-release seeding instinct, and CPU embedding throughput makes "everything at first run" untrue (§25.6) | If a model under 100 MB loads in <200 ms, the seed matters less | agreed (r12) |
| D11 | jina code embedding family, quantised (≈162 MB), lazy, optional reranker; **extended v0.2 by D27** to a `full`/`lite` tier pair | T8 preference; V22 confirms the model is in fastembed at 162 MB quantised and that the reranker is 1.1 GB — hence optional | If the eval shows BM25+fuzzy enough for the query set, drop the embedder | agreed (r12) |
| D12 | One discovery tool (`recall`), merging the transcript's `sys_search` and `sys_recall` | Two names for one mechanism in T5/T8; two similar tools make an agent choose by guessing | None; splitting would only be justified by very different latency classes | agreed (r12) |
| D13 | Exact vector scan with 1-bit codes + int8 rescore; no ANN/HNSW in v1 | V49: 100k f32 scan is 10.5 ms on an M1; 1-bit cuts bytes 32×; ANN adds tuning and drift for a corpus this size | Corpus > 500k chunks, or p95 > 100 ms → add HNSW | pending |
| D14 | Vector namespace keyed by (model, dim, quant, chunker); blue-green rebuild; query refuses on model mismatch | V55: both Qdrant and Meilisearch treat a model change as a full re-embed; a half-migrated index serves geometry that means nothing | None | explained (r12) |
| D15 | Agent identity is a token in a per-agent file; grants per root/op; read-only default; confirm tokens bound to (agent, path, base hash, plan hash, ≤10 min), one-shot; audit every attempt; confirmation requested through elicitation, never form-mode secrets | V41/V43/V57: MCP annotations are untrusted hints and consent is the host's; the server must enforce; V45's filesystem server shows one-shot confirmation that "counts once, and only for the entry the question named" | None foreseeable | agreed (r12) |
| D16 | Secrets detected by key name and value shape, masked in previews, excluded from index and audit before embedding, denied by default on read | A secret's embedding is a fingerprint that outlives redaction; V56 shows how silently config content is lost, V43 forbids secrets in form-mode elicitation | None | agreed (r12) |
| D17 | Never a root daemon; `codex-elevated` through sudo with an argv allowlist | Least privilege; SIP blocks even root for some paths (V35), so a root daemon would still face refusals | If a distribution requires a system service, a separate opt-in unit with the same allowlist | agreed (r12) |
| D18 | Target MCP 2026-07-28 (stateless, handles as arguments, no sampling, `subscriptions/listen`, `ttlMs`/`cacheScope`) | V40–V44: it is the stable revision and rmcp 3.16 implements it; the session-based design the transcript implied no longer exists | A client population stuck on 2025-11-25 → rmcp keeps compatibility; keep the bridge tolerant, the daemon unchanged | agreed (r12) |
| D19 | Never re-serialise a file we did not fully parse; refuse on a pre-existing parse error | V56: two documented cases of a whole config discarded because of a comment or a bad byte | None | agreed (r12) |
| D20 | History = content-addressed snapshots + per-cell re-application intents; `rollback` re-applies, it does not byte-revert | A byte revert would discard legitimate edits made after the write; re-application through the same gate keeps every write validated | None | agreed (r12) |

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
| D29 | Provider defaults are taken from the C15 survey: `fd`, `rg --json`, `eza`, `gdu -o`, `duf --json`, `procs --json`, `lsof -J`, `bat`, `delta --no-git-config`, `glow`, `atuin`, `zoxide`; **revised in v0.3 (C16):** the "output class" no longer decides inclusion — every class-level tool gets one or more of three roles, *data* (schema/contract), *display* (rendered by our panes) or *host* (run as a real TUI in a host pane, §21.5). Nothing is excluded for lacking JSON; exclusion is an explicit recorded decision; TUIs are still never spawned for a value | Survey: schema-native tools are the only ones safe to wrap as facts; but display-only tools are the ones users love, and round 2 rejected demoting them (§21) | If a tool adopted as a default loses its schema mode, or a better schema-native alternative appears | pending |
| D30 | Carapace specs (~1000 commands, MIT) are imported at build time as a switch-schema source, after authored recipes and before `--help` parsing | Survey §4.3: recipes cover only the top ~30; carapace already encodes typed flags with descriptions for most commands, avoiding heuristics | If spec quality is too uneven for type mapping, keep it for completion only | pending |
| D31 | The workspace is one pane tree under two bars and above a modal layer; panes are views of cells (or of a hosted program / a job), and the only state that is not a cell is a host pane's terminal model | C18, C19: panes must behave as one system — focus by direction, resize, docked micro-panes — which a tmux-as-backend cannot give (§21.2) | If a second workspace (tabs) is needed, the tree becomes a tab's root; do not add a second tree | pending |
| D32 | Hosting: relay is the default (pty + emulator model rendered into the pane), full-screen handover is the fallback and the user-selectable alternative; the host registry decides per tool | C17 asked for both, fallback "the most plain solution"; relay gives the workspace its fluency, handover covers graphics, exotic input and known breakage | If the emulator model proves too costly for real tools, handover becomes the default and relay an opt-in | pending |
| D33 | Default key map has no prefix key — `Alt+hjkl` focus by direction, `Tab` next pane in native panes, typing and `Ctrl+C` pass through to the focused program, `Ctrl+\` quotes the next key, `Ctrl+g` locks; global keys are only those a program cannot reasonably claim — **and** a startup probe enables the `Ctrl+b` prefix preset when Alt or `Ctrl+arrows` are not delivered (macOS Mission Control owns `Ctrl+arrows`; Terminal.app's Option is not Meta by default) | C18: tmux's prefix is the barrier; a map must be learnable with no setup, and never eat a keystroke the program expects. The research (cli annex §A.2) says a no-prefix map alone is not deliverable everywhere | If the probe is wrong often enough to annoy, make the preset the default and the Alt map the opt-in | pending |
| D34 | Micro-panes are declared as trigger rules (TOML, `when`/`show` over cells), deduplicated by `(rule, subject)`, never focus-stealing, default-on with a suppress list and a per-rule cooldown | C19: the value is instant visual attribution; the failure mode is nagging, so the rules have budgets | If users find them noisy, flip the default to opt-in per rule family (Q21) | pending |
| D35 | Two bars with one segment registry: top = environment (cwd, git, toolchain, pkg manager, shell, host/time), bottom = activity (state, jobs, load, index lag); each segment declares source, refresh class and cost; layouts are width-driven | C20: "top and bottom hold …" — splitting by rate of change keeps the top calm and the bottom informative | If one bar proves enough, the bottom becomes the default and the top a preset | pending |
| D36 | The find modal is one query over three fixed sections (bins, configs, paths/files); `Tab` cycles, arrows browse, `Enter` dots and narrows; ranking by nucleo; sections never reorder and empty sections stay shown | C21: search is one, convergence is by typing; stable sections are what makes `Tab` learnable | None foreseen; ranking can be swapped without touching the semantics | pending |
| D37 | Inline value editing is schema-driven (type, enum, tags, docs above the value), staged as a plan and committed through the write gate (§24); the same resolver calls back it for the agent | C21: "on the fly from the modal to the inline modification … backend available to the agent" | If a value has no schema, the free-text editor is shown with a warning, never a guessed type | pending |
| D38 | Themes are TOML files of semantic tokens; built-ins are attributed ports of community palettes; `COLORTERM`/`TERM`/OSC 11 drive light/dark and depth; 16-colour fidelity is a requirement | C22: visually appealing, configurable by anyone, near-zero effort | If a terminal's palette query is unavailable, fall back to dark/truecolor and let the user pin | pending |
| D39 | Progress is the job model (§7.6 `jobs.*`) with a presentation layer: bar row, inspect sheet, micro-pane, toast; the Finder-like sheet is a view of the same jobs | C22: progress for "virtually anything", including our own copies and scans | None foreseen | pending |
| D40 | The journal is files: one append-only JSONL file per session, fixed 8 KiB card at the head, footer index/digest at close; SQLite or tantivy only as rebuildable caches; `catalog.jsonl` as the card index | C25: SQLite is a fast default but the owner is reluctant to make it the source of truth; files stay readable, grep-able and portable | If card scans ever exceed the NFR25 budget by an order of magnitude, the catalog becomes a compact binary | pending |
| D41 | Session files live in the user's state dir (`~/.local/state/codex/sessions/YYYY/MM/DD/<hhmm>-<ulid>.session`, 0600); optional project-local `.codex/sessions/` per config or `session new --here` | C25: "home folder, or cwd … this needs to be decided" | If project-local is what users want by default, flip the default; the path is in the card either way | pending |
| D42 | The card is the first line, a fixed 8 KiB slot rewritten in place at close — never moving records after it | C26: "the preamble of each session file" cannot grow on an append-only file unless its size is fixed | If 8 KiB proves too small for agent sessions, the card carries a pointer to an extra index section | pending |
| D43 | A closed vocabulary of step kinds, versioned (`codex-session/1`); readers skip unknown kinds and fields | C24: self-sufficient, parseable, queryable on demand | None foreseen | pending |
| D44 | Flush policy: async batches (≤ 250 ms / 64 KiB), fsync at commits and close and every 5 s dirty; the journal is best-effort, the mutation is not | C25: "frequent flushes to disk, async" | If a lost tail proves annoying, shorten the batch to 100 ms | pending |
| D45 | Sessions are cells (`session.*`) and the fourth find section; `Enter` opens a session rather than dotting it | C24, C27 | TBD with review | pending |
| D46 | Capture levels `full` / `meta` / `off` and `--private`; redaction at the record boundary; export re-scrubs | C24: "for post agent retrospection" must not become a leak | If agents need full transcripts to be useful, the grant `sessions.read` gates it | pending |
| D47 | Bars grammar: bottom = place + system (left: state, dir, tree, dirsize, git; right: procs, queue, fs, pkg, kernel, session, clock), top = session + alerts; every segment declares bar, zone, priority | C28 asked for cwd bottom-left after the glyph and the machine facts on the right | If one bar is preferred, the top bar's segments move into the bottom's right zone | pending |
| D48 | Glyph and border tokens: monochrome Unicode with an ASCII profile, four border presets, focus by weight + glyph + accent; flat, thin, no shadows — Plan 9 as the reference, not the costume | C30, C31 | If a terminal's Unicode coverage is poor, the ASCII profile is the fix, not a Nerd Font | superseded in v0.5 by D55 (unicode default, nerd tier, rounded default) |
| D49 | Metric widgets are docked panes fed by `@hist` ring cells, three views (`hist`, `gauge`, `list`), sampled at 1 Hz only while a consumer exists, never persisted | C32 | If widgets should survive a restart with their history, persist the ring to the session file (rejected in Q32 by default) | pending |
| D50 | The submission echo is a dim one-line header (`time · cwd · #step · dur · exit`) plus two-space-indented output; compact by default | C29 | If `#step` misleads, drop it in compact and keep it in full | pending |
| D51 | Layers `bars` › `notify` › `modal` › `popup` › `dock` › `grid`; scrim α 0.55 (modal), 0.35 (popup/dock); the bars are never dimmed; the scrim is applied by the compositor over lower layers | C33, C34 | If a single alpha is wanted, 0.35 everywhere | pending |
| D52 | Depth is tonal, not alpha: no compositor alpha exists in a terminal, so "shadow" = blended cells behind the scrim; SGR 2 only for inline secondary text; `depth.edge` shadow off by default | C33: "not exactly shadows but a pleasing effect" | If themes want a shadow by default, flip `depth.edge` on in the default theme | pending |
| D53 | Views are tabs in the top bar's left cluster (`work`, `sessions`, `jobs`, `metrics`, …); active = fill + bold + `●`; underline rejected; `Alt+1…9` / `Ctrl+Tab` / click | C33: clear distinctions in tab-switching | If tabs belong on the bottom bar, move the strip; the indicator stays | pending |
| D54 | Pointer is a full input: `?1000h?1002h?1006h` only (never crossterm's `EnableMouseCapture`, which adds `?1003h`), click on release in the same region, one z-ordered hit list, click raises within a layer, backdrop click is the modal's action | C36: keyboard first, mouse included | If any interference with text selection appears, `mouse = "off"` remains | pending |
| D55 | Glyphs: tiers `nerd` → `unicode` (default) → `ascii`; `rounded` is the default border family; fine ramps (eighth blocks, braille sparkline, braille spinner) replace the block ramps as default | C38, C41 corrected v0.4's ASCII-first reading | If a terminal's font lacks braille, the `blocks` profile and then `ascii` are one setting away | pending |
| D56 | Font set: 15 curated OFL/MIT families plus `Symbols Nerd Font Mono`; only unpatched faces ship (11–12 MB before compression); patched NFM families installed on demand; install only on request | C39: curated, embedded, fall back if absent | If users want the patched families shipped, they trade ~100 MB of binary for convenience | pending |
| D57 | Tier resolution: explicit setting → `NERD_FONT`/terminal hint → config parse → `unicode`; `:glyphs test` (visual + CPR width probe) writes the user's answer | No terminal API reports rasterisation; the research is explicit about that | None foreseen | pending |
| D58 | Theme curation: six families (nine variants) as defaults, `theme = terminal` derived from OSC 4/10/11, importers for the rest, WCAG AA clamp, `theme check` | C40: cover 60–70%, additions always possible | If a measured survey shows a gap, swap a family; the importer set does not change | pending |
| D59 | The default theme set is the 25 curated by the rubric (id list §21.18.3); stars are reported but not a ranking input; licences limited to MIT/Apache; `muted` derived; the rest of the bench is importer-only | C42: 25 to cover ~90%, chosen for look | If a measured survey shows a gap, swap a row; the importer covers the bench | pending |
| D60 | Planes are `system`, `user-login`, `user-shell`, `program`, `daemon`, `agent`, `shell`, `session`, plus `bin.<name>` definitions — the GUI session and the shell are **two** planes | C45; measured: `launchctl getenv TMPDIR` ≠ shell `TMPDIR` | If one user plane is preferred visually, group them under one header with two rows | pending |
| D61 | Five states with a source ref; precedence `system → user-login → user-shell → program → daemon → agent|shell → session`; a value's chain is addressable as `env.<NAME>@<plane>` | C44: "inherits or amends, complements, alters, supersedes" | None foreseen | pending |
| D62 | The view is sidebar (planes + definitions) | grouped tree | centred edit modal with before/after and state marks; batches staged then saved through the write gate; undo/redo per plane | C46, C48 | If the tree is too tall, a flat filterable list is one key away | pending |
| D63 | Discovery tiers `documented` › `verified` › `observed` › `inferred`, printed on every entry; one dictionary card per binary; paired with the switch cards | C47: "some sort of discovery… smart and resourceful" | If runtime observation is too sparse, the curated seed is the floor | pending |
| D64 | Writes go through a file plan or a consented, audited API call (launchctl domain, LaunchAgent plist); `/etc` is never written; a write applies at the next exec | C45; measured: setenv from a terminal cannot reach the GUI domain | If users want one-click user-login edits, offer a "persist in LaunchAgent" action with consent | pending |
| D65 | `bin.<name>` is definitions, not values: it documents what a binary reads; setting one is an ordinary `env` write at a chosen plane | C47 | None foreseen | pending |
| D66 | Secrets: mask by name, reveal for 10 s audited, never journaled; the program recommends Keychain/libsecret for stored secrets and injects at spawn | C44 "we need to be careful here in terms of security" | None foreseen | pending |
| D67 | Glyphs in data as well as chrome, from one grammar; one codepoint each, no emoji-presentation, no ZWJ/VS16, EAW-ambiguous assumed narrow; `blocks` tier replaces braille where absent | C43 | If a terminal renders differently, `:glyphs test` picks the tier | pending |
| D68 | Licensing policy (§3.3): candidates are not filtered by licence; licence is a column; a licence register decides packaging; unknown is user-optional, never bundled | C49 | If a candidate is GPL and must be linked, the work is a separate-process design, not exclusion | pending |
| D69 | NL intent is a compiler into the engine, not a chat: `?` at the prompt, `:ask`, `intent.plan/run`, `intent` a §8 verb; the prompt stays the default | C50a | If a conversational feel is wanted, it is a UI over the plan object, not a second engine | pending |
| D70 | Nouns are selectors answered by the graph before any command is composed; enumeration is shown; date source and timezone named | C50b, C50g | If enumeration is too slow for big trees, cap and ask | pending |
| D71 | Capabilities: verb → candidate tools; present / unknown-usage (learn) / absent (ensure); ensure order runner → package manager → cannot | C50c | If a package manager is the only route, say so in the plan | pending |
| D72 | The plan is a typed DAG; argv array; predicates; anchor + CAS revalidation; idempotency keys; no implicit shell | C50d | If a tool has no argv form, a declared `shell:true` step with engine escaping | pending |
| D73 | Dry-run = tool preview + engine diff; undo per step (reverse DAG); `compensable:false` named; `undo:null` forces confirmation | C50d | None foreseen | pending |
| D74 | Ask/assume policy listed; fallback is an `on_fail` branch; the report prints assumptions | C50h | None foreseen | pending |
| D75 | Agent surface `intent.plan/run/verify/report`, bounded evidence, grants decide, MCP annotations published | C50e | If agents need the full item list, paging only | pending |
| D76 | `txn.<id>` is the transaction linking intent, plan, jobs, commits, audit, session; `~undo` | C50h | None foreseen | pending |
| D77 | "Cannot" is a first-class outcome: report the capability searched, what was tried, the nearest existing capability | C50g | None foreseen | pending |
| D78 | Toolchain id grammar with arch and musl: `platform[-arch][-distro]-pkgset[-ext[...]]`; docker is nested, not a distro; platform+arch in the id because prefixes, ABIs and nix system strings vary by both | C51; measured: brew prefix, nix system, rustup triple | If arch should be implicit, the lock can carry it — but the id stays explicit for cache safety | pending |
| D79 | Baseline = the curated floor (the §7.7 modern-CLI catalogue); everything above is extension families | C51b | If a tool moves baseline↔extension, that is a versioned decision | pending |
| D80 | Capabilities are providers across layers and toolchains; an extension only adds providers | C51b | None foreseen | pending |
| D81 | Grounding is six acts (discover, acquire, probe, extract, assert, annotate) and deterministic first; man gives prose/env/files/examples, `--help`/completions give flags | C52 | If a flag is missing everywhere, ask the tool: `--help=long` variants | pending |
| D82 | Every field has provenance and confidence from the four tiers; `inferred` never sole basis for a destructive argv | C52 | None foreseen | pending |
| D83 | Artifacts tracked; `gc` removes only what this program installed; `lock` records versions | C52b | None foreseen | pending |
| D84 | Grow on demand: first start probes only the system layer; acquire/ground only when a capability is asked for | C52c | None foreseen | pending |
| D85 | Optional small model (≈1.7B class measured) parses or proposes **source ranges**, never commands; the text is sliced from the document | C52d | If no model is acceptable at all, the deterministic path stands alone (Q59) | pending |
| D86 | System tool cards are baseline-specific; toolchain switches are events; the per-uid toolchain is stored with the workspace | C51 | None foreseen | pending |
| D87 | Default scope is per-user (LaunchAgent / systemd --user / runtime dir); system scope only with `--system`; OpenRC has no user manager so Alpine is system or foreground | C53 | If systemd user + linger is unavailable, `codex service install` reports and offers system scope | pending |
| D88 | Config changes are messages; restarts are for binary updates only; supervision: KeepAlive.SuccessfulExit=false + ThrottleInterval≥10, Restart=on-failure + WatchdogSec | C53b | If reload of a file is needed, watch it; notify-reload exists where wanted | pending |
| D89 | Update = prepare → quiesce/drain (60 s, checkpoint, defer if not converged) → handoff → verify (10 s/5 s) → commit/rollback; two generations | C53c | If a job must not be checkpointed, defer | pending |
| D90 | Client state lives in client+journal; resume by cursor; staged plans re-validated; jobs adopted by pid+txn | C53c | None foreseen | pending |
| D91 | Never shadow the package manager; self-update only for self-installed generations; `--print` shows manager commands | C53d | None foreseen | pending |
| D92 | Daemon segment: single line, priority P1..P7, own work only, others as `(n other)`/`busy`, rates 4/10/1 Hz, collapse under 100/70 cols | C54 | If a larger presence is wanted, `daemon` view | pending |
| D93 | Motion serves change only: tokens 0/80/120/200/300/600 ms, ease-out, differential redraw, governor, reduced motion as a state change, no flashing pulses | C55 | None foreseen | pending |
| D94 | `dev` domain with subdomains; toolsets as TOML data with default/optional lists; extensions enable subdomains | C56 | If a subdomain is split further, it is a new namespace under `dev.` | pending |
| D95 | Tiers: core via OS baseline, preferred (rust, go, node/ts, sql) by `ext[dev]`, optional everything else | C56 | Promotion of a language to preferred is a recorded decision | pending |
| D96 | First query on a subdomain installs its whole default toolset (consent + size); optionals only on request | C56c, C57d | If the user declines the set, install the single tool and say what was missing | pending |
| D97 | Coverage: defaults ≥ 60%, with optionals ≥ 90%; a default must be CLI < 100 MB, permissive, no daemon/login | C56c | SDKs, servers, copyleft-only tools stay optional | pending |
| D98 | `fs` bytes vs `dev.files.<type>` structure; ambiguous → fs; unknown type → fs only; `.wal` never edited | C57 | None foreseen | pending |
| D99 | `container` is a root domain, not a dev subdomain | C57b | None foreseen | pending |
| D100 | `dev.edit.user` (editors) and `dev.edit.agent` (transforms) are separate toolsets; no agent capability uses an editor | C57c | None foreseen | pending |
| D101 | Seeds embedded at build (types, schema, our rules), refreshed from the local OS at runtime; GPL shared-mime-info and `magic.mgc` parsed from the host, never embedded | C58 | If a host lacks them, the seed + mime-db still types by extension | pending |
| D102 | Recognition order magic → OS type → extension → unknown, with source and confidence; disagreement shown | C58 | None foreseen | pending |
| D103 | One type record per MIME (`type.<mime>`), provenance per field, joins language/view/tools/capabilities | C58 | None foreseen | pending |
| D104 | Catalogues are ingested verbatim per manager into one normalised record; no field invention — absent stays absent (Debian has no licence field) | C59b | None foreseen | pending |
| D105 | Intent classification uses the capability vocabulary; annotations from catalogue text with our semantic layer | C59c | None foreseen | pending |
| D106 | Popularity is a sourced, dated, ecosystem-normalised field; ranking weights 0.45/0.20/0.15/0.10/0.10; candidates shown with pros and cons | C59c | Weights are tunable per capability class | pending |
| D107 | Nix meta sweep via `nix eval` as a job; `nix search --json` only when its narrow fields suffice; nix-index lazily; structuredAttrs read for build metadata | C60 | None foreseen | pending |
| D108 | ~~Nix offered once as a consented, reversible install (Determinate receipt preferred)~~ — **superseded by D133** | C60 | — | superseded by D133 |
| D109 | One wire format: the contract envelope of §16.2; the intent plan is a contract, nested contracts are `contract` nodes | C61 | If an agent needs a thinner call, it is a helper that fills the envelope | pending |
| D110 | Client resolves, daemon arbitrates: priority, conflicts, leases, dedupe and stale-checks live only in the daemon | C61b | None foreseen | pending |
| D111 | Modes `dry-run`/`check`/`apply`, verbosity `silent`/`report`/`verbose`, `wait` return/stream/detach; daemon always records the full chain | C61d | None foreseen | pending |
| D112 | Write-set leases (token + TTL), conflict → blocked with presentation fields; running nodes drain, never killed | C61b | None foreseen | pending |
| D113 | Result chain mirrors the contract; `uncertain` is its own state; evidence capped; error classes decide retry and message | C61c | None foreseen | pending |
| D114 | Slot candidates come from the graph; inheritance is a union marked `inherited`; specificity per op | C63 | None foreseen | pending |
| D115 | A slot resolves silently only when |V|=1 after parse∧type∧safety∧domain with non-inferred provenance and read effect; otherwise it is shown | C63 | None foreseen | pending |
| D116 | Ghost text is never accepted by Enter; Tab accepts or opens the menu; Esc steps back; `?` returns to NL | C63 | None foreseen | pending |
| D117 | `net` is a root domain with declared privilege and partial cells; public addr is opt-in and never cached as a host fact | C64 | None foreseen | pending |
| D118 | No backward compatibility between daemon and clients: same host, same build, `protocol: 1` checked at handshake; mismatch refuses to attach | C80 | None; remote daemons bring their own rule later | agreed (r12) |
| D119 | Build-time seeding is the expensive half: capable models and catalogue extraction at build; runtime pre-index plus delta refresh; seeds include default sets and extension families | C73 | If seed size becomes a distribution problem, ship per-arch subsets | agreed (r12) |
| D120 | `sys` is a root domain mapping one attribute to the native source of each platform with a uniform shape; `config.defaults` wraps macOS `defaults` as primary | C72, C75 | If `sysinfo`/`ioreg` cover a cell natively, the CLI source is the fallback | agreed (r12) |
| D121 | Agent auth: one token, minimal handshake, persisted across restarts and upgrades; grants survive with it | C77 | Tighten later (rotation, expiry) as security review requires | agreed (r12) |
| D122 | Rollback is a three-way restore that preserves intervening third-party edits; a hunk conflict fails visibly | C81 | None | agreed (r12) |
| D123 | Flag parsing and card construction happen at the indexing phase, per binary, once; re-indexed on install | C70 | If a binary's card goes stale between versions, the version check invalidates | agreed (r12) |
| D124 | Nix is the base package catalogue and acquisition route (nixpkgs seed per pinned rev, platform mask at load); native managers are the overlay for casks, unfree binaries, kernels, firmware, systemd units and the fallback when nix is absent or declined. Offered once, reversible | Q93 research (V268–V277) | If seed size or refresh cost proves prohibitive, ship a top-N subset and fetch the rest | agreed (r12) |
| D125 | Model stack as configurable tiers: ≈200 MB (int8 embedder only), ≈700 MB (int8 embedder + 0.8B Q4 parser + lazy reranker), ≈1.5 GB (300M Q8 + reranker int8 + 0.8B Q4); models not in fastembed get their own ONNX entries; build-time classification is a fine-tuned / embedding-kNN classifier over our labelled seed | V278–V285 | If a smaller model matches on the eval set, step down | agreed (r12) |
| D126 | `sys` is the single root domain; the taxonomy is unified across platforms at the naming level, relaxed-fixed, populated at initialisation, and the leaves are fetched by each platform's own resolvers | C82 | If a platform exposes a concept with no cross-platform equivalent, a platform-marked subtree is added, not a rename | agreed (r13) |
| D127 | The specification has four parts and eleven annexes; chapter numbers change on a move; cross-references are remapped and Annex G records the mapping | C83 | None | agreed (r13) |
| D128 | A one-time `sys` snapshot pass runs at first start (and on hardware change); the dynamic half is watched or polled | C82 | If a cell is discovered expensive (fonts 23 s), it is demoted to on-demand with a TTL | agreed (r13) |
| D129 | Annex L is the leaf list of §7.14; §7.14's names are the published ids and the annex records the mapping; `ip -j route` exists on current iproute2 (correction to round 11) | Q94 research | None | agreed (r13) |
| D130 | Retrieval score bands are calibrated and published; capability matching runs retrieve → rerank → schema check before a node exists | C86 | If calibration drifts, re-fit on the evaluation set | agreed (r13) |
| D131 | Multi-witness verification for destructive actions; no-undeclared-effects check; bounded diagnosed repair | C86 | If a witness is unavailable, the node reports `uncertain` | agreed (r13) |
| D132 | `PlanKey` + anchor gates plan reuse; provenance export as PROV-O/OpenLineage | C86 | None | agreed (r13) |
| D133 | (revised v0.12, renumbered from duplicate D108 in round 14) Nix offered once via the upstream installer — receipted `NixOS/nix-installer` preferred, scripted installer = manual undo; nix-darwin present → Nix is managed elsewhere, not offered | C62 | None foreseen | agreed (r14) |


| D134 | Runtime memory tiers are soft targets — slim 400–700 MB, standard 2.0–2.5 GB, max 4–5 GB including a local LLM — with graceful degradation and no hard OOM gate; max may become the default when NL fidelity warrants | round 15 | If measured resident sets diverge, re-fit the numbers; a tier that cannot be met degrades, not fails | agreed (r15) |
| D135 | Models and assets are engine-owned content-addressed cache artifacts with manifests, verification, licence records and our own loader/parameterisation; no package manager, external daemon or Python at runtime | round 15 | If Rust inference cannot meet the tier on a platform, a sidecar engine is a labelled exception | agreed (r15) |
| D136 | A local LLM is a first-class optional component; its output is constrained (grammar/JSON Schema) to typed contracts, never argv; every use degrades to grammar/lexical without it | round 15 | If constrained decoding proves too weak for 0.8B, the max default moves to 2B or grammar-only | agreed (r15) |
| D137 | Learning is a core subsystem with four scoped, versioned stores (preferences, cases, recipes, calibrated statistics) fed by journal signals; local by default | round 15 | If store growth or drift breaks trust, narrow scopes to one root and shorten TTL | agreed (r15) |
| D138 | Every learned artifact is provenance-tagged, inspectable, exportable and deletable; deletion propagates to derived artifacts and leaves a receipt | round 15 | Deletion propagation is tested; a store that cannot delete is not shipped | agreed (r15) |
| D139 | Parametric adaptation (LoRA) is offline, opt-in and eval-gated; no adapter is auto-merged and each has deletion lineage | round 15 | If eval gates cannot show a gain, adapters remain research only | agreed (r15) |
| D140 | One `ModelRuntime` abstraction: `ort` for embeddings/rerankers/classifiers, llama.cpp (GBNF/LLGuidance) — ONNX GenAI as fallback — for LLM, pinned versions | round 15 | If `ort` 2.0 RC stabilises differently, the trait isolates the swap | agreed (r15) |
| D172 | Namespace elevation is ordered: explicit path, then prelude verb, then contextual verb (listed, not guessed), then capability lookup; the tier used is recorded | R-LANG-3 | If a contextual verb collides with a prelude verb, the prelude wins and the collision is shown | agreed (r20) |
| D173 | Dispatch follows Julia's specificity; an ambiguous call is never resolved by definition order — it is a pick (popup / `alternatives[]`); ambiguous pairs are detected at definition time | R-LANG-2 | If a table grows ambiguous pairs, unresolved pairs block the verb until fixed | agreed (r20) |
| D174 | Alias constructors are data (`lang.aliases`) which lowering maps onto `fs`, `env`, `pkg`, `jobs` — they never rename an existing path | D-1 | A user alias that collides with a prelude verb is refused | agreed (r20) |
| D175 | Lambdas `x => expr` are expressions; `_` remains the placeholder form | R284 | None | agreed (r20) |
| D176 | The `node` plane sits between `session` and `program`; an overlay is immutable for its node and inherited only by its sub-DAG | R-LANG-6 | None | agreed (r20) |
| D177 | `'…'` is a glob/selector literal wherever it appears; `"…"` is a string that becomes a selector only in a selector position | D-3 | If the single quote proves confusing, add an explicit `glob(…)` spelling and deprecate | agreed (r20) |
| D178 | Builders are a narrow value type (not objects): immutable, member-first `.segment`, no open handle | D-8 | If builders prove to complicate serialisation or equality, collapse them to plain values plus verbs | agreed (r20) |
| D179 | `job(callable, env?, …)` plus `.dispatch()`; `jobs.*` remains the read side | D-7 | None | agreed (r20) |
| D180 | The contract's states are named Skeleton / Resolved / Anchored; `apply` requires Anchored | plan §3 | None | agreed (r20) |
| D181 | `codex-lang` lowers in four passes: canonicalise → dispatch → ground → emit | §29.1 | None | agreed (r20) |
| D182 | Ambiguities are scanned at table load, not only at call time; the built-in table is immutable (no redefinition of a prelude method) | research V313–V317 | If a legitimate override is wanted, it is a mounted method (T3), never an edit | agreed (r20 research) |
| D183 | Glob is one dialect stated in the spec (`**`, no `*` across `/`, no-match empty); regex always explicit | V320–V321 | None | agreed (r20 research) |
| D184 | `type` is entry kind and `mime` is content type; the two are separate predicates | V322 | None | agreed (r20 research) |
| D185 | `@unset`/`@clear` exist; a job's environment is snapshotted at dispatch; job handle is the query surface | V323–V325 | None | agreed (r20 research) |
| D186 | Builders key on their canonical AST; captured values are data, not closures | V326 | None | agreed (r20 research) |
| D189 | The decoder engine is `llama-cpp-2 =0.1.161` (`common`, `metal`, `llguidance`; `+openmp` on Linux) with `llguidance 1.11.0` / `toktrie 1.11.0`; the JSON Schema is compiled by LLGuidance per turn; GBNF is a fallback only; `mistral.rs`, `candle`, `mlx-rs` and `ort`-as-decoder rejected (supersedes the broad-build clause of D188) | 2-R33 | If a model needs an architecture the crate cannot load, `llama-cpp-4` is the escape hatch; re-run `maskcheck`/`tokcheck` on any bump | agreed (v3.6) |
| D190 | The runtime profile is measured and pinned (8192/4096 ctx, 4 threads, batch 4096, default ubatch, flash auto, KV f16, mmap on, mlock off, `-ngl 99`, one context per process); prefix/KV state reuse by `state_seq_get`/`state_seq_set` is mandatory on the runtime path | 2-R37 | A knob returns only with a 20-doc quality run and a turn-total measurement | agreed (v3.6) |
| D191 | The model ladder is closed: 2B standard, 4B thorough (2.2× latency, 3.2 GB, +2.6/+1.7 pp at the matched 50), no light tier; D171 closed | 2-R36 | Reopen the ultra-light tier only if a 1.2–1.7B candidate meets the bar of §32.8 | agreed (v3.6) |
| D192 | The extraction pipeline is protocol `23`: field-record cards with a content-hash derivation DAG, stages 0–6, gates G1–G8, model on residue only, confidence score + derived bucket, extractive description with gated synth, consensus annotation-only | 2-R25–R31 | A mapping change is a new version, not an edit; a gate is added only with a measured gain | agreed (v3.6) |
| D193 | The program graph is protocol `24`: eleven node types, twelve edge types, operations keyed `(name, label)` for ≥ 2 hosts, label the only cross-host join key, class on `resolves_to`, resolver errors never substitute, semantic hits are references | 2-R34 | A third cross-program vocabulary layer is Q102; the confidence floor in the resolver is Q101 | agreed (v3.6) |
| D194 | The runtime contract is the per-turn grammar compiled from the retrieved candidates plus an error branch; history N=3; the grammar is a UX/safety floor, not the security boundary | 2-R35 | A refusal path of its own is Q100; retrieval needs a reranker before it is a user-facing entry point | agreed (v3.6) |
| D195 | Both adapters are closed no-go — `E-adapter` (extraction) and `H-runtime-adapter`/`H-neg`; nothing is shipped; the three revisit conditions of each are recorded | 2-R32, 2-R38 | Revisit only under the recorded conditions: paraphrased intents at deployment width, task-eval checkpoints, a larger host | agreed (v3.6) |
| D196 | The deferred register is restated with status per hook and the remaining open items are named | §T.10 | Each item is a named hook; none is rejected | agreed (v3.6) |
| D197 | The root is a ledger of claims: every stored fact is subject — predicate — value with a source line; cards, docs, graph, lingual text and state are views over it — append-only, content-addressed, idempotent | 28 §1–§4 | A second store of truth would have to be shown to be necessary; parity 100 % against the ledger is the bar | agreed (v3.7) |
| D198 | Six subject classes — program, system, package, doc, construct, context — with `level` and `landscape` as attributes, never classes | 28 §2 | A new top class is added only when no subclass of the six fits | agreed (v3.7) |
| D199 | Nine source tiers T1–T9, one per claim, and authority as a predicate × tier matrix rather than a global order; conflicts keep every claim | 28 §3, §5 | A predicate group with no stated order is a Q | agreed (v3.7) |
| D200 | Admission rules and the licence ledger: anchored, mapped never merged, licence recorded per claim, a licence gates shipping and never evaluation, no silent overwrite | 28 §6 | Shipping terms are a separate, later decision per source | agreed (v3.7) |
| D201 | External metadata (T7) enters through one adapter → mapper → validator → ledger contract per source, as claims on existing subjects, never as card-schema fields | 28 §7, 2-R66a–d | A T7 field becomes a card field only as a schema decision with its own gate | agreed (v3.7) |
| D202 | Every documentation page present on a family is a doc subject (and a lingual subject) with a level — program, system, development — whether or not a card owns it | 27 §1–§2, 2-R45, 2-R26 §13 | A page is re-classified with a recorded reason | agreed (v3.7) |
| D203 | Configuration state is three planes — declared, observed, effective — over eight layers L0–L7, precedence per knob family; a deviation is a relation, an effective value is derived | 25 §1–§2 | The planes are read by the capability level L3 | agreed (v3.7) |
| D204 | Lingual vendoring: every text the graph ships is produced and gated; span-anchored kinds use `ling-gate-v1.2` (short-anchor leniency, the evidence vocabulary) | 26 §14–§15, 2-R67, 2-R69 | A gate change needs a calibration run on the holdout before it is enabled | agreed (v3.7) |
| D205 | The extraction design is a context plan per kind (`ctxplan-v1`: main block plus named additional blocks with role, feed, budget and rule) and a mappable-field inventory; auxiliaries stay in the store and are assembled at dispatch | 26 §16 (§4b–§4d), 2-R71 | No per-field prose template; §6 stands | agreed (v3.7) |
| D206 | No long produce before the design is verified on a stratified holdout suite (`LINGUAL-cases-v2`, 599 cases, 420 dev / 179 holdout) | 2-R71 | A re-produce is hours of GPU; the holdout comes first | agreed (v3.7) |
| D207 | The produce model is 4B `card.description` with a sentence-boundary cut at the cap; the ultra tier buys nothing on cards; option texts are not produced | 2-R68, 2-R70 | Revisit option text only with a different prompt, measured on the same gate | agreed (v3.7) |
| D208 | A capability is a function, not a name or a version; satisfaction is as-shipped, by equivalent, gap → package, or `no_equivalent`; normalization installs only where a gap exists | 31 §1–§4 | Name and version parity are not goals | agreed (v3.7) |
| D209 | A capability is a record with a level facet L0–L3 per family × host, tied to the state planes, and its fields are claims (a card is not the unit) | 34 §1–§3 | L4 is not defined; the level is not a quality judgement | agreed (v3.7) |
| D210 | The card schema gains the additive `subcommands[]` envelope (v1.2): one record per captured sub-command node, `[]` + `pending` where none was captured | protocol 23, field 2.16; 2-R74 | A 1.0/1.1 card validates unchanged | agreed (v3.7) |
| D211 | The system landscape is the full acquisition surface — 51 classes in 20 groups, 452 enumerators, a mode per class per family — and exhaustiveness is proved by a universe census, a coverage diff and negative claims | 33 §2–§4, 2-R64, 2-R65a–c | A class without a mode cannot enter the catalogue | agreed (v3.7) |
| D212 | The data stores are named by landscape (`data/{programs,development,system,packages,container-extension}`; derived `data/{cards,cards-development,docs,docs-development}`) and read as ledger views | 32 §4, 2-R52–R62 | One rename; a derived store is rebuilt, never edited | agreed (v3.7) |
| D213 | One native Lima VM per family replaces the container harvest; verify fails the build on any loss against the container snapshot; containers are retired after the cutover audit | 32 §1–§7, 2-R60, 2-R62 | A loss blocks retirement until it is explained | agreed (v3.7) |
| D214 | The distillation survey's findings are adopted as named hooks P1–P9 (evidence pack, atomic-claim support check, contextual unit text X1, synthetic queries, sufficiency gate, lexical-first intent index, ultra → 4B corpus, reranker distillation, invariant prefix); the rejections are recorded | 2-R72 §6–§7, §25.9 | Each hook is measured on its own bench before it is enabled | agreed (v3.7) |
| D215 | A capture failure is recorded as a failure, never stored as text; a contaminated card is re-derived from a clean source or left empty pending | 2-R76 | The census numbers derived from such cards are withdrawn | agreed (v3.7) |

## Annex F — Open questions

> **In brief** — *Concept:* the open questions, Q1–Q94: each with the candidates considered and what would settle it · *Basis:* every round; the unresolved comments · *Stance:* an open question is written with its options, so answering it is a pick, not a debate · *Implementation:* Q41 (second configuration view) is the oldest open item in the UI area · *Edges:* the forced defaults in §1.11 are suggestions, not decisions

Each carries a default so the document is usable while the question is open. "Decides" is who can
close it.

| ID | Question | Default in v0.1 | Decides |
|---|---|---|---|
| Q1 | Captured binary or native implementation? (raised T3, never answered) | both, chosen per item (D6) | user |
| Q2 | Is the invented surface acceptable, or should it stay path-only and embed an engine? | path + verbs; Rhai later (D2) | closed — the language is first-class (D23, §8) |
| Q3 | Which formats are in v0.1? (asked twice in T4, never answered) | wave 1: fish, JSON, TOML, plist (read), CSV (read), dotenv, INI; wave 2: zsh/bash, YAML (read) | user |
| Q4 | On-the-fly vs lazy capture of package descriptions (his own hedge, T5) | two-stage; descriptions are an explicit fetch (D9) | user |
| Q5 | Naming. `codex` is taken on crates.io (Typst's Unicode-notation crate) and `openai/codex` exists; `codex-engine` is free | working name `codex-engine`, no rename now; settle before any public release | user |
| Q6 | Auto-generated `@desc` as default, or authored only? | generated, marked `@desc_origin = "generated"`, authored overrides | user |
| Q7 | Does an agent write need confirmation each time, or is a write-scoped grant enough? | grant = write inside roots; confirm only outside roots / `--detach` | user |
| Q8 | Reranker: on, off, or optional? (it costs 1.1 GB, V22) | optional, off by default, behind a flag and a measured gate | user + measurement |
| Q9 | Journal pending writes for crash durability? | no journal in v1; flush on idle and on shutdown | user |
| Q10 | Expose `exec` at all in v1? (widest surface) | yes, per-grant allowlist, argv only (D15) | user |
| Q11 | Job body syntax | verb sequences, no control flow (D2) | closed — the language of §8 (D23) |
| Q12 | TUI at v0.1 or REPL first? | REPL/CLI first; TUI at M5 | user |
| Q13 | What is the cap on `semantic_coverage` before recall answers "semantic not ready"? | 60% of tier-2 nodes, configurable | implementer |
| Q14 | Does the daemon ever index `/etc` by default, or only on request? | read lazily, embed only on request (privacy of system config is lower, but volume is high) | user |
| Q15 | How many components get an authored recipe in the seed, and chosen by what? | top ~150 by install popularity of the manager in use, plus every shell, editor and terminal multiplexer; the long tail is served by convention (§7.9) | user |
| Q16 | Which shell-compatibility level is the v1 promise? | L1 (§8.7); L2 is a roadmap item, L3 is explicitly not promised | user |
| Q17 | Which tier is the default on a machine that could run either? | `full` if the machine has ≥ 16 GB RAM and the model was already cached, else `lite`; always the user's explicit choice in `config.toml` | user |
| Q18 | Does `machine` mode (§6.2) ship in v1 or after `personal` is usable? | `personal` first (it is the whole product for one user); `machine` mode's socket, worker and broker paths are built at M6 but not the default | user |
| Q19 | Which pane-focus keys can be promised across terminals? Some terminals consume the chords before the program sees them: macOS Mission Control owns `Ctrl+arrows`, Terminal.app's Option is not Meta by default, kitty defaults `macos_option_as_alt = no`, VS Code catches `Ctrl+F`/`Ctrl+P` | `Alt+hjkl` is primary, `Ctrl+arrows` an alias delivered only when the probe sees it; a startup probe offers the `Ctrl+b` prefix preset when it does not; `Ctrl+g` lock is always available; a `tmux` preset ships for muscle memory | user |
| Q20 | Which tools are hosted as programs and which get native panes? | host: interactive tools whose value *is* their UI (`lazygit`, `yazi`, `broot`, `htop`, `btop`, `ncdu`, `fresh`, `tig`, `gitui`, `hunk`); native: anything that is a projection of cells (listings, tables, diffs of pending writes, recall cards) | user |
| Q21 | Are micro-panes on by default? | on, with three at most, never focused, dismiss-on-completion and a suppress list per rule (D34); if the first review round finds it noisy, switch to opt-in per rule family | user |
| Q22 | What fits in the default bars at 80 columns? | top: cwd (truncated), git branch + dirt counters, time; bottom: state, jobs, load. Everything else is width-gated (§21.7) | user |
| Q23 | How much scrollback does a relay pane keep? | 2,000 lines per pane by default (`--host-scrollback`), halved when more than four host panes are open; alt-screen programs have no scrollback by definition | implementer |
| Q24 | Do graphics protocols (sixel, kitty, iTerm inline images) ever run in relay, or only in handover? | handover only in v1; the relay refuses and offers the handover — pass-through would need the emulator to own cell-cursor placement of graphics, which is the one thing a relay cannot fake | user |
| Q25 | Where do session files live by default? | the user's state dir, date-partitioned; project-local `.codex/sessions/` only on request | user |
| Q26 | Do agent steps capture full arguments and results by default? | full for the user's own sessions; for a third-party agent, `meta` unless its grant includes `sessions.read` | user |
| Q27 | What is the retention default? | 90 days or 1 GB (whichever first) then compress; pinned sessions kept; `session gc` shows what would go | user |
| Q28 | One file per workspace session with user and agent steps interleaved, or separate files per actor? | one file, steps carry the actor — the order *is* the record | user |
| Q29 | Compress archived sessions with zstd by default? | no by default (grep-able); opt-in per config; compress on archive after retention age | user |
| Q30 | Which border preset is the default? | `single` widgets, heavy focus, `double` for modals, `rounded` popups; ASCII profile maps to plain | closed — `rounded` is the default family (D55, C38); sharp families remain selectable |
| Q31 | Are session cards embedded into the recall index (semantic)? | no — sessions have their own card filter; embedding them into the machine index makes "find a config" ambiguous | user |
| Q32 | Are metric samples recorded in the session journal? | no — rings are memory; a session records that a widget existed, not its samples | user |
| Q33 | Is the echo on by default, and in which form? | on, `compact` | user |
| Q34 | Which glyph tier is the default on a terminal that declares nothing? | `unicode`; `nerd` only after `:glyphs test` or an explicit setting | user |
| Q35 | Which six families are the default theme set? | the research's six (Catppuccin, Tokyo Night, Gruvbox, One Dark, Nord, Solarized); the 60–70% claim is a planning assumption, not measured | user |
| Q36 | May the program install fonts into the user's font directory? | on request only (`codex fonts install`), never silently; `uninstall` reverses it | user |
| Q37 | Does the `nerd` tier use the whole icon font or only the icons in the meaning table? | only the table's icons (about 25 glyphs); the rest of the font is there but unused | user |
| Q38 | Do gradients apply to text foregrounds (a wordmark, a title)? | no — chrome surfaces only; text stays one token | user |
| Q39 | Is the pointer on by default? | yes on a TTY (`mouse = "auto"`), off on a non-TTY; `off` is one setting | user |
| Q40 | Is `depth.edge` (the soft shadow) on in the default theme? | no; a theme may turn it on | user |
| Q41 | Is the second view announced in C44 the natural-language view of the next round? | deferred: recorded, not invented | user |
| Q42 | Is the 25-theme list as shipped approved (including `tron-legacy` with its CC BY-NC-SA provenance note)? | yes, pending review of the list | user |
| Q43 | Which plane does the view open on? | `program` when it has entries, else `user-shell`; the sidebar remembers the last choice | user |
| Q44 | Does the multi-context view generalise to non-env settings (switches, options), or is env the first instance? | the model generalises; the view ships env-only and grows a tab per domain later | user |
| Q45 | Is a session `:let` recorded in the journal? | by name only (`:let FOO`), never the value | user |
| Q46 | May the view edit `user-login` (launchctl domain) without a per-write confirmation? | no — consent per write; a "session-only" switch avoids it | user |
| Q47 | Is the `strings` scan for env names on by default? | no, opt-in (it is noise, and it reads binaries) | user |
| Q48 | Which theme when the terminal palette cannot be read? | `vesper` (top of the rubric), not a guess at the terminal | user |
| Q49 | Is `?` the only escape into the planner? | yes: `?`, `:ask`, palette, `intent.plan`; a line that parses as grammar is never sent to NL | user |
| Q50 | What is the default "recent" window? | 7 days, printed in the dry-run and one key to change | user |
| Q51 | May the planner install a tool without a per-install confirmation? | no; the install is a step, always confirmed (or granted to the agent) | user |
| Q52 | Is the agent's evidence page size 20 items? | yes, `intent.<id>.items(n, after)` | user |
| Q53 | Are confirmed plans immutable (re-validated by CAS, never edited)? | yes; a changed graph makes the plan `stale` | user |
| Q54 | Does NL need a model at all? | no for the enumeration/plan construction; a model parses the sentence when the grammar parser cannot | user |
| Q55 | Is the dry-run text the undo journal's source? | yes, recorded at confirmation | user |
| Q56 | When install is not permitted, does the plan stop or offer the nearest capability? | offers the nearest capability and reports `cannot` for the rest | user |
| Q57 | Is a small model ever required for the intent endpoint? | no — optional 1.7B-class parser only, off by default | user |
| Q58 | Should the baseline toolchain install itself on first run? | not silently: one consent for the curated set, or opt-in per tool | user |
| Q59 | Which small model, if any, ships as the optional parser? | model-agnostic via llama.cpp with JSON schema; sized ≤ 2 GB; a 1.7B class measured adequate | user |
| Q60 | Are the extension families a fixed set? | fixed shortlist (core, data, text, media, archive, net, sec, dev, docs, ai) + user-defined TOML | user |
| Q61 | Is the toolchain per workspace or per session? | per workspace, `:toolchain use <id>` for a session override | user |
| Q62 | When does `gc` remove an artifact? | when no enabled extension requires it and it has not been used for 30 days | user |
| Q63 | Default scope: user or system? | user; `--system` opt-in | user |
| Q64 | Drain budget? | 60 s default, per-job remaining known; defer if exceeded | user |
| Q65 | Generation count kept? | two (current + previous); gc removes the third | user |
| Q66 | Is `SO_REUSEPORT` used? | no: manager-owned socket or SCM_RIGHTS | user |
| Q67 | Motion default? | `full`; `minimal` and `reduced` available; auto-reduced on dumb terminals | user |
| Q68 | Should the daemon segment show other users' jobs? | only as `(n other)`/`busy` when they delay us | user |
| Q69 | Should the status line animate when idle? | no | user |
| Q70 | Is the default set installed whole on first query, or only the named tool? | whole set (consent shown), optionals never | user |
| Q71 | What is the threshold for "default" tools? | CLI < 100 MB, permissive, no daemon/login | user |
| Q72 | Are languages tiered as in §12.3? | core / preferred / optional as written | user |
| Q73 | Should `dev.files` views exist without their toolset? | no: fs stays, view appears with the toolset | user |
| Q74 | Is container a root domain? | yes | user |
| Q75 | Where do default toolsets live for seeding? | TOML seeds per subdomain shipped with releases (§12.1) | user |
| Q76 | Is Terraform default or optional? | optional; `tofu` is the default (BUSL-1.1 noted) | user |
| Q77 | Embed mime-db and linguist, parse shared-mime-info at runtime? | yes (licence-driven) | user |
| Q78 | Is `type.<mime>` the join node to views and tools? | yes | user |
| Q79 | Which popularity sources count? | brew analytics, popcon, pkgstats, npm/pypi/crates downloads, stars; each with source and date | user |
| Q80 | Are ranking weights fixed? | defaults as D106, tunable per capability | user |
| Q81 | Should Nix be installed by default? | no — offered once, consented, reversible | user |
| Q82 | Are catalogue dumps cached or shipped? | cached, evictable; only seeds ship | user |
| Q83 | Do we parse NixOS option modules for config paths? | yes, lazily for the module in question | user |
| Q84 | Is the intent plan literally a contract? | yes — one envelope | user |
| Q85 | Who arbitrates conflicts? | only the daemon; leases on write sets | user |
| Q86 | Does a running node get preempted? | no; drained; queued nodes may be preempted | user |
| Q87 | Is `uncertain` distinct from `failed`? | yes | user |
| Q88 | How many candidates in the popup? | ≤ 5 visible, counter shown | user |
| Q89 | Does Enter accept ghost text? | no | user |
| Q90 | Are denied paths ever shown? | no | user |
| Q91 | Are `net.port.listen` results partial without root? | yes, marked partial | user |
| Q92 | Is `net.addr.public` cached? | no — opt-in probe only | user |
| Q93 | Should Nix be the universal package substrate (nixpkgs as the base catalogue and acquisition route, native managers as fallback) rather than harvesting each distribution's catalogue? | research deleg_5c74fba2; lands in §13.8 | the research comparison (coverage, cost, native-only remainder) | **answered 2026-12-22 — nix-primary with native fallback (D124)** |
| Q94 | What is the exact leaf list of the `sys` taxonomy (150–250 cells), with source, field, cost and permission per platform? | research deleg_c215abca (task 1); lands as Appendix L | the research outline, then a review pass | **answered — Annex L** |
| Q95 | Should `files("md")` sniff content types eagerly, or only when the extension is inconclusive? | open | content sniffing has a cost on large directories |
| Q96 | Is contextual elevation triggered by the session focus, by the argument kinds, or both? | both, with focus first (listed) | a wrong guess shows a verb that is not relevant |
| Q97 | Is a shadowing confirmation per session or persisted per user? | persisted per user in `lang.shadowing` | re-asking each session is friction; persisting may surprise |
| Q98 | Does a load-time ambiguity block the verb (hard error) or warn and defer to the call? | open — v3.5 says the scan reports and the call still picks | a hard block stalls a table with one stale pair |
| Q99 | Is `@clear` allowed on a `pkg`/`job` call that needs `PATH`? | open — `@clear` plus explicit `PATH` only | clearing PATH breaks the child silently |
| Q100 | How does the runtime refuse? The 2B never uses the error branch (0/4 ambiguous, 16/17 unavailable answered with a call) | open — an explicit `abstain`/`confidence` field plus a candidate-set score threshold | a refusal that the model can decline to emit is not a refusal |
| Q101 | Should the resolver refuse a low-confidence behaviour? | open — return it and let the caller decide (`score < 0.40` as caller policy) | a floor hides real options on thin documentation |
| Q102 | Is there a third, cross-program behaviour vocabulary above the `(name, label)` operations? | open — no third layer yet; cross-program semantic search only | a global verb namespace is a different contract |
| Q103 | What is the lifecycle of a `proposed` subject — when does an unmapped external record become a real subject? | closed — proposed subjects are existent placeholders; promotion is never automatic; the rule is applicability (the claim applies to an existent real subject), batch approval (§28 §15) | closed — owner (2-R83) |
| Q104 | How does a query show the losing claims of a conflict? | closed — the accepted claim is the current resolution; conflicts are kept as fallback, ghosted in TUIs, shown on request (vocabulary current/fallback/complement/unsupported/proposed/superseded/unresolved; §28 §12) | closed — owner (2-R82) |
| Q105 | Is T7 text stored verbatim (licence permitting) or as a pointer with a local cache? | closed — pointer + cache; verbatim only where the licence permits and attribution travels; unstated = pointer only; texts are build-time assets (§28 §13, §35 §10) | closed — owner (2-R82/2-R83) |
| Q106 | Claim-id granularity: content-addressed or sequential with a source-local key? | closed — content-addressed ids stay (sha256 of subject, predicate, value_hash, source_hash), plus a short display id (base32 prefix of the hash, collision-checked); hashed intermediaries documented (§28 §15.9) | closed — owner (2-R83) |
| Q107 | How does the ledger scale at ≈ 94k options × ~4 predicates × tiers? | open — 2.6M claims today at 5 GB JSONL / 1.72 GB index; partition by source and tier | the estimate is 3–5× the current size |
| Q108 | Do doc pages need an evidence pack (context plan), or is the man-page block sufficient? | closed — doc pages get an evidence pack (context plan `ctxplan-v1/doc.page`, prompt `P-doc-v1`; §26 §18); ablation queued on the GPU lease (A14) | closed — owner (2-R83) |
| Q109 | Is the exit-status semantics of a package manager curated (T5) or parsed from the docs store? | closed — both: curated and parsed from the docs store, part of the package-operation outcome contract with intermediate states and provenance (§34 §14) | closed — owner (2-R82) |
| Q110 | Does the ultra → 4B distillation corpus take only accepted rows (precision) or also ultra rows the 4B fails (recall)? | closed — accepted rows first (precision); failed rows kept beside it for a later recall pass (§28 §15.11; A6/P7) | closed — owner (2-R83) |
| Q119 | How does a routine capture an arbitrary binary — recipe or generic proxy? | recipe per binary; a generic `CommandProxy` with a parsed `--help`; both, proxy first | user — a spike on 20 common binaries |

## Annex G — Traceability

> **In brief** — *Concept:* the traceability ledger: requirement → section, turn → what it contributed, sections that exist with no requirement behind them · *Basis:* the register; the turn-by-turn analysis · *Stance:* nothing is stated without a source — a turn, a comment or an explicit (spec) mark · *Implementation:* the third table (§G.3) lists the spec-originated sections honestly · *Edges:* the (spec) sections are the ones to challenge first in review

### G.1 Requirement → section

| Requirement | Section(s) |
|---|---|
| R1, R13, R14, R15, R16, R22 | §B capture, §7.5 domains, §25.7 package sources |
| R2, R3, R10, R11 | §7.1 values, §7.2 grammar, §7.4 facets |
| R4, R5, R29 | §7.6 routines and binaries |
| R6, R8, R9 | §24 write path (whole), §24.6 history |
| R12 | §7.3 adapters, §6.1 dependency rules |
| R17, R24, R26 | §17.7 TUI, §7.7 provider table |
| R18, R20, R25, R27, R30 | §25 discovery (whole), §25.7, §25.8 |
| R19, R21 | §17.2 MCP tools, §19.2 grants |
| R23 | §17.2 `jobs`, §B presentation |
| R28 | §7.2 grammar, §8 |
| R31, R32 | §8.1–§8.4 language and postfix composition |
| R33 | §8.6 switch schemas |
| R34 | §7.11 units, math, regex |
| R35 | §7.8 layers and precedence |
| R36 | §7.9 components |
| R37 | §7.10 context |
| R38 | §7.3 adapter contract (registry), §7.3 format table |
| R39 | §7.12 domain registry |
| R40 | §6.2 process model, §4.3, §19.9 |
| R41 | §I.5 model tiers, NFR14 |
| R42 | §8.7 shell levels |
| R43 | §7.9 surface kinds, cli annex §3 |
| R44 | §7.7 roles, §21.5 |
| R45, R46 | §21.5 hosting modes |
| R47 | §21.3 key map |
| R48 | §21.6 micro-panes |
| R49 | §21.7 status bars |
| R50, R51 | §21.9 find modal, inline edit |
| R52 | §21.8 themes |
| R53 | §21.11 progress and operations |
| R54 | §21.10 physics |
| R55 | §21.5 capability policy |
| R56 | §21.6, §21.7 user data |
| R57, R66 | §22.1–§22.2, §22.10 |
| R58, R59 | §22.3–§22.4 |
| R60, R62 | §22.7 |
| R61, R65 | §21.9 |
| R63 | §22.5 |
| R64 | §22.6, §19.5 |
| R67, R68 | §21.7 |
| R69, R70 | §21.13 |
| R71 | §21.15 |
| R72, R73 | §21.14, §21.14.1 |
| R74, R75 | §22.11, §22.7 |
| R76, R77 | §21.16.1–§21.16.2 |
| R78 | §21.16.4 |
| R79 | §21.16.5 |
| R80 | §21.16.3, §21.11 |
| R81, R82 | §21.11 |
| R83, R84 | §21.17 |
| R85 | §21.13.1 |
| R86, R87 | §21.13.2, §21.18.2 |
| R88 | §21.18.1 |
| R89, R90 | §21.18.3 |
| R91 | §21.18.3 |
| R92, R93 | §21.13.2–§21.13.3 |
| R94, R95, R100 | §10.1–§10.3 |
| R96, R97, R98 | §10.6 |
| R99 | §10.4 |
| R101, R102 | §10.5 |
| R103, R104 | §10.7, §10.4 |
| R105 | §3.3 |
| R106, R118 | §15.1 |
| R107, R115 | §15.2, §15.7 |
| R108 | §15.3 |
| R109, R110 | §15.4 |
| R111, R112, R113 | §15.5 |
| R114 | §15.6 |
| R116 | §15.8 |
| R117 | §15.9 |
| R119, R120, R121 | §11.1–§11.2 |
| R122, R123, R124 | §11.3 |
| R125, R126, R130 | §11.4 |
| R128, R129 | §11.5 |
| R127, R131 | §11.6 |
| R132–R134 | §18.1–§18.2 |
| R136, R139 | §18.3 |
| R135 | §18.4 |
| R137, R138, R140 | §18.5 |
| R141 | §18.6 |
| R142–R144 | §21.7.2 |
| R145–R147 | §21.19 |
| R148–R149 | §12.1–§12.2 |
| R150–R151 | §12.3 |
| R152–R153, R155 | §12.4 |
| R158 | §12.5 |
| R160 | §12.6 |
| R159 | §12.7 |
| R156 | §12.8 |
| R161–R164 | §13.2–§13.4 |
| R165–R166, R169 | §13.5, §13.7 |
| R167–R168 | §13.6 |
| R170–R171 | §13.8 |
| R172–R174 | §16.1–§16.2, §16.5 |
| R175 | §16.6 |
| R176–R177 | §16.3, §16.8 |
| R178 | §13.8 |
| R179–R180, R183 | §14.2–§14.4, §14.8 |
| R181–R182 | §14.5–§14.6 |
| R184–R185 | §14.7 |
| R154, R157 | §12.9 |
| D29, D30 | §7.7 provider defaults, §8.6 schema sources, cli annex §4 |
| NFR1–NFR3, NFR11, NFR12 | §I budgets, §9.2 rules |
| NFR4, NFR7 | §19.5 secrets, §25.7 fetch modes |
| NFR5, NFR6 | §I.3 footprint |
| NFR8, NFR9 | §6.2 process model, §D CI |
| NFR10 | §24.4 validation, §J invariants |
| NFR13 | §4.2 placement rule, §I.2 bench |
| NFR14 | §I.5 lite tier |
| NFR15 | §19.9 multi-user sessions |
| NFR16 | §I.4 support matrix |
| R186–R197 | round-11/12 additions: §7.13, §7.14, §21.8, §13.6, §25.4, §22.12→§16.12 (per-ID rows in Annex B) |
| R198–R205 | §7.14, §16.12, §26.10–§26.13 |
| R206–R212 | §27.15 (§27.4, §26) |
| NFR17–NFR64 | §I.2, Annex C (round 7–12 budgets) |
| D31–D133 | Annex E (full register; D133 replaces the duplicate D108) |
| C87-1–C87-37 | Annex M (round-14 decisions; applied across §6–§29) |
| R235–R248, D134–D140, NFR65–NFR69 | §30–§31, Annex I.6, Annex N (round 15) |

### G.2 Turn → what it contributed

| Turn | Contributed |
|---|---|
| T1 | Taste profile (checkable, zero-cost, small surface); no requirement |
| T2 | G1, R1, R2, R3, language = Rust, ecosystem-first criterion |
| T3 | R4, R5, R6, the two-branch question (Q1), the `functions.*`/`dir.*` naming |
| T4 | R8, R9, R10, R11, R12, R28; the `@facet`/`|>`/`set`/`rollback` shape (adopted) |
| T5 | R13–R21, "the most important aspect" (agents), per-user/per-agent consolidation |
| T6 | R22–R26, graph agreement, no-compromise search |
| T7 | NFR6/NFR7, D10, the refusal of multi-GB models |
| T8 | R27, R30, the jina preference |

### G.3 Sections with no requirement behind them (spec-originated)

§9 coherence, §24.3 anchors, §24.4 validation, §24.5 commit sequence, §24.8 refusals, §17.3 error
taxonomy, §17.4 pagination, §19 security (except R21), §J testing, §D milestones, and (v0.2)
§7.8–§7.12's mechanics (the layer-pair table, the recipe format, the switch-schema types), §8.3,
§8.8, §19.9. These are the gap list: the parts the conversation did not address and that a system
of this kind cannot do without.
