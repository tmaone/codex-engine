# Part II — Architecture

*Chapters 6–19: architecture · the data model and the root taxonomy · the language · coherence · planes · toolchains · domains · knowledge · top-down grounding · intent · the contract · interfaces · service · security*

**What this part answers.** how the system is designed: its components and their boundaries, the data model and the root taxonomy, the languages it speaks, how it stays coherent, how it grounds tools and knowledge, how a request becomes a contract, what its interface and security are — with the design choices, the compromises and the technical assessment behind each.

**Boundary.** This is design, not concept (Part I) and not algorithm (Part IV). The research annexes are cited where a choice rests on a measured fact.

**Commentary.** The order is the dependency order: model before language, grounding before top-down, contract before interfaces. §7.2 is the anchor — everything else is a resolver, an adapter or a client of the graph.

---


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
  except through the buffer it was handed; that is what makes the round-trip property test (P1–P3)
  possible.
- `codex-write` is the only crate that calls `rename(2)`. Nothing else in the workspace may write.
- `codex-daemon` is the only crate that spawns watchers or holds long-lived state.

### 6.2 Process model (C4 revision)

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

### 6.3 Where state lives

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


## 7. Data model and addressing

> **In brief** — *Concept:* the model: values, the cell-path grammar, adapters, facets, domains, routines and providers, resolution layers, components, context, units, and the registry · *Basis:* the provider table (R26) and the modern-CLI survey · *Stance:* the graph is a lazy view over the live machine; adapters sniff, parse, plan and validate; every entity has one address · *Implementation:* mount resolvers and change feeds are object-safe registration points; `dev`, `container` and `net` joined the domain table in v0.10–v0.12 · *Edges:* the two-branch question (recipe vs generic proxy, Q1) is still open

### 7.1 Values and nodes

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
must not break `fs.*`. A failed node yields `Value::Error` with a code (§17.3) and keeps its
siblings readable.

### 7.2 Grammar

This is the **path and facet surface** — the part a single expression needs. From v0.2 the full
language (statements, calls, blocks, postfix application, imports) is §8; the productions below
are a strict subset of it. `lowercase.dotted.path` still means what it meant in v0.1, with two
additions: a segment may be followed by `(args)` (call, §8.4) and a leading name may be an alias
from `ctx` (§7.10).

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

### 7.3 Adapters and the format contract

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
| registry (env) | — | n/a | n/a | — | `env.PATH` is a view of the process env of the *daemon*, see §9.6 |
| nix expressions | tree-sitter-nix | **never** | — | — | source files are the user's; the store is immutable (V33) |
| unknown text | — | refused | — | — | `Opaque`, with `@desc` naming the magic bytes |

### 7.4 Facets

| Facet | Type | Meaning |
|---|---|---|
| `@value` | Value | the value itself (default facet when omitted) |
| `@type` | string | declared or inferred type (`Int(1..128)`, `Path`, `Table[name,kind,size]`) |
| `@desc` | string | authored or generated description; `@desc_origin` says which |
| `@prev` | Value | previous value (ring depth 8) |
| `@history` | list | `[{epoch, value, agent, ts}]` from snapshots/history |
| `@source` | string | `path:line:col` of the value in its file |
| `@tier` | 0·1·2 | provenance class (§A) |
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
(`@shadowed`, `@derived_conf`) §7.8; `@allowed` (the set a `declaration` confers) §7.8;
`@component` / `@component_src` / `@coverage` / `@incomplete` §7.9; `@scope` / `@by` on ctx entries
§7.10; `@switches` / `@switches_origin` / `@switches_conf` / `@positional` / `@help` §8.6;
`@recent` §7.10; `@libs` §7.12; `@support` (a node on an untested platform) §I.4; `@tier` of a model
in `status`, not a facet.

### 7.5 Domains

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
| `dev` | development: languages, builds, files, databases, data, web, editors (v0.10, §12) | per-subdomain resolvers; toolsets as data; `dev.files.<type>` views over `fs` | mixed | `dev.lang.rust.version`, `dev.db.sqlite."~/app.db".tables`, `dev.web.nginx.sites` |
| `container` | containers as an execution environment (v0.10, §12.7) | runtime CLI (`docker ps`, `buildx`, compose) | 0/1 | `container.docker.ps`, `container.images.count` |
| `net` | the machine's network state (v0.12, §14.7) | `ifconfig`/`ip -j`, `netstat -rn`, `scutil --dns`, `lsof -i`/`ss`, `scutil --proxy`; privileged reads declared | 0/1 | `net.interfaces`, `net.listeners`, `net.proxy.http`, `net.dns.servers` |

Note the deliberate split between `fs` and `config`: the same file is a byte stream in `fs` and a
structure in `config`. `shell.fish.config.functions.greet` is a *view* over
`config."…/config.fish".functions.greet`; both addresses resolve, and `@source` is identical. This
keeps the raw layer honest (nothing is hidden by a parser) while the structured layer stays the one
people and agents would rather write against.

### 7.6 Routines, captured binaries, and the two-branch question (Q1)

Turn 3 left one question deliberately open: capture the existing binary and pipe through it, or
reimplement the capability natively ("perhaps more efficient, but that's a secondary objective").
The specification does not choose globally; it chooses **per item**, because the trade-off is
different for a flag parser and for a filesystem walk (D6).

**Evaluation.** `expr |> cmd arg…` evaluates `cmd` with the left value as its first argument. Three
kinds of callee:

| Kind | Example | Semantics |
|---|---|---|
| Native routine (`fn.*`) | `fn.take 10`, `fn.sort_text --by name --reverse` | in-process, pure, no subprocess; used by the TUI and by pipelines; cacheable by (args, epoch) |
| Codec operation (`ops.*`) | `ops.list`, `ops.view`, `ops.disk`, `ops.ports` | routed through the provider table (§7.7); picks a modern provider when configured (R26), else the native implementation |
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
argument (prompt-injection containment, §19.3).

### 7.7 Provider table (R26)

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
§4.1): `fd` for find, `rg --json` for content search, `ast-grep` for structural search, `eza` for
display listings (records come from our own resolver — never from a listing tool), `gdu -o` for
disk trees with `ncdu`'s JSON as the interchange format, `duf --json` for mounts, `procs --json`
for processes, `lsof -J` for ports, `bat` for text previews, `delta --no-git-config` for diffs,
`glow` for markdown, `chafa` for images, `atuin` for history, `carapace` specs for completion and
flag metadata, `fastfetch --format json` and `macmon` for facts, `pueue` optionally behind
`jobs.*`, `zoxide` for jumps. `dua` is **not** a data default (interactive-first, no JSON
contract) — but since round 2 it is a first-class *display* provider, not an exclusion: `yazi`,
`broot`, `lazygit`, `btop`, `bottom`, `gping`, `termshark`, `hunk`, `fresh` and `dua` are the tools
the workspace **hosts** (§21.5).

Two rules that fall out of the survey, revised in v0.3 (C16):

1. **Three roles, not three tiers — nothing is sidelined for lacking JSON.** Every class-level tool
   gets one or more roles, recorded as `role = "data" | "display" | "host"` in the registry:
   - *data* — has a schema (or a contract we can parse); facts come from here. `rg --json`,
     `procs --json`, `duf --json`, `lsof -J`, `difft --display json`, `gdu -o`, `trippy --mode json`,
     `hyperfine --export-json`, `just --dump --format json`.
   - *display* — rendered by our panes for the human (listings, previews, diffs, charts): `eza`,
     `bat`, `delta`, `dust -j`, `glow`, `chafa`, `dua`. Never parsed for facts, always offered.
   - *host* — run as a real interactive program inside a host pane (§21.5): `lazygit`, `yazi`,
     `broot`, `btop`, `htop`, `fresh`, `dua`, `ncdu`, `hunk`, `btop`, `gitui`, `tig`… §21.5 defines
     the two hosting modes and when each applies.
   A tool may hold several roles at once (`fzf` is display, host and a palette building block; `bat`
   is display and a preview provider). Exclusion is an explicit, recorded decision (licence, needs
   root, unmaintained, unsafe), never a side effect of the output format.
