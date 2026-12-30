# The graph, planes and the knowledge root

*Reading edition — generated from `docs/implementation/spec/` by `tools/docs/build_design.py`. The normative source is the implementation spec; this is the same text grouped for a reader.*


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

**Round-14 (C87-21) `Value` split.** `codex-proto` separates pure `DataValue`
(serde-serialisable: `Null, Bool, Int, Float, Str, Bytes, Path, List, Map, Table, Ref, Error`, plus
`Size { bytes, base }` with SI/IEC bases, `Duration(i128 ns)`, `Percent(f64)`, `Date(TimeWindow)`,
`Regex { pattern, flags }`, `Range { lo, hi, inclusive }`) from runtime `EvalValue`, which adds
`Opaque`, `Routine`, `Stream`, `Closure`. §7.11, §8.3 and R31/R34 are satisfied by this split; the
Annex A claim that values carry no graph identity now applies to `DataValue` only.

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
cellpath  := root { "." segment [ "?" ] }
root      := ident                                  // resolved at bind time against the domain registry (§7.12)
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

**Round-14 (C87-21) grammar decisions.** §7.2 and §8.2 are one authoritative EBNF: `root` is an open
identifier resolved at bind time against the domain registry (§7.12, §7.10); a segment ends with an
optional `?`; `@` introduces a facet (`@"agent:claude"` is quoted when it contains `:`); `~` names
an action (`txn.<id>~undo`, `bin.rg.env~refresh`, `~=` / `!~`); `.(args)` is a shorthand for a
call on a value; `_` is a placeholder lambda desugaring to `|_| …`; `assign` accepts `set` as well
as bare `=`. Binary `-` must be whitespace-delimited; a hyphenated identifier is a single name.
At the prompt `?` is disambiguated: `? <text>` enters NL intent (§15.1), bare `?` + Enter (or F1 /
`:help`) opens help, trailing `?` inside a cellpath is optionality.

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

**Two tiers (SR-12).** A *writable adapter* is the contract above — parse, plan against anchors,
validate, capabilities — and stays selective because a grammar is cheap while a writer is not
(anchor model, value view, quoting, creation rule, tolerant-parse decision). A *read-only
structural reader* is a tree-sitter grammar with a span map and `Caps { writable: false }`
(markdown, source/language files, data files, nix): it feeds `@source`, cards and M2 chunking and
is extended per domain without touching the write contract. Capability flags matter because they are honest about what we cannot do:

| Format | Read | Write | Comment-preserving | Block granular | Note |
|---|---|---|---|---|---|
| fish | tree-sitter-fish | yes | yes | yes (`set`, `function`, `abbr`) | community grammar, 3.6.0 (V38) |
| zsh / bash | tree-sitter-zsh / -bash | yes, wave 2 | yes | partial | bash config is a *precedence list* (V37), not a file |
| sh (POSIX) | tree-sitter-bash (POSIX subset) | yes, wave 2 | yes | partial | no rc of its own: `/etc/profile` + `~/.profile`, `$ENV`; dash counts as `sh`; csh/ksh/tcsh not default (SR-12) |
| line-list env files | own (`/etc/paths`, `/etc/paths.d/*`) | yes | yes — line-preserving | line | persistent PATH lists; a write changes no live env (SR-12) |
| environment.d | own (`KEY=VALUE`, `~/.config/environment.d/*.conf`) | yes | yes | key | systemd user environment; persistent, separate cells from `env.*` (§9.6) |
| launchctl setenv | — | n/a — route to `launchctl` | n/a | — | macOS session env, a domain like `defaults` (D8) |
| markdown / source / data readers | tree-sitter grammars (read-only tier) | **no** | n/a | — | `Caps { writable: false }`: spans for `@source`, cards, M2 chunking; not part of the write contract (SR-12) |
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
| nix expressions | tree-sitter-nix 0.3.0 (ABI 15, MIT, SR-13) | **never** | — | — | read-only reader tier (`Caps { writable: false }`): flakes, home-manager, NixOS, nix-darwin sources for `@source`, cards, chunking; the store is immutable (V33); changes route through nix tooling |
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
| `bin` | executables | `$PATH` scan, plus `/opt/homebrew/bin`, `/usr/local/bin` | 0/1 | `bin.sort` (binary), `bin.sort@version`, `bin.<name>.spec.*` (v3.1, §32.4) |
| `config` | parsed configuration | adapter dispatch by sniff | by ownership | `config."~/.config/fish/config.fish".functions.greet` |
| `shell` | shells and their views | `/etc/shells` + `$SHELL` + rc order | 2 | `shell.default.config`, `shell.installed.zsh`, `shell.fish.config.paths` |
| `pkg` | package managers | manager metadata | 1 | `pkg.brew.installed.eza`, `pkg.nix.profile.elements` |
| `fn` | built-in routines | static table | — | `fn.take`, `fn.sort_text` |
| `jobs` | scheduled routines | jobs db + scheduler | 2 | `jobs.refresh_indexes@next_run` |
| `comp` | one component, all its surfaces (v0.2, C7) | facet `@component` + recipe + convention + package list, computed | mixed | `comp.fish.completions`, `comp.fish.config@layers` |
| `ctx` | session context (v0.2, C8) | session state: cwd, aliases, history | 2 | `ctx.cwd`, `ctx.aliases.fish`, `ctx.history[0]` |
| `models` | adopted models, what this host has, and what serves each function (v0.2, SR-16 §30.13–§30.17) | the §30 asset store + adopted roster + bindings: `models.adopted.<id>`, `models.enlisted.<id>`, `models.<class>.<function>.default`, `models.tuning.<id>` | 1 | `models.language.parse.default`, `models.coding.default`, `models.adopted.qwen4-35b-a3b.variants` |
| `dev` | development: languages, builds, files, databases, data, web, editors (v0.10, §12) | per-subdomain resolvers; toolsets as data; `dev.files.<type>` views over `fs` | mixed | `dev.lang.rust.version`, `dev.db.sqlite."~/app.db".tables`, `dev.web.nginx.sites` |
| `container` | containers as an execution environment (v0.10, §12.7) | runtime CLI (`docker ps`, `buildx`, compose) | 0/1 | `container.docker.ps`, `container.images.count` |
| `net` | the machine's network state (v0.12, §14.7) | `ifconfig`/`ip -j`, `netstat -rn`, `scutil --dns`, `lsof -i`/`ss`, `scutil --proxy`; privileged reads declared | 0/1 | `net.interfaces`, `net.listeners`, `net.proxy.http`, `net.dns.servers` |
| `node` | **other codex nodes in the network** (v3.14, SR-14, §37) | the network transport (iroh / libp2p): `node.<alias>.<domain>…`, canonical `node.<fingerprint>.<domain>…`, auto-mounted on join | remote | `node.titan.config."/etc/docker/daemon.json".log-driver`, `node.titan.caps`, `node.titan.share.<name>.files.<relpath>` |

**Shells by default — a load-order domain (SR-12).** The default supported shells are **fish,
zsh, bash, sh (POSIX)**; csh, ksh and tcsh are not default (a read-only grammar at most), dash
counts as `sh`. A shell is not a file: the `shell` domain models the **precedence** — bash
`/etc/profile` → `~/.bash_profile`|`~/.bash_login`|`~/.profile` (login) vs `~/.bashrc`
(interactive non-login, usually guarded) and `BASH_ENV`; zsh `$ZDOTDIR/.zshenv` → `.zprofile` →
`.zshrc` → `.zlogin`; `sh` `/etc/profile` + `~/.profile` + `$ENV`; fish `conf.d/*.fish` →
`config.fish` → `functions/*.fish` (XDG-aware). The effective value is computed from the order
(conditional sourcing, `source` chains, `$ZDOTDIR`, `$XDG_CONFIG_HOME`), and a write splices one
file through its adapter (V37 generalised).

**Persistent environment surfaces (SR-12).** `env.*` is the view of the daemon's own process env
(§9.6); persistent env lives in `dotenv` files, the line-list env files (`/etc/paths`,
`/etc/paths.d/*`), `environment.d/*.conf` and, on macOS, `launchctl setenv` (a domain like
`defaults`). They are separate cells: a write to a persistent file changes no live env until a
new shell starts.

**Network nodes (SR-14, §37).** `node` is the root domain of the other codex nodes in the
network: `node.<alias>.<domain>…` (alias = a local binding) and the canonical
`node.<fingerprint>.<domain>…`. A node joined to a network is addressable immediately (auto-mount,
no mount step) through the same verbs as a local address; the remote node's gate, epochs and
audit apply. `net.*` stays this host's network state (§14.7) — `node.*` is other hosts.

**Nix hosts (SR-13).** Nix is a first-class host family spanning both kernel families: NixOS,
macOS with **nix-darwin**, **home-manager** on either, and nix-managed configurations where nix is
only a package manager. The surfaces are the existing ones — `pkg.nix.*` (profile elements, store
paths, `pkg.nix.<attr>.meta/.outputs/.deps/.position`, §13.8), `bin` via nix profiles,
`config."<file>.nix"` read-only views parsed by **tree-sitter-nix** (reader tier; `flake.lock` is
JSON), and the §13.8 option knowledge (`pkg.nix.option.*`). No `.nix` file and nothing in
`/nix/store` is ever written (V33); changes go through nix tooling.

Note the deliberate split between `fs` and `config`: the same file is a byte stream in `fs` and a
structure in `config`. `shell.fish.config.functions.greet` is a *view* over
`config."…/config.fish".functions.greet`; both addresses resolve, and `@source` is identical. This
keeps the raw layer honest (nothing is hidden by a parser) while the structured layer stays the one
people and agents would rather write against.

**Round-14 (C87-22) root registry.** `sys` is the conceptual machine root; the 17 registered root domains of §7.5 (`sys env fs bin config shell pkg comp ctx fn jobs dev container net node models`) are top-level
aliases mounted at `/` beside it, and the engine meta-objects (`eng.*`, `session`, `type`, `tool`,
`capability`, `toolchain`, `intent`, `txn`, `chain`) are engine space. No domain is duplicated under
`sys.*`; `sys.net.hardware_ports` is hardware inventory only and listening sockets are
`net.listeners`. §7.13's duplicate path table is superseded; §7.14 is the one published `sys` tree
and Annex L maps to it (see C87-22, Annex M Tier 1).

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
  for bytes, the UTF-8 bytes for a string;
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