2. **Never spawn a TUI for a value, and pin flags on every preview.** `lazygit`, `yazi`, `broot`,
   `hunk`, `zellij` need a controlling terminal and hang or corrupt a non-TTY capture. A preview
   must not be shaped by the file it previews: `delta --no-git-config`, `bat --style=plain`,
   explicit `--color`, no user alias — a repo-local `core.pager` or `yazi.toml` must not change what
   `ops.view` returns. And a *display* invocation is display only: its exit code is not a fact.

This is the "re-associate" behaviour of T6 implemented as data, not as a shell alias.

### 7.8 Resolution layers and precedence (C6)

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
   requires elevation (§19.7); `os_default` and `package` are unwritable by design (`E_MANAGED`).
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

### 7.9 Components: one thing, all its surfaces (C7)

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
  .config        the layer stack of §7.8: package defaults → /etc/fish → ~/.config/fish/config.fish,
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
The survey's host probes are the evidence (cli annex §3): fish keeps config in `~/.config/fish`, history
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

### 7.10 Context: imports, cwd, history (C8)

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

### 7.11 Values: units, math, regex (C11)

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

### 7.12 Domain registry and extension (C13)

Domains are registered as data — name, resolver, kinds, facets, ops — and the built-ins use the same
registration path, so adding one is a crate plus an entry, never a change to the model:

```
env  fs  bin  config  shell  pkg  comp  ctx  fn  jobs        (v0.2)
dev  container  net                                        (v0.10–v0.12, §12, §14.7 — subdomains inside)
lib                                                          (still reserved, below)
```

**The extension hook that answers C1.** The resolver chain is `Vec<Box<dyn MountResolver>>` and the
change feed is `Vec<Box<dyn ChangeSource>>` — both object-safe, both registered at start-up. A
kernel-side or out-of-process projection (a FUSE view of the graph, an EndpointSecurity/kevent
sensor, a kext, a remote resolver) can therefore be added later without touching `Node`, the
grammar, or the adapters. Nothing in v0.2 implements or depends on one; the seam is simply kept
where it would have to be cut.

Two domains were named for phase 2 in v0.2; as of v0.10 **`dev` is built** (§12) and **`container`
is a new root** (§12.7), while `lib` remains the one still reserved:

- **`dev`** — toolchains and compilers: `dev.toolchain.rust.version`, `dev.python.versions`,
  `dev.sdk.xcode`, and the env managers (`mise`, `asdf`, `direnv`) that decide which one is active.
  It is the domain where the layer model pays off twice (system toolchain < package < user <
  `env`/`PATH` < direnv).
- **`lib`** — shared libraries: `lib.<soname>.paths`, linked from `otool -L`/`ldd`, and
  `comp.<x>.libs`. Libraries are nodes and appear under their component, but they are not offered
  for direct editing by default — the note's "the agent may not need to directly set them to begin
  with" is a requirement, not an accident.

### 7.13 The `sys` domain and `config.defaults` (v1.1, from C72, C75)

Two additions to the domain table, both from the round-12 answers.

**`sys` — the machine's own attributes.** A root domain in the same sense as `net`: a
consolidated read of what the machine *is*, so a question like "how are my thermals?" resolves to
cells rather than to a remembered incantation. The resolvers map one cell to the native source on
each platform and return the same shape:

| Cell | macOS source | Linux source | Cost | Refresh |
|---|---|---|---|---|
| `sys.os`, `sys.kernel` | `sw_vers -productVersion`, `uname -rv` | `/etc/os-release`, `uname -rv` | trivial | 1 h |
| `sys.hw.cpu`, `sys.hw.mem` | `sysctl -n machdep.cpu.brand_string hw.memsize hw.ncpu`, `system_profiler SPHardwareDataType -json` | `/proc/cpuinfo`, `/proc/meminfo`, `lscpu -J` | ~10 ms / ~0.3 s | 1 h |
| `sys.hw.gpu`, `sys.displays` | `system_profiler SPDisplaysDataType -json` | `/sys/class/drm/*`, `lspci`, `xrandr` | 0.3–1 s | 1 h |
| `sys.storage`, `sys.volumes` | `system_profiler SPStorageDataType -json`, `df -kP` (`SPVolumesDataType` does not exist) | `lsblk -J`, `/proc/mounts` | 0.3–1 s | 1 min |
| `sys.usb`, `sys.pci` | `system_profiler SPUSBDataType SPPCIDataType -json` | `/sys/bus/usb/devices`, `lsusb`, `lspci -mm` | 0.3–1 s | 5 min |
| `sys.fonts` | `system_profiler SPFontsDataType -json` — **23.45 s** for 2,537 fonts; CoreText for counts | `fc-list --format=%{family}\n` | 1–3 s | 1 h |
| `sys.extensions`, `sys.kexts` | `system_profiler SPExtensionsDataType -json`, `kmutil showloaded` | `lsmod`, `modinfo` | 1 s | 1 h |
| `sys.power` | `pmset -g batt`, `system_profiler SPPowerDataType -json` | `/sys/class/power_supply/*`, `upower -d` | 50 ms | 1 min |
| `sys.thermals` | `notifyutil -g com.apple.system.thermalpressurelevel`; `pmset -g therm`; temperatures need root (`powermetrics`) or SMC | `/sys/class/thermal/thermal_zone*/temp` + `type`, `hwmon`, `sensors` | 50–500 ms | 30 s |
| `sys.nvram` | `nvram -p` | `/sys/firmware/efi/efivars` | 20 ms | 1 h |
| `sys.locale`, `sys.tz` | `defaults read -g AppleLocale AppleLanguages`, `systemsetup -gettimezone` | `locale`, `/etc/localtime` | 50 ms | 1 h |
| `sys.wifi`, `sys.net` | `net.*` (§14.7) | `net.*` | — | — |

Measured on 2026-12-22 (V287–V289): `system_profiler -detailLevel full -json` is **28.77 s and
8.86 MB**, `mini` 8.20 s and `basic` 8.40 s — the detail level does not restrict which reporters
run, so there is no cheap "full profile": the 51 data types are asked for one by one
(AirPort 7.4 s cold / 0.81 s warm, Extensions 0.58 s, Applications 2.17 s, Fonts 23.45 s) and
cached per type. And unprivileged thermals on a Mac are mostly **not available**: `pmset -g therm`
is empty, there are no thermal sysctls and no temperature keys in `IOPMrootDomain`; the thermal
*pressure level* is readable, `powermetrics` is root-only. A `sys.thermals` read that has nothing
to report returns `unknown` with that reason rather than a number it does not have.

`sys.capabilities` is the computed one: what the union of the above implies (a Touch Bar, a
discrete GPU, an Apple Neural Engine, a battery at 81 % design capacity) — a cheap read used by
`sys.simulate`-style answers ("this export would take ~40 s on this machine"). The expensive
sources (`system_profiler -detailLevel full` is seconds, the AirPort type 7.5 s per §14.7) are
never on the prompt path: they are refreshed in the background, cached with the TTL above, and a
cell read returns the cached value with its age (`@stale 42s`) when it has one. No source in this
domain writes anything.