**Defaults come from the survey, not from taste** (D29, `02-research/modern-cli-landscape.md`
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

**Round-14 (C87-27) precedence.** §7.8's `@layers` and §10.1's `@planes` are one **Scope Stack Poset**:
`system → user-login → user-shell → program → daemon → agent:<id> | shell → session`, with
`user-login` and `user-shell` incomparable branches (not a linear chain) and a per-cell merge
semilattice (`LastWins`, `ListPrepend`, `ListAppend`, `SetUnion`, `Constrain`). Scopes are addressed
by structured facet `env.TMPDIR@scope["program"]` (quoted when the name contains `:`), never by
injecting arbitrary names into `@facet`. `@chain` is the linearised active path for a chosen
context; bare `user` is retired. The five provenance vocabularies collapse into one
`@prov { confidence, origin, source_ref, observed_at, tool_version? }`.

**Round-14 (C87-33) — built-in enabler verbs.** Already-paid primitives are exposed as pure
built-in routines (Ring 2): `sys.diff(t1, t2)` / `comp.<name>@drift` (host drift), `session.<id>~
extract-chain` (session → reusable chain), `chain.check_portability(<toolchain-id>)`,
`cell@dependents` (reverse-dependency blast radius), `comp.<name>@doctor`, `contract.compare(planA,
planB)`, `txn.<id>~bundle` (redacted incident export), and `host.help` (passive micro-pane trigger).
`comp.<name>@doctor` and `txn.<id>~bundle` ship in v1.1; the rest are recorded as Ring 2 recipes.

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
| `ctx.cwd` | the session's current directory, when it is inside a root; `cd` to an fs path changes it; when `ctx.loc` is a graph node, `ctx.cwd` keeps the last fs directory |
| `ctx.loc` (v3.11, SR-09) | the **location** the prompt is at: a cell path — a graph node written with dots (`sys.devices`) or an fs path written with slashes (`/`, `~`, `.`, `..`, `fs."…"`) |
| `ctx.prev` (v3.11, SR-09) | the previous location (`cd -`) |
| `ctx.stack` (v3.11, SR-09) | the pushd/popd stack of locations |
| `ctx.aliases` | short names bound to cell paths (`fish.config` → `shell.default.config`) |
| `ctx.history` | ordered recent locations `{path, ts, via}` with `@count`; first class |
| `ctx.imports` | same as aliases, kept separate only as the syntactic record of an `import` |

- `import <path> [as <alias>]` binds; the alias may be dotted. Session aliases are tagged
  `@scope = "session"`; aliases declared in `config.toml` are `@scope = "user"` and survive.
- **Resolution order** for a name that is not a domain (deterministic and reported in errors):
  (1) alias; (2) `ctx.loc` + relative suffix, if the location is a node (the cwd when `ctx.loc` is an fs path); (3) unique prefix of a known
  cell path (one match binds, and the binding is recorded in history); (4) more than one match →
  `E_AMBIGUOUS` with candidates.
- **History is a suggestion, never a meaning.** It feeds completion, the recall palette and
  `@recent`, but it never silently changes what a path resolves to (NFR12). The note allowed either
  "implied from cwd" or "suggested from history"; cwd is binding, history is suggestion.
- `ctx` is per user session, shared by TUI, CLI and agents acting as that user, and every entry
  carries who put it there (`@by`).
- **Locations (v3.11, SR-09).** A location is a cell path: a graph node with dots (`sys.devices`) or an fs path
  with slashes (`/…`, `~…`, `.`, `..`) — `fs."…"` when written explicitly. `cd` sets `ctx.loc`: `cd sys.devices`
  enters the graph and leaves `ctx.cwd` alone; `cd ~/x`, `cd ..`, `cd -` are fs and set `ctx.cwd` too. A leading
  `/`, `~` or `.` is fs; otherwise a first segment that is one of the 15 root domains (`sys env fs bin config
  shell pkg comp ctx fn jobs dev container net`) is graph; anything else is fs-relative. `..` from a domain goes
  to the graph root; from `/` it stays. `pwd` reads `ctx.cwd`; `where` reads `ctx.loc`; both are shown by the
  prompt (§21.20) and the echo line (§21.15). `ctx.history` records locations `{path, ts, via}` as before.
  Interactive prompt only (the round-14 rule): scripts and `fn` bodies stay explicitly rooted.

**Round-14 (C87-21).** `ctx.cwd` and unique-prefix resolution apply to **interactive prompt
expansion only** (resolved visibly before evaluation). Inside scripts, `fn` bodies and contract
`expr` nodes, identifiers must be lexically bound, imported, or rooted; an unresolved identifier is
`E_UNBOUND_IDENT` (determinism, NFR12).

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

**The `user` root (v3.12, SR-10).** A sixteenth root domain, `user`, holds the user's declared sub-domains:
`user.<id>.*`. It exists only when the profile declares one (§36.6); its declarations are data — three
declarative resolvers in v1: `fs-tree` (a directory's entries are nodes), `document` (the keys of a
TOML/JSON/YAML file are nodes) and `map` (static `key = cellpath` entries, a namespace alias). No code, no
network; reads follow the §9 coherence rules; a write where the backed path is a cell goes through the
write gate. A domain that needs code is still the seam above (a crate).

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

**Round-14 (C87-22).** The `sys.*` path table in this section is superseded by §7.14 (one published
ID per leaf); its measured `system_profiler` timings remain the basis for `sys`'s background init
(§7.14, Annex L). The `config.defaults.*` rules stay here, with `defaults export` + 1–5 s TTL for
reads and `defaults import <domain> -` for nested writes (§14.7, C87-25).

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
├─ security (sip/secure-boot, firewall, filevault/luks, gates: spctl, mdm/enrollment, remote login)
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
| `sys.net.*` | `net.*` resolvers (§14.7), `networksetup -listallhardwareports`, `scutil --dns`, `ipconfig getpacket` | `ip -j link|addr|neigh`, `ip -j route`, `ss`/`lsof`, `resolvectl`, `iw`, `nmcli`, `/sys/class/net` | init + watched |
| `sys.power`, `sys.thermals` | `pmset -g`, `pmset -g batt`, `system_profiler SPPowerDataType -json`, `notifyutil -g com.apple.system.thermalpressurelevel`, `powermetrics` (root) | `/sys/class/power_supply`, `upower -d`, `/sys/class/thermal`, `hwmon`/`sensors` | 30 s–1 min |
| `sys.fonts`, `sys.locale`, `sys.users` | `system_profiler SPFontsDataType -json` (23 s — cached), `defaults read -g`, `dscl`/`id`, `who` | `fc-list`, `localectl`, `loginctl`, `/etc/passwd` | 1 h |
| `sys.security`, `sys.software` | `csrutil status`, `spctl --status`, `fdesetup status`, `socketfilterfw --getglobalstate`, `profiles status`, `pkgutil` count, `kmutil showloaded` | `/sys/kernel/security/lsm`, `ufw`/`nft`, `mokutil`, `dpkg -l`/`rpm -qa` count, `lsmod` | 1 h |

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


**Round-14 (C87-22) — one `sys` table, background init.** Append is the canonical tree: the
duplicate path table in §7.13 is superseded; §7.14's names win and Annex L.8 maps to them
(`sys.software.fonts` → `sys.fonts`; `sys.locale.time` → `sys.locale.tz`;
`sys.identity.{hostname,model,serial,uuid,chassis}` → `sys.{hostname,model,serial,uuid,chassis}`;
extras always in `@extra`). The static `sys` snapshot is populated by an **asynchronous background
job started after the socket binds** (R199/D128 clarified): reads arriving before completion wait on
that cell's resolver or return a cached answer, preserving NFR1 (≤ 80 ms cold start). Eager macOS
`system_profiler` calls (Annex L.3; > 4.5 s, 23.45 s with fonts) never sit on the boot path.
`sys.memory.effective_limit_bytes` and `sys.virtualization.container` expose cgroup-v2 limits (C87-35).

### 7.15 The stores, the ledger, and how a view is read (v3.7)

Every acquisition writes one store per landscape, and every derived artefact is a view (§33). The
names are landscape-consistent from the VM rounds on (D212): the OS-and-program snapshot is
`data/programs/`, the development frame `data/development/`, the system layer `data/system/`, the
package records `data/packages/`, the container extension `data/container-extension/`; the derived
stores are `data/cards/`, `data/cards-development/`, `data/docs/`, `data/docs-development/`. The
earlier working names (`operating-system/`, `cards-dev/`, `docs-dev/`) are retired — renamed once,
with the builders and parsers reading the new names.

| Store | Holds | Kind |
|---|---|---|
| `data/programs/<family>-arm64-<date>/` | `programs.jsonl`, help captures, `docs/` page records, `subcommands/`, `_snapshot.json` (now `source: vm`, `pin`, `capture_date`) | primary |
| `data/development/<family>-<date>/` | the development frame: compilers, build tools, dev programs, subcommands | primary |
| `data/system/<family>-<date>/` | services and unit files, the `/etc` tree, `surface/<class>/` (universe, capture, diff, negatives) | primary |
| `data/packages/<family>-<date>/` | installed DB, manager records, `config.json` (observed plane) | primary |
| `data/container-extension/alpine-3.24-…/` | the Alpine extension snapshot | primary |
| `data/cards/<snap>/<name>/card.json`, `data/cards-development/<snap>/` | the cards (schema v1.2, §34.10) | derived |
| `data/docs/<family>/<sec>/<name>.json`, `data/docs-development/…` | doc records (§33.10) | derived |
| `data/claims/<source_id>/<release>.jsonl` + `claims.db` | the claim ledger, the canonical record (§33.4) | canonical |
| `data/sources/<source>/`, `data/sources/LICENCES.json` | T7 source snapshots and the licence ledger (§33.6) | primary |
| `data/vm/images/`, `data/lingual/`, `data/emb/`, `data/graph/`, `data/models/` | VM images, the T6 lingual store, embeddings, the graph, weights | cache / derived |

Two rules hold the layout: a store is either **primary** (captured from a family) or **derived**
(recomputable from the ledger or from another store) — a derived store is never edited by hand,
it is rebuilt; and a snapshot keeps its layout across the container → VM move, so cards, the docs
parser, the graph builder and the claims migration read a VM snapshot unchanged (§34.9). `data/`
is git-ignored except its `README.md`.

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
| `program` | codex's own configuration | `~/.config/codex/config.toml` (`env:` block), `profiles/<name>/env` | user — write gate |
| `daemon` | the machine daemon's environment | the environment `codexd` was started with (its launchd job / systemd unit `Environment=`) | user — consented |
| `agent` | one agent's environment, per agent id | the agent's profile `env:`; inherits `daemon` | user — write gate |
| `shell` | a shell session's environment at spawn | the shell's own state (fish universal variables, etc.); inherits `daemon` | user |
| `universal` | the user's persisted environment layer (v3.9, SR-06) | the state store, with the other persisted artifacts (loaded at daemon start; not a separate env file) | user — write gate (`env.FOO@universal = v`) |
| `session` | one workspace session — ephemeral | `:let NAME=value`; dies with the session | user |
| `node` | one call, an overlay on its sub-DAG (v3.4, §8.12) | `ENV=val` in an argument or `[ENV=val]` on the call; a `job[…]` projection | user / agent — in the contract |
| `bin.<name>` | what a binary **documents** — definitions, not values | discovery cards (§10.5) | read-only |

Precedence, lowest first: **`system` → `user-login` → `user-shell` → `program` → `daemon` →
`agent` | `shell` → **`universal`** → `session`**. A later plane's entry replaces an earlier one. Two caveats, both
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
  program   /tmp/codex               ~/.config/codex/config.toml:41     ~ amended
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
- `env.<NAME>@<plane>` — the value at one plane (`env.TMPDIR@user-shell`, `env.TMPDIR@program`).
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
| `program` | `~/.config/codex/config.toml` `env:` | same | yes — write gate | plan undo |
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
units (`02-research/configuration-planes.md` §K, §2).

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

**Round-14 (C87-25).** Runtime-discovered env entries carry `@observed_at = "exec"`:
`ps eww`, `KERN_PROCARGS2` and `/proc/<pid>/environ` show only the initial `execve` environment,
not later `setenv` mutations (and `KERN_PROCARGS2` is blocked for hardened binaries). A value is
never presented as live shell state without that mark.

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
│   program     codex/config.toml │   TMP        /tmp                  ● inherited          │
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
│ plane program · source ~/.config/codex/config.toml:41                     │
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

**Round-14 (C87-5).** Secret classification is one shared `codex-redact` `SecretScrubber` — file
basename denylist, key-name rules (`*_KEY`, `*_TOKEN`, `*_SECRET`, `PASSWORD`, `PRIVATE_KEY`, `AUTH`,
value shapes, URI credentials, Shannon entropy ≥ 4.5 bits/char on ≥ 20-char tokens) — applied
identically by §10, §19.5, §22.6, §25.2 and §26.7. The scrubber runs on **every** chunk before
tokenisation/embedding, parsed or not. Secret delivery to a tool node is by inherited read-only fd
(`--password-fd` / `memfd`), never `argv`, and env injection only when the card declares it and the
user consented.

### 10.8 What the model is not

- **Not a system environment manager.** It never writes `/etc`; it edits the user plane through
  plans it can show and undo.
- **Not retroactive.** A running process's environment is fixed at `exec`; the view says "applies
  to new processes" when it is about to change one.
- **Not a secret vault.** See §10.7.
- **Not a replacement for `direnv`/`mise`.** If the project declares an environment with them,
  that declaration is read as a `user`-plane source (a card), not fought.

**v3.7 — configuration state is three planes over eight layers (§34.4).** The planes of §10.1 answer
"where is this value set"; a configuration value is also never stored as "the value": the
**declared** plane is the knob (name, file, key, documented default, precedence, when read), the
**observed** plane is what is on a host at a time (file bytes + hash + mtime, the env of a process,
argv, enumerator output), and the **effective** plane is the resolution, a derived cache. The
planes resolve over eight layers — L0 built-in, L1 system defaults, L2 package-vendored, L3 site or
admin, L4 user, L5 session, L6 invocation, L7 context overlay — with precedence per knob family,
never universal (ssh_config first-obtained-value-wins, git config last-wins). A **deviation** is a
relation between observed and declared; the capability level L3 of §34.3 reads it. Round 22's
protocol `25` is the normative statement; `data/packages/<snap>/config.json` is the observed-plane
store.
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

A capability is also a **generic verb** (v3.4, §8.9): its providers are the methods of that verb,
so `capability.copy` is the family whose methods sit in `copy`'s `@methods` table and elevation
(§8.10, tier 4) is the lookup of an unqualified verb name against these families.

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

**Round-14 (C87-10) — `--help` probing is sandboxed and tier-limited.** Automatic index-time
`--help`/`--version` execution is restricted to T0/T1 root- or package-verified binaries (paths in
root/package stores) inside an empty-env, no-network, read-only sandbox with `stdin=/dev/null`,
500 ms wall cap, `RLIMIT_AS`/`RLIMIT_NPROC`, and a denylist of non-idempotent binaries (`halt`,
`reboot`, `shutdown`, `yes`, `kill`, `rm`, …). T2 user-writable `$PATH` binaries are never
auto-executed at index time; they are met passively from man pages, carapace specs, seeds, or an
explicit user-invoked `tool.<bin>~probe`. Shell completion files are parsed statically (AST only,
never sourced).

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

**Round-14 (C87-10, C87-28).** A `dry_run` flag is used only when its provenance is `documented`
(curated seed) or `verified` (tested in a disposable directory); anything sliced from unverified
`--help`/man/model text is `unverified_dry_run` and the daemon computes its own diff instead. The
separate 1.7B `llama.cpp` parser tier of §11.5 is retired in favour of the unified three-tier
ONNX/parser stack of §26.8 / D125; `D27`, `R41` and Annex I.5 are superseded.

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

## 12. Domains, subdomains, and development (new in v0.10, from C56–C57)

> **In brief** — *Concept:* domains, subdomains and development: the tree (domain → subdomain → toolset → extension), `dev` subdomains and cells, tiers and the first-need install, the language table, `dev.files.<type>` and the fs rule, databases, `container`, editors, the extension families · *Basis:* C56–C57; dev-domain-toolchains, dev-filetype-tooling and domain-tool-catalog annexes (measured baselines, 2026 survey shares) · *Stance:* the first query on a subdomain installs its whole default toolset; `fs` owns bytes, `dev.files` owns structure; the user's editor is not the agent's · *Implementation:* toolsets as TOML seeds; `dev.lang.<id>` rows carry compiler, build, package manager, lint, format, LSP, version manager · *Edges:* coverage is stated (≥60% default, ≥90% with optionals); `container` is a root; Q41's sibling question — the second view — is elsewhere

v0.2 reserved the name `dev` for phase 2 (§7.12). Round 9 promotes it to a working domain and
gives the program a **domain tree**: root domain → subdomain → toolset. A domain is the vocabulary
of cells; a subdomain is an area of work with its own curated toolset; an extension (§11.2) is the
switch that enables a set of subdomains. Development — languages, build tools, filetypes, linters,
formatters, language servers, database clients, notebooks, editors — is where the tree does the
most work, so it is specified in full; the other domains follow the same shape.

### 12.1 The tree: domain, subdomain, toolset, extension

```
domain      fs  env  bin  config  shell  pkg  comp  ctx  fn  jobs  dev  container        (roots)
subdomain   dev.lang.rust   dev.db   dev.web   dev.data   dev.files.md   dev.edit   …     (areas)
toolset     default (installed when the subdomain is first needed) + optional (on demand)
extension   ext[data] → dev.data + dev.db + …        ext[web] → dev.web + dev.lang.node + …
```

- **Domains are roots of cells** (§7.5); subdomains are namespaces inside them:
  `dev.lang.rust`, `dev.db`, `dev.web`, `dev.data`, `dev.docs`, `dev.shell`, `dev.build`, `dev.edit`,
  `dev.files.<type>`, `dev.lsp`, `dev.pkg`. `container` is a new **root** domain (C57).
- **A toolset is data** — a TOML seed per subdomain listing `default` and `optional` tools with
  the provider and capability each contributes; it is the same shape as an extension family (§11.2).
- **An extension enables subdomains.** `ext[data]` turns on `dev.data` + `dev.db`; `ext[web]` turns
  on `dev.web` + `dev.lang.node`; the shortlist becomes `core, data, web, cloud, system, mobile,
  dev, db, container, docs, media, archive, net, sec, ai` (Q60 revisited in §12.9).

### 12.2 `dev` subdomains and their cells

| Subdomain | What it addresses (examples) | Default toolset (first need) | Optional |
|---|---|---|---|
| `dev.lang.<id>` | `dev.lang.rust.version`, `.active`, `.pkg`, `.lsp`, `.targets` | compiler + build + package manager + linter + formatter + LSP (§12.4) | extra versions, cross targets, profilers |
| `dev.build` | `dev.build.make.targets`, `dev.build.cmake.targets`, `dev.build.ninja` | make (system), cmake/ninja where the language needs it | bazel, meson, sccache |
| `dev.db` | `dev.db.sqlite."~/app.db".tables`, `dev.db.pg.*`, `dev.db.engines` | sqlite3, postgres client tools, duckdb (§12.6) | mysql, redis, mongo clients, GUIs |
| `dev.data` | `dev.data.notebooks`, `dev.data.datasets`, `dev.data.envs` | jupyter tooling, pandas, polars, duckdb, uv | dvc, mlflow, quarto, julia, marimo |
| `dev.web` | `dev.web.nginx.sites`, `dev.web.servers`, `dev.web.assets` | html/css tooling, prettier, nginx, link checker | caddy, write-your-own dev server |
| `dev.shell` | `dev.shell.scripts`, `dev.shell.lint` | shellcheck, shfmt, bash-language-server | bats, shdoc |
| `dev.docs` | `dev.docs."README.md".headings`, `.links` | markdownlint, mdformat, glow/mdcat | pandoc, lychee, quartz |
| `dev.edit` | `dev.edit.user`, `dev.edit.agent` | see §12.8 | user editors, structural editors |
| `dev.files.<type>` | `dev.files.sql."q.sql".statements`, `dev.files.yaml."x.yml".documents` | parser + linter for that type (§12.5) | formatters, extra linters |
| `dev.lsp` | `dev.lsp.installed`, `dev.lsp.rust.command` | servers for the languages that are present | remaining servers |
| `dev.pkg` | `dev.pkg.py.manager`, `dev.pkg.js.manager` | one default manager per ecosystem (§12.4) | alternatives |

### 12.3 Defaults, tiers, and the first-need install

Two rules, and they are the heart of the round:

1. **If development is needed and the OS baseline is missing, install the OS's own development
   baseline first**, through the native package manager, with consent and a size figure. Measured
   on this host and in three container images (2026-12-21):

   | Host | Command | What it gives | Cost |
   |---|---|---|---|
   | macOS CLT | `xcode-select --install` | clang/clang++, clangd, clang-format, lldb, make, git, python3, **swift/swiftc, sourcekit-lsp**, bison, flex, m4, perl | 1.3 GB on disk; `xcode-select -p` detects it; Xcode.app 4.0 GB |
   | Debian / Ubuntu | `apt-get -y install build-essential` | gcc, g++, libc6-dev, make, dpkg-dev, binutils, cpp | 52 pkgs, 73 MB download, 323 MB installed |
   | Fedora | `dnf -y install @c-development` | gcc, gcc-c++, binutils, bison, flex, gdb, glibc-devel, libtool, make, pkgconf, strace, autoconf/automake | 163 pkgs, 175 MiB download |
   | Arch | `pacman -S --needed base-devel` | gcc, make, binutils, bison, flex, pkgconf, autoconf/automake, libtool, patch, m4 | ~26 packages |
   | Alpine | `apk add build-base` | gcc, g++, make, musl-dev, binutils, patch | 37 pkgs, 247 MiB with base |
   | openSUSE | `zypper -n install -t pattern devel_basis` | gcc, g++, make, autoconf/automake, libtool | 504 MiB (dry-run) |
   | Gentoo | `emerge @system` | gcc, binutils, portage (already in stage3) | source build |

   Two findings that changed the wording: Fedora's `@Development Tools` group **has no compiler**
   (`@c-development` is the one), and **no container base image has a toolchain** — `debian:trixie`,
   `fedora:43`, `alpine:3.23` ship neither python3, make, gcc nor git. On macOS the CLT already
   gives more than Linux's baseline: it includes Swift and a C++ toolchain.
2. **The first query against a subdomain installs that subdomain's whole default toolset** — not
   just the one tool named. A question about SQLite does not fetch only `sqlite3`: it installs the
   `dev.db` default set (sqlite3, postgres client tools, duckdb), because the toolset is the
   program's promise about that area. Optionals are never installed unprompted; they are listed,
   ranked and available on demand.

Tiers, so "default" stays defensible:

| Tier | Meaning | Who is in it |
|---|---|---|
| **core** | present on a development machine before we ask; installed by the OS baseline in one host transaction (≤ ~500 MB) | C/C++ via `cc`/`clang`, `make`, `python3`, `sh`/`bash`, `git`, `pkgconf` |
| **preferred** | default for the `dev` extension; installed on first need, rootless in `$HOME` where the language allows | Rust (rustup, 1.3 GB; cargo, clippy, rustfmt, rust-analyzer), Go (271 MB; go, gopls, golangci-lint), Node + TypeScript (234 MB; node, pnpm, tsc, eslint, typescript-language-server), SQL clients (sqlite3, psql, duckdb) |
| **optional** | catalogued, ranked, installed only on request or on a query that names it | Java/JDK (~300 MB+), C#/.NET (~400 MB), Ruby (rbenv), PHP, Swift on Linux (free on darwin via CLT), Kotlin, Dart, R, Julia, Elixir, Erlang, Haskell, Lua, Zig, Perl, Scala, Clojure, OCaml, Fortran, Solidity, Nim |

The tiers are the user's judgement (C56) written down: clang/c++ primary, Python assumed, Rust
and Node in the preferred bucket, Go preferred, SQL utilities default, Java/JDK optional. Coverage
is stated against a population, as in §11.2: the **default** sets aim at ≥ 60% of that population
and the **catalogue with optionals** at ≥ 90%; a niche (Mongo, a GUI SQL client, Julia) is an
optional, never an omission.

### 12.4 Languages: `dev.lang.<id>`

Each language subdomain carries one row of toolchain facts and the package-manager family that
belongs to it. The manager we default to is the modern one; alternatives are optionals.

| id | Tier | Compiler / runtime | Build | Package manager (default) | Lint / fmt | LSP | Version manager |
|---|---|---|---|---|---|---|---|
| `c` `cpp` | core | clang or gcc | make, cmake, ninja | — (conan/vcpkg optional) | clang-tidy, clang-format | clangd | — |
| `rust` | preferred | rustc | cargo | cargo | clippy, rustfmt | rust-analyzer | rustup |
| `python` | core | python3 | — | uv (pip optional) | ruff, mypy | pyright/basedpyright | uv, pyenv optional |
| `js` `ts` | preferred | node | (bundlers optional: esbuild, vite) | pnpm (npm, yarn, bun optional) | eslint, prettier / biome | typescript-language-server | fnm or volta |
| `go` | preferred | go | go build | go mod | golangci-lint, gofumpt | gopls | go toolchain |
| `java` | optional | javac | maven, gradle | maven or gradle | spotless, checkstyle | jdtls | sdkman |
| `csharp` | optional | dotnet | dotnet | nuget | dotnet format | roslyn (omnisharp) | — |
| `ruby` | optional | ruby | — | bundler (gem) | rubocop | ruby-lsp | rbenv or mise |
| `php` | optional | php | — | composer | phpcs, php-cs-fixer | intelephense or phpactor | — |
| `swift` | optional | swiftc | swift build | swift package | swiftlint, swift-format | sourcekit-lsp | — |
| `kotlin` | optional | kotlinc | gradle | gradle | ktlint, detekt | kotlin-language-server | sdkman |
| `dart` | optional | dart | pub | pub | dart analyze | dart analysis server | — |
| `shell` | core | sh, bash, zsh | — | — | shellcheck, shfmt | bash-language-server | — |
| `r` `julia` `elixir` `erlang` `haskell` `lua` `zig` `perl` `scala` `clojure` `ocaml` `fortran` `solidity` | optional | their own | their own | Pkg.jl, mix/hex, cabal, luarocks, cpanm, … | credo, hlint, stylua, … | elixir-ls, haskell-language-server, lua-language-server, zls, perlnavigator, metals, clojure-lsp, ocaml-lsp, fortls … | as needed |

Two facts sit under the table. **Python on a modern distribution is externally managed**: PEP 668
puts an `EXTERNALLY-MANAGED` marker next to the interpreter (probed: Debian 13's python3.13 has
it, Fedora 43 dropped it, Alpine never had it), and `pip install` refuses; the engine never
deletes the marker — `dev.lang.python.pkg` answers `uv venv`/`uv run` (rootless, `uv.lock`), with
`python3 -m venv` as the fallback. **rustup toolchains are channel + host triple** —
`stable-aarch64-apple-darwin` — pinned in `rust-toolchain.toml`, and the precedence is flag >
`RUSTUP_TOOLCHAIN` > nearest directory > default; `dev.lang.rust.active` reports it. Licences are
noted per tool (§3.3): rust-analyzer MIT/Apache-2.0, clangd Apache-2.0 with LLVM exception, gopls
BSD-3, pyright MIT, typescript-language-server Apache-2.0, jdtls EPL-2.0, ruby-lsp MIT,
sourcekit-lsp Apache-2.0, kotlin-lsp Apache-2.0; **golangci-lint and shellcheck are GPL-3.0**,
`intelephense` is proprietary (so `phpactor`, MIT, is the PHP default), and erlang_ls is archived
(so `elixir-ls`/Lexical are the BEAM defaults).

**Package-manager families** are `dev.pkg.<family>`: `js` (pnpm), `py` (uv), `rust` (cargo), `go`
(go mod), `java` (maven/gradle), `dotnet` (nuget), `ruby` (bundler), `php` (composer), `elixir`
(hex/mix), `dart` (pub), `swift` (spm), `c`/`cpp` (none by default), `haskell` (cabal), `ocaml`
(opam), `lua` (luarocks), `perl` (cpan). `dev.pkg.py.manager` answers from which of uv/pip/poetry
is installed, with uv first; on a PEP 668 system python, `uv` is the answer rather than `pip`.

The development landscape **accounts for every row above at build** (protocol 22 §15, 2-R94):
the VM language frame installs the toolchain and the default manager per family and records
`present · version` or `absent` for each language and tool; a language absent from a family is a
fact, never an omission. Host discovery adds any of these toolchains found on the host outside the
frame with the same row shape (`dev.lang.<id>.<tool>`).

### 12.5 Filetypes: `dev.files.<type>`, and the fs rule

`fs` owns **bytes**: stat, list, move, copy, hash, read a bounded prefix. `dev.files.<type>` owns
**structure**: parse, validate, query, transform a file of that type, as a *view* over the `fs`
node (the same split as `fs` vs `config`, §7.5). A file is always an `fs` node; the typed view
exists only when its extension (or the type it enables) is on.

| type | view | default tools | optional |
|---|---|---|---|
| `md` | headings, links, frontmatter, code fences | markdownlint, mdformat, glow | pandoc, lychee, marksman / markdown-oxide |
| `json` | keys, path query | jq | jaq, fx, dasel |
| `yaml` | documents, keys | yq | yamllint, yaml-language-server |
| `toml` | tables | taplo | — |
| `sql` | statements, tables referenced | sqlfluff, sql-formatter | pgFormatter, sql-language-server |
| `sqlite` / `wal` | tables, schema, pragmas | sqlite3, litecli | sqlean |
| `csv` / `tsv` | columns, types, row count | miller (`mlr`), csvkit | qsv, duckdb |
| `dockerfile` | stages, instructions | hadolint | dive, dockerfile-language-server |
| `nix` | attrs, packages | nil or nixd, alejandra | statix, deadnix (nixpkgs-fmt retired) |
| `tex` `typst` | structure | texlab, chktex (tex); tinymist, typst (typst — typst-lsp is retired) | tectonic, latexmk |
| `proto` | messages, services | buf | protoc |
| `graphql` | schema, operations | graphql-language-service (in graphiql) | — |
| `tf` / `hcl` | blocks, resources | terraform-ls, `terraform fmt` | tflint, checkov |
| `html` `css` | document tree, selectors | tidy, htmlhint; stylelint | prettier, lightningcss |
| `make` `cmake` | targets, rules | checkmake; cmake-lint (neocmakelsp for the LSP) | cmake-format is stale |
| `xml` | tree | xmllint | xsltproc |
| `parquet` | schema, columns | duckdb | pyarrow |

The rule, in five lines: **bytes are `fs`, semantics are `dev.files.<type>`**; when a file could be
either, `fs` wins; an unknown type stays `fs` with no typed view; CSV/Parquet are `dev.files`
views for the format and `dev.data`/`dev.db` for the dataset or table (the same bytes, different
questions); a `.wal` file is never edited — it is read as a SQLite artefact. The view is offered
only when its toolset is enabled. Tool names in the table are current as of 2026-12-21: several
that look obvious are retired or do not exist — `mdcat` (archived), `nixpkgs-fmt`, `typst-lsp`,
`ansible-language-server`, `md-language-server`, a make language server, and any Apache-conf, INI
or `.env` language server.

### 12.6 Databases: a default set, not the named engine

`dev.db` is the case that shows the rule working. A query about SQLite installs the default set —
`sqlite3`, the PostgreSQL client (`psql`, `pg_dump`, `pg_isready`), and `duckdb` — so the next
question about Postgres needs no install; MySQL (`mysql`, `mycli`), Redis (`redis-cli`), MongoDB
(`mongosh`) and a GUI client are optionals. Cells: `dev.db.engines` (what is present),
`dev.db.sqlite."<path>".tables`, `dev.db.pg.<conn>.databases`, `dev.db.migrations.tool` (sqlx-cli,
atlas, alembic, flyway are optionals chosen by the project's stack). All three defaults are CLIs
well under 100 MB with no daemon — the default rule of §12.9 — which is why the whole set can be
promised at once; Redis and MongoDB are servers and stay optional for that reason too. The same pattern applies to
every subdomain: **the default toolset is the whole set, the optionals are the remainder.**

### 12.7 Containers: a root domain of their own

C57 introduces a root **`container`** domain, because containers are an execution environment, not
a development tool:

```
container.runtimes            docker (cli + engine), podman, nerdctl, colima/lima (macOS VM)
container.images              container.images.count, ."<name>".digest, .size
container.<runtime>.ps        container.docker.ps, .containers.<id>.state
container.compose             services, health, ports (container.docker.compose)
container.build               buildx builders, cache
container.limits              cpus, memory, disk (container.docker.info.limits)
```

Docker, buildx, compose, `dive`, `hadolint` and `trivy` are the default toolset; Podman and
nerdctl are optionals. Containers are visible to `intent` and to agents through the same
capabilities (`capability.run.container`, `capability.build.image`) and every container
operation goes through the API mutation gate (§24B) — creating, stopping and removing are writes.

**Round-14 (C87-20).** Imperative OS mutations are not file-patch writes: `container.*`,
`defaults write`, `launchctl`, `net.reconfig` and `pkg` installs go through the
**Resource/API Mutation Gate (§24B)**: state precondition, logical resource lease
(`container:docker:<name>`, `defaults:<domain>:<key>`, `net:dns:<service>`), read-only diff,
consented argv, postcondition, compensating inverse (or `compensable: false`). They share the
authorization, audit and transaction envelope of the file gate (§24A). `dev.edit.agent` transforms
(`sed`, `sd`, `ast-grep`, `jq`) run on a temp copy or stdin→stdout and feed the bytes through
`codex-write`'s validate + CAS + snapshot + atomic-rename sequence.

### 12.8 Editors: the user's and the agent's are different tools

A GUI/TUI editor is for a person: `nano`, `micro`, `fresh`, `helix`, `neovim`, `emacs` — a user
may have a preference, and `dev.edit.user` records it. An agent does not open a TUI; it edits
through **transforms**: `sed`, `awk`, `perl`, `sd`, `patch`, `ast-grep`, `comby`, `tree-sitter
query`, `jq`/`yq`/`dasel`, plus the parser views of §12.5 — each with a dry-run diff and an undo
(§15.5). So `dev.edit.agent` lists the non-interactive toolbox and `dev.edit.user` the editors,
and no capability in the agent path requires an editor to be installed. An interactive editor is
an optional attachment at best (Helix can be fed from stdin with `hx -`); the defaults are
transforms and diff renderers. A "good editor" for a
human is not a "good editor" for the agent, and the domain says so.

### 12.9 Extensions and the five priority domains

The extension families (replacing the earlier shortlist) are: `core` (the baseline of §11),
`dev` (the preferred language tier), `data` (AI & data science), `web`, `cloud`, `system`,
`mobile`, `db`, `container`, `docs`, `media`, `archive`, `net`, `sec`, `ai`.

| Extension | Subdomains it enables | Default toolset (summary) | Optional |
|---|---|---|---|
| `dev` | `dev.lang.{c,cpp,rust,python,js,ts,go,shell}`, `dev.build`, `dev.edit`, `dev.lsp` | baseline compiler set, rust, go, node/ts, python/uv, rg/fd/jq/just, shellcheck | other languages |
| `data` | `dev.data`, `dev.db` | jupyter stack, pandas, polars, duckdb, uv, default db set | dvc, mlflow, quarto, julia, r, spark, kafka |
| `web` | `dev.web`, `dev.lang.node` | prettier, eslint, stylelint, tidy, nginx, lychee | caddy, playwright, bundlers |
| `cloud` | `dev.cloud` (iac), `container` | terraform/tofu, kubectl, helm, docker, buildx, compose | k9s, pulumi, aws/gcloud/az, ansible |
| `system` | `dev.lang.{c,cpp,rust,zig}`, `dev.embedded` | clang, cmake, ninja, gdb/lldb, qemu | arm-none-eabi, probe-rs, openocd, platformio |
| `mobile` | `dev.lang.{swift,kotlin,dart}` | swift, kotlin, flutter/dart, adb, simctl | fastlane, maestro, xcodebuild |
| `db` | `dev.db` | sqlite3, psql, duckdb | mysql, redis, mongo, GUIs |
| `container` | `container` | docker, buildx, compose, dive, hadolint, trivy | podman, nerdctl, colima |

The five domains the round names as priority — AI & Data Science, Web Development, Cloud &
Backend, Systems & Embedded, Mobile Apps — are `data`, `web`, `cloud`, `system`, `mobile`; each
has a default toolset sized to the ≥ 60% rule and an optional list reaching ≥ 90% (§12.3).

**What may be a default**: a CLI under ~100 MB, permissively licensed, with no daemon and no
login. SDKs, servers, copyleft-only tools and anything that needs an account stay optional
(Terraform is BUSL-1.1, so `tofu` is the default and `terraform` is the optional; bacon and k6
are AGPL-3.0; Redis is tri-licensed, MongoDB SSPL — all listed, none dropped by licence, §3.3).
Measured against the 2026 surveys: the ten-per-domain default sets proposed by the research cover
23 of the 51 Stack Overflow language options, 11 of its top 12 (PowerShell is excluded), 100% of
TIOBE's top four and Octoverse's top three — about 84% of the weighted language points
(516 of 617, computed from the eleven top languages; respondent-level share is not derivable from
multi-select data).

### 12.10 What this changes elsewhere

- **§7.5 / §7.12**: `dev` is no longer "phase 2"; it and `container` are registered domains with
  subdomains as namespaces, and the domain registry lists them alongside `fs`, `pkg` and the rest.
- **§21.7**: the bottom bar's `toolchain` segment reads `dev.lang.*` / `pkg` rather than a fixed
  string.
- **§11.1–§11.2**: extension families are the list in §12.9; `toolchain.<id>-ext[...]` selects them;
  the baseline remains the modern-CLI floor and `ext[dev]` adds the language tier.
- **§15.4**: capabilities resolve through `dev.*` providers (`capability.format.markdown` →
  `markdownlint`/`mdformat`; `capability.query.json` → `jq`), and a `dev.*` capability can be
  "absent" until its subdomain is installed — which is exactly the `ensure` path of §15.4.

---

## 13. Knowing what exists: the file-type universe and the package catalogues (new in v0.11, from C58–C60)

> **In brief** — *Concept:* knowing what exists: seeds at build and refresh at runtime, the file-type universe, recognition, the type→semantics→tools join, the package catalogues, popularity and ranking, classification, Nix as a declarative resource, maintenance · *Basis:* C58–C60; filetype-universes, package-catalogues and nix-knowledge-resource annexes (IANA 2,393; smi 908 types, GPL; 2,839 UTIs; formula.json 8,801; nixpkgs sweep 14.5 s) · *Stance:* the licence decides what is embedded (mime-db, linguist) and what is read from the host (shared-mime-info, magic); popularity is dated and sourced · *Implementation:* merged type records with provenance per field; `pkg.<mgr>.catalog.<name>`; ranking 0.45/0.20/0.15/0.10/0.10 · *Edges:* Nix is offered once through the upstream installer; home-manager and nix-darwin option documents are ingested when present

Rounds 7 and 9 built the machinery to ground a tool once you know its name. Round 10 asks a
prior question: how does the program know **what can exist at all** — which file types it may meet
on this host, and which tools any package manager could deliver — before a query names them? Two
a-priori sources answer it, and both are seeded at build time and refreshed at run time:

1. the **file-type universe**: the MIME/media-type registries, shared-mime-info, the macOS UTI
   hierarchy, libmagic — merged into one type record per type, so recognition, semantics and the
   `dev.files.<type>` view hang off the same node;
2. the **package catalogues**: each manager's own index (Homebrew's formula JSON, nixpkgs'
   `meta`, Debian's `Packages`, Arch's sync db, …) with descriptions, licences, dependencies,
   main programs and — where it exists — popularity, normalised into one catalogue record.

Round 17 (v3.1) adds a third source of the same kind: the **program surface** — the
programs the host exposes, their origin and every documentation form they carry — specified in
§32.

### 13.1 Seeds at build, refresh at runtime

Both universes ship as **compiled seeds** inside the binary (small, offline, reviewed with each
release) and are **refreshed at runtime from the local OS and the manager on the host** — the
catalogues a machine actually has, not a snapshot from our build server. `seed@version`,
`seed@built`, `seed@refreshed` are cells; the refresh is a job (§28.1) with a lock entry.

**Build-time seeding is the expensive half (v1.1, from C73–C74).** The seed is produced at
build time by whatever is best on the build machine — frontier-class models on 8–12 GB of RAM are
in budget for the build job (classification of descriptions into capability categories, label
dedupe, synonym generation, man-page field extraction) — and shipped as data. Runtime then has a
pre-index and refreshes only a delta. The seed is expected to include the curated default sets and
extension families (§12) so that first run is fast. Across distributions, catalogue extraction may
also run against official container images (latest Debian, Fedora, Arch, Alpine, openSUSE) to read
each index natively and port the records out — one deterministic path beside the curated Nix
route.

**Should Nix be the substrate? (C79, Q93)** The user asked whether leaning on nixpkgs everywhere —
its store, its recipes, its meta and option documents — would be simpler and more uniform than
harvesting every distribution's catalogue. It is a fair question and the honest answer needs
research: nixpkgs is far wider than any single distribution's index and gives one acquisition
route, one licence field, one option system, and a cache of binary substitutes; what it does not
give is a distribution's own truth (the version apt will install, security-patched packages,
kernel modules, GUI casks) and it costs a store on disk and a first install. The candidate
answers — *nix-primary with native fallback*, *catalogues in parallel with nix as one of them*,
or *native-primary with nix offered* — have been researched (V268–V277, `nix-universal-substrate.md`,
2026-12-22) and the answer is in §13.8: **nix-primary, native fallback, offered once and
reversible** (D124). Nix is still never required: a host that declines it keeps the native
catalogues.

### 13.2 The file-type universe: four sources, one record

Selectors may ask for a type or an extension interchangeably (v3.4, §8.11: `files("md")` matches
either), so this record is what makes `files("md")` find a markdown file that has no extension.

| Source | What it knows | Size (measured 2026-12-21) | Local form | Licence |
|---|---|---|---|---|
| **IANA media types** | the registered names `type/subtype` — 2,393 registrations (application 1,834, video 97, …) | per-type CSV exports; **no combined file, no extension data** | fetched at build | no licence statement (ICANN terms) |
| **shared-mime-info 2.4** | 908 types, 1,225 globs, 507 magic blocks (885 matches), 496 `sub-class-of`, 323 aliases | `mime.cache` 158 KB; 2.5.1 (not yet shipped) is 1,038 / 1,441 / 657 | `/usr/share/mime/` on Linux | **GPL-2.0-or-later** — parsed at runtime, not embedded |
| **macOS UTIs** | CoreTypes: 768 exported + 474 imported = 1,242 ids; `lsregister -dump` knows 2,839 UTIs and 5,864 `conforms-to` edges | dump 24.5 MB, 4.3 s | `mdls`, `CoreTypes.bundle`; **no list-all command** | system |
| **libmagic** (`file`) | 362 Magdir files of content rules | `magic.mgc` 7.3 MB | `/usr/share/file/magic.mgc` | BSD-2-clause-like |
| **mime.types** | Apache 783 types / 1,010 ext; nginx 80 / 108; Python 198 built-ins | small | `/etc/mime.types`, package files | permissive |
| **mime-db 1.54** | 2,522 entries, 1,291 extension→MIME pairs, no magic | ~0.3 MB | fetched at build | MIT |
| **linguist** | 869 languages: extensions, filenames, interpreters, aliases | ~0.7 MB `languages.yml` | fetched at build | MIT |

None of these is complete alone. IANA has no extensions. shared-mime-info and the UTI database are
per-OS (macOS has **no** `/usr/share/mime`, no `xdg-mime`, no `mimetype`; Linux has all three). The
union of the extension tables is **2,126 pairs over 1,835 extensions, with 236 collisions** —
`.ts` is TypeScript or MPEG transport stream (macOS `UTType(filenameExtension: "ts")` answers the
transport stream, with four candidates), `.m4` is m4 or audio, `.h` is C, C++ or Objective-C —
and mime-db and shared-mime-info disagree on 204 of their 507 shared extensions. **Dockerfile has
no MIME type anywhere** — it is a filename rule only; **`.db-wal` is in no source at all** (its
header `377f0682` is the only recognition). The merged **type record** is one row per MIME type
with the union of the facts and the **provenance per field**.

```
type.<mime>  { aliases[], extensions[], magic[], subclass_of, uti, conforms_to[],
               description, language_ids[], category, default_view, tools{default,optional},
               sources[] }
```

`type.text/markdown` → extensions `md markdown mdx?`, uti `net.daringfireball.markdown`,
language `markdown`, view `dev.files.md`, tools markdownlint/mdformat/glow (§12.5).

**Round-14 (C87-36).** Large catalogue ingestion (`packages.json` 422.8 MB, Homebrew
`formula.json` 32.9 MB, `lsregister -dump` 24.5 MB) runs in a short-lived streaming worker
subprocess (`codex internal ingest`) that writes directly into SQLite/mmapped binary caches and
exits, so the long-lived daemon RSS stays within NFR5 (≤ 60 MB). `serde_json` streaming
deserialization inside that worker is the default; no in-process DOM of a catalogue dump.

### 13.3 Recognition: content before name

The order is **magic → UTI → MIME by extension → unknown**; each match carries the source and a
confidence, and a disagreement (an extension saying `.png`, magic saying JPEG — measured on a real
Photos library in round 6) is reported, never silently resolved. The tools themselves disagree:
`xdg-mime` picks a backend by chain and on this host preferred `mimetype` (glob-first) over `gio`,
so the two give different answers for a `.ts` file; `file` calls a `.ts` source
`application/javascript`, and for a Parquet file reports "Apache Parquet" while `--mime-type` says
`application/octet-stream`; and libmagic has no rule for a `.db-wal`. So recognition is not a
single call: the engine takes magic from libmagic, the type from the OS (UTI / `gio`) when it
exists, the extension map when neither decides, records which answered, and treats Parquet,
Dockerfile and `.db-wal` as **known gaps with a rule of our own** (magic `PAR1`, filename
`Dockerfile`, magic `377f0682`) in the seed. `type."<path>"` is a cell:
`type."~/Downloads/x"` → `{mime, uti, language, confidence, by}`. On macOS the UTI comes from the
system (`mdls`); on Linux from `xdg-mime`/`gio`; `file --mime-type` is the fallback everywhere;
unknown stays `application/octet-stream` plus the observed magic, and is **not** forced into a
view.

### 13.4 From type to semantics to tools

`type.<mime>` is the join table the round asks for: type → language → `dev.files.<type>` view →
default and optional tools → capabilities. A type with no view is still typed (magic, extension)
and its `fs` handling works; a type with a view gains parse/validate/transform when its toolset is
enabled (§12.5). Classification is data, not code: a type record names the capability family it
serves (`text.markdown`, `data.sqlite`, `image.jpeg`).

### 13.5 The package catalogues: what every manager already knows

Each manager publishes an index with more than the install command. The catalogues are ingested
into `pkg.<manager>.catalog.<name>` records:

| Manager | Index (measured 2026-12-21) | What it carries | Popularity signal |
|---|---|---|---|
| Homebrew | `formula.json` 32.9 MB, **8,801** formulas; `cask.json` 20.0 MB, 7,963 (no `license` key) | `desc`, `homepage`, `license`, `versions`, `dependencies`, `bottle`, `keg_only`, `deprecated`, `aliases` | analytics 30 d / 90 d / 365 d: 23,166 formulae, 28.1 M events in 30 d — **counts operations, not users**; opt-out exists |
| Nix | `packages.json.br` 10.6 MB → 422.8 MB; **152,779** attrs, 27,345 with `mainProgram`; nixpkgs 342 MB, 45,956 `.nix` files | `description`, `license`, `mainProgram`, `platforms`, `position`, outputs | none per package (surveys only); search.nixos.org is an OpenSearch index: 152,774 packages, 26,267 NixOS options, 5,630 home-manager, 1,165 darwin |
| Debian | trixie main: **68,829** binary / 37,652 source; `Contents` 12.7 MB | description + long description, `Depends`, `Recommends`, `Homepage`, `Section`, `Priority`; **no licence field** | popcon `by_inst`: 230,996 rows from 297,882 submissions; "vote" = used in 30 days; lagging |
| Arch | sync db: 15,811 (core 300 + extra 15,327 + multilib 184); AUR via RPC | description, deps, licence; AUR: votes, popularity | AUR votes/popularity (yay: 2,651 votes); pkgstats opt-in (ripgrep: 26,787 samples, 79.8%) |
| Alpine | `APKINDEX`: 27,587 | short fields | none |
| Fedora 43 | repodata: 77,664 rpms, 16 MB primary; comps 158 groups | description, licence, requires | none |
| openSUSE Tumbleweed | 52,968 | description, requires | none |
| Gentoo | 19,461 (git tree 2.8 GB) | description, licence, use flags | none |

A **normalised catalogue record**:

```
pkg.<mgr>.catalog.<name> { version, summary, description, homepage, licence[],
                           deps[], main_program, files?, deprecated,
                           popularity{metric,value,window,source,date},
                           categories[], tags[] }
```

### 13.6 Popularity, and ranking candidates

When several tools do the same job — the dupe finders of round 6 are the example — the user
should see which are actually used, not just which exist. Popularity is a **field with a source and
a date**, never a bare number: Homebrew analytics installs (with the caveat that it undercounts
opt-outs), Debian popcon, Arch pkgstats, npm/PyPI/crates download counts, GitHub stars. It is
normalised **within its ecosystem** (a Homebrew count is not comparable to a crates.io count) and
combined with: capability fit, maintenance (last release, archived?), licence (§3.3), size, and
probe facts from the tool card (§11.4). The default weights — **fit 0.45, popularity 0.20,
maintenance 0.15, licence 0.10, size 0.10** — are a starting point, recorded in the plan's
explanation so the user sees why one dupe finder outranked another. Caveats written into the
field: Homebrew analytics counts *operations*, so re-installs inflate it and opted-out users are
absent; popcon lags and is Debian-only; pkgstats is opt-in; Nix has no per-package popularity at
all (the score falls back to fit and maintenance). `capability.dedupe.files@candidates` returns the ranked
list with pros and cons, and the plan's dry-run says why it picked one (§15.4).

### 13.7 Classification: annotate what the catalogue says

Every catalogue description is text, and the semantic layer already exists (§11.5): summary,
keywords, BM25, embeddings, optional small-model proposals validated against ranges. The
classifier assigns each package **intent categories** from our own capability vocabulary
(`dedupe.files`, `format.json`, `serve.http`, `lint.markdown`, `convert.image`, …), with a
specialisation path where one exists (`compress.archive` → `compress.archive.zip`), and keeps the
evidence. So "something that finds duplicate files" is a query on our index that lands on
`capability.dedupe.files` candidates, whether or not the user knew the tool's name.

### 13.8 Nix as a declarative resource — and a capability we may offer

nixpkgs is the richest catalogue of the set because its definitions are **programs**: each package
is a derivation with `meta` (`description`, `longDescription`, `license.spdxId`, `mainProgram`,
`outputsToInstall`, `position` = file:line), inputs, phases and outputs, and each module is a set
of **options** whose names map to real config files and environment variables (§10). What that
yields:

- `pkg.nix.<attr>.meta`, `.outputs`, `.deps`, `.files` (via `nix-index`), `.position` — grounded
  facts with a line in nixpkgs. Measured on this host (Nix 2.36.1): `legacyPackages.aarch64-darwin`
  has 29,045 attrs / 25,653 derivations, and a **full one-platform meta sweep takes 14.5 s warm**
  for 26,467 records (9.7 MB) — cheap enough to run as a background job; `nix search nixpkgs …
  --json` is 26.5 s cold / 1.2 s warm and returns only description/pname/version, so the sweep
  uses `nix eval` instead. In Nix 2.36's `nix derivation show` (schema v4) the build metadata —
  `pname`, `version`, `buildInputs`, `configureFlags` — has moved to `structuredAttrs`, with
  `env` holding only the output name; runtime dependencies come from `references`/`closureSize`,
  not from the `.drv`. `nix-index` is a separate build (the full walk timed out at 300 s here);
  prebuilt index databases are 70–113 MB (a `-small` variant 1.2–1.8 MB) — so file paths are
  populated lazily from it, not eagerly.
- **options as config knowledge**: `programs.git.userName` → `~/.config/git/config` (an
  inference the research marks UNVERIFIED — the option docs carry a type, default, example and
  module source, not the target path); `services.nginx` → its config file; the module system's
  option JSON is a map of *where settings live* only partly — `option_source` is the module link,
  and the managed files come from parsing the module body (`environment.etc` appears 451 times in
  414 files, `systemd.services` in 1,459). So NixOS/home-manager/darwin options are a **config
  knowledge source** (§10) with a parser step, not a ready-made mapping;
- **the store as evidence**: `nix path-info --json -S` gives closure and NAR sizes,
  `nix why-depends` the dependency path, `nix store diff-closures` what an upgrade changed;
- derivation env attributes (`buildInputs`, `configureFlags`, `installPhase`) as text for the
  semantic layer — the "natural-language resource" of C60.