**`config.defaults.<domain>.<key>` — macOS preferences, wrapped.** On macOS the plist file is
not the only reader: `cfprefsd` holds a cache and re-writes it over direct edits, so the write
path is `defaults write <domain> <key> -<type> <value>` (D8, confirmed C72) and the read path is
`defaults export <domain> -` (a plist, parsed) with the file's mtime as the freshness signal. The
cell is the same one as any other config cell — `config.defaults.com.apple.dock.autohide`,
`config.defaults.NSGlobalDomain.AppleInterfaceStyle` — so `@source defaults` or `@source file`
tells which path answered. Domains the system manages (MDM, `com.apple.*` protected keys) are
read-only and say `managed` (`E_MANAGED` on write). Measured (V290–V292): 439 domains listed in
0.149 s, `defaults read -g` 48 top-level keys; the CLI addresses top-level keys only
(`defaults read dom Nested.Alpha` fails; `-dict-add` on the parent works), `export` is XML that
`plutil -convert json` refuses on date or data values — so parse the plist itself — and a direct
rewrite of an idle domain was seen by `defaults read`, a nuance that does not change the rule:
read the file, write through `defaults`, never `killall cfprefsd`. nix-darwin models 204 options
across 23 default domains (NSGlobalDomain 55, dock 44, trackpad 22, finder 20) plus a freeform
`CustomUserPreferences`, and shells out to `defaults write` for them. The supported default is `defaults`, but the user confirmed the
defaults **are the primary source** for macOS preferences where the defaults exist, wrapped
rather than bypassed. `nix-darwin`'s `system.defaults.*` options, when present, are the same
facts declared: their option records' `writes[]` points at this path, so the plane view can show
"declared in nix-darwin, materialised by `defaults`" (§13.8). Linux has no equivalent universal
preference database; there `config.*` reads the files it knows and `gsettings` is a per-schema
API behind its own config cell.

### 7.14 The root taxonomy: `sys` is the root (v2.0, from C82)

Every address in the graph begins at the machine itself. The root domain is **`sys`** — not a
namespace of convenient facts beside the other domains, but the top of the tree from which the
rest hangs: the hardware, the devices, the systems and the volumes are the thing being
addressed, and `fs`, `env`, `bin`, `config`, `pkg`, `dev`, `container`, `net` are *views onto
parts of it* (the same machine seen as files, environment, executables, …). This section fixes
the taxonomy — the names and the nesting — not the sources; how each leaf is populated is the
resolver's business (§7.8, §7.10).

**The principle of taxonomical unification (C82).** Every computer is a computer: it has a
processor, memory, storage with volumes and mounts, devices, interfaces, screens, audio, a
firmware, a board, a chassis, a kernel, an operating system. The root tree is therefore written
**once**, the same on macOS and Linux, at the level of abstraction that names those things; only
the leaves differ in where they come from. A cell exists on both platforms or it is marked as
platform-only — never renamed for one of them. An attribute a platform cannot answer resolves to
`unknown` with a reason, not to a missing cell.

**Population at initialisation.** `sys` is the one subtree that is filled eagerly at first start
(and refreshed on a schedule): the daemon takes a **snapshot pass** over the static half
(identity, hardware, firmware, board, storage inventory, devices present, displays, fonts
counted) and writes the cells into the graph with `@source` and a timestamp; the dynamic half
(power, thermals, load, volumes mounted, interfaces up, battery) is watched or polled by the
sources that already exist for it (§25.6). The split matters: identity is a fact for the life of
the boot, thermals are a fact for the last 30 seconds.

```
sys
├─ os · kernel · hostname · boot · uptime · load
├─ firmware (bios/uefi, boot mode, secure boot, sip/spctl, sip in sys.security)
├─ board · chassis · serial/identity (uuid, model, machine-id)
├─ cpu (model, vendor, arch, cores p/e, threads, max/cur mhz, cache, virtualization, features)
├─ memory (total, free, swap total/used, pressure)
├─ gpu (devices[], vram, driver)
├─ audio (devices[], default in/out)
├─ displays (devices[], resolution, refresh, scale, connection, edid)
├─ storage
│   ├─ disks (id, model, serial, size, bus, smart, removable, ssd/hdd/nvme)
│   ├─ partitions (id, size, fs, label, uuid)
│   ├─ volumes (id, name, fs, size, used, free, mountpoint, encrypted, snapshot-able)
│   └─ mounts (list: source, target, fstype, options, ro/rw)
├─ devices
│   ├─ usb (id, vendor/product, class, speed, bus, power)
│   ├─ pci (id, class, driver, vendor)
│   ├─ bluetooth (devices[], controller)
│   ├─ input (keyboards, pointers, touchpads)
│   ├─ cameras · printers · thunderbolt · sd/card-readers · tty/serial
├─ net
│   ├─ interfaces (name, mac, mtu, state, addresses v4/v6, rx/tx)
│   ├─ ports (protocol, listen addr, port, pid, process, owner)
│   ├─ routes (default, list) · dns (servers, search, resolvers[])
│   ├─ wifi (ssid, band, channel, signal, rate) · proxy · firewall · neighbours · dhcp leases
├─ power (source, battery: present/charge/cycles/health, adapters, assertions, sleep settings)
├─ thermals (thermal pressure, fans, sensor zones, cpu/gpu temps where readable)
├─ fonts (count, families[]) · locale (lang, region, tz) · users (current, logged in, home)
├─ security (sip/secure-boot, firewall, filevault/lecture, gates: spctl, mdm/enrollment, remote login)
└─ software (os version/build, kernel, extensions/kexts, packages installed count, runtimes)
```

The names above are the stable ones; the table below gives, for each subtree, the kind of source
on the two platforms. The full leaf list — with the command, field, cost and permission for every
cell — is the taxonomy in Appendix L (research `sys-taxonomy.md`, 2026-12-22); the tree stops
here at the level of naming, which is what the specification fixes.

| Subtree | macOS source (kind) | Linux source (kind) | Populated |
|---|---|---|---|
| `sys.os`, `sys.kernel`, `sys.hostname` | `sw_vers`, `uname`, `scutil --get`, `sysctl kern.osversion` | `/etc/os-release`, `uname`, `hostname` | init, 1 h |
| `sys.firmware`, `sys.board`, `sys.chassis`, `sys.serial` | `system_profiler SPHardwareDataType -json`, `ioreg -c IOPlatformExpertDevice`, `sysctl hw.model`, `nvram` | `/sys/class/dmi/id/*`, `/proc/device-tree` (ARM), `dmidecode` (root) | init |
| `sys.cpu`, `sys.memory` | `sysctl machdep.cpu.* hw.memsize hw.ncpu`, `hw.perflevel*`, `vm_stat` | `/proc/cpuinfo`, `lscpu -J`, `/proc/meminfo`, `sysfs` `cpu/cpu*/topology` | init, 1 h |
| `sys.gpu`, `sys.displays`, `sys.audio` | `system_profiler SPDisplaysDataType SPAudioDataType -json`, `ioreg` | `/sys/class/drm`, `lspci`, `/proc/asound`, `pactl`/`wpctl`, `nvidia-smi` | init, 1 h |
| `sys.storage.*` | `diskutil list -plist`, `system_profiler SPStorageDataType -json`, `df -kP` | `lsblk -J`, `/proc/mounts`, `findmnt -J`, `/sys/block` | init, 1 min (mounts) |
| `sys.devices.*` | `system_profiler SPUSBDataType SPPCIDataType SPBluetoothDataType SPCameraDataType SPPrintersDataType SPExtensionsDataType -json` | `/sys/bus/usb/devices`, `lsusb`, `lspci -mm`, `bluetoothctl`, `lsmod` | init, 5 min |
| `sys.net.*` | `net.*` resolvers (§14.7), `networksetup -listallhardwareports`, `scutil --dns`, `ipconfig getpacket` | `ip -j link|addr|neigh`, `ip route`, `ss`/`lsof`, `resolvectl`, `iw`, `nmcli`, `/sys/class/net` | init + watched |
| `sys.power`, `sys.thermals` | `pmset -g`, `pmset -g batt`, `system_profiler SPPowerDataType -json`, `notifyutil -g com.apple.system.thermalpressurelevel`, `powermetrics` (root) | `/sys/class/power_supply`, `upower -d`, `/sys/class/thermal`, `hwmon`/`sensors` | 30 s–1 min |
| `sys.fonts`, `sys.locale`, `sys.users` | `system_profiler SPFontsDataType -json` (23 s — cached), `defaults read -g`, `dscl`/`id`, `who` | `fc-list`, `localectl`, `loginctl`, `/etc/passwd` | 1 h |
| `sys.security`, `sys.software` | `csrutil status`, `spctl --status`, `fdesetup status`, `socketfilterfw --getglobalstate`, `profiles status`, `pkgutil` count, `kmutil showloaded` | `/sys/kernel/security/lsm`, `ufw`/`nft`, `mmcli`? — `mokutil`, `dpkg -l`/`rpm -qa` count, `lsmod` | 1 h |

**Rules that hold the taxonomy steady.**

1. *Same id, same shape.* `sys.memory.total` is bytes on both platforms; `sys.storage.mounts` is a
   list of `{source,target,fstype,options}` on both. No platform-specific field names at the
   named level; platform extras go in an `@extra` map.
2. *Names are the nouns of the machine,* not of the tools: `sys.displays`, not
   `sys.system_profiler_displays`.
3. *One level of honest absence.* A cell that exists in the tree but not on the host answers
   `unknown` with `@why` (e.g. "no battery: desktop", "thermals need root"); a cell that only
   one platform has is marked `@platforms [darwin]` and still exists in the tree.
4. *Extensions attach below, never beside.* A new domain (`dev`, `container`, `net`) or a plugin's
   cells mount **under** a `sys` branch (or are reached through one), so the root stays one tree.
5. *The tree is relaxed-fixed.* Adding a subdomain or a leaf is a minor change to a data file;
   renaming or moving a published id is a breaking change and goes through a decision (D).
6. *Derived cells are declared.* `sys.capabilities` (a Neural Engine, a battery at 81 % design
   capacity, a discrete GPU), `sys.virtualization`, `sys.formfactor` are computed from the leaves
   and say so; they never shadow a leaf.

**Prior art, and how far it goes.** The idea of a machine model is old and the standards are
large: DMTF's CIM Schema 2.56.0 (2026-01-21) has 1,648 classes; Redfish (DSP0266 1.25.0,
2026-09-14) publishes 331 resource schemas under `/redfish/v1`; SMBIOS (DSP0134 3.10.0, 2026-09-07)
defines 47 structure types (0–46) and Windows' WMI/CIM classes are the existence proof that one
object model can span every machine. Our tree borrows their nouns and keeps their object-oriented
shape (`sys.hardware.cpu`, not `sys.cpu` in the standards' spelling), but is deliberately far
smaller and read-only: **Annex L** is the leaf list — about 90 leaves expanding to ~150 cells,
ceiling 200 — with the macOS and Linux source, fields, cost and permission for each. Where
Annex L's names are longer than the published ones used above (`sys.hardware.cpu` for `sys.cpu`,
`sys.identity.serial` for `sys.serial`, `sys.power.thermals` for `sys.thermals`), **§7.14's names
are the published ids** and the annex records the mapping; a name is one id, not a family of
synonyms. One earlier fact is also corrected here: `ip -j route` *does* exist on current iproute2
(Debian trixie, 2026-12-22) — the round-11 probe that missed it ran an older `ip`; the Linux route
source is the JSON form where available and text otherwise.

**What it is for.** It gives the graph a root so that "how are my thermals?", "is this machine
virtual?", "how much free space before the export?" and "does it have a camera?" are address
resolutions rather than program guesses; it is the first thing a new host fills in; and it is
where an agent looks before it assumes what the machine can do (§15.9's cost model reads
`sys.capabilities`).


## 8. Language (new in v0.2, from C3)

> **In brief** — *Concept:* the language: grammar, semantics, postfix application, functions as nodes, calls with typed arguments and switch schemas, scripts and shell compatibility levels · *Basis:* C3, C9, C10; the source's request for a general scripting surface · *Stance:* one language over the graph; expressions over cells; side effects only through declared operations · *Implementation:* an AST evaluated by the interpreter; switch schemas derived from recipes, `--help` or observation · *Edges:* §8.8 lists what the language is not allowed to do (no ambient IO, no unchecked shell strings)

v0.1 deliberately stopped at a path grammar plus a fixed verb set (D2). Round 1 rejected that: the
system is meant to "actually have a sort of general scripting language that can accommodate scripts,
or functions, or evaluation/evaluated expressions in the leaf nodes if they exist there, or in the
command line through tui". D23 supersedes D2. What does **not** change is the design target from T4:
intuitive, clean, easy to understand and manipulate. The difference is that the language now
*computes*.

### 8.1 What it is

A small, expression-oriented language whose only ambient noun is the graph. Four properties:

- **Everything is a value.** A cell path is an expression; a block's last expression is its value.
- **Functions are nodes.** `fn greet(...)` defines `fn.user.greet`, a node with `@desc`,
  `@switches`, `@source` — callable by path, visible to recall, inspectable in the TUI. This is
  T3's "a leaf may be the program's instructions" taken literally, and it is why the language and
  the graph are one thing rather than two.
- **No classes, no macros, no user-defined types, no implicit coercions** beyond numeric widening.
- **Errors are values** (`Value::Error`), catchable; an uncaught error at top level fails the
  program with the code and a span.

### 8.2 Grammar

The path surface of §7.2 stays; this extends it with statements and calls.