**The counter-offer.** If Nix is absent and the user wants the full capability base, the program
offers — once, with consent, through the same plan/undo machinery — a **reversible** Nix
installation, and records it as an artifact (D83). Which installer, settled by the user in round
11 (C62) and verified against the host: **upstream, from NixOS** — in Dec 2026 `nixos.org/download`
offers Nix 2.36.1 through `https://nixos.org/nix/install` (the scripted installer, no receipt;
uninstall is manual: restore `/etc/*.backup-before-nix`, unload two plists, delete `/etc/nix`,
`/nix`, the `synthetic.conf` line, the 32 `_nixbld` users and the profile lines) — and the newer
upstream **`NixOS/nix-installer`** (the "official Nix installer maintained by the NixOS community
and the Nix team", LGPL-2.1) writes a receipt `/nix/receipt.json` and has `uninstall`. The host
runs the latter (`nix-installer 2.36.1`, planner `macos`, 9 actions), so the engine prefers the
receipted path when it counter-offers and treats the scripted route as manual-undo. We detect an
existing install (`nix --version`, `/nix`, `/etc/nix/nix.conf`, `~/.nix-profile`, the `_nixbld`
users, the Nix LaunchDaemons — one of them may still carry a `systems.determinate.…nix-hook` label
from the installer's history) and never touch it. Footprint: 256 MB base store, +342 MB per nixpkgs
tree; probing here grew `/nix/store` from 2,228 paths / 256 MB to 3,471 / 1.3 GB — a size the
consent screen must say. Declining leaves everything else working: the catalogue is still seeded
from the manager in use.

**On macOS also `home-manager` and `nix-darwin`** (C62). Both are option systems whose documents
are a map of *declared* configuration — `programs.*` for the user, `system.defaults`,
`environment.etc`, `launchd.*` for the machine. Their option JSON is **not published** as files
(probed: 404 on six paths); the darwin manual page (1.23 MB) carries 1,167 `opt-` ids (services
306, system 255, launchd 249, programs 106, …) and home-manager publishes per-module mdBook pages;
search.nixos.org indexes ≈ 5,630 home-manager and 1,165 darwin options. When either is on the
host, the option documents are ingested with `name`, `type`, `default`, `example`, `description`,
`declared-by` (module path) — and, because **macOS "configuration" is often a command rather than
a file**, each option record carries a `writes[]` list derived from the module body:
`{kind: file|default|command|plist, target}`. Examples verified from module sources:
`programs.git` → `~/.config/git/config` via `xdg.configFile`; `programs.ssh` → `~/.ssh/config`;
darwin `networking.dns` → `networksetup -setdnsservers` per service (not a file);
`system.defaults.*` → `defaults write` in the user's or system's preferences domain;
`launchd.daemons` → `/Library/LaunchDaemons/` + `launchctl load -w`; `launchd.user.agents` →
`~/Library/LaunchAgents/` via `launchctl asuser`. **Caution**: with `nix.enable = true`,
nix-darwin owns the Nix daemon and `nix.conf`, aborts on a custom `nix.custom.conf`, and
uninstalling Nix underneath it breaks networking — so when nix-darwin is present, the engine
treats Nix as *managed elsewhere* and does not offer its own install or uninstall.

**The substrate decision (v1.2, Q93 → D124).** The nixpkgs snapshot of 2026-12-17 holds 152,779
attributes over 117,241 unique package names — 25,247 top-level (23,639 names) and 127,532 nested
(rPackages 35k, haskell 19.6k, python 3.13 and 3.14 12k each) — against 8,801 Homebrew formulae
(+ 7,963 casks), 68,829 Debian, 15,811 Arch, 27,587 Alpine and 77,664 Fedora records. Declared
platforms: x86_64-linux 137,230, aarch64-linux 135,564, aarch64-darwin 124,893, and **x86_64-darwin
71** — nixpkgs 26.11 dropped Intel Macs. Licence metadata is present for 91.4 % (79.1 % with an
`spdxId`, 13,133 none, 8,920 unfree). Substitutes hold up: of 45 sampled top-level attributes the
binary cache answered for 43/43 on x86_64-linux, 40/40 on aarch64-linux and 37/38 evaluated on
aarch64-darwin. One full meta sweep is 14.5 s warm per platform; `nix search --json` returns only
description, pname and version (26.5 s cold), so the seed is read from `packages.json`, not from
`nix search`. Flox already builds a catalogue this way (daily evaluation of a nixpkgs fork with
narinfo checks), and mise 2026.12.15 added an experimental Nix backend; no surveyed tool pairs
nixpkgs as catalogue with a native-manager fallback, which is what we would do.

So: **nixpkgs is the base catalogue and, where the user lets us, the acquisition route**; the
host's own managers stay as an overlay for what nix does not carry — 7,963 GUI casks, proprietary
binaries (unfree only), kernel modules, firmware and systemd units, which live in NixOS modules
rather than in package meta — and as the fallback when nix is absent or declined. The seed is the
full attr table for the pinned rev, with a per-platform `meta.platforms` mask applied at load;
refresh is a re-evaluation on rev change plus the native delta. Cross-source identity is the
Repology project id where it exists (342,072 projects, 5.25 M package records — but only about
55 % of Debian's, 31 % of Fedora's and 45 % of Alpine's packages are mapped, so the join is a
hint, not a key). Docker is not needed to read the other indexes: the static index files are
published; containers are only useful for *probing* a family's live behaviour.

**The parser step is `tree-sitter-nix` (SR-13).** Nix sources — `flake.nix`, `default.nix`,
`home.nix`, `configuration.nix`, `darwin-configuration.nix`, modules — are read-only structural
reads (`Caps { writable: false }`, §7.3): spans for `@source`, option/module bodies for the
config knowledge above, cards and chunking. `flake.lock` is JSON. The adopted grammar is
`tree-sitter-nix` 0.3.0 (nix-community, MIT, ABI 15, `tree-sitter-language ^0.1`, compatible
with the workspace `tree-sitter 0.27`); the store stays immutable (V33) and no `.nix` file is
written.

### 13.9 Maintenance

What is **embedded** and what is **read at runtime** follows from the licences: the seed carries
the IANA names, mime-db (MIT), the Apache/nginx/Python tables, linguist (MIT), the catalogue
schema and our own rules for the gaps — **not** shared-mime-info's XML (GPL-2.0-or-later) and not
`magic.mgc`; those are parsed from the host at runtime, as is `lsregister -dump` (4.3 s, so once at
start and on refresh, never per file). Seeds are versioned per release; the runtime refresh reads
local `shared-mime-info`, `mdls`, `magic.mgc`, the manager's index and `formula.json` on a cadence (weekly for the managers that
change daily, on toolchain change otherwise). Each record keeps `sources[]` with date and origin;
a record older than its source's mtime is re-derived, the rule of §2 (Tier 0). Disk: the compiled
seeds are a few MB; the full Homebrew formula JSON and a nixpkgs meta dump are tens of MB and live
in the cache, evictable like any other cache (§6.3, §28.1).

---

## 32. The program surface: the host's programs and what we can know about them (new in v3.1, from round 17)

> **In brief** — *Concept:* every program a host exposes is accounted for — where it comes from, what documentation it carries, what it does, how it is used, what its arguments are and of what kind — and that knowledge is harvested into the graph as a typed, queried, traversable record · *Basis:* round-17 directive; `2-research/2-R15`…`2-R24`; pilot census on macOS 27.3.1 (1,265 system programs in `/bin /usr/bin /sbin /usr/sbin`; 2,985 man files; 957/1,265 with a man page; 95/120 answering some help form; 886 Homebrew programs) · *Stance:* the surface is **assumed to exist**; the documentation is **assumed to exist** for user-facing programs (help and/or man); what the documentation says is extracted deterministically where possible and by a local LLM where not, with every field carrying its source and confidence · *Implementation:* `bin.<name>` nodes with a `ProgramSpec` record; a harvest job that enumerates, attributes, collects, parses and extracts; per-OS datasets as the baseline for choosing the model · *Edges:* system-internal programs with no user-facing documentation; programs whose `--help` is not a help form; documentation that is wrong or stale; never run a program to harvest what a static file already says

### 32.1 The assumption: a host has a program surface, and we account for all of it

Every host the engine runs on exposes a **program surface**: the executables it can invoke. The
engine assumes the surface exists, that it is enumerable, and that it is part of the graph — not a
list fetched on demand. The surface has three classes, and every program belongs to one:

1. **system-OS components** — shipped with the operating system, documented in the system's own
   manual set: on macOS `/sbin`, `/usr/sbin`, `/usr/libexec`, `/System/...`; on Linux `/usr/sbin`,
   `/sbin`, `/usr/libexec`, `/lib/...`. These are assumed to be present on every host of that OS.
2. **system-OS user-facing tools** — the standard utilities: macOS `/bin`, `/usr/bin`; Linux `/bin`,
   `/usr/bin` (merged-`/usr` on modern Debian/Fedora/Arch). Assumed present, assumed documented.
3. **user-installed programs** — package managers and prefixes (`/opt/homebrew/bin`,
   `/usr/local/bin`, `/nix/store/...`, `~/.local/bin`, language managers), or placed by hand.
   Present when the host has them; not assumed.

The standard locations are a **default set, resolved per host** (the pilot found `/usr/bin/ls`
absent on macOS 27 while `/bin/ls` exists): the enumerator walks the OS's standard directories
plus the prefixes its package managers declare, deduplicates by `(dev, ino)`, and records the
resolved path, the symlink chain and the file kind (Mach-O, ELF, script with a shebang, shim).
A program that is a multi-call binary (busybox, toybox, a coreutils multicall) is one file with
many names; each name is a program node that points at the same file.

The assumption is **not** that every program is documented, nor that the documentation is
complete: it is that *for the programs the engine is meant to drive* (class 2 and class 3) a help
message and/or a man page exists, and that a class-1 program with neither is a system-internal
component to be recorded as such and not treated as a gap (§32.3).

### 32.2 Origin, version and date: where a program comes from

A program's origin is part of its definition. The origin classes are: **OS component**,
**OS user-facing tool**, **package manager** (brew, apt/dpkg, dnf/rpm, pacman, apk, nix),
**language package manager** (pip, npm, cargo, gem, go), **manual** (placed by the user, a script
included). Attribution is evidence-based and carries a confidence:

- macOS: `pkgutil --pkgs`, `pkgutil --file-info <path>` (receipt), `/var/db/receipts` — **measured
  (R-PROG-2): 0 of 1,269 system files carry a receipt**; attribution there rests on signature
  identity (`Platform identifier=27`, 771 distinct `com.apple.*` identifiers, no `Authority=`
  chains), path, and the Cellar for Homebrew (309 formulae + 97 casks with version, time,
  licence) —
  `brew list --versions`, `brew info --json`, Cellar paths, `codesign -dv`, `otool -l`.
- Linux: `dpkg -S <path>`, `rpm -qf <path>`, `pacman -Qo <path>`, `apk info --who-owns`, `nix-store
  --query --requisites`.
- When no database knows the file: path prefix, shebang, binary metadata (build-id, comment
  section, `otool`/`strings`), timestamp — recorded as **inferred**, never as a fact.

The record holds: `origin.kind`, `origin.manager`, `origin.package`, `origin.version`,
`origin.installed_at` (where knowable), `origin.source_url`, `origin.confidence`
(`receipt | database | manifest | inferred`). Version and date come from the owning database when
it exists; from the binary's own `--version` output only as a fallback and only as **reported**
(the program's claim, not the package's).

### 32.3 Documentation: every form we can find, and the default assumption

The engine assumes that **for a user-facing program the documentation exists in at least one of
these forms**, and it probes for all of them, in this order (static files first — they cost
nothing and cannot execute anything):

1. **man pages** — all sections (`man1`…`man9`, `mann`), the OS manual set, the prefixes'
   `share/man`, compressed (Linux `man-db`) or plain (macOS 27 ships them uncompressed). Read with
   `mandoc -T tree` for the AST on macOS and `man-db` on Linux. Text rendering: `man -P cat`
   equals `mandoc -T utf8` byte-for-byte **with overstrike** — strip with `col -b`, or use
   `mandoc -T markdown` / `-T html` (R-PROG-4).
2. **GNU info / texinfo** (`/usr/share/info`), **`/usr/share/doc`**, **`/usr/share/help`**,
   package READMEs and changelogs.
3. **completion definitions** — bash-completion, zsh `_`-functions, fish completions, carapace
   specs — which encode options, subcommands and argument kinds in a machine-readable form.
4. **package metadata** — the description fields of the owning manager.
5. **`whatis` / `apropos`** databases, the man index (`man -k`).
6. **the program's own help**, which is the only form that requires executing it: the probe set is
   **not only `--help` and `-h`** but every conventional form — `--help`, `-h`, `-help`, `-?`,
   `--usage`, `-H`, `help`, `h`, `?`, `usage`, `help <subcommand>`, `--manual`/`-m` where the
   program documents one. A form counts as help only by its **shape and stream**, not by the flag
   and not by the exit code: real help exits 0, 1 and 2 across programs (`npm --help` rc 1,
   `go --help` rc 2), and ~70 % of macOS help output goes to **stderr**; a usage *error* (bare
   `usage:` line, no option list) is not help. Measured (R-PROG-3): `--help` 88/120, `-h` 81,
   union of ten forms 95, `--help` ∪ `-h` 93 — the extended forms add programs (`erb`,
   `iconutil`), and lenient vocabulary matching yields 536 false positives (`ls -h`, `du -h`).
7. **language-tool documentation** where the program is a language tool (`perldoc`, `pydoc`,
   `ri`, `go doc`).

A program with **no** documentation form is recorded with `documentation: none` and a
`system-internal` flag if it lives in a system directory — that is a fact about the surface, not a
failure. Coverage is reported, never assumed: measured on macOS 27.3.1 (R-PROG-3, R-PROG-8) —
**80.5 %** of system programs (1,018/1,265) have a man page by basename (the pilot's 75.7 % was a
filename-split artifact), 37.2 % of Homebrew programs do, and 95/120 of a random sample answer some
help form; a minimal Alpine 3.24 has **no** man pages and a stock Ubuntu container carries none
until the docs are installed.

### 32.4 The record: a `ProgramSpec` per program

Every program node (`bin.<name>`) carries a `ProgramSpec`. Fields, each with `source` and
`confidence`:

| Group | Fields |
|---|---|
| **Identity** | `name`, `path`, `real_path`, `kind` (macho, elf, script, shim, multicall), `arch`, `sha256`, `signed`, `inode` |
| **Origin** | `origin.kind`, `origin.manager`, `origin.package`, `origin.version`, `origin.installed_at`, `origin.source_url`, `origin.confidence` (§32.2) |
| **Documentation** | `docs[]` — `{kind, path, sha256, retrieved_at, coverage}` for each form found (§32.3); `docs.none` when none |
| **Summary** | `summary.one_line`, `summary.what_it_does`, `summary.what_it_is_for` |
| **Uses** | `uses.inputs[]` (what it operates on: path, file, dir, url, device, socket, port, process, data, source code, …), `uses.config_files[]` (assumed locations, formats), `uses.env[]`, `uses.reads[]`, `uses.writes[]`, `uses.network` |
| **Arguments** | `args[]` — `{name, form: flag|positional, arity: nullary|1|n, kind, acceptance, default, repeatable, required, effect}`; `options[]` the same for `--flag` forms; `env[]`; `files[]`; `sockets[]`; `ports[]` |
| **Subcommands** | `subcommands[]` — the schema-v1.2 envelope of captured sub-command nodes: `{name, short, options[], depth, parent, source, confirmed, has_help, provenance, confidence, field_provenance}` (§32.6, §34.10) |
| **Outputs** | `outputs.stdout`, `outputs.stderr`, `outputs.exit_codes[]`, `outputs.files_written[]`, `outputs.effects[]` |
| **Examples** | `examples[]` — `{argv, note, source}` as the documentation gives them |
| **Trust** | per field: `parsed` (deterministic, from a structured source), `extracted` (LLM, validated against the source), `inferred` (heuristic), `reported` (the program's own claim) |

The record is a **cell subtree**: `bin.<name>.spec.summary`, `bin.<name>.spec.args.<arg>.kind`,
`bin.<name>.spec.subcommands.<sub>.…` — queryable with the graph's selectors, indexable, and
traversable (a chain that needs "a program that takes a path and writes a file" resolves through
the argument kinds, not through a name list).

### 32.5 The argument model: arity and kind

An argument definition that says only "takes a string" is useless to the engine: what matters is
**what kind of thing** the slot expects. The kind taxonomy:

`path`, `file`, `dir`, `path_list`, `url`, `device`, `pattern` (glob/regex), `enum` (with its
values), `number` (int/float), `size`, `duration`, `port`, `pid`, `socket`, `user`, `group`,
`mode` (octal/symbolic), `date_time`, `format_string`, `encoding`, `config_file` (with its format
and, where known, its schema), `source_file`, `data`, `other`.

Arity: `nullary` (a switch), `1`, `n` (a list). A record carries `acceptance` (what makes a value
valid), `default`, `repeatable`, `required`, and the `effect` (what the option changes). The
model comes from three places in this order: (a) the **structured source** — mdoc macros
(`.Fl`, `.Ar`, `.Op`), completion specs, `argparse`/`clap`/`cobra` metadata when introspectable;
(b) the **prose** of the man page or help text, by LLM extraction; (c) **inference** from the
argument's name and position, flagged `inferred`.

### 32.6 Subcommands, and how deep the surface goes

Programs with subcommands (git, brew, docker, cargo, npm, systemctl, kubectl…) expose a tree. The
harvest records the tree — each subcommand a `ProgramSpec` child with its own arguments — and the
depth it walked. Subcommands are discovered from the help output (a `Commands:`/`Subcommands:`
section), the `help` subcommand, the completion definition, or the man page's own structure.
Recursion stops at a configurable depth and on a per-program budget; a program that prints its
subcommands only on a TTY is recorded as `subcommands: []` with a `pending` provenance rather
than guessed.

**v3.7 — the sub-command envelope.** The card carries the sub-command tree as the additive
field `subcommands[]` (schema v1.2, D210, §34.10): one record per **captured** sub-command
node — `name`, `short`, `options[]` in the option shape, `depth` (1 or 2), `parent`, `source`
(`subhelp`), `confirmed` (the G5 check per node), `has_help`, `provenance`, `confidence`,
`field_provenance`. A card with no capture keeps `subcommands: []` and a `pending` provenance;
`schema_version` 1.0 and 1.1 cards validate unchanged. Measured (`2-R74`): **8,381 nodes on
716 of the 26,463 cards** (baseline 3,356 on 351, development 5,025 on 365), **65,371
options**, 6,855 nodes with an rc-0 help capture, 4,775 with a `short`; the ledger holds
**79,288 claims on 5,498 `program:<family>:<name>#<subcmd>` subjects** (depth 2 as
`#<parent>/<child>`), with `has_subcommand` on the program subject. A capability reached
through a subcommand (`git commit`, `dnf5 history undo`) is now visible to the card and to
the capability census.

### 32.7 Harvesting: enumerate → attribute → collect → parse → extract → consolidate

One job, one pass per host, run once and refreshed on change:

1. **Enumerate** the standard directories and package prefixes; dedupe by inode; classify kind.
2. **Attribute** origin, version, date (§32.2).
3. **Collect documentation** statically first (§32.3); probe help forms only under the sandbox
   rules of §32.9.
4. **Parse deterministically** what is structured: `mandoc -T tree` sections, mdoc macros,
   completion specs, the usage line.
5. **Extract with the local LLM** what is prose: summary, uses, argument kinds, effects. The
   schema is bounded and grammar-constrained (§30.5); the model is told to quote the source; every
   option or argument name it returns is **validated against the source text** — a name that does
   not appear is dropped, not trusted.
6. **Consolidate** into the graph: `bin.<name>.spec.*` cells, provenance per field, confidence,
   the documentation hashes, and the harvest record (`harvest.at`, `harvest.model`, `harvest.cost`).

**v3.6 — the pipeline is protocol `23` (D192).** The `ProgramCard` of protocol `23` is the
field-level record behind `ProgramSpec`: thirteen fields (`program`, `synopsis`, `description`,
`description_synth`, `usage`, `inputs`, `outputs`, `options[]`, `positionals[]`, `outcome`,
`references[]`, `coverage`, `disagreements[]`) plus `undocumented_candidates[]`, each an envelope
`{value, provenance}` whose record id is a content hash over the inputs' hashes, the
parser/mapping/model version and the value — so a mapping change re-derives only the records that
depend on it. Stages: `0 discovery → 1 doc bundle → 2 deterministic parsers → 3 model pass (residue
only) → 4 merge and adjudicate → 5 validation gates → 6 graph materialisation`. The gates are
**G1** name in the decoded document, **G2** dash retained, **G3** label kebab-case and unique,
**G4** kind in the enum, **G5** no invented subcommand, **G6** required fields present, **G7**
provenance complete, **G8** the description contract. A rejected record falls back to its last
accepted value or stays `pending` — never repaired by guess. Stage 6 writes the graph of protocol
`24` into the §32.4 cells.

### 32.8 Datasets, the model ladder, and what the dataset is for

The harvest is **per family snapshot**. The baseline is **eight host families** — the native
macOS arm64 host and seven Linux families harvested in containers (the host's own system is
measured natively):

- **macOS arm64** — the native host (pilot: 1,265 system programs, 886 Homebrew programs, 2,985
  man files, 283 `/usr/share/doc` files, 1,293 zsh completion files; no info tree).
- **Ubuntu** and **Debian** (usrmerge, `dpkg`, `man-db`).
- **Fedora** (`rpm`, `dnf`), and its RHEL rebuilds.
- **openSUSE** (zypper), **Arch** (pacman), **Gentoo** (portage), **NixOS** (the `nixos-system`
  frame, 838 programs — D162/D166).
- **Alpine is not a baseline family**: it is a **container-extension target** (D187, Annex R) —
  a 329-program BusyBox surface with no per-applet man pages, kept under
  `data/container-extension/alpine-3.24-…`. A chain resolved for a container runs there when it
  adheres to the expected characteristics, limitations and exceptions included.

Each dataset is a snapshot: image digest, package versions, the documentation corpus, and the
extracted specs — the **baseline OS-oriented dataset** the directive asks for. Its purpose is to
**measure the local models**: for the extraction task (and the other documentation-grounded tasks),
run the same dataset through 0.8B, 2B, 4B (and any larger model the host can afford) and measure
wall-clock, schema validity, field completeness and factual accuracy against the source. The
result decides the **model ladder** the host uses:

- **measured (2-R25, 2026-12-23, 60-doc set):** 0.8B fills `options` to the schema cap with
  duplicates and truncates on 38 % of docs; 2B is schema-valid on 98.3 % and keeps every dash;
  4B invents 26.4 % of option names and needs a closed-world gate. The ladder is therefore fixed:
  **2B is the standard minimum** for extraction (`harvest.model` default); **0.8B is dropped**
  entirely (D165 — no light tier: it could not type options or subcommands and a host that cannot
  run 2B does not run the extraction);
- 4B is the `thorough` tier where the host can afford it, always with the closed-world gate;
- the tiers are a **per-host capability decision**, made once and recorded
  (`harvest.model`, `harvest.measured_on`, `harvest.tier`), not a compile-time constant.

**v3.6 — the ladder is closed on measurement (D191; `2-R36`).** A screen of 14 sub-4B candidates
(12 measured on the 150-doc harness; 2 dropped on facts: Nanbeige4.3-3B is 4.17 B parameters, over
the 4B ceiling, and K2-Horizon-3.7B is 5.06 B with a `k2-horizon` architecture the pinned crate
cannot load) found **nothing that reaches the 2B**: the best new 3B-class models (Qwen2.5-Coder-3B
75.7 %, Qwen3-4B-Instruct-2507 75.5 %, Ministral-3-3B 74.5 % all-option recall) sit 4–9 points
below the 2B's 80.4 % and 8–15 points below on long options, on the same prompt, schema, gate and
template conventions. **Keep 2B standard** (`harvest.model` default) **and 4B thorough**: the 4B is
the only model above the 2B (83.0 / 88.7 % at the matched 50 → +2.6 / +1.7 pp) for **2.2× the
latency and 3.2 GB RSS**. **D171's conditional light tier is closed**: LFM2.5-1.2B is valid 100 %
and 2.0× faster, but **−17.8 / −23.9 pp recall** on 100 docs, and Qwen3-1.7B is valid 33.3 %,
truncates 66.7 % and returns no option names at 111 s/doc — no 1.2–1.7B candidate is on par, so
there is no light tier (D165 stands for 0.8B). **The gate still does the work**: the closed-world
post-filter takes every model's invented names to 0.0 % for ≤ 0.3 points of recall. A future
1.2–1.7B candidate must reach valid 100 %, dash ≥ 99.3 %, invented-after-gate 0, recall ≥ 76 / 81
and ≤ 9.3 s median on this host.


**v3.10 — the optional ultra step (SR-08).** The ladder stays **2B standard / 4B thorough** for the stable assumption. An **ultra** rung joins as an optional step: when a host has such a model present and its availability can be estimated, a mode may use it (for the high-stakes prompt modes of §35, or for documentation extraction); otherwise the ladder stands. Where the model offers reasoning effort, the levels **`high` and `xhigh` (maximum)** are the ones we use; effort is a per-mode knob recorded in the prompt plan, and changing it must not rewrite the prompt prefix (prompt-cache stability, §35.7).
The harvest is a one-off per host and may take as long as it takes: it is a background job that
pauses, resumes, and reports progress.

### 32.9 Safety: the documentation is untrusted input and the binary is untrusted code

- **Static first.** A man page or completion file cannot do anything; a `--help` invocation runs
  the program. Help probing happens only when no static form answers, under a timeout, with stdin
  closed, an empty or minimal environment, a scratch working directory, and a sandbox where the
  OS provides one (`sandbox-exec`/seatbelt on macOS; `bwrap`/`unshare`/containers on Linux).
- **Never invoke** a program on the deny list (anything destructive or state-changing: `rm`,
  `dd`, `mkfs`, `shutdown`, `reboot`, `kill`, `launchctl`, `diskutil`, …) in the open; read its man
  page only. **Nothing is excluded from documentation capture**: a deny-listed program keeps its
  full record, man page, info, completions and `/usr/share/doc`, and its help forms are probed
  inside a sandbox (seatbelt read-only profile on macOS, container on Linux) where one is
  available; where no sandbox is available the record states `help: denied` and the docs are the
  source. A program that cannot run at all (daemon killed at exec, setuid EPERM) is recorded the
  same way — never dropped from the dataset.
- **Prompt injection.** Man and help text is attacker-controlled text. The model has no tools and
  no authority; its output is schema-validated and grammar-constrained; every name it emits must
  occur in the source; values are never taken from the model (the resolver reads values from the
  graph). A documentation text that contains instructions is data, not a directive.
- **Contradictions** between help and man are recorded, not resolved silently: the help text is
  generated from the binary (current), the man page may lag; both are stored and a `mismatch` flag
  is set.
- **Trust levels** are per field (§32.4): `parsed` > `extracted` > `inferred` > `reported`.

**v3.6 — evidence order, consensus, and the strings probe (D192, D193).** Trust runs `parsed` >
`extracted` > `inferred` > `reported`; the static forms (man, completions, package metadata,
whatis) rank above help, which is a current-behaviour check. Cross-family **consensus is an
annotation only**: the agreement of other families enters the confidence score (`cons_k`/`fam_n`)
and never adds an option — adoption by consensus is right **2.2 %** of the time (52/2,333) against
75.6 % for what the host itself documents, because 20.6 % of shared names are different
implementations. The binary `strings` probe is a completeness cross-check with its own confidence:
on macOS 64.1 % of its tokens are documented and 90 % of the surviving candidates are true options
on a 30-item review; on Linux multicall binaries it is family noise (11 % / 45 % / 5 % own-doc
match) and is collapsed to family-unknown tokens. `undocumented_candidates[]` lives on the card,
apart from `options[]`, and is **never** a card option (D167). A gate rejection is a logged record
with its failing gate; a conflict between two documents is recorded in `disagreements[]` with both
spans, never resolved silently.

### 32.10 Rust blueprint

```rust
// codex-progsurface
pub enum Arity { Nullary, One, Many }
pub enum ArgKind { Path, File, Dir, PathList, Url, Device, Pattern, Enum(Vec<String>),
                   Number, Size, Duration, Port, Pid, Socket, User, Group, Mode,
                   DateTime, FormatString, Encoding, ConfigFile { format: String }, Source, Data, Other }
pub struct ArgSpec { name: String, form: Form, arity: Arity, kind: ArgKind,
                     acceptance: Option<String>, default: Option<String>,
                     repeatable: bool, required: bool, effect: Option<String>,
                     source: FieldSource, confidence: Confidence }
pub enum FieldSource { Parsed, Extracted, Inferred, Reported }
pub struct DocSource { kind: DocKind, path: PathBuf, sha256: Hash, coverage: Coverage }
pub struct Origin { kind: OriginKind, manager: Option<String>, package: Option<String>,
                    version: Option<String>, installed_at: Option<Time>, confidence: Confidence }
pub struct ProgramSpec { id: ProgramId, identity: Identity, origin: Origin, docs: Vec<DocSource>,
                         summary: Summary, uses: Uses, args: Vec<ArgSpec>, options: Vec<ArgSpec>,
                         subcommands: Vec<ProgramSpec>, outputs: Outputs, examples: Vec<Example> }
pub struct Harvest { host: HostId, os: OsId, arch: Arch, started_at: Time, model: Option<ModelId>,
                     programs: u32, docs: u32, cost: Cost }
```

### 32.11 Measured by the round-17 research (2026-12-23)

The ten item reports (`2-R15`…`2-R24`) and the consolidated `2-11` measured the surface and the
extraction; the clauses above carry the numbers that changed a rule.

| Measurement | Result |
|---|---|
| Surface, macOS 27.3.1 | 1,266 names in `/bin /usr/bin /sbin /usr/sbin` = **948 inodes** (318 hardlink aliases; one Xcode shim `nlink=78`); `/usr/libexec` +398 → 1,661; Homebrew 886 (16 overlap) → **2,136** host union; 974 binaries signed `Platform identifier=27` with no `Authority=` chain |
| Surface, Ubuntu 26.04 (guest) | `/usr/bin` 1,157 + `/usr/sbin` 660 → 1,863 unique; 5,188 man files; man1 coverage 73.5 % |
| Surface, Alpine 3.24 | 515 names → ~236 objects, 281 BusyBox links, 304 applets, **0 man pages** |
| Attribution | macOS: **0/1,269** receipted → signature identity + path + Cellar; Ubuntu: `dpkg -S` 0 unowned after realpath; Homebrew: 309 formulae + 97 casks |
| Man coverage | macOS **80.5 %** by basename (1,018/1,265); Homebrew 37.2 %; a *stock* Ubuntu container 0 (docs stripped by `dpkg path-exclude`), 1,094 files after reinstall |
| Man-page structure (3,008 pages) | DESCRIPTION 89.6 %, SYNOPSIS 70.7 %, **OPTIONS only 13.6 %**, EXIT STATUS 6.1 %, ENVIRONMENT 5.5 %; 239 `.so` stubs; `mandoc -T tree` gives prologue meta + `.Fl/.Ar/.Op` semantics; `man -P cat` = `mandoc -T utf8` **with overstrike** |
| Deterministic parse | `mandoc -T tree` recovers option names without a model: `ls` 42, `grep` 44, `tar` 33, `ssh` 27 |
| Help text | `--help` 88/120, `-h` 81, union 95; exit codes 0/1/2 all occur for real help; ~70 % of macOS help on **stderr**; lenient vocabulary → 536 false positives; 8/80 probed programs hung past 500 ms; 0 cwd writes in the 80-program sweep (one probe program wrote a dotfile during positional probing) |
| Subcommands | depth ≤ 3; top-level: git 173, brew 118, npm 72, docker 53, cargo 48, gh 43; multicall busybox 439 / toybox 357 applet names; 2 of 36 interactive programs died at the 2 s cap with 0 bytes |
| LLM extraction (pilot, 16 docs, Qwen3.5 Q4_K_M) | 0.8B: 6/16 valid at n=900, 10/16 at n=1800, 13.7 s/doc; 2B: 6/8 valid, 23.5 s/doc, 81 options, **0 invented**, 28 lost their leading dash; JSON-schema `pattern` is **not enforced** by llama.cpp 1.2.0; validation must use the **whole** document (12 of 13 "absent" names occur later on the page) |
| Model floor | **2B** for man-page option typing; **0.8B** for summaries and short help; deterministic parse first, LLM on the residue |
| Dataset | macOS 2,985 files / 36.6 MB; Ubuntu 1,094 / 9.40 MB; Debian 828 / 6.98 MB; Fedora 3,134 / 9.52 MB; Alpine 1,481 / 7.71 MB (3 % name coverage) → **≈ 84 MB text ≈ 21 M tokens** modelled; help text ≈ 0.2 % of the corpus |
| Budget, full macOS surface (2,151 programs) | ≈ **8–13 h at 0.8B**, 14–22 h at 2B, ~52 h at 4B; deterministic-first residue cuts it to **3.9 h / 6.6 h**; decode dominates (26.1 / 46.0 / 105.9 ms/token); hashing all 2,985 man files 0.76 s; storage ≈ 3–5 MB + 0.3 MB digests |
| Licensing | no blanket licence: 1,183/2,985 macOS pages (39.6 %) carry no licence signal, 584 Apple notices; Linux man-pages per-page BSD/GPL; store facts + bounded quotes locally, `redistribute: false`, never ship Apple text |
| Safety | `--help` executes code (a probe marker was written; 10 files clobbered); 88/1,271 names (6.9 %) in never-invoke classes; `LESSOPEN` and `man -P` execute; whole-text substring grounding **failed** to reject an injected flag, OPTIONS-section grounding after roff unescape rejected it; `sandbox-exec` works but is deprecated since 2017 → the container is the real boundary |

**Errata this research fixed in §32.** (1) The man-coverage figure is 80.5 %, not 75.7 % (a
`split('.')` artifact in the pilot). (2) `mandoc -T utf8` keeps overstrike — the clean paths are
`col -b`, `-T markdown`, `-T html`. (3) Help is classified by shape and stream, not by exit code
(§32.3). (4) macOS system files are not receipted (§32.2) — signature and path carry attribution.
(5) Arity gains the `0..1` form, `multiple`, `action`, `value_syntax`, `exclusive_with`, `implies`;
a program-level `invocation` block records option order, bundling, end-of-options, long-option
abbreviation, negation prefix and dash-as-stdin (`2-R19`). (6) Subcommand depth is bounded at 3.
(7) A stock container is not a documentation frame — the dataset snapshots install the doc
packages first (`2-R22`).

**Measured by the rounds-18–22 research (2026-12-24) — Annex T.** The extraction, graph, runtime and
engine rounds changed clauses in §30.5, §30.7 and §32.7–§32.9; the numbers are in Annex T.
Headlines: the engine pair pinned and measured (compile 0.27 / 0.68 ms, sampler tax +0.7–1.3
ms/token, +3.23 MiB, 0 mismatches over 248,320 tokens, 40/40 byte-identical to GBNF); prefix state
reuse 5.68 s → 1.51 s per turn (−73 %) with bit-identical output; the ladder closed at 2B standard
/ 4B thorough, no light tier; the extraction pipeline yields 89.2 % option coverage from the
extractive description and a numeric confidence (Brier 0.159 vs 0.201 for the naive ordinal); the
F1 graph builds 476 cards into 9,984 nodes / 20,410 edges in 0.48 s with exact queries under 3 ms
and 42 % of (operation, host) pairs still unresolved for want of a short-label map; the runtime
layer reaches 53.5 % end-to-end (70.4 % of the answerable) with the per-turn grammar, +12.7 pp over
unconstrained JSON; and both adapters (extraction, runtime) are closed no-go.

**Measured by the rounds 23–24 research (2026-12-27) — Annex U.** The knowledge root, the
lingual vendor and the capability rounds changed clauses in §7.15, §10, §25.9, §32.4, §32.6 and
added §32.12, §33 and §34; the numbers are in Annex U. Headlines: the claim ledger holds
**2,612,947 claims** at 0 errors with parity 100 % (26,463 cards, 174,961 doc records, 3,210
services, 3,874 packages reconstruct from their claims); 17 T7 external sources add **797,940
claims**; the documentation corpus is 46,548 pages (program 6,387 / system 9,209 / development
30,952); the lingual gate is at v1.2 with a context plan over 17 kinds and a 599-case holdout
suite — 4B cards pass 60 % after a sentence-boundary cut, knobs 51.7 %, config 55 %, env not
ready, and the ultra card driver measures 106.4 s/card for 3,539 eligible cards; a capability is
a record with levels L0–L3, the package-manager operation matrix is 200 cells (129/49/22/8), the
program census maps 10,135 of 16,881 candidates (60.0 %) in 53 classes, the system taxonomy is
51 classes with 452 enumerators and its probe ran in all nine families.

### 32.12 Lingual vendoring: the text the graph ships (rounds 21–23)

Every part of the graph and every landscape carries **vendored text** — names, labels,
descriptions, usages, parameters, node and edge types, verbs, intents, errors, system knobs — and
that text is produced by a model and **gated** (D204). Nothing in the graph falls back to a bare
identifier where a sentence belongs. Protocol `26` is the normative statement; this section records
the clause shape and what rounds 21–23 measured.

**Kinds, floors, caps.** Seventeen kinds (`card.description`, `card.summary`, `option.description`,
`option.value_description`, `env_var`, `config_path`, `system_knob`, `node`, `edge`, `verb`,
`intent`, `label`, `error`, `example`, `lexical`, `usage`, `outcome`), each with a floor and a cap
in words and a required-aspect list (`LINGUAL-floors.json`). An asset declares its **anchor** (the
span it describes), its structured `fields`, and a prose `text`; the floors and caps are soft
targets with a `short_of_target` flag, a text above the cap is cut at a sentence boundary rather
than dropped (§32.12's produce rules), and the aspect list is a **checklist for the author**, not a
template: the prompt does not ask for the aspects as a paragraph (§6 of the protocol stands — prose
is free; aspects are checked on finished sentences).

**Documentation pages are lingual subjects.** Every doc record of §33.10 — 46,548 pages, levels
program / system / development — is a subject anchored on its own page: id
`doc:<family>/<section>/<name>`, the anchor the page's NAME/DESCRIPTION span with its sha256,
family and section, kinds `page summary`, `system_knob` (via `describes_knob`) and, on command
pages, `option`, `env var`, `config path` from `options[]`, `environment[]`, `files[]`. A page not
attached to a card (40,248 of them) is a first-class subject that the card-corpus path never
reached; the graph edge is `is_source_of` (doc → `lingual:<subject-id>`).

**The gate (G-L1 … G-L7).** G-L1 floor and cap; G-L2 sentence support (mean ≥ 0.80 over sentences
≥ 0.6, strict content-token support of the sentence against the anchor); G-L3 closed world (no term
absent from the anchor — option forms, paths, env names, upper-case tokens, numbers, quoted
single-token values; a multi-word quoted phrase is prose, scored by G-L2); G-L4 the required aspects
present; G-L5 no duplicate; G-L6 no contradiction (a default that is "n/a", an article or a
non-scalar is not a stated default); G-L7 the literal support. Three rule versions exist and the
kind picks its own:

| Version | Applies to | Rule change |
|---|---|---|
| `ling-gate-v1` | document-anchored kinds | as written above |
| `ling-gate-v1.1` | span-anchored kinds (anchor < 200 words) | stemmed support scorer below 200 words; the action-verb aspect accepts one leading adverb; evidence-bearing aspects (default, interaction, precedence, format) required only where the anchor or the record's fields carry them |
| `ling-gate-v1.2` | span-anchored kinds, from 2-R69 | **short-anchor leniency**: a sentence with ≥ 3 content tokens is scored `min(1.0, matched / (n_content − 1))` — one unanchored token is forgiven per sentence; **evidence vocabulary**: the anchor block plus the record's declared field values (kind, type, knob kind, values, format, role, access, default, layer, volatility, evidence tier) count as evidence; P4 aspects where the anchor carries them; G-L6 tightened (a Kconfig "say Y here" is not a default; role/access conflicts untested without a vocabulary row) |

The v1.2 prompts (`P-knob-v2`, `P-env-v2`, `P-cfg-v2`) leave the aspect checklist out of the prose
request, return the structured fields as JSON rather than as sentences and never write "n/a"; the
v1 and v1.1 files stay. Anchors for `env_var` and `config_path` are the manual's ENVIRONMENT /
FILES **block** (`anchors.field_block_anchor`), not the provenance line.

**The extraction design: a context plan, a field inventory, textual sectioning.** Round 23's
protocol `26` §16 adds three normative subsections and they change what a producer is *shown*, never
what it may write (D205):

- **§4b context plan** — `ctxplan-v1/<kind>` for all 17 kinds (`lingual/context.py:PLANS`): an
  ordered, labelled list of blocks replacing the single flat anchor. The **main** block always
  (`role: main`, `source: doc:NAME+SYNOPSIS+DESCRIPTION`, a `budget` in characters, the rule that
  selects it); **additional** blocks each with an id, a `role` (`evidence`, `pointers`), a `feed`
  (`feed` or `on-demand`), a `source` (`doc:OPTIONS`, `doc:SEE ALSO`, the record's fields), a
  budget and the condition under which they are fed. `assemble(plan, include/only)` builds the
  prompt input, `evidence_text(plan)` is what the gate compares against, `context_record(plan)` is
  stored with the asset, and `dispatch(kind, src, want)` is the runtime path that fills an
  `on-demand` block when the caller asks for it.
- **§4c mappable-field inventory** — per subject class, which captured fields have a prose kind,
  which are structured-only, which are auxiliaries, and the map from field to the claim predicate
  that carries it (§33.4). This is the answer to "everything we capture and maintain" — a field
  with no kind is named as structured-only rather than silently unproduced.
- **§4d textual sectioning** — the main block plus context, or **on-demand auxiliaries** constructed
  at runtime dispatch: auxiliary blocks stay in the store and are assembled when needed. The
  sectioning is segmentation of the input; it is never a per-field prose template.

**The design is verified before any long produce** (D206). `2-R71` built a stratified, record-derived
suite — **`LINGUAL-cases-v2`: 599 cases, 420 dev / 179 holdout** — and ran an old-vs-plan holdout
pilot: `env_var` 4B 36.7 → 53.3 % and `option` 2B 17.9 → 32.1 % move to the plan; `config` 4B 60 →
26.7 % and `knob` 51.7 → 48.3 % keep the main-only feed; cards (ultra) 15/20 → 13/20 keep the flat
12,000-character window. A re-produce is hours of GPU, so the rule is the order: design → map →
identify → expand → **verify on the holdout** → then produce.

**What the produce measured** (`2-R68`, `2-R69`, `2-R70`):

| Run | Result |
|---|---|
| Pilot, 170 records, `ling-gate-v1.1` | 2B 14/170 (8.2 %) · 4B 32/170 (18.8 %) · ultra 1/10 |
| `card.description` (4B) | 9/30 pass; 9/30 above the 1,000-word cap with support 0.876–0.979 → **cutting at a sentence boundary recovers all 9: 18/30 = 60.0 %**; ultra's 3/3 above-cap also pass after the cut — ultra buys nothing a 4B + cut does not already get; 2B is not adequate (29/30 fail G-L2) |
| Short spans (4B) | `option` 12/40 · `config_path` 2/20 · `system_knob` 7/60 · `env_var` 2/20; all fail first on G-L2 — the 0.80 support floor is calibrated on 400-word documents and a 1–3 sentence condensation loses it on one word |
| The knob re-pilot (`2-R69`, v1.2) | `system_knob` 4B 31/60 (51.7 %, 65 % with one T=0.4 regeneration) · `config_path` 11/20 (55 %) · `env_var` 5/20 (25 %; 0/7 where no ENVIRONMENT block exists) |
| The option texts | not worth producing — 2B 6/40 (15 %) and 4B 12/40 (30 %) at 174 h / 387 h for 305k options; the 2-R44 finding stands at 4B |
| The ultra card driver (`2-R70`) | **106.4 s/card** mean (109.9 median; 56.3–135.4), 3,539 eligible cards → **104.6 h ≈ 4.4 days**; 9/10 pass, 1 above-cap cut, 1 rejected synth → extractive fallback (`review.status = needs_review`); raising the context from 16,384 to 32,768 buys nothing; the output length drives the time, so the target stays 800 words |
| What the vendor claim is measured at | vendored **option** text changes nothing at the 2B (0 fixes / 0 regressions on the runtime bench); the prompt is the lever, so the produce is spent on **card descriptions and system knobs**, and card-level text is tested on selection before it scales |

The produce path in numbers: 4B `card.description` is the produce model and the cut is part of the
rule (D207); the ultra tier invents option names at the `2-R42` rate (1/10 here) and G-L3 catches
it with the extractive fallback holding the card; a fallback can itself fail the gate against the
12,000-character window and is then kept as `rejected`/`needs_review`, never deleted.

**Adopted from the distillation survey (`2-R72`), as hooks** — the evidence pack (`ctxplan-v1`, P1),
atomic claims with an opt-in semantic support check (`ling-gate-v1.3` / G-L2b, P2), the ultra → 4B
**distillation corpus** persisted during the card marathon (P7), and the invariant prompt prefix for
KV-state reuse (P9). All four are stated with their measurements in §25.9; none is enabled by
appeal.

## 33. The knowledge root: subjects, claims and sources

> **In brief** — *Concept:* everything the system holds is a **claim** about a **subject**, from a **source**: the root is two hierarchies crossed — six subject classes and nine source tiers — and every card, doc record, graph edge, lingual string and state observation is a materialised view over claims · *Basis:* protocol `28` (knowledge root), the claim ledger (`2-R63`: 1,712,441 claims, 135,655 subjects; `2-R76`: 2,612,947 claims, 0 errors), the documentation corpus (protocol `27`, `2-R45`) and the T7 adapters (`2-R66a`–`2-R66d`: 17 sources, 797,940 claims) · *Stance:* append-only, content-addressed, idempotent; no silent overwrite; authority is per predicate, never a global tier order; a licence gates shipping, never evaluation · *Implementation:* `data/claims/<source_id>/<release>.jsonl` plus a rebuildable SQLite index (`claims/cli.py`: `add`, `query`, `stats`, `validate`); one adapter → mapper → validator → ledger contract per source · *Edges:* the `proposed` subject lifecycle (Q103), the conflict query (Q104), verbatim vs pointer for T7 text (Q105), claim-id granularity (Q106), ledger scaling (Q107)

### 33.1 The root: one subject, one claim, one source

The acquisition rounds built stores — programmes, docs, system state, packages. Round 22 named
their common root, and the ledger built in `2-R63` is that root: nothing is stored without a
**subject** (what the claim is about), a **predicate** (which fact), and a **source** (who said so,
on what basis, under which licence).

```
Root
├── subject:  what a claim is about            (entity, typed, identified, §33.2)
├── claim:    subject — predicate — value      (typed, qualified, append-only, §33.4)
└── source:   who said so, on what basis       (tier, pointer, licence, date, §33.3)
```

A card, a graph edge, a lingual description, a state observation, a doc record: all are **views**
selected from the ledger by subject, predicate and tier. The ledger is the store of truth; the
builders keep writing their views, and a view must be reconstructible from the claims or it is not
a view (`2-R63` proved parity record for record: 26,463 cards, 174,961 doc records, 3,210
services, 7,801 `/etc` entries, 3,874 package records, 712 capability pairs, 89 capabilities,
0 mismatches).

### 33.2 Subject classes

Six top classes; every other class is a subclass, and an attribute is never a class.

| Top class | Subclasses (depth 1) | Deeper levels |
|---|---|---|
| **program** | executable, applet, subcommand, implementation class | program → option / operand / env / config path / subcommand → attribute |
| **system** | knob (sysctl, defaults domain, nix option), service (launchd/systemd/OpenRC), format, path, device, clock, locale | system → domain (kernel, network, users, power, lookup, time, storage, locale) → surface → key |
| **package** | distribution, package manager, package, file | manager (dpkg/rpm/pacman/nix/apk/brew) → package → file/version/dependency |
| **doc** | page (man/info/pkgdoc/kernel doc), section, span | level (program/system/development) → section → page → span |
| **construct** | our own: intent, verb, grammar rule, error class, chain step, query verb, node type, edge type, function | language → construct → parameter |
| **context** | host, family, session, task, observation | host → family → snapshot / session → observation |

`level` (program/system/development) is an attribute of `doc` and of system/program subjects (the
documentation corpus, §33.10); `landscape` (baseline, container, development, package-manager,
OS-services) is an attribute on context and package subjects. Subject ids are declared by one
grammar — `program:<family>:<name>`, `program:<family>:<name>#<subcmd>`,
`option:<family>:<program>:<label>`, `env:<NAME>`, `config:<normalised-path>`,
`knob:<domain>:<key>`, `package:<manager>:<name>`, `doc:<family>:<section>:<name>`,
`intent:<class>`, `verb:<name>`, `err:<code>`, `edge:<type>`, `node:<type>`,
`ctx:<host>|<session>|<task>` — and a family-specific fact is a qualifier on the same subject,
never a new subject. An alias is an `alias_of` claim; equivalence across families is an
`equivalent_to` claim; an id is never merged (D208, §34.1).

### 33.3 Source tiers

Every claim names exactly one tier. The tier is the *kind* of authority, not a rank: §33.5 gives
the order per predicate.

| Tier | What | Examples | Authority for |
|---|---|---|---|
| **T1 corpus** | the subject's own documentation, harvested | man/help/completions/info/doc tree | what the program or OS states about itself |
| **T2 enumerator** | another program's reading of state | `defaults read`, `systemctl show`, `sysctl -a` | observed state, the accessibility method |
| **T3 observed-state** | files/env/argv we read or saw | config file hash, the env of a process | what is on the host now |
| **T4 package manifest** | vendor file lists and checksums | `dpkg --verify`, `rpm -V`, formulae files | what the vendor shipped |
| **T5 curated** | human knowledge with a reason | short-label map entries, `DYLD_*`, `/etc/paths.d` | where no corpus exists (must be marked) |
| **T6 authored** | the model-written lingual assets (§32.12) | vendored descriptions | the shipped text; never the default of a technical fact |
| **T7 external metadata** | third-party datasets and tool ecosystems | completion specs, tldr, NixOS options JSON, Homebrew API, AppStream, Contents indexes, NL corpora | only as `alternate`, `seed`, `example` |
| **T8 upstream corpus** | the upstream source of the same document | kernel `Documentation/`, systemd/launchd man sources, `manpages-dev` | filling gaps in T1, cross-check |
| **T9 derived** | computed from claims | effective configuration value, consistency check | nothing — a computation with a recipe |

Each claim also carries `source_record` (file:line+hash | URL+date | command+args+stdout hash |
model+prompt+seed), `licence` (the licence of that string), `retrieved_at` and `confidence`.

### 33.4 The claim record

```
claim_id      content-addressed: sha256(subject, predicate, value_hash, source_hash)
subject       id (§33.2)
predicate     ontology term
value         typed: text | enum | bool | number | path | list | ref | absent
qualifiers    unit, when (read_when), scope, language, page, family, actor, context
source        tier + record
method        verbatim | extracted | summarised | generated | observed | mapped | inferred
confidence    0–1 (or high/medium/low with basis)
status        active | superseded_by(claim) | conflict(group) | proposed
```

**Append-only.** A change is a new claim plus a status change on the old one; nothing is deleted.
`source_hash` includes the anchor (`file`, `pointer`/`line`, `sha256`), so the same content at two
positions in one record is two claims and nothing collapses — re-running a migration adds zero
claims (`2-R63`: 1,712,441 duplicates skipped, twice measured).

The predicate ontology is open and extensible: `is_a`, `has_option`, `has_subcommand`,
`has_operand`, `has_env`, `has_config`, `has_knob`, `has_doc`, `has_example`, `has_alias`,
`has_default`, `has_value_domain`, `has_type`, `has_format`, `read_when`, `precedence`, `effects`,
`requires`, `provides`, `consumes`, `sees_also`, `equivalent_to`, `resolves_to`, `deviates_from`,
`shadowed_by`, `documents`, `belongs_to_level`, `describes_format`, `describes_knob`,
`describes_syscall`, `has_description`, `has_summary`, `has_label`, `has_usage`, `has_outcome`,
`shipped_by_package`, `installed_at`, `owned_by_package`, `pkg_desc`, `pkg_caveats`,
`intent_example`, `seed_text`, and the capability predicates of §34.2.

### 33.5 Authority: a predicate × tier matrix, not a global order

A single tier order would be wrong: the program's own documentation beats an external summary for
`has_option`, but observation beats documentation for "what is it set to now". Precedence is
therefore fixed per predicate group:

| Predicate group | Authority order |
|---|---|
| declared facts (option exists, value domain, default, type) | T1 corpus > T8 upstream > T7 external > T5 curated |
| declared text (description, summary) | T6 authored (gated on T1 anchors) > T1 extractive > T7 alternate |
| state (current value, presence) | T3 observed-state > T2 enumerator > T4 manifest |
| packaging | T4 manifest > T7 external |
| our constructs | T6 authored > repository source (docstring/code) |
| conflict | **all claims kept**; the view shows the highest-authority one and lists the rest as conflicts |

A claim never changes tier. Disagreement is expressed as `conflict(group)` plus the resolver in the
view — never by overwriting (T7 homebrew's one `pkg_desc` conflict against T4 is kept, not
resolved by deletion).

### 33.6 Admission rules and the licence ledger

1. **Anchored** — every claim needs a pointer that can be re-resolved (path+line+hash, URL+date,
   command+args, model+prompt) and a source licence; unlicensed or unretrievable text is a pointer
   only (`ref` claim), never content.
2. **Mapped, never merged** — an external record enters as claims on **existing** subject ids when
   the mapping is unambiguous (name+family, option label, env name, path, knob id). Ambiguity →
   a `proposed` subject plus `candidate_match`, never a silent match.
3. **Licence ledger** — per claim `licence`; `data/sources/LICENCES.json` (schema
   `source-licences/v1`) records per source: licence, claim licence, redistribution note,
   attribution, claim count, ledger file and sha256, snapshot sha256. **Licence gates shipping,
   never evaluation**: every candidate is measured whatever its licence; the shipping decision is
   taken separately and later; a user-side download at install is an accepted path for a
   non-commercial asset. `unixman` is ingested with `licence_status: unstated`.
4. **No silent overwrite** — a contradicting claim is a conflict, not a replacement.
5. **Provenance closure** — every materialised view field points at claim ids; every claim points
   at a source record.

### 33.7 The ingestion contract

One contract per external source, three steps:

```
source → adapter   (fetch + normalise + snapshot hash + licence)
       → mapper    (records → candidate claims, entity resolution to subject ids)
       → validator (schema, anchor resolvable, licence, no invented subject)
       → ledger    (data/claims/<source_id>/<release>.jsonl, append-only)
       → views     (cards, graph, docs, lingual, state — rebuilt from the ledger)
```

A source is re-ingested by release (date+hash), idempotent on `claim_id`; unmapped records go to
the source's `_unmapped.jsonl`, never dropped; names that are not in the pre-ingest universe become
`proposed` subjects under the source's own namespace, never active claims.

### 33.8 What the ledger holds (measured)

`2-R63` built the ledger from the stores; `2-R76` reset and re-migrated it after the capture-failure
scrub. The measured state (2026-12-27): **2,612,947 claims, 0 errors, 214,363 anchors sha-ok, 0
option orphans, parity 100 %, idempotent**; status active 2,549,054 / proposed 59,435 / conflict
4,458; JSONL ≈ 5 GB, SQLite index 1.72 GB (`2-R63` figures at 1,712,441 claims: `cards` 369,151,
`cards-development` 461,979, `docs` 348,400, `docs-development` 479,212, `system` 34,574,
`packages` 11,054, `capabilities` 1,457, `labels` 6,614; **T7 797,940 = 31.7 %** of the ledger). After the `capability-census` release `2026-12-27b`
(`2-R78`: development 1,848 + engine 120 claims) the ledger stands at **2,614,915 claims, 0
errors, 214,365 anchors sha-ok**; capability subjects 176 → **219**, claims on them 11,281 →
**13,249** (§34.14–§34.16).

Validation is whole-ledger, not sampled: schema, predicate in the ontology and value type allowed
for it, method/status/tier in domain, confidence 0–1, `claim_id` recomputed == stored, licence
present, every anchor file exists and matches its sha256, and the orphan check.

What is deliberately not in the ledger yet: graph edges as claims (built from them), the T6
lingual store (a view), system knobs beyond the system store, package repository universes
(376,861 packages), `trees.json` — each named as a next migration, not a silent gap.

### 33.9 External metadata: the T7 adapters

Seventeen sources, **797,940 claims**, each through the §33.7 contract, each with a licence row,
each re-run adding 0. Records enter as claims on existing subject ids — **never as card-schema
fields** (D201).

| Source | Claims | Predicates written | Licence |
|---|---|---|---|
| `nl2bash` | 205,030 | `intent_example` 102,495, `has_example` 102,535 | MIT (data split) |
| `kconfig-db` | 68,297 | `has_type`/`has_field` 17,579, `has_summary` 14,774, `has_description` 14,409, `has_default` 3,956 | GPL-2.0 kernel Kconfig, kconfiglib ISC |
| `ubuntu-contents` | 87,211 | `has_field` 83,581, `owned_by_package` 3,630 | facts, no copyright asserted |
| `nix` (nixpkgs / home-manager / nix-darwin) | 93,532 | `has_type` 28,265, `has_description` 28,262, `has_default` 26,348, `has_example` 10,657 | MIT |
| `debian-contents` | 71,970 | `has_field` 68,751, `owned_by_package` 3,219 | facts, no copyright asserted |
| `homebrew` | 64,421 | `pkg_desc` 16,771, `has_version` 16,771, `has_homepage` 16,771, `has_licence` 8,802, `requires` 4,556, `pkg_caveats` 750 | BSD-2-Clause API data |
| `tldr` | 59,454 | `has_example` / `intent_example` 24,071, `has_summary` 11,312 | CC-BY-SA-4.0 |
| `carapace` | 42,268 | `has_description` 32,149, `has_option` 6,139, `deviates_from` 1,848, `has_value_domain` 1,287, `has_summary` 845 | MIT |
| `unixman` | 29,418 | `intent_example` / `has_example` 14,709 | **no licence stated** (tokenised commands) |
| `fig` | 20,161 | `has_description` 14,582, `has_option` 3,136, `deviates_from` 1,255, `has_summary` 510 | MIT (archived 2025-05-05) |
| `cheat-sheets` | 17,816 | `has_example` 9,073, `intent_example` 8,743 | CC0-1.0 |
| `arch-files` | 16,311 | `has_field` 13,581, `owned_by_package` 2,730 | facts; per-package licence in the value |
| `udev-modules` | 7,131 | `has_field` 4,043, `has_description` 1,176, `has_licence` 1,181, `has_alias` 731 | LGPL-2.1+ hwdb, GPL-2.0 module metadata |
| `appstream-dep11` | 4,284 | `pkg_desc` 4,284 | DEP-11 catalogues, per-component metadata |
| `navi-cheats` | 4,090 | `has_example` 2,052, `intent_example` 2,038 | CC0-1.0 |
| `ubuntu-cnf` | 4,007 | `owned_by_package` 4,007 | GPL-3.0 tool and data generation |
| `sysctl-db` | 2,539 | `has_description` 828, `has_field` 1,284, `has_default` 427 | Unlicense over kernel docs |
| **total** | **797,940** | | 17 licence rows |

What the T7 layer buys: an English intent corpus six times tldr's (NL2Bash's 12,607 NL↔command
pairs, cheat's 3,511 entries, navi's 611 with argument placeholders, UnixMan's 11,484 mined pairs);
option descriptions and value domains for the completion specs, with `deviates_from` where a spec
and the corpus disagree; the system knob universe (kconfig 68,297, sysctl, udev, NixOS options);
package descriptions and file ownership. `intent_example` grew 6.3× (24,071 → 152,056) and
`has_example` 4.7× (34,728 → 163,097) in phase 4 alone; 1,897 program subjects carry intent
examples from ≥ 2 independent corpora. Unmapped material is residue, counted per source, not
dropped.

### 33.10 The documentation corpus

**Everything that has documentation is a subject of ours** (protocol `27`): not only what attaches
to a program card. Every manual page and documentation file present on a family — default images
plus the doc packages fetched to complete them — is parsed, classified, described textually and
entered as a `doc` subject. A page exists in its own right when no card owns it (man 5
`launchd.plist`, man 8 `systemctl`, man 5 `sysctl.conf`, man 2 `sysctl`, man 5 `sudoers`, …): its
text is what tells us how the services, the kernel and the formats behave.

`2-R45` executed it: **46,548 doc records** (38,905 as shipped + 7,643 fetched dev/POSIX pages),
**6,387 program · 9,209 system · 30,952 development**; **40,248 pages unattached to any card** are
the queue, not an absence. In the ledger the two doc stores hold **174,961 records** (`docs`
72,739, `docs-development` 102,222), T1, with `documents` claims joining pages to programs.
Section → level is the default map (1/1m/1p program; 2/3/3p/3pm development; 4/5/7/8 system; 6
deferred) and a page may be re-classified with a recorded reason. Doc pages are lingual subjects
too (§32.12): the anchor is the page's NAME/DESCRIPTION span with its sha256, family and section.

### 33.11 Capture failure is a record

`2-R76` scrubbed 4,381 cards (1,729 `data/cards` + 2,652 `data/cards-development`) whose synopsis,
description and usage held the harness message "timeout: the monitored command dumped core" — a
capture failure stored as if it were text (13,143 ledger claims derived from it). The fix is a rule,
not a cleanup: a failed or empty capture is recorded as failed (`help_capture_failed`, the
capture's `failed`/`empty` flag in the capture scripts), never stored as a string in a field; a
card is re-derived from a clean source (51 cards from man/whatis) or left empty pending. The scrub
dropped 12,886 → 8,500 no-verb phrases in the capability census and lifted mapped 10,135 → 10,136.

### 33.12 Views: cards, docs, graph, lingual, state

| View | Selects from the ledger | Built by |
|---|---|---|
| **card** | program claims with the card-schema predicates (§32.7) | `cards/build_cards.py` (a view, not a store) |
| **graph** | claims whose predicate is a relation (§32.4) | graph builder |
| **docs corpus** | `doc` subjects and their text/relation claims | the docs parser |
| **lingual layer** | T6 authored claims (§32.12) | the lingual release builder |
| **state** | T3/T2 claims with `as_of` (§34.4) | the state probe |
| **root query** | the ledger itself: anything, by subject / predicate / tier / source | `claims/cli.py query` |

The migration of what existed is lossless (§33.8): cards → T1 extractive claims, the label map →
T5, the docs parse → T1 doc claims, the lingual store → T6, the state probe → T3.

### 33.13 Rust blueprint

```rust
pub struct ClaimId([u8; 32]);              // sha256(subject, predicate, value_hash, source_hash)
pub struct Subject(String);                // the §33.2 grammar, validated at insert
pub struct Claim {
    pub id: ClaimId, pub subject: Subject, pub predicate: Predicate,
    pub value: ClaimValue,                 // typed; `Absent` is a value, not a missing row
    pub qualifiers: Qualifiers,            // unit, family, page, host, when
    pub source: SourceRef,                 // tier + record pointer + licence
    pub method: Method, pub confidence: Conf,
    pub status: ClaimStatus,               // Active | SupersededBy(ClaimId) | Conflict(GroupId) | Proposed
}
pub trait Adapter { fn fetch(&self) -> Snapshot; fn licence(&self) -> Licence; }
pub trait PredicateAuthority { fn order(&self, p: &Predicate) -> &[Tier]; }
```

The store is one append-only JSONL per source and release plus a SQLite index holding metadata and
the byte offset of each line (the value is read from the file itself); `validate` recomputes every
`claim_id` and every anchor hash. A view is a query, not a copy.

### 33.14 Measured by rounds 23–24, and what remains open

| Measurement | Result |
|---|---|
| Ledger, after the scrub | **2,612,947 claims**, 0 errors, 214,363 anchors sha-ok, parity 100 %, idempotent |
| Ledger, first build | 1,712,441 claims · 135,655 subjects · 8 sources · 5.30 GB; T1 1,674,504 · T2 3,210 · T3 15,664 · T4 10,992 · T5 8,071 |
| T7 layer | 17 sources · **797,940 claims** (31.7 %) · 0 conflicts on descriptive predicates · 162 proposed subjects |
| Documentation corpus | 46,548 records (38,905 shipped + 7,643 fetched); program 6,387 / system 9,209 / development 30,952; 40,248 unattached |
| Store parity | 26,463 cards, 174,961 docs, 3,210 services, 7,801 `/etc` entries, 3,874 packages, 62 manager tools, 712 capability pairs, 89 capabilities — 0 mismatches |
| Capture-failure scrub | 4,381 cards cleaned; 13,143 claims re-derived; census no-verb 12,886 → 8,500; mapped 10,135 → 10,136 |

Open (Annex F): the `proposed` subject lifecycle (Q103), the conflict query (Q104), whether T7 text
is stored verbatim or as a pointer with a local cache (Q105), claim-id granularity (Q106), and how
the ledger scales at ≈ 94k options × ~4 predicates × tiers (Q107). Nothing here is adopted on
appeal: each hook is named, measured, and kept in the deferred register.

## 34. Capability accounting and the system landscape

> **In brief** — *Concept:* a **capability** is what a machine can be asked to do — `<verb> × <object>` — and it is a record with a level facet per family×host, a configuration surface, a census and a routine binding; the **system landscape** is the full acquisition surface that supplies the system half of it · *Basis:* protocols `31` (normalization), `34` (accounting), `33` (surface exhaustiveness), `25` (configuration state), `32` (VM pipeline), `29` (routines), `30` (artifacts); `2-R51`, `2-R62`–`2-R65`, `2-R73`–`2-R75`, `2-R78`–`2-R80` · *Stance:* a capability is a function, not a name or a version; a landscape is claimed only when its census closes; nothing is installed for name parity · *Implementation:* `probes/capabilities/` builders → `CAPOP-managers.json` / `CAPCENSUS-*.json` → claims (`capability-ops`, `capability-census`) → the resolver rule and the runtime query
`probes/runtime/capability.py` (§34.17); the system surface executed by `harvest/vm/surface_probe.py` in the nine families · *Edges:* the 20 partial correspondence domains; L3 is not evaluated for the programs and development landscapes; the held-out paraphrase set is no longer pristine and the lexicon is program-attributed; the development frames hold no Rust/Go/Node toolchain or linter; the L4 "modified" level is not defined; the capability level is per manager family (10), not per tool (61)

### 34.1 A capability is a function, not a name or a version

A capability is what a user or an agent needs — "search text with a regular expression", "copy a
directory tree preserving metadata", "list processes", "set a key in a plist", "restart a service",
"remove a package" — and it is satisfied on a family when that family has at least one
**function-equivalent implementation** in its frames. What matters:

- **not the name** — `awk` on macOS, `gawk` or `mawk` on Linux; `otool` vs `readelf`; `pbcopy`
  vs `xclip`;
- **not the version** — the Xcode `clang` still implements the compile capability;
- **not identical behaviour** — an option delta is a **partial** equivalence, recorded with its
  delta, not a reason to install the other implementation.

The owner's rule: *if they serve the same function, we may not need to install `gawk` on macOS
since it has `awk` already; not looking for identicals with version parity — just function
equivalence* (D208). Satisfaction per capability and family has four outcomes: **as-shipped** (≥ 1
member in the family's baseline frame), **by equivalent** (a member under another name, a curated
T5 bridge with `full|partial`), **gap** (no member; the fill is the family's package manager and the
package is recorded as `added_for_normalization` in `data/normalized/<family>/`), **no_equivalent**
(nothing installable, nothing equivalent — recorded, and the resolver must say so, never a silent
substitution).

Normalization therefore installs **only where a gap exists**. The as-shipped and development
frames stay exactly as harvested; the normalized layer is additive. Capability classes come from
three places: the graph's `equivalent_to` edges and implementation classes, the label map and
option-level matches, and curated bridges (T5, each with evidence and a `partial` flag) for the
cross-OS pairs no corpus states.

### 34.2 The capability record

Protocol `34` makes the capability the unit of account for what a machine can be asked to do. It is
a record, not a card field: the card says what a program documents about itself; the capability
says what a machine can be asked to do and how it is reached on each family.

| Field | Meaning |
|---|---|
| `capability` | `capability:<verb>-<object>` — `capability:install-package`, `capability:service-restart`, `capability:compile-source-file` |
| `verb`, `object` | the two dimensions; the object is what it acts on (`package`, `all-packages`, `package-repository`, `service`, `knob`, `file-tree`, `source-file`, …) |
| `domain` | the landscape: `program \| development \| system \| packages \| engine` |
| `definition` | one intent-level sentence |
| `preconditions` | `present`, `privilege` (`root \| user \| root\|user`), `network`, `config`, plus landscape-specific ones |
| `effects` | `{state[], artifacts[]}` — what changes and which artifacts (protocol `30`, §34.12) are produced or consumed |
| `configuration surface` | `{keys[], files[], env[]}` — the declared knobs governing the capability |
| `level` | L0–L3 per family × host (§34.3) |
| `equivalents` | per family `full \| partial` + `delta`; `no_equivalent` with a reason |
| `evidence tier` | the strongest tier confirming existence on that family (T1, T2, T5, T7); the weakest link is named, not averaged |
| `routine binding` | which routines implement it and by which steps (§34.12) |
| `member ops` | per family the concrete form: tool, subcommand / flag / config edit, key options, non-interactive and dry-run flags, exit semantics |

Capability ids are global (`capability:<verb>-<object>`), never per family: a family fact is a
claim on the same subject with qualifiers (`manager`, `family`, `host`), so no id encodes a family.
A program-specific nicety is a program-domain capability with a narrow scope, not a new global
capability; the curated 89 stay authoritative for their ids and this set is additive.

Every field is a claim on the capability subject (§33.4), with these predicates: `provides_op`
`{manager, tool, form, status, kind, confirm, hosts}`, `via_subcommand`
`{manager, tool, token, kind, form}`, `uses_option`
`{manager, form, label, role, form_source}`, `configured_by` `{manager, keys[], files[], env[]}`,
`acts_on`, `requires_privilege`, `has_effect`, `level_of` `{manager, host, level, status, confirm}`,
`equivalent_to` `{from, to, equivalence, delta}`, `no_equivalent` `{manager, reason, scope}`,
`requires` `{present, privilege, network, config}`. The queries that buys: which families
implement a capability and how; at which level it sits on a host; which capabilities are L0
everywhere; which need root; which have a declared knob but no observed configuration; which have
no routine.

### 34.3 The level facet: L0–L3, tied to the state planes

The level is the honest answer to "how far up the configuration stack does this capability go on
this family × host". It is monotone and evidence-backed — each step requires the plane below.

| Level | Name | Rule | Tie to the state planes (§34.4) |
|---|---|---|---|
| **L0** | absent | no implementation in the family; a negative record with a reason (`no_equivalent`) | — |
| **L1** | unlocked | an implementation is present as-shipped and works with its defaults (a confirmed command form exists) | declared plane, vendor defaults only (layer L0) |
| **L2** | configurable | the family exposes a documented configuration surface applying to this capability (≥ 1 knob / env var / config file) | declared plane: `configured_by` non-empty |
| **L3** | configured | on this host an observed configuration record exists for that surface (a config file present in the snapshot, or a knob set) | observed plane: the state store |

Rules: L0 is recorded, not omitted; L1 needs a *confirmed* implementation (an unconfirmed candidate
is residue and holds the level at L1-at-most); L2 is about **applicability** — a knob that does not
govern the capability does not lift it (the knob → operation map is curated T5 per manager); L3 is
per **host**, so `level_of` claims are emitted per host; the level is **not** a quality judgement
(L1 is not worse than L3 — it says how much of the behaviour can be pinned by configuration); and
levels do not replace the state layers of §34.4 — `configured_by.keys` map onto them and a
deviation found there is the L3 evidence.

### 34.4 Configuration state: declared, observed, effective

A configuration value is never stored as "the value". Three planes are kept apart because they
answer different questions and change at different rates:

| Plane | Object | Lives in | Answers |
|---|---|---|---|
| **declared** | the knob: env var name, config file, key inside it, documented default, precedence, when read | the card (§32.4) | what can be configured, where, how precedence works |
| **observed** | what is on a host at time T: file bytes + hash + mtime, env of a process, argv, enumerator output | the state store, versioned | what is there now |
| **effective** | what a program will actually use = declared × observed × context | a derived cache, fingerprinted | what happens if we run it |

A **deviation** is a relation between observed and declared (or observed and the vendored default);
an effective value is the resolution of all layers. Cards are stable, observations are snapshots,
effective values are pure functions of both.

| Layer | Owner | Examples | In the baseline snapshot? |
|---|---|---|---|
| L0 built-in | vendor source | compiled defaults, "the default is …" in the manual | declared only |
| L1 system defaults | OS vendor | `/etc/defaults/*`, distro-compiled paths | yes (static) |
| L2 package-vendored | package maintainer | `/etc/ssh/ssh_config`, `/etc/default/*`, unit files, NixOS module output | yes (static) |
| L3 site / admin | sysadmin | `/etc/paths.d`, `/etc/profile.d`, drop-in directories | yes if present |
| L4 user | account holder | `~/.ssh/config`, `~/.gitconfig`, `$XDG_CONFIG_HOME/…` | no (live) |
| L5 session | shell / process | exported env, `FOO=bar cmd` | no (live) |
| L6 invocation | the command | CLI flags / IR arguments | per resolution |
| L7 context overlay | our runtime | REPL/TUI session setting, agent-task setting | no (runtime) |

Precedence is per knob family, never universal (ssh_config is first-obtained-value-wins, git config
is last-wins, sysctl is file order); the plane name is carried on every observation so a later
resolution never guesses which layer a value came from.

### 34.5 Derivation: evidence → candidates → confirmation → cell → level

The method is the same in every landscape, and curated knowledge never enters as a fact — it enters
as a **candidate** the captured evidence must confirm:

1. **Extract candidates** per implementation from the structured evidence that names verbs for
   that landscape (help command list, usage line, option forms, man synopsis, sub-command capture
   node, docs FILES/ENVIRONMENT, observed config); each carries tool, form, token, kind
   (`subcommand | flag | config | file | usage`), key options, non-interactive and dry-run
   candidates, privilege, status, note.
2. **Confirm the token** against the captured evidence in order (help command list → usage line →
   option forms → docs synopsis → sub-command node → docs files/observed config → prose, flagged
   weaker). A token that only appears in prose does not confirm a subcommand.
3. **Resolve options** to the exact form the card, doc or help actually holds; unresolved
   candidates stay as residue with the candidate string.
4. **Attach the configuration surface** from docs FILES/ENVIRONMENT, "Configuration Item: …"
   phrases, the curated knob→operation applicability and the observed config entries per host.
5. **Compute the level** per family × host (§34.3).
6. **Equivalence** — one canonical implementation per capability (the first family that is present
   and confirmed); every other family gets `equivalent_to` `full|partial` plus its delta; absent
   families get `no_equivalent`.
7. **Emit** the matrix JSON (the store) and the claims (the query surface).

Evidence per landscape: **programs** — `data/docs/<family>/<sec>/<name>.json` synopsis and option
table, `data/cards/<snap>/<name>/card.json`, T7 completion specs (carapace, fig) and the
`subcommands.jsonl` captures; **development** — the same under `data/docs-development`,
`data/cards-development`, `data/development/<snap>/subcommands`; **system** — `SYSTEM-catalogue.json`
and `SYSTEM-enumerators.json`, the unit-type/action vocabularies from `systemctl --help`,
`launchctl help`, `rc-service`, and the knob taxonomies of §34.4; **packages** — manager `--help`
lists, man synopsis, card option forms, sub-command captures, observed config; **engine** — the
repository's own CLIs and the protocol catalogues.

### 34.6 The exhaustiveness census

A landscape is claimed only when its census closes (the protocol `33` standard applied to
capabilities): **universe** (the enumerable candidate universe and where it comes from),
**designed** (the verb×object ids chosen), **covered** (cells with a confirmed implementation,
split by family and field), **residue** (unconfirmed candidates, unresolved option candidates,
absent cells, empty fields — enumerated), **negatives** (every absent cell with its reason: "the
tool has no such verb" vs "not captured"), **level census** (per capability the count of families
at L0–L3; per family the distribution) and **field completeness** (cells × fields filled). Numbers
are produced by code from the store; the builder prints them and the report quotes them. A
landscape whose census is not closed is reported as *designed* with its residue, never as done.

### 34.7 The landscapes and what is built

| Landscape | Status (2026-12-27) | Measured |
|---|---|---|
| **packages** | **built** (`2-R73`) — 20 operations × 10 manager families | 200 cells: 129 present / 49 partial / 22 absent / 8 unconfirmed; 2,288/2,800 field slots; 1,532 claims (`capability-ops`, T5); residue 8 unconfirmed + 8 unresolved option candidates |
| **programs** | **built** (`2-R75`) — 53 verb×object classes (26 reuse the curated 89, 27 new) | 16,881 candidates, **10,136 mapped (60.0 %)**; 5,095 member program@family records over 1,792 programs, 9 families; levels L1 4,021 / L2 1,074 / L0 19; residue 6,745 occurrences / 382 pairs; 8,231 claims |
| **system** | **built** (`2-R75`) | service actions 10 × 3 init families = 30 cells (22 present / 3 partial / 4 absent / 1 unconfirmed); knob ops 4 × 7 families = 28 cells (25 / 1 / 2; L2 23, L1 3, L0 2); 8 correspondence domains from 30 candidates (9 designed / 20 partial / 1 unknown); 283 claims |
| **development** | **built** (`2-R78`) — 39 toolchain classes (2 reuse-programs, 4 reuse-89, 33 new) | 151 pairs; 2,067 candidates; **806 member cells** over 124 inventory tools / 227 program names, 9 families; lexical 543/1,080 mapped (50.3 %); residue 537 occurrences / 89 pairs + 510 no-verb phrases; levels L1 599 / L2 207 / L0 48 / L3 0; 1,848 claims |
| **engine** | **built** (`2-R78`) — 10 verbs (9 planned + `append-claim`) | 5 implemented / 4 partial / 1 planned; 79 fields; 30 profile cells (slim 9 L1 + 1 L0; standard 10 L1; max 10 L1, `spec-tier-design`); 1 L0 profile cell; 120 claims |

The package-manager operation matrix is the first built instance: install / remove / upgrade /
search / list / add-repo / refresh / verify / hold / clean / history / build / export-import … ×
ten manager families (apt, dnf, pacman, zypper, apk, emerge, nix, brew, …), each cell a tool, a
form, key options, non-interactive and dry-run flags, privilege, status and confirm. It is the
pattern every other landscape follows. The census is a claim, not a boast: the 60.0 % mapped is
reported with its residue (6,745 occurrences) and the no-verb phrases dropped by the scrub
(§33.11). The program and development landscapes' levels were evaluated without L3 (no
observed-config pass yet); the development and engine censuses are built (§34.14–§34.15) and the
five domains are summarised in §34.16.

### 34.8 The system surface: 51 classes in 20 groups

The system landscape is not one list of keys: it is the full spectrum of attributes a family's OS
exposes, discovered in different ways, and the aim is an **exhaustive acquisition surface** — a map
with coverage evidence, not a sample of enumerator output (`2-R64`). The taxonomy is **51 classes
in 20 topical groups** (protocol `33` had listed 16: structurally right, materially incomplete).

| Group | Classes (examples) |
|---|---|
| init & services | unit/service universe, states, enablement, unit types (service, socket, timer, target, mount, automount, swap, path, scope, slice), generators, presets, masks, drop-ins; launchd jobs from every domain |
| kernel | version, cmdline, release, modules + params, the sysctl / `/proc/sys` **set**, sysfs trees, `/proc` interface files, dmesg, livepatch, kexec |
| devices & hardware | `/dev`, block devices, udev rules/data/db, `/sys/class`, PCI/USB, DMI, device tree, CPU/memory, firmware/EFI |
| storage & filesystems | mounts, fstab/autofs, swap, LVM/LUKS, filesystem features, quotas, layout, snapshots, xattrs/ACLs, `storage.attributes` |
| boot chain | bootloader, ESP/EFI vars, initramfs, secure boot, measured boot, boot entries |
| identity & auth | users/groups (hash only), `login.defs`, PAM, sudoers, shells, sshd effective config, host keys, `identity.privilege` |
| policy & security | SELinux/AppArmor, audit rules, `policy.firewall`, polkit, TCC, Gatekeeper, `csrutil`, quarantine, `policy.audit-integrity`, `policy.posture` |
| network | interfaces, addresses, routes, neighbours, resolver config, hosts/hostname, NTP, `ss` listeners, bridges, VLANs, profiles |
| runtime state | process table, open files/sockets, cgroups, namespaces, limits, `getcap`, setuid list, load, uptime, memory pressure, `runtime.sessions` |
| scheduling, logging, time/locale | cron/at/anacron/timers/launchd jobs; journald, rsyslog, `/var/log`; timezone, NTP source, locale, keymaps, console |
| environment defaults | `/etc/environment`, `/etc/profile.d`, `/etc/skel`, `/etc/shells`, init and launchd env |
| registries & alternatives | `update-alternatives`, MIME/magic, `binfmt_misc`, `ld.so.conf`, pkg-config roots, `registry.declarative`, `registry.subsystems` |
| macOS surface | `defaults` domains, `launchctl print system`, `ioreg`, `system_profiler`, `pmset`, `softwareupdate --history`, `spctl`, `csrutil`, `nvram`, `scutil`, `macos.ioreg-profile`, `macos.mdm` |
| package state, image, update, cloud | installed DB, repo universe, manager config, caches; `image.generations`; `update.channel`; `cloud.provisioning` |
| crypto, virtualisation, diagnosis | `crypto.trust`; `virt.containers`; `diagnostics.capture`; `behavior.dynamic` |

Every class names a **discovery mode** per family: **enumerable** (an enumerator lists the
universe), **attributable** (the universe is declared in documentation — we enumerate names and
read values), **observable** (visible only through behaviour), **derived** (computed from other
claims), **absent** (checked and not there — a negative claim). The mode split per group: systemd
30 enumerable / 14 attributable / 5 absent / 1 derived / 1 observable; NixOS 30 / 13 / 5 / 2 / 1;
OpenRC 30 / 14 / 5 / 1 / 1; macOS 39 / 5 / 5 / 1 / 1. **452 enumerators** are catalogued, each
with the universe it sizes; 89 need root, 57 are conditional. The `absent` five on Linux are the
macOS-only classes (defaults, ioreg-profile, MDM, platform-tools, consent) and on macOS the
Linux-only ones (procfs, udev, MAC, declarative drop-ins, cloud-init): each a negative claim, not an
omission. Cross-OS correspondence is a claim, never an id merge: services (systemd unit ↔ launchd
plist ↔ OpenRC script), knobs (sysctl ↔ `defaults`), firewall (nftables ↔ pf), identity, storage,
scheduling, boot — at capability level (§34.2) and routine level.

**Exhaustiveness is proved, not claimed** (protocol `33` §4): the probe fails if any of a universe
census per class, a coverage diff (universe vs capture → residue list), negative claims per
checked-absent class, or a declared mode is missing. The probe `harvest/vm/surface_probe.py` ran in
all nine families: **357 class records** (51 × 7 for batch b), **304 classes with raw capture**
(debian 45, fedora 45, arch 44, opensuse 44, gentoo 42, alpine 40, nixos 44), **220 universes
measured**, **1,416 of 1,967 class-enumerator pairs succeeded** (26.0 MB / 593,047 rows), **662
residue entries of which 109 are gaps** and 553 are checked-absent negatives, **844 negative
claims**, **4,631 surface claims**; of the 18 classes zero-captured before, 15 are captured on each
systemd family and NixOS, 13 on Gentoo, 11 on Alpine (busybox has no `lsof`/`nft`/`who`/`loginctl`
— tool absences, recorded). The residual macOS root-gated surface is closed by an owner-run sudo
wrapper.

### 34.9 Nine families and the VM snapshot pipeline

The host families are the eight baselines (macOS, Ubuntu, Debian, Fedora, openSUSE, Arch, Gentoo,
NixOS) with Alpine as the container extension (D187). The container harvest trimmed the system
layer — no booted `systemd`, no real kernel, no unit runtime state (`2-R49` blockers) — so the
acquisition is **one native VM per family** (Lima / Apple Virtualization, aarch64) provisioned
from the distro's official cloud image (protocol `32`, D213):

- **pin** per family in `harvest/vm/pins.json`: release, image URL, **sha256**, release date,
  arch, template, expected version ids; latest at pin time, pinned once; a bump is a deliberate,
  recorded event; the image is cached and checksum-verified on every create;
- **VM** — `vmType: vz` where the template supports it, 2–4 CPUs, 2–4 GiB, no host mounts, no GUI,
  a 26–30 GiB sparse disk, a passwordless-sudo user for the root captures (`/etc/shadow` hash-only,
  `systemctl`, `sysctl -a`, `modprobe`, `udevadm`), SSH only; one VM at a time;
- **pipeline** — `pin.sh` → `create.sh` → `provision.sh` → `capture.sh` → `organize.sh` →
  `verify.sh` → `trim.sh` → `retire.sh`, each idempotent and logged;
- **verify fails the build** on any of: non-empty floors (programs ≥ the family floor, docs > 0,
  services > 0 with init recorded); **superset of the container snapshot** for program names and
  doc pages (a loss blocks retiring the container snapshot); structure (every program has
  `meta.json`, every man file parses, zero-byte is zero, symlinks resolved, manifest sha256);
  a deterministic spot re-read of 20 programs; root-only fields captured and marked; a leak check
  for host paths and credentials;
- **snapshots keep their layout** (`data/programs/<family>-arm64-<date>/`,
  `data/system/<family>-<date>/`, `data/packages/<family>-<date>/`), with `_snapshot.json` gaining
  `source: vm`, `pin`, `capture_date`, so cards, the docs parser, the graph builder and the claims
  migration read them unchanged;
- **trim and retire** — `fstrim` inside, compact the sparse disk, record sizes; the legacy container
  image is removed per family after its VM verifies and the cutover audit (`2-R60`, `2-R62`) holds;
  the container snapshots stay in `data/` until a later cleanup decision.

### 34.10 Sub-command cards: the card schema v1.2

A capability reached through a subcommand (`git commit`, `dnf5 history undo`) was invisible to the
card: `options[]` holds only top-level options. Protocol `23` gained the additive field
`subcommands[]` (D210): one record per captured sub-command node — `name`, `short`, `options[]` in
the option shape, `depth` (1/2), `parent`, `source` (`subhelp`), `confirmed` (the G5 check per
node), `has_help`, `provenance`, `confidence`, `field_provenance`. **Schema v1.2 is additive**:
`schema_version` may be 1.0, 1.1 or 1.2; a 1.0/1.1 card without `subcommands` validates unchanged;
cards without a capture carry `subcommands: []` with a `pending` provenance — never null, never
guessed.

Built in `2-R74`: **8,381 nodes on 716 of the 26,463 cards** (baseline 3,356 on 351; development
5,025 on 365), **65,371 options**; 6,855 nodes carry an rc-0 help capture, 4,775 a `short`, 5,113
at least one option. In the ledger: **79,288 claims on 5,498 `program:<family>:<name>#<subcmd>`
subjects** (depth 2 as `#<parent>/<child>`), with `has_subcommand` on the program subject. Both
stores were rebuilt (26,463 valid) and the global validation is 0 errors.

### 34.11 Routines and artifacts: the binding

A capability is what a user can ask for; a **routine** is the chain that delivers it (protocol
`29`). A routine is a named, typed, self-contained chain macro — parameters in, a chain of carded
operations out, outputs as **attributes** and a **subgraph fragment**, plus a **grounded statement**
whose sentences cite the attributes they come from. It is callable like an intent; a matching
routine (ours, the user's, an agent's in context) runs, else the resolver falls back to the program
surface directly. Three authors, one contract: **ours** (a versioned distributed library),
**user** (may override steps, bindings and defaults but must keep the function id and the outputs
schema), **agent** (scoped to a context, promotable). An override that changes the contract is a
new routine under a new function id.

Binding: `capability:<id> has_routine routine:<rid>`; every step names the capability it
exercises, so a routine is accounted; a capability with no routine is reported; a routine whose
capability is L0 on the host is not runnable there (the resolver rule of §34.1). Per-family
equivalence is what lets one routine serve every family: the steps carry `uses: <program> |
fallback` and the per-host resolution is the routine's binding table — `capability:install-package`
→ one `install_package` step with ten bindings (`apt-get install -y {pkg}` / `dnf5 install -y {pkg}`
/ `pacman -S --noconfirm {pkg}` / …).

An **artifact** (protocol `30`) is a thing an execution encountered, used, referenced or changed —
not something we construct: `path`, `dir`, `url`, `config`, `brewfile`/`manifest`, `plugin`,
`service`, `archive`, `repo`/`image`, `socket`/`port`, `envvalue`, `credential`. The record is
`artifact_id` (kind + canonical locator), `kind`, `locator`, typed `attributes`, `role` (source,
destination, input, output, read, written, listed, served, installed, removed), `first_seen` /
`last_seen`, `state` (present, changed, missing), `capture` (execution, step, the rule that produced
it), `links` between related artifacts, and `sensitivity` — a credential is **locator + hash only,
never content**. Artifacts are filled from each operation's artifact slots; they are what
`effects.artifacts` in the capability record names and what makes a change reviewable afterwards.

### 34.12 Rust blueprint

```rust
pub struct CapabilityId(String);           // capability:<verb>-<object>, global
pub struct Capability {
    pub id: CapabilityId, pub verb: Verb, pub object: ObjectKind, pub domain: Domain,
    pub definition: LingualText,           // T6, gated (§32.12)
    pub preconditions: Preconditions,      // present, privilege, network, config
    pub effects: Effects,                  // state[], artifacts[]
    pub surface: ConfigSurface,            // keys[], files[], env[] (declared plane)
}
pub enum Level { L0, L1, L2, L3 }          // per family × host, monotone, evidence-backed
pub struct LevelFact { pub capability: CapabilityId, pub family: Family, pub host: HostId, pub level: Level }
pub trait Landscape {
    fn universe(&self) -> Census;          // candidates + their evidence
    fn confirm(&self, c: &Candidate) -> Cell;
    fn level(&self, cell: &Cell) -> Level;
}
pub trait Routines { fn bind(&self, cap: &CapabilityId) -> Vec<RoutineId>; }
```

The matrix JSON is the store for a landscape instance; the claims are the query surface; the
resolver consults a capability's per-family cell and level before it names a program.

### 34.13 Measured by rounds 23–24 and after (2-R78–2-R80)

| Measurement | Result |
|---|---|
| Package-manager operation matrix | 20 ops × 10 families = 200 cells; 129 present / 49 partial / 22 absent / 8 unconfirmed; 2,288/2,800 field slots; 1,532 claims |
| Program capability census | 53 classes (26 reuse, 27 new, 5 merge notes); 16,881 candidates; 10,136 mapped (60.0 %); 5,095 member records; 1,792 programs; L1 4,021 / L2 1,074 / L0 19; residue 6,745 / 382 pairs; 8,231 claims |
| System action matrices | service 30 cells (22 / 3 / 4 / 1); knob 28 cells (25 / 1 / 2); 8 domains, 30 candidates (9 / 20 / 1); 283 claims |
| System taxonomy | 51 classes in 20 groups; **452 enumerators** (89 root-gated, 57 conditional); 1,913 enumerator-family pairs; 50 of 51 classes have a documentation page |
| Surface probe (7 VMs) | 357 class records; 304 with capture; 220 universes; 1,416/1,967 pairs; 26.0 MB / 593,047 rows; 662 residue (109 gaps); 844 negatives; 4,631 claims |
| Sub-command cards | 8,381 nodes on 716 cards; 65,371 options; 79,288 claims on 5,498 subjects; 0 validation errors |
| VM families | nine snapshots (eight baselines + Alpine); one native VM per family; verify = six checks, a loss blocks the container retirement |
| Development capability census (2-R78) | 39 classes (2 reuse-programs, 4 reuse-89, 33 new); 151 pairs; 2,067 candidates; 806 member cells over 124 tools / 227 program names, 9 families; lexical 543/1,080 (50.3 %); residue 537 / 89 pairs; 510 no-verb phrases; L1 599 / L2 207 / L0 48 / L3 0; 1,848 claims |
| Engine landscape (2-R78) | 10 verbs (9 + `append-claim`); 5 implemented / 4 partial / 1 planned; 79 fields; slim 9 L1 + 1 L0, standard 10 L1, max 10 L1 (`spec-tier-design`); 120 claims |
| Five-domain census (2-R78) | 166 capabilities or verbs; 6,169 cells (200 + 5,095 + 58 + 806 + 10); 13,249 capability claims on 219 subjects |
| Runtime capability query (2-R79, 2-R80) | 194 records, 7,473 members, 26 aliases; index 37 ms (69–122 ms with the lexicon); 76 cases / 72 answerable: hit@1 91.7 %, hit@3 95.8 %, abstain 4.2 %; held-out 76.0 % / 88.0 % / 12.0 %; controls 4/4; `how` 90/91 (98.9 %), e2e 98.1 %; median 1.7–2.5 ms |
| Paraphrase lexicon (2-R80) | 152,056 T7 `intent_example` claims → 2,121 phrasings over 153 capabilities (cap 40; 7,844 before the cap); scorer weight +1.4; +4 pts hit@1 and +4 hit@3 on the held-out slice over the overlays alone |
| Ledger of the capability layers | 2,614,915 claims total; capability-ops 1,532; capability-census 10,484 (programs + system 8,516 · development 1,848 · engine 120); capability subjects 219, claims on them 13,249; T7 797,940 |

### 34.14 The development landscape: the toolchain census (2-R78)

The development landscape is the **toolchain** the development frames ship — compilers, assemblers,
linkers, binutils, build systems, build configuration, VCS, language package managers, test
runners, formatters, debuggers, tracers, profilers, packagers, signers, publishers, doc generators
and i18n tools: a curated T5 inventory of **124 tools** (227 program names counting
cross-toolchain aliases — `aarch64-linux-gnu-gcc-14` canonicalised to `gcc` by a prefix guard that
requires an architecture token and linux/none/apple/darwin, so `glib-compile-schemas` is not read
as `as`), matched to the dev card store: **639** tool×family records, **1,831** of the store's
5,025 sub-command nodes (951 with a short), **236,497** option records. The extractor is
lexical-first (protocol `34` §4; the census of §34.6):

| census item | count | note |
|---|---|---|
| inventory tools / tool×family records | 124 / 639 | curated `DEV_TOOLS` (name → role, primary capability); 227 program names |
| phrases read | 1,590 | 639 synopses + 951 sub-command shorts |
| candidates | **2,067** | inventory 619 · lexical 1,080 (445 synopsis, 635 sub-command) · sub-command token 287 · option-action 81 |
| designed classes | **39** | 2 reuse-programs (`compile-source`, `version-control-commit`), 4 reuse-89 (`inspect-object-file`, `symbols-list`, `strip-symbols`, `strings-extract`), 33 new; 151 verb×object pairs; 41 verbs, 27 objects |
| covered | 39/39 classes · **806 member cells** | 122 canonical tools, 227 program names, 9 families |
| lexical mapping | **543/1,080 = 50.3 %** | 34.2 % of all phrases read |
| residue | **537 occurrences (49.7 %), 89 pairs** | top: `show:unspecified` 61, `generate:archive` 31, `create:unspecified` 18, `show:file` 17, `compile:project` 17, `profile:coverage` 15; 510 no-verb phrases (32 %) |
| negatives | **48 L0 cells in 13 classes** | an evidence-negative per class × family, enumerated in `CAPCENSUS-dev.json` |
| levels | **L1 599 · L2 207 · L0 48 · L3 0** | L2 = the member's sub-node carries an option, or the program has an option/env/config record; L3 not evaluated |

Members by class (the census store carries `members[]`, `evidence_sample` and `by_family`):

| capability | origin | members | tools | families |
|---|---|---|---|---|
| `compile-source` | reuse-programs | 77 | 11 | 9 |
| `archive-object` | new | 75 | 8 | 9 |
| `measure-coverage` | new | 48 | 4 | 8 |
| `inspect-object-file` / `symbols-list` | reuse-89 | 42 each | 7 / 6 | 9 |
| `build-project` | new (extends curated `build-make`) | 39 | 11 | 9 |
| `debug-program` | new | 37 | 12 | 9 |
| `configure-build` | new | 36 | 7 | 5 |
| `translate-messages` | new | 33 | 8 | 6 |
| `link-binary` | new | 29 | 6 | 9 |
| `sign-artifact` | new | 27 | 7 | 7 |
| `resolve-dependency` / `install-dependency` | new | 26 / 17 | 6 / 6 | 9 / 7 |
| `generate-parser` · `preprocess-source` · `run-tests` | new | 20 · 18 · 18 | 4 · 2 · 6 | 5 · 9 · 9 |
| `lint-code` · `profile-program` | new | 17 · 16 | 2 · 5 | 6 · 9 |
| `version-control-{commit,stage,diff,branch,merge,push,fetch,clone,init,status,log,tag}` | 1 reuse-programs + 11 new | 9–10 each | 1–2 (git; `scalar` in clone, `gitk` in log) | 9 |
| `strings-extract` | reuse-89 | 9 | 1 | 9 |
| `publish-artifact` | new | 4 | 4 | 1 (macos) |
| `format-code` · `index-symbols` | new | 3 · 2 | 2 · 1 | 2 (fedora, macos) |

The **48 L0 cells** are real negatives of the dev frames, not omissions: `publish-artifact` L0 on
8 families (only macOS has `altool`, `notarytool`, `stapler`, `xcodebuild --exportArchive`),
`format-code` and `index-symbols` L0 on 7, `configure-build` and `generate-parser` L0 on 4 (no
autotools / bison / flex in the ubuntu, debian, nixos and alpine dev frames), `package-artifact`
L0 on 4 (no `rpmbuild` / `abuild` captured), `lint-code` L0 on 3 (gentoo, alpine, macOS).

Method: four candidate kinds, all confirmed against the dev card store in the ledger — the tool's
primary class (kind `inventory`, confirmed by its `has_summary` record), lexical verb→object
extraction from synopses and sub-command shorts (41 verbs / 27 objects, first verb by position,
object by order), a curated per-tool sub-command token map where the node has no short (pip, git
`init-db`, swift-package), and a curated `(tool, option label) → class` map confirmed by the
`has_option` record (`gcc --fanalyzer`, `ctest --build-and-test`, `readelf --lint`, `gpg
--detach-sign`, `xcodebuild --exportarchive` …). The first member's canonical tool is canonical;
every other tool gets `equivalent_to {equivalence: full}` (120 claims). **Four verb×object pairs**
mean different things in the two tool domains and are recorded as collisions, not merged ids
(`create:archive` `archive-object` vs `create-archive`; `sign:file` `sign-artifact` vs
`sign-file`; `compare:file` `version-control-diff` vs `compare-text`; `merge:file`
`version-control-merge` vs `sort-lines`): pair tables are per landscape, ids stay global.

What the development census does **not** claim:

- **The dev frames hold no Rust, Go or Node toolchain, and no linter binary.** `rustc`, `cargo`,
  `go`, `node`, `npm`, `pytest`, `eslint`, `clang-tidy`, `shellcheck`, `cppcheck` are absent from
  both card stores (0 `has_summary` records): the language package managers of the landscape are
  `pip`/`pip3` (4 families), `cpan` (5), `nix-env`, `swift-package`. Linters are reached by
  option, not by program (`gcc -fanalyzer` on 7 families, `readelf --lint` on 8, `makepkg
  --check` for tests); coverage by `gcov*` (8) and `gcc -ftest-coverage`. A language-toolchain
  frame is a capture task, not a census result.
- `publish-artifact` is macOS-only in this evidence; the Linux dev frames hold no upload or
  publish tool (no `dput`, `twine`, `gem`, `npm`).
- **git dominates the sub-command evidence**: 1,598 of the 5,025 dev nodes; the 12 VCS classes
  have git as their only tool (9 classes) or git plus one member; `svn` contributes no node.
- The classification is **lexical-first**: 49.7 % of lexical candidates and 32 % of phrases stay
  residue, sub-command shorts are noisy for helper sub-commands (`git mktree` → `build:project`),
  and an inventory tool absent from `DEV_TOOLS` (`objcopy`, `elfedit`, `dwp`, `groff`,
  `xsltproc`) is outside the universe. 2,159 of the 5,025 dev nodes have no short.
- **L3 is not evaluated** (no observed configuration record attributes a set value to a dev
  capability); the census is per family, not per host-at-a-moment. The universe is the curated
  toolchain inventory, not the whole dev card store — the rest (busybox, lvm, netctl, udevadm) is
  the programs landscape's evidence.

### 34.15 The engine landscape: ten verbs (2-R78)

The engine's own verbs, probed against the repository (`claims/cli.py`, `probes/graph/query.py`,
file existence, ledger counts) rather than from a plan. The 2-R75 plan listed 9 verbs and marked 2
implemented; the probe found `claims/cli.py` exposing **4 verbs** (`add`, `query`, `stats`,
`validate`) and `probes/graph/query.py` **11 query forms**, so the set is **10 verbs**:

| capability | status | built evidence (probed) | slim | standard | max |
|---|---|---|---|---|---|
| `query-graph` | **implemented** | `claims/cli.py query` (4 filters + `--with-value`); `probes/graph/query.py` 11 forms (label, options, operations, resolve, caps, seealso, pattern, config, env, semantic, stats) | L1 | L1 | L1 |
| `resolve-intent` | partial | `query.py resolve <name> <label> --hosts` (the D170 option resolver); intent → routine (protocol 31 §7) designed only | L1 | L1 | L1 |
| `route-task` | **planned** | §26.8 tier table, Annex I.6, D134/R235/NFR65; `[models.<role>]` + tier in `config.toml`; no code | **L0** | L1 | L1 |
| `explain-claim` | partial | `cli.py query --with-value` returns value + anchor (file, sha256, pointer); no explain verb | L1 | L1 | L1 |
| `trace-chain` | partial | `query.py pattern --consumes/--provides` (one hop), `seealso`; no transitive tracer | L1 | L1 | L1 |
| `diff-snapshots` | partial | `probes/graph/validate_label_map.py battery_diff(before, after)`; no general snapshot diff | L1 | L1 | L1 |
| `assemble-card` | **implemented** | `cards/build_cards.py` (cards + `subcommands[]`), `probes/capabilities/*` census builders | L1 | L1 | L1 |
| `validate-ledger` | **implemented** | `claims/cli.py validate`, `claims/validate.py`, `claims/parity.py`, `claims/run_all.py` | L1 | L1 | L1 |
| `stats-ledger` | **implemented** | `claims/cli.py stats` | L1 | L1 | L1 |
| `append-claim` | **implemented** (not in the plan) | `claims/cli.py add`, `claims/claimlib.py Writer` (idempotent on `claim_id`) | L1 | L1 | L1 |

Status **implemented 5 / partial 4 / planned 1**; field completeness **79 fields** — preconditions
10/10, effects 10/10, configuration surface 10/10, profile levels 30/30, evidence 10/10,
`implemented_in` 9/10 (`route-task` has none). The three profile columns are a **design-level**
reading of the runtime tiers (§26.8, Annex I.6, `confirm: spec-tier-design`): slim 9 L1 + 1 L0,
standard 10 L1, max 10 L1. No runtime probe exists, so the only L0 is structural — `route-task` has
nothing to choose at slim (one embedder, no model choice to route). As built, no engine key governs
a verb (the CLIs take arguments and read `data/claims/claims.db` / `data/graph/graph.db`); the only
keys the spec names for a verb are `route-task`'s `[models.<role>]` and the tier in
`~/.config/codex/config.toml` (§6.3). Preconditions are `privilege: user`, `network: false`, with
`config: true` only for `route-task`. `append-claim` is recorded although the plan listed nine
verbs: the census measures the CLI, and the CLI has four.

### 34.16 The census summary across the five domains (2-R78)

Read from the stores and the ledger by `claims/migrate_capcensus2.py` into
`CAPCENSUS-report-2R78.json` `summary[]`, never retyped. **166 capabilities or verbs**, 6,169 cells,
**13,249 capability claims on 219 capability subjects**:

| landscape | round | capabilities | cells | present | partial | absent | residue | coverage | levels | claims |
|---|---|---|---|---|---|---|---|---|---|---|
| packages | 2-R73 | 20 ops | 200 | 129 | 49 | 22 | 8 unconfirmed | 89.0 % (cells) | L0–L3 per family | 1,532 |
| programs | 2-R75 (+2-R76) | 53 classes | 5,095 member cells | 5,095 | 0 | 19 L0 cells | 6,745 occurrences / 382 pairs | 60.0 % (10,136/16,881) | L1 4,021 / L2 1,074 / L0 19 | 8,516 (with system) |
| system | 2-R75 | 44 (10 service + 4 knob + 30 domain candidates) | 58 (30 + 28) | 47 | 4 | 6 | 1 unconfirmed cell; 20 partial + 1 unknown domain candidate | 87.9 % (cells) | service L1 30; knob L2 23 / L1 3 / L0 2 | inside the 8,516 |
| **development** | **2-R78** | **39 classes** | **806 member cells** | 806 | 0 | 48 L0 cells | **537 occurrences / 89 pairs**; 510 no-verb phrases | **50.3 %** (543/1,080) | **L1 599 / L2 207 / L0 48 / L3 0** | **1,848** (`2026-12-27b`) |
| **engine** | **2-R78** | **10 verbs** | **79 fields** | **5 implemented** | **4 partial** | **1 planned** | 1 L0 profile cell | **90.0 %** | slim 9 L1 + 1 L0; standard 10 L1; max 10 L1 (`spec-tier-design`) | **120** (`2026-12-27b`) |
| **total** | | **166** | **6,169** | | | | | | | **13,249 claims · 219 subjects** |

Coverage bases differ by landscape and are named: cells for packages and system, lexical
candidates for programs and development, verbs implemented + partial for engine. The summary is
the census claim in one place: each row carries its own residue and its own basis.

### 34.17 The runtime capability query (2-R79–2-R80)

The capability layer is queryable at the runtime, **deterministically** — no model, no embeddings,
no VM: `probes/runtime/capability.py` builds an in-memory index in 37 ms (69–122 ms once the
lexicon is loaded) from five JSON stores plus the protocol `31` curated 89, and answers the four
questions the protocol promised — *which capability* (`resolve` / `intent`), *how* (`how`), *at
which level* (`levels`), *what exists* (`list`):

```
python3 probes/runtime/capability.py resolve <id | "verb object" | "free text"> [--family F] [--json]
python3 probes/runtime/capability.py intent "<NL text>" [--top N] [--json]
python3 probes/runtime/capability.py how <capability | NL text> [--family F] [--json]
python3 probes/runtime/capability.py levels <capability | NL text> [--json]
python3 probes/runtime/capability.py list --landscape packages|system|programs|development|engine|curated
python3 probes/runtime/capability.py eval [--write]
```

`resolve` returns the id, `verb × object`, `domain`, `landscapes`, the definition, the level per
family with `level_census`, preconditions, effects, config surface, `equivalents`
(`full|partial|no_equivalent` + delta), the per-family `members` (ranked, capped at 25 with
counts), the op-matrix `details` (form, token, kind, status, confirm, key options,
non-interactive, dry-run, privilege, config, evidence) and `evidence` (store refs + claim source
ids). A curated id the census subsumed aliases to its census class and is reported in
`requested` / `aliases`.

| landscape | store | records | members (2-R80) | notes |
|---|---|---|---|---|
| packages | `CAPOP-managers.json` | 20 ops | 260 | 10 manager families; level = the highest of the family's manager cells |
| system | `CAPCENSUS-system.json` | 10 service actions + 4 knob ops + 26 candidates | 488 (90 + 164 + 234) | service cell status → L1/L0; knob cells carry the census level; candidates carry design status, no level claimed |
| programs | `CAPCENSUS-programs.json` | 53 classes | 5,148 (5,095 + 53) | `by_family` levels L1/L2; L0 negatives with reason |
| development | `CAPCENSUS-dev.json` | 39 classes | 806 | joins the programs class where the id is shared (2 classes) |
| engine | `CAPCENSUS-engine.json` | 10 verbs | profiles | slim / standard / max, `spec-tier-design` |
| curated | `curated_bridges.json` + `CAP-gaps.json` | 89 ids → 82 records | 771 (712 + 59 alpine) | per-family member + status + equivalence; levels derived (as-shipped / by-equivalent → L1, gap / no_equivalent → L0), basis stated |

**194 records** (packages 20, system 40, programs 53, development 39, engine 10, curated 82 — 40
shared with a census class, 42 curated-only), **7,473 member records**, **26 aliases**; 184 records
carry members. The system correspondence candidates carry design status, not a level. 2-R79 first
reported 195 records and 7,361 members; 2-R80 removed one duplicate record (`extended-attrs` →
`file-xattr`) and added two member overlays (+53 `print-file` family, +59 alpine curated column).

**Scoring** (one function, `_scores`; cue table and lexicon as data): an **id** resolves exactly,
then by alias, then case-folded; a **verb × object** pair resolves by exact record or a unique
verb/object (or object synonym) match; **free text** scores every record on — verb (the record's
verb in the query's canonical-verb set of 85, or a stem match, **+1.0**), object (44 canonical
objects, or stem, **+0.8**), idf-weighted definition overlap (**up to +1.2**), cue phrases (832
curated phrases over 157 capabilities: a phrase of ≥ 2 tokens +1.6, a single token +0.4, a dotted
path +0.8, capped at 2.4), a known program name (2,041 names; as the **first word** of the query
and a member of the record **+1.4**, +0.4 more with a member token, token match only +0.9,
elsewhere +0.3 — the first-word rule stops `head -n 5 file` awarding `file` to `print-file`), and
the paraphrase lexicon (**+1.4** max, below). **Abstain when the best score is < 1.7**: an unknown
capability gets silence, not a substitute (`rsync -av …` abstains because the census has no `rsync`
class); the four out-of-scope controls score 1.17 / 1.38 / 0.00 / 1.00 and all abstain.

**Evaluation** (76 cases, unchanged between the two passes: 22 authored NL phrases, 25
program-shaped queries, 25 held-out paraphrases written after the cue table was frozen, 4 abstain
controls; numbers in parentheses are the 2-R79 pass, before the 2-R80 gap fixes and lexicon):

| slice | n | hit@1 | hit@3 | abstain |
|---|---|---|---|---|
| NL (authored) | 22 | 100.0 % (100.0) | 100.0 % (100.0) | 0 % (0) |
| program-shaped | 25 | 100.0 % (100.0) | 100.0 % (100.0) | 0 % (0) |
| paraphrase (held-out Q01–Q25) | 25 | **76.0 %** (64.0) | **88.0 %** (72.0) | **12.0 %** (20.0) |
| controls (must abstain) | 4 | 4/4 abstain | | |
| **all answerable** | **72** | **91.7 %** (87.5) | **95.8 %** (90.3) | **4.2 %** (6.9) |

`how`: **90/91 = 98.9 %** top-implementation match (macOS 19/19, ubuntu 48/49; 2-R79 86/91);
end-to-end (capability hit **and** `how` right) **52/53 = 98.1 %**. A sweep of every id × the nine
families returns a row or an explicit `unknown` for all, 0 exceptions. Latency median 1.7–2.5 ms,
p90 2.3–4.1 ms (no model, no SQLite; five JSON stores). The authored 100 % is not a generalisation
claim — the cue table is written from the same census definitions the cases were phrased from; the
held-out slice is the honest measure of the structural scorer.

**`how` is the concrete invocation.** From the op matrix: `apt-get install --yes <pkg>` (the cell's
non-interactive flag inserted before the first placeholder), dry-run `apt-get install --simulate
<pkg>`, privilege, key options, level, status; ten manager families for `install-package`
(ubuntu/debian `apt-get`, fedora `dnf5`, opensuse `zypper`, arch `pacman`, nixos `nix-env`, gentoo
`emerge`, alpine `apk`, macos `brew`). From the system matrix: `systemctl restart <unit>` /
`launchctl unload <plist> && launchctl load -w <plist>` / `rc-service <svc> restart`; knob ops
return every applicable knob family for the host (ubuntu `knob-persist`: `sysctl.d` present,
`sysctl -p` partial, `options …` modprobe, `CONFIG_<SYM>=y` kconfig). For programs and development
the top implementation is the curated canonical member where the capability has one, else the
most-shared census member, with the member's sub-command token and up to five card options
(`subcommands[]` when the token matches a captured node, else top-level options ranked by label
overlap); the engine answers with `implemented_in` + evidence.

**The 2-R80 gap fixes are overlays with a source, not rewrites of the census stores** — the census
JSONs (2-R73 / 2-R75 / 2-R78) are untouched:

| gap (2-R79 §5) | fix | evidence |
|---|---|---|
| duplicate ids `socket-list` / `net-socket-list`, `extended-attrs` / `file-xattr`; ids shared across layers (`disk-free-space`, `block-device-list`, `current-user`, `date-time`, `env-vars`) | one record each with a dedupe note and an alias; 26 aliases in the map; **195 → 194 records** | curated 89 name vs system candidate id |
| `print-file` had no `cat` member (top member `df`) | member overlay: canonical `cat`, family `cat/tac/more/less/head/tail` where the snapshot ships the program (macOS has no `tac`) → 53 member records | `data/cards/<family>/<prog>` presence |
| curated 89 was an 8-family baseline (no alpine) | alpine column derived from curated member names ∩ alpine snapshot names (594 alpine cards): 59 capabilities get an alpine member (as-shipped if canonical, else by-equivalent), 23 have none | curated bridge `canonical` + `members[]` |
| curated said `sha256sum` on macOS | member corrected to `shasum` (partial, `-a 256`) | `curated_bridges` member list; census reads `shasum` on 6 families |
| system candidates had no forms | candidate class → the protocol `33` enumerator census (`SYSTEM-enumerators.json`, 452 enumerators): forms per family from `cmd`, ranked enumerable → attributable → observable → derived, non-root, class-known tool, single command; a family without an enumerator is an explicit `unknown` | enumerator id per form |
| curated-only / candidate records had no `verb × object` (lost 1.8 in the scorer) | `VERB_OBJECT` overlay: 63 records named with an existing canonical verb and object (new objects `disk-space`, `memory`, `permission`, `xattr`, `env`, `locale`, `dns`, `lines`, `clipboard`, `connectivity` …); umbrellas (`service-control`, `kernel-parameter`, `manage-package`) stay unlabelled — labelling them cost a false hit | record definition / curated name / candidate class axis |
| `how` ordering across layers | `_impl_key` leads with the implementation class (matrix or canonical curated 0, census canonical 1, census member 2, curated record 3, candidate enumerator 4); curated members always added | code + `how` eval 90/91 |

**The paraphrase lexicon is evidence, derived from the T7 `intent_example` claims, not authored
cues** (`probes/runtime/capability_lexicon.py` → `capability_lexicon.json`, 552 KB):

1. **claims** — active T7 `intent_example`: **152,056** (nl2bash 102,495 · tldr 24,071 · unixman
   14,709 · cheat-sheets 8,743 · navi-cheats 2,038), each with an NL `value` and
   `qualifiers.command` + `qualifiers.program`.
2. **program** — `qualifiers.program`, else the command head after env assignments / `sudo`-family
   wrappers, basename of the token (`/bin/grep → grep`); 1,119 have no usable head.
3. **candidates** — the index's program map (2,041 names); 17,170 name a program no capability
   lists.
4. **capability** — the sub-command token narrows candidates where a member record carries it
   (2,198); one candidate (31,773); the curated bridge canonical/member names exactly one
   capability (75,590); else idf overlap of the phrase with the record document, 1.5× margin, else
   dropped (6,957 kept; 6,749 dropped as ambiguous — `git` 1,629, `mount` 920, `cat` 615). An NL
   override lets a phrase that clearly names another candidate win (10,180 curated and 320
   sub-command resolutions corrected).
5. **curation** — the phrasing must name the capability (≥ 2 of its content tokens in the record's
   naming set): 24,181 dropped; malformed (placeholders, code characters, < 3 words, > 140 chars)
   27,342.
6. **output** — normalised, deduped on the sorted token key, capped at 40 per capability, sorted
   by count/source/text: **2,121 phrasings over 153 capabilities** (7,844 before the cap).
7. **scoring** — a token bag per capability, idf over the 153 paraphrase documents, a cosine-like
   overlap against the query tokens, weight **+1.4 max**, beside the definition overlap (+1.2).

The lexicon is worth **+4 points hit@1 and +4 hit@3 on the held-out slice** over the overlays
(overlays alone: 90.3 % / 94.4 %, paraphrase 72.0 % / 84.0 % / 16.0 % abstain, `how` 89/91; with
the lexicon 91.7 % / 95.8 %, 76.0 % / 88.0 % / 12.0 %, 90/91); the `how` fixes are overlays only.
Examples kept: `show last 5 lines in file` → `tail-lines`; `list all listening ports` →
`socket-list`; `make file.sh executable` → `change-mode`; `print free disk space in a
human-readable format` → `disk-free-space`; `search for a pattern within files` →
`regex-search-text`.

**Residue (6) and abstention.** `change-mode` (`make the wrapper script executable`, abstain 1.34),
`socket-list` (`what is listening on port 8080`, abstain 1.53, top-1 right), `memory-usage` (`how
much memory is free`, abstain 1.63, top-1 right), `compare-text` (`show the differences between two
files` → `print-file`, top-3), `regex-search-text` (`find the word TODO inside the source tree` →
`find-files`, top-3), `tail-lines` (`look at the end of a log file` → `service-logs`, top-3). All six
are vocabulary or broad-class ties within 0.4 of the threshold; no structural change is implied.
Where the layer cannot answer it abstains — five held-out paraphrases abstained rather than guess
in 2-R79, three in 2-R80.

**Limits, stated rather than papered over:**

- **The held-out set is no longer pristine.** Q01–Q25 has been looked at twice (written in 2-R79
  after the cue table was frozen; measured in 2-R80 after the lexicon). 76.0 % is an honest
  before/after figure but not an unbiased generalisation estimate; a fresh paraphrase set is
  needed for that.
- **Lexicon noise.** Attribution is by program, so a program mapped to several classes can donate a
  phrasing to the wrong one (a `knob-list` phrasing that reads like an `ls` description); the
  40-per-capability cap bounds the damage and `--stats` shows it. `git`, `mount` and `cat` lose
  their ambiguous phrasings entirely.
- **Dev `how` is census-ranked** (`run-tests --family ubuntu` tops at the `ctest
  build-and-test` option-action member): the 33 new development classes have no curated canonical.
- **Store-side gaps left alone** (not query bugs): `kernel-parameter` and `service-control` stay
  umbrellas over the knob ops and service actions; `print-file`'s 890-member census is still noisy
  (the overlay only adds the canonical family); the curated alpine column is derived here, not a
  `CAP-gaps` column; candidate forms are enumerators, not per-capability invocations
  (`schedule-list --family ubuntu` tops at `cat /etc/at.allow …`, the list enumerators are the
  alternatives).

## Annex L — The `sys` taxonomy, leaf by leaf (round 13 research)

*The leaf list behind §7.14: about 90 leaves expanding to ~150 cells, with the macOS and Linux source, fields, cost and permission for each. §7.14's shorter names are the published ids; the mapping is in L.5.*

Probes 2026-12-22. macOS 27.3 (26C62), M1 `Macmini9,1`, 16 GB; Linux in a `debian:trixie`
container (pulled, probed, removed; kernel = host). Raw: `data/sys-taxonomy-probe.json`,
`data/system_profiler-types-probe.json`. `system_profiler` timings are from the round-12 annex
`macos-prefs-and-sys-attributes.md` (V287–V289).

### L.1 Prior art

| Model | Version / date | Size | Shape that transfers |
|---|---|---|---|
| DMTF CIM Schema | **2.56.0**, 2026-01-21 (dmtf.org/standards/cim/schemas) | **1,648 class declarations** (eclipse-fennec/common.models #79, 2026-11-22) | Entity-per-class: `CIM_ComputerSystem`, `CIM_Processor`, `CIM_Memory`/`CIM_PhysicalMemory`, `CIM_StorageVolume`, `CIM_LogicalDevice`, `CIM_NetworkPort`, `CIM_ThermalZone`, `CIM_Battery`, `CIM_Chassis`, `CIM_BIOSElement`, `CIM_DiskDrive`, `CIM_TemperatureSensor`, `CIM_Fan`, `CIM_PowerSupply`. Sensors are **their own classes**, never fields on `Processor`. |
| DMTF Redfish | DSP0266 **1.25.0**, 2026-09-14 | `/schemas/v1` index fetched 2026-12-22: **7,167 JSON files, 331 unique resource schemas** | Collections under `/redfish/v1`: `Systems`, `Chassis`, `Managers`, `Storage`, `Thermal`, `Power`, `TelemetryService`, `Fabrics`; sub-collections `Systems/{id}/Processors`, `/Memory`, `/EthernetInterfaces`, `/Storage`, `/Bios`, `/SecureBoot`. One JSON schema per resource plus `@odata.id` links — the collection-and-link shape our cells need. `Thermal`/`Power` migrate to `ThermalSubsystem`/`PowerSubsystem` (release UNVERIFIED). |
| SNIA SMI-S | **1.8.0 rev 5**, 2020-03-23 (ISO/IEC 24775) | six books, ~40 profiles | CIM profiles for storage only (Array, Block Services, Disk Drive Lite, Server); no new grain. |
| SMBIOS / DMI | DSP0134 **3.10.0**, 2026-09-07 | **47 defined structures, types 0–46** (+126, 127); smbios-lib README 2026-02-13 | Typed records: 0 BIOS, 1 System, 2 Baseboard, 3 Chassis, 4 Processor, 7 Cache, 8 Port Connector, 9 Slots, 10 On Board Devices, 16 Memory Array, 17 Memory Device, 22 Portable Battery, 27 Cooling Device, 28 Temperature Probe, 39 Power Supply, 43 TPM, 45 Firmware Inventory. `dmidecode --type N|keyword` (`--list-types`; bios/system/baseboard/chassis/processor/memory/cache/connector/slot). Types 1/3/16/17 give vendor, chassis, DIMMs; serial/UUID **root-only**. |
| Windows WMI/CIM | `root\cimv2` Win32_ classes (count UNVERIFIED) | — | One flat namespace: `Win32_ComputerSystem` (manufacturer, model, TotalPhysicalMemory, UUID), `Win32_BIOS`, `Win32_BaseBoard`, `Win32_Processor`, `Win32_PhysicalMemory`, `Win32_DiskDrive`, `Win32_LogicalDisk`, `Win32_NetworkAdapter`, `Win32_VideoController`, `Win32_Battery`, `Win32_USBController`. `Win32_<Thing>` is exactly `<subdomain>.<collection>.<id>`. |

### L.2 Linux ground truth (measured in `debian:trixie`)

- `/sys/class`: `block drm graphics hwmon net tty input leds backlight firmware power_supply thermal
  pci_bus scsi_host scsi_device scsi_disk scsi_generic dmi tpm hidraw watchdog rtc`; `sound`,
  `bluetooth`, `video4linux`, `mmc_host` exist only with the driver module. `/sys/bus`: `pci usb
  scsi platform i2c spi serio hid cpu memory node nvmem acpi amba clocksource edac gpio mmc
  pci_express pnp virtio xen`. `/sys/devices/system`: `cpu memory node clocksource container edac`.
  `/proc`: `meminfo cpuinfo mdstat swaps loadavg uptime partitions mounts`; `device-tree` only on
  aarch64 (`/sys/firmware/devicetree/base`: `model`, `compatible`, `serial-number`). `/etc/os-release`.
- JSON, verified by execution: `lsblk -J` (`-J -O`; 7 ms), `lscpu -J` (7 ms; `-J -e` adds rows),
  `ip -j link|addr|neigh|route` (**`ip -j route show default` returns a JSON array, rc 0**),
  `lshw -json`, `smartctl --scan --json` (`-j` per device), `udevadm info --json=short|pretty`
  and `--export-db --json=short` (**systemd ≥ 255**, 2023-12-06), `sensors -j`,
  `fwupdmgr get-devices --json`, `nvidia-smi --query-gpu=… --format=csv,noheader` (CSV; JSON
  UNVERIFIED).
- Text only: `lsusb`/`-t`/`-v`, `lspci -mm|-nnk`, `iw`, `nmcli -t`, `ethtool <dev>` (`--json` only
  on a **subset**; base-command JSON since ethtool **6.10**, 2024-08-09; `ethtool --json` with no
  subcommand errors on 6.14), `upower -e|-d`, `dmidecode` (3.6, root), `udevadm info --export-db`
  (udev rules), `loginctl`. In a container `power_supply`/`thermal_zone`/`hwmon` are absent and
  `sensors -j` prints a plain "No sensors found!" line.

### L.3 macOS ground truth (measured on host)

- `system_profiler -listDataTypes`: **51** types, 0.16 s. Costs: Fonts 23.45 s, full 28.77 s /
  8.86 MB, AirPort 7.4 s cold, Applications 2.17 s, Extensions 0.58 s, Storage 0.49 s, most ≤ 0.26 s.
- `sysctl -a`: **1,794 keys** — `net` 624, `vm` 411, `kern` 329, `hw` 148, `vfs` 95, `security` 72,
  `debug` 57, `user` 20. `hw.memsize` 17179869184, `hw.ncpu` 8, `hw.model` `Macmini9,1`,
  `machdep.cpu.brand_string` `Apple M1`, `hw.perflevel0/1.physicalcpu` 4/4, `kern.osversion` 26C62.
  No CPU-frequency sysctl found on Apple Silicon.
- `ioreg -r -c IOPlatformExpertDevice -d 1` (0.02 s): `IOPlatformSerialNumber`,
  `IOPlatformUUID`, `model`, `target-type` (`J274`), `platform-name`. `AppleSmartBattery`
  0.018 s (zeroed on a desktop); `ioreg -a` = plist; `ioreg -l` = 4.31 MB.
- Measured: `pmset -g batt` 12 ms (AC only), `-g therm` 12 ms (empty notes), `fdesetup status`
  44 ms (Off), `csrutil status` 7 ms (enabled), `spctl --status` 7 ms (assessments enabled),
  `profiles status -type enrollment` 166 ms (DEP No, MDM No), `tmutil destinationinfo` 17 ms
  (1 local), `networksetup -listallhardwareports` 47 ms, `diskutil list -plist` 61 ms / 34.6 KB,
  `nvram -p` 6 ms / 22 vars, `scutil --get` 10 ms (HostName unset), `launchctl list` 8 ms /
  **553** rows, `pkgutil --pkgs` 24 ms / **35** packages, `ifconfig -a` 7 ms / 22 interfaces,
  `sw_vers` 10 ms. Root-only: `systemsetup -get*`, `powermetrics`, `wdutil info`,
  `socketfilterfw`. No `airport` binary (use `networksetup -getairportnetwork` / CoreWLAN —
  UNVERIFIED).

### L.4 The leaf list

Annotation `[macOS source | Linux source | cost | perm | TTL]`. TTL: **S** static/24 h, **H** 1 h,
**M** 1 min, **D** 30 s. `<id>` = natural key (disk serial/by-id, interface name, USB `bus-port` or
`vid:pid:serial` where serial is unique, PCI `domain:bus:slot.fn`). `net.*` stays owned by §14.7; `sys` keeps only the port inventory.

```
sys
├── identity                                                        S
│   ├─ hostname, model, serial, uuid, arch, chassis, vendor
│   │    [scutil --get LocalHostName; ioreg IOPlatformExpertDevice | hostnamectl; DMI 1/3; /proc/device-tree/model | 20 ms | user; serial root on Linux | S]
├── os                                                              H
│   ├─ name, version, build, kernel   [sw_vers; uname -r/-v | os-release; uname -r | 10 ms | user | H]
│   ├─ boot.time, uptime_s, boot.mode, host.id
│   │    [sysctl kern.boottime; SPSoftwareDataType boot_mode; IOPlatformUUID | /proc/stat btime; /proc/uptime; EFI dir; /etc/machine-id | 5–200 ms | user | D/S]
├── hardware                                                        S
│   ├─ cpu.model, cores {physical,logical,performance,efficiency}, cache {l1d,l2,l3}, freq_mhz
│   │    [sysctl machdep.cpu.brand_string, hw.ncpu, hw.perflevel0/1.physicalcpu, hw.l1dcachesize, hw.l2cachesize | lscpu -J; /sys/devices/system/cpu/cpu*/topology | 5–7 ms | user | S]
│   ├─ memory.total_bytes, memory.dimms.<id> {size,type,speed,vendor,part}
│   │    [hw.memsize; DIMMs: — soldered | /proc/meminfo MemTotal; DMI 17 (root) | 1–20 ms | user / root | S]
│   ├─ gpu.<id> {model,vendor,vram_bytes,cores} [SPDisplaysDataType -json | lspci -nnk; /sys/class/drm/*/device/*; nvidia-smi --query-gpu --format=csv,noheader | 0.24 s / 10–100 ms | user | S]
│   ├─ audio.<id> {name,kind} [SPAudioDataType -json | /sys/class/sound/*; aplay -l | 0.2 s | user | S]
│   ├─ board {vendor,model}, accelerator {ane} [SPHardwareDataType; — | DMI 2; /dev/nvidia* | 20 ms | user | S]
├── firmware                                                        S
│   ├─ boot.mode, secure_boot, version  [SPSoftwareDataType secure_vm/boot_mode; nvram -p | EFI dir; mokutil --sb-state; efivars (root); DMI 0 | 20 ms | user/root | S]
│   └─ tpm {present,version}  [— Secure Enclave | /sys/class/tpm/tpm0; DMI 43 | 5 ms | user | S]
├── storage                                                         M
│   ├─ disks.<id> {model,serial,size_bytes,kind,bus} [diskutil info -plist; SPStorageDataType -json | lsblk -J -O -b; /sys/block/*/device/{model,serial} | 60/7 ms | user | S]
│   ├─ disks.<id>.smart {ok,temp_c,power_on_h} [smartctl -j (root); internal APFS → unknown | smartctl --scan --json; -j | 0.5–2 s | root | H]
│   ├─ volumes.<id> {name,size,free_bytes,fs,uuid,encrypted} [diskutil list -plist; df -kP | lsblk -J (FSTYPE,UUID); df -Pk | 60/7 ms | user | M]
│   ├─ mounts.<id> {source,target,fs,options}, pools  [df -kP; diskutil apfs list -plist | /proc/mounts; findmnt -J; zpool list (text; -j UNVERIFIED) | 5–50 ms | user | M/H]
├── devices                                                         S + hotplug watcher
│   ├─ usb.<id> {name,vid_pid,serial,speed,class} [SPUSBDataType -json (empty on this mini); ioreg -rc IOUSBHostDevice | /sys/bus/usb/devices/*; lsusb | 0.2 s / 5 ms | user | S]
│   ├─ pci.<id> {vendor,device,class,driver} [SPPCIDataType -json; ioreg -rc IOPCIDevice | lspci -mm|-nnk; /sys/bus/pci/devices/* | 0.1 s / 10 ms | user | S]
│   ├─ bluetooth.<id> {name,address,connected} [SPBluetoothDataType -json | /sys/class/bluetooth/*; bluetoothctl devices | 0.1 s | user | S]
│   ├─ input.<id> {kind,name} [ioreg -rc IOHIDDevice | /sys/class/input; /proc/bus/input/devices | 10 ms | user | S]
│   ├─ cameras.<id>  [SPCameraDataType -json | /sys/class/video4linux/*; v4l2-ctl --list-devices | 0.2 s | user | S]
│   ├─ printers.<id> {name,state} [SPPrintersDataType -json; lpstat -p | lpstat -p; cups printers.conf (root) | 0.2 s | user | S]
│   └─ thunderbolt.<id>  [SPThunderboltDataType -json | /sys/bus/thunderbolt/devices | 0.9 s / 5 ms | user | S]
├── net.ports.<id> {hardware_port,mac,device} [networksetup -listallhardwareports; ifconfig -a | /sys/class/net/*/{address,type,operstate}; ethtool <dev> | 47/5 ms | user | S]   # addresses/routes/wifi/DNS → net.* §14.7
├── displays.<id> {name,resolution,refresh_hz,scale,vendor,builtin,main} [SPDisplaysDataType -json | /sys/class/drm/card*-*/{status,modes,edid}; xrandr (X), wlr-randr (Wayland) | 0.24 s / 10 ms | user | H]
├── power                                                           D
│   ├─ source, battery {percent,state,time_to_empty_min,cycles,capacity_pct} [pmset -g batt; ioreg AppleSmartBattery | /sys/class/power_supply/BAT*/{capacity,status,cycle_count,energy_full*,time_to_empty_now}; upower -d | 12–15 ms / 5 ms | user | D]
│   ├─ settings {sleep_s,display_sleep_s,lowpowermode} [pmset -g custom | logind; /etc/systemd/sleep.conf (mostly unknown) | 12 ms | user | H]
│   └─ thermals {pressure, zones.<id>.{name,temp_c,critical_c}} [notifyutil -g com.apple.system.thermalpressurelevel; pmset -g therm; powermetrics (root) | /sys/class/thermal/thermal_zone*/{type,temp}; /sys/class/hwmon/*/temp*_input; sensors -j | 12/5 ms | user (root mac) | D]
├── locale                                                          H
│   ├─ language, region, keyboard [defaults read -g AppleLocale AppleLanguages; SPInternationalDataType -json | locale; localectl; /etc/default/keyboard | 20 ms | user | H]
│   └─ time {tz,ntp} [readlink /etc/localtime; systemsetup -gettimezone (root) | timedatectl | 10 ms | user | H]
├── users                                                           H
│   └─ current, sessions {count,list} [id -un; who | logname; who; loginctl list-sessions | 10 ms | user | M]
├── security                                                        S
│   ├─ sip, gatekeeper  [csrutil status; spctl --status | — n/a | 7 ms | user | S]
│   ├─ firewall, disk_encryption  [/usr/libexec/ApplicationFirewall/socketfilterfw --getglobalstate (user read/root write); fdesetup status | ufw status; nft -j; lsblk -J type crypt; cryptsetup status | 10–50 ms | user/root | S]
│   └─ mdm {enrolled,dep} [profiles status -type enrollment | — n/a | 166 ms | user | S]
└── software                                                        H
    ├─ extensions.<id> {version,path} [SPExtensionsDataType -json; kmutil showloaded | lsmod; modinfo; /sys/module | 0.58 s / 5 ms | user | H]
    ├─ packages {count,name.version}, apps.<id> {version} [pkgutil --pkgs (35); SPApplicationsDataType -json (2.17 s, 374) | dpkg-query -W / rpm -qa; flatpak/snap | 25 ms–2.2 s | user | H]
    ├─ services {count} [launchctl list (553) | systemctl list-units --type=service | 8 ms | user | H]
    └─ fonts {count,families} [SPFontsDataType -json 23.45 s (2,537) background only; CoreText for count | fc-list | 23 s / 1 s | user | S]
```

**No cross-platform equivalent** (cell exists, one side is `unknown` with reason): macOS-only
`sip`, `gatekeeper`, `mdm`; Linux-only `hardware.board`, `memory.dimms.*`, `cpu.freq_mhz`,
`secure_boot.efi`, `tpm`, unprivileged serial/UUID; `identity.vendor` is a constant on macOS.
macOS lacks DIMMs, frequency and TPM; Linux lacks SIP/Gatekeeper/MDM and often any thermal zone.

### L.5 Depth and naming

- **Size**: ~90 leaves, ~150 cells once collections expand (`disks`, `volumes`, `usb`, `pci`,
  `displays`, `gpu`, `net.ports`); ceiling **200 cells**. Beyond that it is an inventory dump;
  `sys.capabilities` compresses the union.
- **Grouping** by object: `sys.hardware.cpu.freq_mhz`, not `sys.cpu.freq_mhz` — the parent is the
  thing, the child its attribute; a node is never both. `hardware` = static capability, `power` =
  live state, `software` = installed code, `security` = posture, `devices` = buses, `net` = ports.
- **Naming**: collections plural, leaves singular; natural-key ids in the path, never indices;
  unit suffixes (`size_bytes`, `freq_mhz`, `temp_c`, `uptime_s`, `percent`); closed lowercase enum
  tokens (`ac`, `battery`, `unknown`); no vendor words (`gpu`, not `metal`).

### L.6 Sources and JSON availability

| Source | Platform | JSON? | Cost · perm |
|---|---|---|---|
| `system_profiler <Type> -json`; `diskutil … -plist` | mac | **JSON / plist** | 0.1–23.5 s · user |
| `ioreg -r -c <class> -d 1` / `-a` | mac | text / **plist** | 0.02 s · user |
| `sysctl -n`, `scutil --get`, `pmset -g`, `nvram -p`, `sw_vers`, `uname`, `df -kP` | mac | text | 5–20 ms · user |
| `fdesetup`, `csrutil`, `spctl`, `profiles`, `tmutil`, `pkgutil`, `launchctl`, `networksetup` | mac | text | 7–170 ms · user |
| `systemsetup -get*`, `powermetrics`, `wdutil`, `socketfilterfw` | mac | text | — · root |
| sysfs (`/sys/class|bus|devices`), `/proc/*`, `os-release` | linux | text, one value/file | < 5 ms · user (some root) |
| `lsblk -J`, `lscpu -J`, `findmnt -J`, `ip -j link|addr|neigh|route` | linux | **JSON** (route verified) | 5–7 ms · user |
| `udevadm info --json=short`, `--export-db --json=` | linux | **JSON**, systemd ≥ 255 | 10–50 ms · user |
| `lshw -json`, `sensors -j`, `fwupdmgr get-devices --json` | linux | **JSON** | 0.1–1 s · user |
| `smartctl --scan --json`, `-j` | linux | **JSON** | 0.5–2 s · root |
| `nvidia-smi --query-gpu --format=csv,noheader` | linux | CSV (JSON UNVERIFIED) | 0.2 s · user |
| `lsusb`, `lspci -mm|-nnk`, `iw`, `nmcli -t`, `ethtool` | linux | text; ethtool `--json` subset (base ≥ 6.10) | 10 ms · user |
| `upower -e|-d`, `dmidecode` | linux | text | 20 ms · user / root |

### L.7 Static vs dynamic; crates

- **Initial population (S)**: `identity.*`, `os.*` (version, build, host.id), `hardware.*`,
  `firmware.*`, `security.*`, `locale.*`, `software.packages/extensions/fonts`, `devices`
  inventory, `storage.disks` identity, `net.ports`. Read once at init; re-read on an install/dock.
- **Watcher (dynamic)**: `power.*` (30 s poll or IOKit power-source notification),
  `storage.mounts`/`volumes.free_bytes` (DiskArbitration; udev + `/proc/mounts` on Linux),
  `devices.usb|bluetooth|thunderbolt` (IOKit notification; udev netlink `monitor`),
  `displays.*` (reconfigure), `net.*` §14.7, `os.uptime` (computed on read). Each dynamic leaf is
  an event or a short poll; a read returns cache + age (`@stale`).
- **Crates (crates.io API, 2026-12-22)**: `sysinfo` **0.40.5** (2026-11-30) — cpu, memory, disks,
  networks, component temperatures; covers `hardware.cpu/memory`, not a facts collector.
  `starship-battery` **0.12.0** (2026-12-19) — batteries. `iokit` **0.7.0** (2026-12-10) — IOKit
  bindings. `nvml-wrapper` **0.13.0** (2026-08-31) — NVIDIA. `procfs` **0.18.0** (2025-08-30) —
  `/proc`. `udev` **0.9.3** (2025-01-23) — libudev. `psutil` **5.4.0** (2025-07-25) — process
  overview. `pci` **0.0.1** (2015) is an abandoned placeholder and `usb` **0.3.0** (2025-03-02)
  constants only → PCI/USB needs `ioreg`/sysfs or `lspci`/`lsusb`. **No crate**: fonts, printers,
  cameras, extensions, displays, locale, SIP/Gatekeeper/FileVault, services, packages — subprocess
  + parser.

### L.8 Rules for unification

1. One cell id, one shape on both platforms; `<id>` is a natural key, never an index.
2. Missing source → `unknown` with a reason token (`no-tpm`, `root-required`, `soldered`), never 0,
   never omitted. `sys.*` is read-only.
3. Collection members share one field set across platforms; extras live in the `@extra` facet (not a `vendor` sub-record).
4. Cost is declared per source (trivial < 50 ms, cheap < 1 s, slow > 1 s); slow sources (Fonts
   23 s, Applications 2.2 s) are background-only and cached.
5. Prefer `-j`/`-J`/`--json`; otherwise parse one command's stable text, never localized headers.
6. `net.*` (§14.7) owns addresses/routes/wifi; `sys.net.ports` is inventory only. `sys.capabilities`
   is derived, not sourced.

**Mapping to spec §7's published tree.** The names above are the research form; where v2.0 §7
publishes a shorter path, §7 wins: `sys.hardware.cpu|memory|gpu|audio` → `sys.cpu`, `sys.memory`,
`sys.gpu`, `sys.audio`; `sys.identity.{hostname,model,serial,uuid,chassis}` →
`sys.hostname`, `sys.model`, `sys.serial`, `sys.uuid`, `sys.chassis`; `sys.firmware.*` →
`sys.firmware`; `sys.power.thermals` → `sys.thermals`; `sys.software.fonts` → `sys.fonts`;
`sys.locale.time` → `sys.locale.tz`; `sys.net.ports` → `sys.net.hardware_ports` (listening sockets
are `net.listeners`); `sys.displays`, `sys.users`, `sys.security`, `sys.software`,
`sys.capabilities` unchanged; extras always in `@extra`.


---

## Annex U — Rounds 23–24: knowledge root, capability accounting, the system landscape (v3.7)

*Source: the protocol set `3-implementation/25`–`34` (configuration state, lingual vendor,
documentation corpus, knowledge root, routines, artifacts, capability normalization, VM snapshot
pipeline, system-surface exhaustiveness, capability accounting); the reports `2-R39`…`2-R76`
(`2-R45` corpus, `2-R47` embeddings, `2-R62`–`2-R65` landscapes and surface probe, `2-R66a`–`2-R66d`
T7 adapters, `2-R67`–`2-R71` lingual gate and produce, `2-R72` distillation survey, `2-R73`–`2-R75`
capability accounting and census, `2-R76` capture-failure scrub); evidence under
`2-research/data/program-surface/` (`ADAPT-t7-*`, `CAPOP-managers.json`, `CAPCENSUS-*`,
`SYSTEM-*`, `CLAIMS-*`), the ledger `data/claims/` and the licence ledger
`data/sources/LICENCES.json`. This annex records what the fold changed and the measured numbers
behind it; the clauses are in §7.15, §10, §25.9, §32.4, §32.6, §32.12, §33 and §34.*

### U.1 Ids minted here

| Kind | Ids | Subject |
|---|---|---|
| Decisions | **D197–D215** | the ledger as the root, subject classes, tiers, authority matrix, admission and licence ledger, T7 adapters, the doc corpus, the state planes, lingual vendor and gate v1.2, the context plan, verify-before-produce, the produce model, capability as function, the level facet, `subcommands[]`, the 51-class surface, the data-store naming, the VM pipeline, the adopted hooks, capture failure as a record |
| Requirements | **R313–R342** | the same areas as testable requirements (Annex B) |
| Non-functional | **NFR86–NFR93** | ledger validation and parity, ledger scale, produce cost, gate quality, census closure, surface-proof failure, VM verify |
| Open questions | **Q103–Q110** | `proposed` subject lifecycle, conflict query, T7 text verbatim vs pointer, claim-id granularity, ledger scaling, doc-page context plan, EXIT STATUS parsing, the distillation corpus's rows |

| ID | Requirement |
|---|---|
| NFR86 | Whole-ledger validation: 0 schema errors, `claim_id` recomputed on every claim, every anchor sha-ok, 0 orphan claims; a re-run adds 0 (idempotent) |
| NFR87 | Parity: every record of every store reconstructs from its claims with 0 mismatches (26,463 cards, 174,961 docs, 3,210 services, 7,801 `/etc` entries, 3,874 packages, 712 capability pairs, 89 capabilities) |
| NFR88 | Scale: 2,612,947 claims in ≈ 5 GB JSONL plus a 1.72 GB rebuildable SQLite index; a query by subject/predicate/tier/source reads through the index, never by scanning a file |
| NFR89 | Produce cost: 4B cards at 106.4 s/card (3,539 cards ≈ 104.6 h); a re-produce is a day-scale job, so the design is verified on the holdout before any long produce (D206) |
| NFR90 | Gate quality: support floor 0.80 mean over sentences ≥ 0.6, 0 invented terms (G-L3), literal support (G-L7); the short-anchor rule of v1.2 only where the anchor is < 200 words |
| NFR91 | Census closure: a capability landscape is claimed only when its universe, designed set, covered cells, residue, negatives, level census and field completeness are produced by code from the store |
| NFR92 | Surface proof: the probe fails the build if any class lacks a universe census, a coverage diff, its negative claims or a declared mode |
| NFR93 | VM verify: non-empty floors, superset of the container snapshot, structural checks, spot re-read, root-only fields marked, leak check; any failure fails the build |

### U.2 Amendments in this edition

| Where | Amendment |
|---|---|
| Header | Edition 3.7 line, Version 3.7, Date, Derived from; Contents gains §33, §34 and Annex U; the annexes opener names them |
| §1.11 | the reviewed / not-yet-reviewed paragraph names §33–§34 as new and unreviewed |
| §1 (change table) | `### What changed in v3.7 (rounds 23–24)` after §1.11 |
| §7.15 | new: the stores, the ledger, and how a view is read (the landscape naming, primary vs derived, the same snapshot layout across the container → VM move) |
| §10 (end) | v3.7 block: configuration state is three planes over eight layers, deviation, the L3 tie |
| §25.9 | new: unit text C0/O2/D2/E0/K0, the embedding tiers, the adopted hooks P1–P9 and the rejections |
| §32.4 | the Subcommands row points at the card envelope (§34.10) |
| §32.6 | v3.7 block: `subcommands[]` as the schema v1.2 envelope, 8,381 nodes, `pending` provenance |
| §32.11 | v3.7 pointer paragraph: the measured-by-rounds-23–24 headline with the Annex U pointer |
| §32.12 | new: lingual vendoring — kinds, gate versions v1/v1.1/v1.2, the context plan §4b, the field inventory §4c, textual sectioning §4d, the verification suite, the produce numbers |
| §33 | new chapter: the knowledge root — subjects, claims, sources, tiers, authority, admission, licence ledger, the T7 adapters, the doc corpus, capture failure, views |
| §34 | new chapter: capability accounting and the system landscape — capability record, levels L0–L3, state planes, derivation, census, landscapes, the 51-class surface, VM pipeline, sub-command cards, routines and artifacts |
| Annex B | R313–R342 appended after R312 |
| Annex C | NFR86–NFR93 appended after NFR69 (following the v3.6 pattern: NFR82–NFR85 stay in Annex T) |
| Annex E | D197–D215 appended after D196 |
| Annex F | Q103–Q110 appended after Q102 |
| Annex U | this record |

### U.3 The claim ledger and the T7 layer (measured)

`2-R63` built the ledger: **1,712,441 claims, 135,655 subjects, 8 sources, 5.30 GB** (T1 1,674,504
· T2 3,210 · T3 15,664 · T4 10,992 · T5 8,071), parity record-for-record, validation clean on all
claims (not a sample), idempotent (`claim_id` = sha256(subject, predicate, value_hash,
source_hash)), 201,464 anchor files sha-ok. `2-R76` reset and re-migrated it after the capture-failure
scrub: **2,612,947 claims**, 0 errors, 214,363 anchors sha-ok, parity 100 %, idempotent; active
2,549,054, proposed 59,435, conflict 4,458.

The T7 adapters (`2-R66a`–`2-R66d`) are 17 sources and **797,940 claims** — tldr 59,454, homebrew
64,421, nix 93,532, ubuntu-cnf 4,007, carapace 42,268, fig 20,161, debian-contents 71,970,
ubuntu-contents 87,211, arch-files 16,311, appstream-dep11 4,284, sysctl-db 2,539, kconfig-db 68,297,
udev-modules 7,131, nl2bash 205,030, cheat-sheets 17,816, navi-cheats 4,090, unixman 29,418 — with
the licence ledger at 17 rows. Measured properties: 0 conflicts on descriptive predicates; 162
proposed subjects; every source 0 validation errors and re-run adds 0; unmapped records counted in
each source's `_unmapped.jsonl`. Corrections found while ingesting: cheat/cheatsheets is CC0-1.0
(not MIT), UnixMan's release is tokenised and states no licence (`licence_status: unstated`,
`command_form: tokenized`), tldr translations were not ingested.

Findings recorded about the stores, not fixed here: the F1-era label map matches the VM cards on
940/1,359 entries (415 description-derived and 4 same-program-consensus entries match no current
label → 419 proposed claims); the doc manifest over-counts files (gentoo 3 pages lost to APFS case
collisions, fedora development 2 unlisted files and 2 case collisions); 15 macOS/debian services and
415 packages share an id across two families (both claims kept with family/manager qualifiers);
33 services list an uncaptured unit file; only 5 of 89 curated capabilities carry a note.

### U.4 The documentation corpus

`2-R45`: 46,548 doc records (38,905 as shipped + 7,643 fetched dev/POSIX pages), 6,387 program /
9,209 system / 30,952 development, 40,248 unattached to any card. In the ledger: `docs` 72,739 +
`docs-development` 102,222 = 174,961 records, 348,400 + 479,212 claims. Section → level map: 1/1m/1p
program, 2/3/3p/3pm development, 4/5/7/8 system, 6 deferred. The `documents` claim joins a page to
its program (18,670 claims over 18,669 program subjects; one derived claim kept for a page whose
program has no card).

### U.5 Lingual gate, context plan, produce

`2-R67` calibrated the gate and split `ling-gate-v1` (document-anchored) from v1.1 (span-anchored:
stemmed scorer below 200 words, one leading adverb). `2-R69` set v1.2 for spans: short-anchor
leniency (`min(1.0, matched/(n_content − 1))` for ≥ 3 content tokens), the evidence vocabulary,
P4 aspects where the anchor carries them, G-L6 tightened; prompts v2 for knob/env/cfg; block anchors
for env/config. Re-pilot: system_knob 4B 31/60 (51.7 %), config_path 11/20 (55 %), env_var 5/20
(25 %, 0/7 without an ENVIRONMENT block).

`2-R68` pilot (170 records, v1.1): 2B 14/170 (8.2 %), 4B 32/170 (18.8 %), ultra 1/10; cards 4B
9/30 → 18/30 (60.0 %) after a sentence-boundary cut, ultra 3/3 after cut (nothing ultra buys); the
option texts not worth producing. `2-R70`: the ultra card driver at 106.4 s/card, 3,539 eligible
cards ≈ 104.6 h, 9/10 pass with one extractive fallback and one above-cap cut; raising the context
16,384 → 32,768 buys nothing.

`2-R71` added the design (protocol 26 §16): §4b `ctxplan-v1` for 17 kinds (main block plus named
additional blocks with roles, feed, budget, rule), §4c mappable-field inventory, §4d textual
sectioning with on-demand auxiliaries, `lingual/context.py`, prompts v3, and the verification suite
`LINGUAL-cases-v2` (599 cases, 420 dev / 179 holdout). Holdout pilot old vs plan: env_var 4B
36.7 → 53.3 %, option 2B 17.9 → 32.1 % (adopt plan); config 4B 60 → 26.7 %, knob 51.7 → 48.3 %
(keep main-only); card ultra 15/20 → 13/20 (keep the flat 12,000-character window).

### U.6 Capability accounting and the system landscape

`2-R73` built the package-manager operation matrix — 20 operations × 10 manager families = 200 cells
(129 present / 49 partial / 22 absent / 8 unconfirmed), 2,288/2,800 field slots, 1,532 claims in
`capability-ops` (T5), residue 8 unconfirmed + 8 unresolved option candidates — and drafted
protocol `34` (capability records, L0–L3). `2-R74` built the sub-command cards: schema v1.2
(`subcommands[]`), 8,381 nodes on 716 of the 26,463 cards, 65,371 options, 6,855 rc-0 captures,
4,775 `short`s, 5,113 with ≥ 1 option; ledger 79,288 claims on 5,498 subjects; both stores rebuilt,
0 validation errors. `2-R75` built two more landscapes: programs — 53 verb×object classes (26 reuse
the curated 89, 27 new, 5 merge notes), 16,881 candidates, **10,135 mapped (60.0 %)**, 5,094 member
records over 1,792 programs, 9 families, L1 4,020 / L2 1,074 / L0 19, residue 6,746 occurrences /
382 pairs, 8,231 claims — and system — service actions 10 × 3 = 30 cells (22 / 3 / 4 / 1), knob
operations 4 × 7 = 28 cells (25 / 1 / 2; L2 23, L1 3, L0 2), 8 correspondence domains from 30
candidates (9 / 20 / 1), 283 claims; development (16 verbs) and engine (9 verbs) are plans.
`2-R76` scrubbed 4,381 contaminated cards, which moved the census to no-verb 8,500 and mapped
10,136.

`2-R64` produced the system taxonomy: **51 classes in 20 groups**, **452 enumerators** (89
root-gated, 57 conditional), 1,913 enumerator-family pairs, modes per group (systemd 30 enumerable
/ 14 attributable / 5 absent / 1 derived / 1 observable; macOS 39 / 5 / 5 / 1 / 1), 50 of 51 classes
with a documentation page (the one without: `policy.posture`). `2-R65a`–`2-R65c` ran the probe:
357 class records, 304 with capture, 220 universes, 1,416/1,967 pairs, 26.0 MB / 593,047 rows, 662
residue (109 gaps, 553 checked-absent negatives), 844 negative claims, 4,631 surface claims. `2-R52`
–`2-R62` built the nine VM snapshots (eight baselines + Alpine) and the cutover audit that retires
the containers.

### U.7 Rejected, deferred, or planned — with reasons

- **Deferred by design**: the development (16 verbs) and engine (9 verbs) capability landscapes; the
  20 partial correspondence domains; L4 "modified" as a capability level (L0–L3 is the stated set);
  L3 for the program landscape (no observed-config pass yet); the 61 manager tools as individual
  rows (the matrix is per family, 10); exit-status semantics (curated T5 — 1 of 24 manager pages
  mentions it, in prose); the package repo universes (376,861 packages) in the ledger.
- **Not produced**: vendored option descriptions (measured no gain at 2B, 4B 30 %); a re-produce
  before the holdout verification; a semantic chunker, chunk-level KV caching, GraphRAG summaries
  for fact lookup, a hybrid dense+TF-IDF index, an online reranker, a same-family judge — each with
  its source in §25.9 and `2-R72` §7.
- **Not a card field**: T7 metadata (claims on existing subjects only); a capability (a record and
  claims, not a card field); the state planes (a store, not a card field).
- **Open** (Annex F): Q103–Q110, and the ledger's own three: `proposed` lifecycle, conflict query,
  claim-id granularity.

### U.8 Errata in v3.6 corrected here

1. §32.4 called `subcommands[]` "recursive `ProgramSpec` nodes": the card field is an envelope of
   captured sub-command nodes with `name`, `short`, `options[]`, `depth`, `parent`, `source`,
   `confirmed`, `has_help`, `provenance` (schema v1.2, §34.10); the recursion is in the capture
   tree, bounded, and stored per node.
2. §32.6 said a program that prints its subcommands only on a TTY is recorded `subcommands:
   unknown`: the record is `subcommands: []` with a `pending` provenance — never null, never
   `unknown`, never guessed.
3. §32.11's "Subcommand depth is bounded at 3": the harness walks to depth 3, the stored captures
   and cards are depth 1–2 (8,381 nodes). The bound is the harness's; the stored depth is 2.
4. R308/§32.11's semantic surface ("bge-small int8 ONNX, TF-IDF fallback") is under-specified: the
   unit text is fixed per kind (C0/O2/D2/E0/K0), the tiers are LIGHT bge-small and STANDARD
   Qwen3-Embedding-0.6B, and bge-reranker-v2-m3 is measured too slow for query time (§25.9).
5. The 2-R75 program census counted verb phrases from 4,381 cards whose synopsis, description and
   usage was a capture-failure message; after the scrub the no-verb phrases fall 12,886 → 8,500
   and mapped rises 10,135 → 10,136. Counts derived from those cards are withdrawn.
6. The store names used in the protocols before the VM rounds (`data/operating-system/`,
   `cards-dev/`, `docs-dev/`) are retired: `data/programs/`, `data/development/`,
   `data/cards-development/`, `data/docs-development/` (§7.15).
7. The v0.1 gate wording ("support ≥ 0.80 / 0 invented / literal support") is incomplete for spans:
   v1.1 adds the stemmed scorer below 200 words, v1.2 the short-anchor leniency and the evidence
   vocabulary; a `system_knob` asset must declare `fields.layer` and `fields.volatility` (the 2-R44
   pilot assets fail G-L4 for not declaring them).
8. The expectation that vendored option text would carry the option kinds is measured false at 2B
   (0 fixes / 0 regressions): the produce is spent on card descriptions and system knobs.

### U.9 What remains unmeasured

The produce at scale (3,539 cards at 106.4 s each has not been run to completion; the holdout
verification of §4b–§4d is 599 cases, not the full corpus); a gate calibration on 200 assets with a
human ceiling; L3 for the program landscape; the 109 surface-probe gaps and the
662-entry residue by cause; the engine and development capability landscapes; the ledger's scaling
at the 94k-option estimate (Q107).

---

## Annex V — Capability census and runtime query (v3.7.1, 2-R78–2-R80)

*Source: the reports `2-R78` (the development and engine censuses, the five-domain summary),
`2-R79` (the runtime capability query) and `2-R80` (gap fixes and the paraphrase lexicon); the
evidence `2-research/data/program-surface/CAPCENSUS-dev.json`, `CAPCENSUS-engine.json`,
`CAPCENSUS-report-2R78.json`, `RUNTIME-capability-summary.json`, `RUNTIME-capability-results.jsonl`;
the code `probes/capabilities/capcensus_dev_src.py`, `capcensus_dev.py`, `capcensus_engine.py`,
`claims/migrate_capcensus2.py`, `probes/runtime/capability.py`, `capability_cases.py`,
`capability_eval.py`, `capability_lexicon.py` / `capability_lexicon.json`; the claims
`capability-census/2026-12-27b`. This annex records what the patch changed and the measured
numbers behind it; the clauses are §33.8, §34.7, §34.13 and §34.14–§34.17.*

### V.1 Ids minted here

None. The rounds measured and corrected; they decided nothing new — no `D`, `R`, `NFR` or `Q` row
is added and no earlier row is superseded.

### V.2 Amendments in this edition

| Where | Amendment |
|---|---|
| Header | Edition 3.7.1 line, Version 3.7.1, Date, Derived from; the annexes range A–V and the annexes opener name Annex V |
| §1.11 | the not-yet-reviewed sentence names §34.14–§34.17 as new in v3.7.1 |
| §1 (change table) | `### What changed in v3.7.1 (patch edition, 2-R78–2-R80)` replaces the v3.7 change table, which stays in `codex-engine-spec-v3.7.md` |
| §33.8 | the ledger after the `capability-census/2026-12-27b` release: 2,614,915 claims, 214,365 anchors, 219 capability subjects, 13,249 capability claims |
| §34 (brief) | *Basis* gains `2-R78`–`2-R80`; *Implementation* gains the runtime query; *Edges* replaces the plan rows with the census and query caveats |
| §34.7 | the development and engine rows: `planned` → `built`, with the measured numbers; the closing paragraph no longer calls them domains with a plan |
| §34.13 | heading widened; new rows for the development census, the engine landscape, the five-domain total, the runtime query and the lexicon; the ledger row corrected |
| §34.14 | new: the development landscape — universe, candidates, classes, coverage, residue, negatives, levels, method, the four pair collisions, what it does not claim |
| §34.15 | new: the engine landscape — the 10 verbs with probed status, 79 fields, the profile levels (`spec-tier-design`) |
| §34.16 | new: the census summary across packages / programs / system / development / engine |
| §34.17 | new: the runtime capability query — interface, index composition, scoring, the 76-case eval, `how`, the 2-R80 gap fixes, the lexicon builder, residue and abstention, limits |
| Annex V | this record |

### V.3 Errata in v3.7 corrected here

1. **§34.7 called development and engine `planned`** (16 dev verbs, 9 engine verbs): both have a
   census (`2-R78`) — development **39 classes** and **806 member cells**; engine **10 verbs**. The
   2-R75 plan under-counted the built surface: `claims/cli.py` exposes 4 verbs and
   `probes/graph/query.py` 11 query forms, so the engine reads **5 implemented / 4 partial / 1
   planned**, plus `append-claim`, a verb the plan did not list.
2. **The chapter brief's edge "the 16 development and 9 engine verbs are plans"** is withdrawn:
   39 development toolchain classes and 10 engine verbs, both built; the "9 engine verbs" count of
   the plan is replaced by 10.
3. **Ledger total and capability claims.** v3.7 quoted 2,612,947 claims and 8,514 capability-census
   claims; after `capability-census/2026-12-27b` the ledger is **2,614,915 claims, 0 errors,
   214,365 anchors sha-ok** and `capability-census` **10,484** (programs + system 8,516,
   development 1,848, engine 120); capability claims on capability subjects **11,281 → 13,249**,
   subjects **176 → 219**. The **17 T7 adapters and 797,940 T7 claims stand** unchanged; NFR88's
   2,612,947 is the figure at the v3.7 cut and is kept as the requirement's baseline.
4. **The query index is 194 records / 7,473 members, not 195 / 7,361.** 2-R79's first pass
   reported 195 records, 7,361 members and 25 aliases; 2-R80 deduped `extended-attrs` into
   `file-xattr` (195 → 194), added the `print-file` member family (+53) and the alpine curated
   column (+59), for 7,473 members and 26 aliases.
5. **Engine field completeness** is 79 fields over 10 verbs (`implemented_in` 9/10); the profile
   levels are a design-level reading of §26.8 / Annex I.6 (`confirm: spec-tier-design`), not
   measured runtime facts — the engine runtime is not built.
6. **The five-domain totals are computed, not retyped**: `claims/migrate_capcensus2.py` writes
   them into `CAPCENSUS-report-2R78.json` `summary[]` (166 capabilities or verbs; 6,169 cells;
   13,249 claims on 219 subjects).

7. **The programs row in §34.7 and §34.13 still carried the pre-scrub figures** (10,135 mapped,
   5,094 members, L1 4,020, residue 6,746) although v3.7's own §U.8 recorded the scrub; both now
   read post-scrub — **10,136 mapped (60.0 %), 5,095 member records, L1 4,021 / L2 1,074 / L0 19,
   residue 6,745** — and agree with the §34.16 summary. R331 in Annex B and the Annex U text keep
   the figures as recorded at the v3.7 cut.

### V.4 What remains open

- A fresh paraphrase set (vocabulary not in the lexicon) for an unbiased generalisation number —
  the held-out Q01–Q25 has been looked at twice. Lexicon v2 (phrase-level retrieval, sub-command-
  aware attribution for `git` / `mount` / `cat`).
- A language-toolchain dev frame (Rust, Go, Node, Python test stack, linters) and a Linux publisher
  tool — capture tasks, not census results.
- Store-side: an `alias_of` rule for system candidates against curated ids; the curated alpine
  column and the macOS `shasum` correction promoted into the protocol `31` layer; a member prune
  for `print-file`; the engine's `route-task` (§26.8) built and the intent → routine resolver
  (protocol 31 §7); routine binding (`has_routine`, protocol 29 §8) and L3 evaluation on the dev
  VM snapshots.