```
program   := { NEWLINE } stmt { ( NEWLINE | ";" ) stmt }
stmt      := let | fn_def | if | for | while | match | assign | expr
let       := "let" ident "=" expr
fn_def    := [ "export" ] "fn" ident "(" params ")" block
if        := "if" expr block [ "else" ( if | block ) ]
for       := "for" ident "in" expr block
while     := "while" expr block
match     := "match" expr "{" { pattern "=>" ( expr | block ) } "}"
assign    := cellpath ( "=" | "+=" | "-=" ) expr          # mutation, gate of §24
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

### 8.3 Semantics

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

### 8.4 Postfix application, and order-free composition (C9)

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

The earlier `|>` pipeline examples stay valid; nothing in §7.2 changes.

### 8.5 Functions as nodes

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

### 8.6 Calls, typed arguments, and switch schemas (C10)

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

### 8.7 Scripts, and shell compatibility levels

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

### 8.8 What the language is not allowed to do

- No network, no process spawn except through `exec`/`bin.*` (which the grant gates), no
  filesystem access except through the graph. The language has no ambient I/O: that is what makes
  it safe to run from an agent and testable in `Local` mode.
- No eval of a string into code, ever. A config value is data; interpolation happens at compile
  time in our own parser, not at run time on data (§19.1).
- No unbounded loops (step cap), no unbounded recursion (depth cap), no unbounded output (the
  `exec.max_output` cap applies to values coming from processes).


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
- writes to `env.*` do not exist in v1. Setting an environment variable for a future process is a
  shell-config write; the spec refuses `env.X = …` with `E_NOT_WRITABLE` and a hint naming the
  shell config that owns it. This is the honest answer and it keeps the graph from lying about
  process state.

### 9.7 Residual risks (stated, not solved)

- A foreign process holding an open fd across our rename writes to an unlinked inode; its next save
  clobbers ours (V39). Mitigation: hash verification on read, the `overwritten_by_other` warning,
  snapshots. No lock protocol is shared with editors.
- `defaults`/cfprefsd: never written by us directly (V34), so the class is avoided rather than
  managed.
- Nix: home-manager re-links on the next activation and moves the user's file aside (V33). We
  refuse the write; a user who insists uses `--detach` (P2) and is told what will happen.


## 10. Configuration planes (new in v0.6, from C44–C48)

> **In brief** — *Concept:* configuration planes: the planes, the chain of one variable, the environment as cells, the mechanisms and what a write may do, per-binary environment definitions, the plane view, secrets, what the model is not · *Basis:* C44–C48; the configuration-planes research (host probes for TMPDIR, launchctl, pam_env) · *Stance:* launchd's domain and the shell's rc environment are incomparable, so both are shown; a write is a file plan or a consented API call · *Implementation:* `Var{name,value,state,source}` with five states; secrets as `@secret` handles resolved at spawn · *Edges:* the second configuration view is Q41; `/etc` is never written by us

Every configuration system the program has built so far answers "what is the value of X here?".
Round 5 asks the other question: **where did this value come from, and what did it overtake?** The
environment is the oldest example — a `TMPDIR` set by the OS, replaced by the user's login session,
replaced again by the program — and the same layering applies to every setting the program reads.
This chapter models the layers, gives the environment's per-binary side a discovery pipeline, and
specifies the **plane view** that shows and edits them (the multi-context view of C44).

### 10.1 Planes

A **plane** is one layer of configuration with a scope, a mechanism and a mutability. Every plane
above `system` inherits the whole effective set from the one below it, then adds, amends, supersedes
or unsets entries; it never has to restate what it does not change.

| Plane | Scope | Mechanism | Mutable by |
|---|---|---|---|
| `system` | the OS and what it hands every process | macOS: `/etc/paths(.d)`, `/etc/zprofile`, and the per-user `TMPDIR` computed by `confstr(_CS_DARWIN_USER_TEMP_DIR)`; Linux: `/etc/environment`, `/etc/profile(.d)`, PAM | nobody (read-only) |
| `user-login` | the GUI login session | macOS: the `gui/<uid>` domain (`launchctl setenv`), a LaunchAgent's `EnvironmentVariables`; Linux: `~/.config/environment.d/` (the systemd *user manager* only) | user — API call or plist, consented |
| `user-shell` | the shell's startup files | `~/.zshenv`, `~/.zprofile`, `~/.zshrc`, `~/.config/fish/config.fish`, `~/.bash_profile` | user — file plan |
| `program` | codex's own configuration | `~/.config/codex/config.yaml` (`env:` block), `profiles/<name>/env` | user — write gate |
| `daemon` | the machine daemon's environment | the environment `codexd` was started with (its launchd job / systemd unit `Environment=`) | user — consented |
| `agent` | one agent's environment, per agent id | the agent's profile `env:`; inherits `daemon` | user — write gate |
| `shell` | a shell session's environment at spawn | the shell's own state (fish universal variables, etc.); inherits `daemon` | user |
| `session` | one workspace session — ephemeral | `:let NAME=value`; dies with the session | user |
| `bin.<name>` | what a binary **documents** — definitions, not values | discovery cards (§10.5) | read-only |

Precedence, lowest first: **`system` → `user-login` → `user-shell` → `program` → `daemon` →
`agent` | `shell` → `session`**. A later plane's entry replaces an earlier one. Two caveats, both
measured on macOS 27.3 (§10.4): the launchd domain dictionary and the shell's environment are *not*
the same plane and are not ordered against each other — `launchctl getenv TMPDIR` is empty on a
stock machine while the shell's `TMPDIR` is `/var/folders/…/T`, because the OS computes it; the
view therefore shows the two as separate rows and says where the value actually comes from.
`bin.<name>` sits outside the order: it says what a program reads, not what it gets.

### 10.2 The chain of one variable

```
TMPDIR                                                  effective: /tmp/codex
  system    /var/folders/lv/…/T/     launchd session env / confstr      ● inherited
  user      ~/.tmp                   ~/.config/fish/config.fish:12      + added
  program   /tmp/codex               ~/.config/codex/config.yaml:41     ~ amended
  daemon    /tmp/codex               inherited from program              ← inherited
```

Five **states** describe an entry at a plane, and every row in every view carries one:

| Mark | State | Meaning |
|---|---|---|
| `●` | inherited | the plane has no entry; the value comes from below unchanged |
| `+` | added | the name did not exist below; this plane introduces it |
| `~` | amended | the name exists below with a different value; this plane replaces it |
| `←` | superseded | this plane sets it, but a higher plane replaces that value |
| `✕` | unset | this plane names it and removes it (`unset`), shadowing lower planes |

Each plane-entry records its **source**: a file and line (`~/.config/fish/config.fish:12`), a
mechanism (`launchctl setenv`, `confstr(_CS_DARWIN_USER_TEMP_DIR)`), or "inherited". A source is
what makes `e` ("open the place that sets it") possible.

### 10.3 Model: the environment as cells

- `env.<NAME>` — the effective value, the one a child process would receive.
- `env.<NAME>@<plane>` — the value at one plane (`env.TMPDIR@user`, `env.TMPDIR@program`).
- `env.<NAME>@chain` — the whole chain as an ordered list of `{plane, value, state, source}`.
- `env.<NAME>@doc`, `@secret`, `@type`, `@values` — from the discovery card (§10.5) when it exists.
- `env` (no name) — the effective set, enumerable; `env.unset`, `env.default` etc. are ordinary
  sub-nodes; `env@planes` lists the planes that exist for this session (including `agent:<id>` for
  every granted agent).

Facets compose with the rest of the model: `env.PATH@user | lines` splits, `env.LANG@program ==
"en_US.UTF-8"` is a boolean query, an agent reads `env.TMPDIR@chain` like any cell (§17.2).

### 10.4 Mechanisms, and what a write is allowed to do

| Plane | macOS | Linux | App can write without root? | Undo |
|---|---|---|---|---|
| `system` | never written | never written | no | — |
| `user-shell` | `~/.zshenv`, `~/.zprofile`, `~/.config/fish/config.fish`, `~/.bash_profile` | `~/.profile`, `~/.bashrc` | yes — a **file plan**, a managed `# codex: env begin/end` block | plan undo; block removed whole |
| `user-login` | `launchctl setenv NAME value` (the `gui/<uid>` domain), or a LaunchAgent plist `EnvironmentVariables` | `~/.config/environment.d/*.conf` | `launchctl` yes (domain API); plist yes — takes effect at next login/bootstrap | `launchctl unsetenv NAME`; plist undo + `bootout` |
| `program` | `~/.config/codex/config.yaml` `env:` | same | yes — write gate | plan undo |
| `daemon` | the launchd job's `EnvironmentVariables` | the unit's `Environment=` / `EnvironmentFile=` | yes with consent (a restart) | restore the unit |
| `agent` | the agent's profile `env:` | same | yes — write gate | plan undo |
| `session` | `:let` | same | yes (memory only) | `:unlet`, or the session ends |

**What a write cannot do**, measured on macOS 27.3: `launchctl setenv CODE_PROBE 1` returns 0 and
`launchctl getenv` then sees it — but only in the caller's own domain (`Background` for a terminal
child): the shell does not see it and neither does `gui/501`. A setenv from inside a terminal
therefore cannot reach GUI applications; reaching them needs a LaunchAgent plist and a
re-login/bootstrap, which is a consented, persistent change. `launchctl export` is documented but
answers "Unrecognized subcommand" on this release, and `/etc/launchd.conf` no longer exists. On
Linux `~/.pam_environment` is not read (PAM's `user_readenv` is off, and the file is deprecated),
and `environment.d` feeds the systemd user manager only — not the shell and not already-running
units (`../02-research/configuration-planes.md` §K, §2).

A write to a plane is an ordinary **plan** when it touches a file (§24.2) and an **API call** when
it does not: `launchctl setenv` is the one API call, consented, recorded in the audit log (with the
domain in the record) and reversed by `launchctl unsetenv` — or by restoring the prior value when
there was one. The program never writes `/etc` and never edits a shell file without a stated diff.

An environment is fixed at `exec`: a write affects what is spawned **next**, and never a process
already running. The view says so when a change cannot apply to the current shell.

**macOS preferences go through `defaults` (v1.1, C72).** A preference write in this plane is a
plan against `config.defaults.<domain>.<key>`, materialised by `defaults write` rather than a
plist edit — `cfprefsd` caches the domain and would undo a file-level change (D8). Reads come from
`defaults export`, with the file mtime as freshness; a domain under MDM is `managed` and read-only.

### 10.5 Per-binary environment definitions

Shells have their own variables, and so does every binary that reads one. The definitions live in
the index as a **discovery card** (§25.1) of kind `env`, beside the switch cards from the carapace
seed:

| Source | What it reads | Tier |
|---|---|---|
| `curated` | the seeded dictionary: the standard binaries — package managers (brew, nix, apt, port), shells (fish, zsh, bash), terminals (kitty, ghostty, iTerm2, wezterm, tmux), toolchains (cargo, rustup, go, node, python, cc), core tools (git, ssh, rg, curl, less, man, tar) | **documented** |
| `man` | the ENVIRONMENT section of the man page | **documented** |
| `help` | `--help` text that names a variable | **documented** |
| `verified` | probed on this host: the binary was run with the variable set and the effect observed (or with `DYLD_PRINT_ENV=1`, which prints the launch environment for Homebrew binaries but not for SIP-protected ones) | **verified** |
| `runtime` | the env of a running process — `ps eww -p` or `KERN_PROCARGS2` on macOS, `/proc/<pid>/environ` on Linux; `ps eww` shows a same-uid non-Apple child's whole environment and **nothing** for platform binaries and root processes | **observed** — what was in use, not what was read |
| `strings` | the binary's string table for `NAME=`, `NAME_*`, messages naming a variable — noisy, capped, opt-in | **inferred** |
| `inferred` | the model's reading of a man page or `--help`, stored with the model id and its confidence | **inferred** |

- **Merged, not replaced**: for one binary the card holds `{name, doc, default, type, values?,
  secret?, sources:[…]}`; a name seen in several sources keeps all of them and the highest tier.
  The four tiers are `documented` › `verified` › `observed` › `inferred` — the view prints the tier
  on every entry, so a guess is visibly a guess (D63).
- **Keyed and refreshed** by `(path, mtime, size, version)` of the binary and the man page; a
  refresh is per card (`bin.rg.env~refresh`), never at every launch.
- **Paired with switches**: the same resolver that answers "what flags does `rg` take" answers "what
  environment does `rg` read" — same card, same `@doc`, same citations.
- **Addressable**: `bin.rg.env.RIPGREP_CONFIG_PATH@doc`, `bin.git.env.GIT_DIR@default`. Setting
  one is an ordinary `env` write at the chosen plane, with the card's validation (`@values`, `@type`).

### 10.6 The plane view — the multi-context view

The view is a first-class view of the workspace (§21.16.5 `Alt+5`, `:planes`), full-screen,
bordered and titled like any other; it is also reachable from the prompt (`env.TMPDIR@chain` in the
inspector opens it at that row).

```
┌ planes ──────────────────────────────────────────────────────────────────────────────────┐
│ environments                    │ program plane · 34 variables          / filter · ? help  │
│                                 │                                                         │
│ ● system      read-only         │ ▾ path & temp                                           │
│ ▸ user        ~/.config/fish    │   TMPDIR     /tmp/codex            ~ amended  ← user      │
│   program     codex/config.yaml │   TMP        /tmp                  ● inherited          │
│   daemon      codexd            │   PATH       /opt/homebrew/bin:…   ~ amended  ← user      │
│   shell       fish              │ ▾ identity                                              │
│   agent:claude                  │   USER       mds                   ● inherited          │
│   session     01jg7k           │   HOME       /Users/mds            ● inherited          │
│ ── definitions ──                │   SHELL      /opt/homebrew/bin/fish ● inherited         │
│   bin:rg      (12 vars)         │ ▾ locale                                                │
│   bin:git     (88 vars)         │   LANG       en_US.UTF-8           + added              │
│   bin:ssh     (41 vars)         │ ▾ secrets                                               │
│                                 │   GH_TOKEN   ●●●●●●●●              ★ secret             │
│                                 │ ▾ toolchain                                             │
│                                 │   CARGO_HOME ~/.cargo              ● inherited          │
└──────────────────────────────────────────────────────────────────────────────────────────┘
```

- **Sidebar**: one row per plane that exists for this session — `system` first and immutable, then
  `user`, `program`, `daemon`, `shell`, one row per granted `agent:<id>`, `session` — and below a
  rule the `bin:<name>` definitions. The sidebar is the selector: `↑↓` or a click chooses whose
  environment the main pane shows. This is how "inspect an agent's environment" works: it is one
  row.
- **Main pane**: variables as a grouped tree (`▾`/`▸`, `├─`, `└─` from §21.13.2) under headings —
  path & temp, identity, locale, XDG, SSH/agent, proxy/network, package managers, toolchains,
  editor & pager, terminal, secrets. Groups, not flat: a hundred variables is a wall, five groups
  is a map (`↑↓` skips headings, `Space` folds).
- **Row**: name, value (masked if `@secret`), state mark, and the previous plane it came from
  (`← user`). The digits keep alignment; the glyphs carry the state.
- **Navigation and edit**, the flow C46 describes: `Tab` moves into the pane; `↑↓` to the row;
  `Enter` opens the **edit modal**; the new value is typed or picked from a list if the card has
  `@values`; `Enter` stages it, `Ctrl+S` saves the staged batch, `u`/`Ctrl+R` undo and redo a stage;
  `Ctrl+Z` after a save undoes the saved plan. `d` opens the full chain (§10.2) for the row; `e`
  opens the source file at its line; `x` sets the variable *unset* at this plane; `r` reveals a
  secret for ten seconds.
- **The edit modal** is centred and foreground (C48), and it is a comparison, not a field:

```
┌ edit TMPDIR ──────────────────────────────────────────────────────────────┐
│ plane program · source ~/.config/codex/config.yaml:41                     │
│                                                                           │
│   before   /tmp/codex            from  user  ~/.config/fish/config.fish:12 │
│   after    /tmp/codex/tmp                                                 │
│                                                                           │
│   ~ changed   (● unchanged would show the same two values)                │
│                                                                           │
│   Enter stage · Tab pick a known value · Esc cancel                       │
└───────────────────────────────────────────────────────────────────────────┘
```

  The left column is always "before", the right always "after" (C48): the same value shows as
  `● unchanged`, a different one as `~ changed`, an empty one as `✕ unset`. When the card knows the
  value's domain (an enum, a path, a number, a boolean), the editor offers it: a pick-list for
  enums, path completion for paths, validation for numbers. A staged batch across several rows is
  saved as one plan — "set 3 variables in plane program" — through the write gate (§24.2).
- **Undo/redo is per plane**: the last N saved plans are a stack; session-plane edits are undoable
  for the session's life; `launchctl` edits undo by `unsetenv`.
- **The sidebar's second section** — definitions — shows `bin:<name>` cards: the documented
  variables of a binary, with source and confidence, and a `→ set` action that stages the variable
  into a chosen plane (with the card as its doc). This is where per-binary discovery becomes
  actionable without pretending a documented default is a current value.

### 10.7 Secrets in the environment

An environment is readable by every process of the same uid — that is how it works, not a defect
the program can fix (§10.8). So:

- `@secret` variables (`name.to_upper()` ending `_TOKEN`, `_KEY`, `_SECRET`, `_PASSWORD`, or
  marked by a card) are displayed masked everywhere: the plane view, the echo, the session journal
  (`@secret` values are never written — §22.6), the agent's view.
- Revealing is an explicit action (`r`), lasts ten seconds, and is recorded as a step without the
  value.
- The program **does not recommend** env vars as a long-lived secret store: cards say so, and the
  recommendation is the macOS Keychain (`security`) or libsecret on Linux, injected per child at
  spawn (the §10.7 rule) — env is for what the child needs at exec, not for what is kept.
- Writes to the `user` plane that add a value matching a secret pattern require the reveal
  confirmation (the same guard as `@secret` in the write gate).

### 10.8 What the model is not

- **Not a system environment manager.** It never writes `/etc`; it edits the user plane through
  plans it can show and undo.
- **Not retroactive.** A running process's environment is fixed at `exec`; the view says "applies
  to new processes" when it is about to change one.
- **Not a secret vault.** See §10.7.
- **Not a replacement for `direnv`/`mise`.** If the project declares an environment with them,
  that declaration is read as a `user`-plane source (a card), not fought.

---


## 11. Toolchains and the grounding layer (new in v0.8, from C51–C52)

> **In brief** — *Concept:* toolchains and grounding: the layers, the id grammar, capabilities and providers, the grounding layer's six acts, the learning layer, artifacts and cleanup, what is out of scope · *Basis:* C51–C52; toolchain-baselines and cli-grounding-sources annexes (BSD/GNU/BusyBox divergence, man-page regularity, small-model probes) · *Stance:* a toolchain is a named, ordered set of enablement layers; a toolcard is built deterministically first (man, `--help`, completions); the model may parse, never compose · *Implementation:* `<platform>[-arch][-distro]-<pkgset>[-ext[...]]`; tool cards with per-field confidence; grow on demand · *Edges:* the baseline is the modern-CLI floor; extensions are TOML families

Round 7 names what round 6 implied: the natural-language endpoint needs **a grounding layer, not
an LLM that writes bash**. The engine already has graphs, cells, DAGs, ASTs, paths, histories,
configs, envs and tools; what it lacked is a named way to say *which set of enablements is in
force*, and a subsystem that turns a tool into grounded knowledge — its switches, its environment,
its files, its exit codes, its examples — so that the intent compiler and the agent call it
precisely without guessing.

### 11.1 What a toolchain is

A **toolchain** is a named, ordered set of enablement layers. It is a set-oriented claim — *with
this toolchain, these capabilities are available* — not a list of binaries. It is a cell:
`toolchain.<id>` with facets `@layers`, `@pkg`, `@tools`, `@capabilities`, `@ext`, `@lock`.

| Layer | What it is | Examples |
|---|---|---|
| **system** | the OS's own userland — what is there before a package manager | macOS/BSD (`find`, `sed`, `stat`, `date`, `ps`), GNU userland on Linux, BusyBox on Alpine |
| **package** | what the distribution's native package manager has installed, and the runners that provide tools without installing | `brew`, `nix`, `apt`, `dnf`, `pacman`, `apk`, `zypper`, `emerge`, and on-demand `nix run`, `uvx`, `npx`, `pkgx` |
| **baseline** | the curated set the program considers its own floor — a sensible, robust, high-performing toolchain | `rg fd fzf jq yq sd bat eza delta dust btm procs hyperfine zoxide tealdeer trash just` (§7.7's catalogue) |
| **extension** | a named family that adds capabilities on top of the baseline | `ext[data]` adds `mlr csvkit duckdb xsv`; `ext[media]` adds `exiftool ffmpeg`; `ext[archive]`, `ext[sec]`, `ext[net]`, `ext[dev]`, `ext[docs]`, `ext[ai]` |

The system layer is **not interchangeable**, and it is not two-way either — measured on this host
and in an Alpine container: BSD `sed -i` needs an empty argument while BusyBox takes the GNU form;
`find -printf` is GNU only while BusyBox has neither `-printf` nor `-newermt` (macOS `find` has
`-newerXY`); BusyBox has no `grep -P`, no `xargs -d`, no `printf %q`, no associative arrays — but it
does have `date -d`, `stat -c`, `getopt -l`, `find -delete` and `pipefail`. So the toolchain id names
the platform *and* the architecture, and every system-tool card carries the baseline it was
measured on; a step composed for one baseline is not silently reused on another.

### 11.2 The naming grammar

```
toolchain-id := platform [ "-" arch ] [ "-" distro ] "-" pkgset [ "-ext[" family { "," family } "]" ]
platform     := "darwin" | "linux" | "linux-musl" | "freebsd" | "wsl"
arch         := "arm64" | "x86_64" | "armv7" | "riscv64"      (canonical: never aarch64/amd64)
distro       := "debian" | "fedora" | "arch" | "alpine" | "suse" | "gentoo" | "nixos"   (linux only)
pkgset       := pkg { "+" pkg }                 (resolution order, first wins)
pkg          := "sys" | "brew" | "nix" | "apt" | "dnf" | "pacman" | "apk" | "zypper" | "emerge" | "port"
```

- **Arch is in the id** because it changes everything that can be cached: the Homebrew prefix
  (`/opt/homebrew` on arm64, `/usr/local` on Intel), the Nix system string (`aarch64-darwin`), the
  rustup triple, the OCI image tag. Aliases (`aarch64`, `amd64`, `MacArm64`) are normalised on the
  way in; only the canonical spelling is stored.
- **`linux-musl`** is a platform of its own: `libc` decides whether a prebuilt binary runs at all
  (mise ships separate `-musl` builds; nixpkgs' `x86_64-linux` is glibc-only). Alpine is musl by
  definition; a generic musl host is `linux-musl-sys`.
- **`docker` is not a distro** — a container's userland comes from its image. A container is a
  *nested* toolchain: the host id plus an inner id read from the image (`linux-arm64-debian-apt`),
  resolved separately, never mixed into one id.
- `sys` alone means the system layer with no package manager: `darwin-arm64-sys`,
  `linux-x86_64-debian-sys`. Examples: `darwin-arm64-brew+nix`, `darwin-arm64-brew+nix-ext[data]`,
  `linux-x86_64-debian-apt+nix`, `linux-arm64-fedora-dnf`, `linux-x86_64-arch-pacman`,
  `linux-arm64-alpine-apk`, `linux-x86_64-suse-zypper`, `linux-x86_64-gentoo-emerge`,
  `linux-x86_64-nixos-nix`.
- **Why these eight distro families**: they are the native managers the spec can name with
  confidence — Debian/Ubuntu `apt`, Fedora/RHEL `dnf`, Arch `pacman`, Alpine `apk`, openSUSE
  `zypper`, Gentoo `emerge`, NixOS `nix` — and the population they describe is the one the surveys
  actually measure: in W3Techs (Dec 2026) Ubuntu is 15.2% and Debian 5.0% of Linux sites with
  RHEL-family another ~0.9%; the Stack Overflow 2025 survey puts macOS at 32.9%, Ubuntu 27.7% and
  non-WSL Linux at 16.7% of professional developers — so `{brew, apt, dnf, apk}` plus `nix` is the
  defensible set, and "80%" is a coverage statement about a *declared* population, not a promise
  about every distribution. `linux-*-sys` is the fallback for anything else.
- `ext[...]` families are sorted alphabetically and stable; the id is **stored, not recomputed**
  silently: enabling an extension changes the id, and the change is an event (a toolchain switch).
- **A toolchain id is not a lockfile.** `toolchain.<id>@lock` holds the resolved versions
  (name, version, provider, store path) for reproduction; the id says what is enabled, the lock
  says what that was on a date.

Extension families are data (TOML): a family declares the tools it requires and the capabilities it
provides.

```toml
[ext.data]
requires = ["mlr", "csvkit", "duckdb"]
provides = ["capability.format.json", "capability.group.by", "capability.query.csv"]
ext.data = { tools = ["mlr", "csvkit", "duckdb"], kind = "data" }
```

### 11.3 Capabilities, providers, and what the baseline guarantees

A **capability** is a verb the host can do; a **provider** is the tool that does it; a **layer** is
where the provider comes from. `capability.<verb>.<object>` has `@providers` — each
`{tool, layer, toolchain, available, confidence}` — and `@toolchains` (which ids provide it):

```
capability.move.files        providers: mv (system), rsync (baseline), …        available in every toolchain
capability.format.json       providers: jq (baseline), mlr (ext[data]), python3 (system), … 
capability.dedupe.files      providers: fclones, rmlint, jdupes, fdupes           requires ext[data] or an install
capability.import.photos     providers: Photos.app (darwin; scriptable import), none on linux
```

The **baseline** toolchain is the curated floor: it must be small, fast, ubiquitous and cheap to
install, and it is where the tool catalogue of §7.7 meets a concrete default set. Enabling an
extension is `toolchain ext enable data` — the `ensure` steps for its tools, a consent, a lock entry.
Disabling does not uninstall by itself (`toolchain gc` does, §11.6).

Every manager but Docker has a simulate mode the plan can lean on — `apt-get -s`, `dnf --assumeno`,
`pacman --print`, `apk --simulate`, `zypper --dry-run`, `emerge -p`, `nix build --dry-run`,
`brew install -n` — and only Nix, Homebrew and `uv` are rootless by default. Nix is also the runner
of choice when nothing may be installed: `nix shell nixpkgs#hello -c hello` measured 0.69 s cold
and 0.14 s warm on this host, with a 45.9 MB closure and a store of 2,228 paths / 256 MB — which is
why it can be both a package layer and a "pure toolchain" that leaves the system untouched.

### 11.4 The grounding layer

**Grounding** is the process that turns a tool into knowledge the engine can reason over, and the
layer is the subsystem that does it. Its six acts:

| Act | Input | Output |
|---|---|---|
| **discover** | a missing capability | candidates from system, packages (native manager, on-demand runner), the curated catalogue |
| **acquire** | a chosen tool | installed or run-on-demand; an artifact record (§11.6) |
| **probe** | the tool on disk | version, `--help`, man page, shell completions, `--version`, config/env docs, examples |
| **extract** | probe output | structured fields: switches, arguments, env vars, files, exit codes, modes, dry-run, JSON support, examples |
| **assert** | the structured fields | cards and cells in the graph: `tool.<bin>` card (`summary`, `synopsis`, `options[]`, `args[]`, `env[]`, `files[]`, `exit_codes[]`, `examples[]`, `dry_run`, `supports_json`, `version`, `licence`), `bin.<bin>.*` cells, `env.*` entries (§10.5), `capability.*` providers |
| **annotate** | the text of the card | summary, keywords, description, embeddings — the linguistic surface (§11.5) |

Extraction is **deterministic first**, and the measurements temper it:

- **Man pages are irregular.** A probe of 300 `man1`/`man5` pages on this host found `SYNOPSIS` in
  204, `EXAMPLES` in 69, `OPTIONS` in only 57, `FILES` 56, `ENVIRONMENT` 43, `EXIT STATUS` 42; 130
  were mdoc, 139 man(7), 31 other. So a man page yields a *synopsis* and *some* options, not a
  complete flag table; the flags come from `--help` and completions, the man page supplies prose,
  environment, files, exit codes and examples. `mandoc -T` offers ascii, html, markdown, tree, lint
  and more but **no JSON**, and its own manual warns that `-T tree` is "subject to change"; the
  parse goes through `mandoc -T markdown`/`-T html` or `libmandoc`.
- **`--help` is regular by framework** — argparse, clap and cobra each have a stable shape, and
  clap/cobra can emit completion scripts (a machine-readable option/argument list) that are
  preferred when present.
- **Carapace** (1.8.6) carries 1,005 completers — the closest thing to a large curated switch
  database — but its `--list` is metadata only; the flag detail lives in its embedded completers.
- **tldr** pages (7,760, common 4,837) and man EXAMPLES give command *shapes*; a shape is an
  example, not a schema, and is stored as such.
- **`apropos`** covers 16,106 entries on this host: the index of "what manual exists", not what it
  says.

Each field carries **provenance and confidence** (`documented`, `verified`, `observed`,
`inferred`); a field that only a model could infer stays `inferred` and low-confidence until a
probe confirms it, and is never the sole basis for a destructive argv.

**Index-time parsing (v1.1, from C70).** Flag parsing is not a per-call cost: the first full
index is a one-off background pass (daemon-owned) that walks the installed binaries of the
system and of each toolchain, extracts `--help` and man text, and builds each tool card once —
summary, options, env, files, exit codes, examples. After a package install, the daemon
re-indexes just the new binaries on the fly. The choice of *which* binary serves a capability is
then a lookup over cards (native vs modern utility, inputs it accepts, outputs it produces), not
a parse at request time; the card is kept with the binary's version and invalidated when it
changes.

### 11.5 The learning layer: how grounding accumulates

The learning layer is the glue the round asked for, and its rule is **grow only what is asked for**:

- **Defaults already there**: the system toolchain and the curated baseline are probed at first
  start (version, help, synopsis) into cards — no install, no network.
- **On demand**: an intent or an agent asks for a capability that is not provided → discover →
  ensure → acquire → probe → extract → assert. The knowledge exists because it was needed, not
  because a crawl ran.
- **Accumulation**: every card persists (`tool.<bin>`, keyed by path + version + mtime + man
  mtime); a new binary version invalidates the card and it is re-probed on next use; all of it is
  in the index with BM25 + embeddings, so "find me the tool that deduplicates files" and "what can
  group CSV by date" are queries on our own data.
- **Semantic and linguistic annotation** is what makes the retrieval work without a model: the
  one-line summary comes from the man page's NAME/description sentence, keywords by extraction,
  embeddings by the same `fastembed` ranker as §25.4. A model is **optional and bounded**: it may
  parse a sentence into intent fields when the grammar parser fails, and it may *propose* a field
  the deterministic extractors missed — never compose a command; its proposal is validated against
  the card's schema and the plan's predicates like any other. How small it can be was measured on
  this host with `llama.cpp` JSON-schema constrained output: Qwen3-0.6B at 87.5 tok/s and
  SmolLM2-360M at 85 tok/s produced *shape-valid but value-wrong* answers (a hallucinated option,
  a wrong `takes_value`); Qwen3-1.7B (33.5 tok/s) was correct on extraction but misplaced a
  fallback clause in an intent probe. The lesson is the pattern explainshell adopted: **the model
  returns source ranges, and the text is sliced from the document** — the output is a pointer into
  the man page, so a hallucinated value cannot enter the graph.

### 11.6 Artifacts: what we fetched, and cleaning it up

Every acquire writes an **artifact record** — `{tool, toolchain, layer, source (brew/nix/apt/runner),
version, path, size, date, licence, by (intent|agent|user)}` — so the program knows exactly what it
brought onto the machine. `toolchain gc` shows what would go (not referenced by an enabled
extension, not used for N days, or a requested removal) and removes only artifacts this program
installed — never a system or user package. `toolchain lock` writes the resolved versions; a
workspace can carry its toolchain id, so a session is reproducible.

### 11.7 What is out of scope

- **Not a package manager.** It installs through one, when asked. It does not replace brew/nix/apt,
  and it does not manage the system layer.
- **Not a language model wrapper.** The endpoint that writes text is optional, small, and only a
  parser; the commands come from the graph's grounded cards and the plan's typed steps.
- **Not multi-user provisioning.** A toolchain is per uid; the machine daemon's toolchain is the
  system's, not the user's.

---


