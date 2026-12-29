# Requirements register

Derived from the eight-turn conversation (`../00-source/codex-ai-specification.transcript.md`) and
analysed in `turn-by-turn-analysis.md`. IDs are stable; the specification
(`../codex-engine-spec-v0.1.md`) cites them and its §20 maps them back.

Status values:
- **user** — asserted or chosen by the user in the transcript; binding unless he changes his mind.
- **adopted** — proposed by the assistant, not objected to, carried into the design; reversible at
  review.
- **spec** — added by this specification as a consequence, a gap fill, or a safety requirement;
  not present in the transcript.

Priority: **P0** = without it the product is not the thing described; **P1** = first usable release;
**P2** = after the loop closes. Priority is the spec's proposal, not the user's; the user's own
priority signals are quoted where they drove the ranking.

---

## Goals

| ID | Goal | Source |
|---|---|---|
| G1 | One addressable, typed, live model of the local machine's state (env, fs, bins, configs, shells, packages, routines) | T2, T3 |
| G2 | Let an AI agent resolve, recall and mutate that state in one deterministic step instead of a trial-and-error search loop | T5 ("the most important aspect") |
| G3 | Give the human the same surface interactively: REPL/TUI, completion, suggestions, inspection | T5, T6 |
| G4 | Mutate real config files surgically and reversibly — block-level, comment-preserving, atomic, with shallow history | T3, T4 |
| G5 | Linguistic + lexical + fuzzy discovery over the graph that is as good as the state of the art, locally | T6 ("no compromises") |
| G6 | Near zero-cost extensibility: new binary, format, package manager or shell becomes addressable without writing bindings | T4 |
| G7 | macOS and Linux, multi-arch, multi-endpoint (several shells, several package managers) with defaults resolved per machine | T5, T6 |
| G8 | Per-user and per-agent consolidation of "all the pathways and configurations and setups", still grounded to the actual setup | T5 |

## Non-goals

| ID | Non-goal | Why |
|---|---|---|
| NG1 | Kernel module, FUSE filesystem, or anything requiring a kernel extension — **for now** | T2 says "in systems level sense"; a userspace process reading the same sources is what he described. Amended C1: non-goal but *not a closed door* — the resolver and change-source seams stay open (D28) |
| NG2 | Package manager or installer | T6: leverage brew/apt/nix, do not replace them. Amended C2: a *declared default target set* (any system + nix) exists, with capability-detected fallbacks |
| NG3 | A POSIX-complete shell replacement — **reversed C3** | C3: a general scripting language is first-class, as are scripts/functions/evaluated expressions; only POSIX compliance is out. See §10, R31, D23 |
| NG4 | Cloud service, telemetry, remote index | NFR7; the corpus is local config |
| NG5 | Running a large (multi-GB) model at runtime | T7 explicit refusal. Amended C14: a `full` tier is permitted, a `lite` tier (≤300 MB) is the fallback |
| NG6 | Multi-user / multi-tenant daemon — **revised C4** | v0.1: per-user process. C4: one daemon **per machine** with a session per user; cross-machine multi-tenancy and any cross-user visibility remain out (D21) |

---

## Functional requirements

| ID | Requirement | Source | Status | Pri |
|---|---|---|---|---|
| R1 | Domains `env`, `fs`, `bin`, `config`, `shell`, `pkg`, `fn` (plus `jobs`) each mount as a graph root | T2, T3, T6 | user | P0 |
| R2 | Hierarchical dotted addressing of any node; leaves typed; address is stable and human-writable | T2 | user | P0 |
| R3 | Lazy materialisation with implicit unwrap: a file node yields raw bytes until a field is requested, then parsed content (CSV→table, JSON→map, plist→map) | T2 | user | P0 |
| R4 | Evaluatable leaves: a node may be a routine and evaluate with arguments (native fn or captured binary) | T3 | user | P0 |
| R5 | Binary capture: binaries found in `$PATH` are addressable, wrappable and invokable; stdout returns into the graph as a typed node | T2, T3, T5 | user | P0 |
| R6 | Config writes resolve the specific *block* (a `set -gx PATH` statement, a `function` body, a TOML key) and edit in place, preserving comments, whitespace and ordering | T3 | user | P0 |
| R7 | Lazy loading of large config corpora (`/etc`, `~/.config`, `/usr/local/etc`, `/opt/homebrew/etc`) — nothing parsed before traversal | T3 | user | P0 |
| R8 | Read is synchronous and fast; write is acknowledged immediately and committed to disk asynchronously but promptly (write-behind, bounded) | T4 | user | P0 |
| R9 | Shallow history on every node (`@prev`), and a `rollback` verb | T4 | user | P1 |
| R10 | Every node exposes facets: value, type, desc, prev, source (file:line), ext/kind | T4 | user | P0 |
| R11 | Descriptions auto-generated on the fly from domain + type + source comments when not authored | T4 | user | P1 |
| R12 | Near zero-cost extensibility: new `$PATH` binary or new registered format adapter is addressable with no per-item code | T4 | user | P1 |
| R13 | Three tiers: 0 system core, 1 package managers, 2 user/runtime; tier 1 is "additional on top of" tier 0, not a replacement | T5 | user | P0 |
| R14 | Tier 0 captured by default at program initiation; Linux and macOS both primary | T5 | user | P0 |
| R15 | Multi-endpoint: all installed shells and package managers are present; `shell.default` / `pkg.default` resolve per machine | T5 | user | P0 |
| R16 | Universal capture: plist, JSON/TOML/YAML/INI/ENV configs, binaries, shells are all capturable; shells embeddable | T5 | user | P0 |
| R17 | Human surface: autocompletion, ghost suggestions, single view of system + package definitions | T5 | user | P1 |
| R18 | `pkg.search "terminal file manager"` resolves against manager metadata and captured descriptions | T5 | user | P1 |
| R19 | Agent surface: query, configure, manage, introspect the same live graph | T5 | user | P0 |
| R20 | Natural-language definitions are indexed and retrievable, for user and agent alike | T5 | user | P1 |
| R21 | Per-user and per-agent state: separate agent identities, scoped grants, consolidation without losing the local grounding | T5 | user | P1 |
| R22 | Nix is a first-class package pillar (co-equal with brew/apt), cross-architecture | T6 | user | P1 |
| R23 | Native-first scheduled routines (cron-like), first class in the graph, best available crate | T6 | user | P2 |
| R24 | TUI: panes, mini status bar (paths, shell, command, running job, file/IO dispatch, load) | T6 | user | P1 |
| R25 | Semantic search at the quality ceiling available locally, no compromise | T6 | user | P1 |
| R26 | Modern CLI re-association: standard verbs route to eza/bat/dust/fd/rg/zoxide/atuin/… via persistent config, wrapped, not replaced | T6 | user | P1 |
| R27 | Fzf-style + semantic recall on both planes, results ranked, annotated and self-sufficient (path, type, source, preview, ops, invocation hint) | T8 | user | P0 |
| R28 | Expression surface: intuitive, dotted-hierarchy-first, low-friction, extensible | T4 | user | P0 |
| R29 | Ephemeral fallback: a missing tool may be resolved via `nix run nixpkgs#<tool>` when Nix is present | T6 (reply) | adopted | P2 |
| R30 | Model selection: jina *code* embedding family preferred | T8 | user | P1 |
| R31 | General scripting language is first-class: expressions, functions, control flow, scripts; user functions are nodes | C3 | user | P0 |
| R32 | Postfix application (`v.sort`, `v.sort(args)`) ≡ pipe; composition in any order | C9 | user | P1 |
| R33 | Typed switch schemas and help as data; arguments validated by type (`ExistingPath` vs `CreatablePath` …) | C10 | user | P0 |
| R34 | Math, units (size/duration/percent), regex as first-class values | C11 | user | P0 |
| R35 | Layered configuration: `@layer`/`@layers`, declarations constrain, layer-pair table global | C6 | user | P0 |
| R36 | Per-component consolidation: `comp.<name>` gathers all surfaces; `@component` facet; recipes | C7 | user | P0 |
| R37 | Session context: `ctx.cwd`, `ctx.aliases`, `ctx.history`; imports; deterministic relative resolution | C8 | user | P0 |
| R38 | Format read coverage is a registry incl. JSONL and XML | C12 | user | P1 |
| R39 | Domains are a registry; `dev` and `lib` named as phase-2 | C13 | user | P2 |
| R40 | One daemon per machine; sessions per user; kernel-verified identity; no cross-user visibility | C4 | user | P1 |
| R41 | Two model tiers: `full` (best jina, unbounded) and `lite` (≤ 300 MB) | C14 | user | P1 |
| R42 | Shell-compatibility levels L0–L3 declared, L0–L1 committed | C3 | user | P2 |
| R43 | Component surfaces carry `surface_kind`; membership not inferred from one directory | C15 + C7 | user | P1 |
| R44 | Three roles: data / display / host; nothing sidelined for lacking JSON | C16 | user | P0 |
| R45 | Host pane, relay mode (pty + emulator, keys/mouse/paste, resize, exit status) | C17 | user | P0 |
| R46 | Full-screen handover, terminal state restored on every exit path | C17 | user | P0 |
| R47 | Zero-config multiplexing key map, passthrough by default, no prefix | C18 | user | P0 |
| R48 | Contextual micro-panes from declarative triggers, 12 built-in rules | C19 | user | P1 |
| R49 | Two bars from one segment registry (top environment, bottom activity) | C20 | user | P1 |
| R50 | Find modal: one query, three sections, Tab cycling, dot narrowing, preview | C21 | user | P0 |
| R51 | Inline typed value editing from the modal, staged through the gate, agent parity | C21 | user | P1 |
| R52 | Themes: semantic tokens, built-ins, user TOML, live switch, depth degradation | C22 | user | P1 |
| R53 | Progress: job rows/sheets, cancel, toasts | C22 | user | P1 |
| R54 | Quiet when idle: refresh classes, animation only on change, no focus stealing | C22 | user | P1 |
| R55 | Capability policy per host pane (pass-through / mediated / refused → handover) | C17 | user | P2 |
| R56 | Bars and triggers are user data (TOML, cells, codex-lang) | C20 | user | P2 |
| R57 | Session journal of steps (REPL + agent), intermediates kept, actors user/agent/system | C24 | user | P0 |
| R58 | One append-only `.session` file: 8 KiB card + JSONL records + footer/digest | C25 | user | P0 |
| R59 | Self-sufficient card: identity, dates, actors, cwd/project, counts, outcome, tags, topics, entities, summaries, outline | C26 | user | P0 |
| R60 | Preamble-first query: filter cards, then load chosen sessions only | C26 | user | P0 |
| R61 | Sessions = fourth find section; `session.` namespace; open from modal | C27 | user | P0 |
| R62 | Derived catalog; sqlite/tantivy only as rebuildable caches | C25 | user | P1 |
| R63 | Async batched flush, fsync at commits/close, torn-tail recovery, digest check | C25 | user | P0 |
| R64 | Redaction at write, capture levels full/meta/off, private sessions, re-scrub on export | C24 | user | P0 |
| R65 | Namespace-prefix completion in prompt/modal (bi→bin., pa→path., confi→config., ses→session.) | C27 | user | P1 |
| R66 | `session.*` cells with facets | C24 | user | P1 |
| R67 | Bars grammar: bottom-left state→cwd→tree→size→git, bottom-right procs/queue/fs/pkg/kernel/session/clock, top session+alerts | C28 | user | P1 |
| R68 | Tree segment: dir/file/link counts with distinct glyphs; recursive size on demand | C28 | user | P1 |
| R69 | Monochrome glyph policy with ASCII profile | C30 | user | P1 |
| R70 | Border tokens + presets; focus by weight+glyph+accent | C31 | user | P1 |
| R71 | Submission echo: time/cwd/step/duration/exit + 2-space indent | C29 | user | P1 |
| R72 | Metric widgets (cpu, mem, disk, net, gpu, scoped procs) with hist/gauge/list | C32 | user | P1 |
| R73 | `@hist` ring, 120 samples at 1 Hz, shared, not persisted | C32 | user | P2 |
| R74 | Import sessions from other harnesses (read-only, provenance) | C24 | user | P2 |
| R75 | `codex session list/show/find/check/gc/export/import` | C25 | user | P2 |
| R76 | Depth model: layers bars/notify/modal/popup/dock/grid; scrim over lower layers; bars never dimmed | C33–C34 | user | P0 |
| R77 | Scrim recipe (fg+bg blend toward theme bg; α 0.55/0.35; dim set in 16-colour; no SGR 2; optional depth.edge) | C33 | user | P0 |
| R78 | Surface gradients on chrome rows only; ΔE ≥ 8, ≤ 40 cells, no dithering | C33 | user | P1 |
| R79 | Views + tab strip (work, sessions, jobs, metrics); fill+bold+`●`; Alt+1..9 / Ctrl+Tab / click | C33 | user | P0 |
| R80 | Foreground job scrim (0.35, after 100 ms); bars/prompt/job pane exempt; non-modal | C34 | user | P0 |
| R81 | Top-left rolling job indicator (root + children summary) | C35 | user | P0 |
| R82 | Floating job pane with attribute strip in top-left border region | C35 | user | P1 |
| R83 | Pointer: ?1000h?1002h?1006h, click on release, z-ordered hit list, raise, backdrop click, drag, wheel | C36 | user | P0 |
| R84 | Pointer parity: key equivalent for everything; host pane forwarding | C36 | user | P0 |
| R85 | Border families catalogue (8), per-token defaults; dashed previews only | C37 | user | P1 |
| R86 | Glyph tiers nerd → unicode (default) → ascii; build-time NF table; :glyphs test | C38–C39 | user | P0 |
| R87 | Rounded default; fine ramps (eighth-block fills, braille sparklines + spinner) | C38, C41 | user | P1 |
| R88 | Curated font set (15 + Symbols Nerd Font Mono), unpatched shipped, install on request | C39 | user | P1 |
| R89 | Theme default set (6 families / 9 variants) + theme = terminal via OSC | C40 | user | P1 |
| R90 | Theme importers, WCAG clamp, theme check; user TOML wins | C40 | user | P1 |
| R91 | Theme set: 25 curated ids (18 dark/7 light), rubric-ranked, MIT/Apache, muted derived | C42 | user | P1 |
| R92 | Glyph grammar: a glyph for every datum in data as well as chrome | C43 | user | P1 |
| R93 | Glyph safety: no emoji-presentation/ZWJ/VS16, one codepoint, EAW-assumed narrow, blocks tier | C43 | user | P1 |
| R94 | Planes: system, user-login, user-shell, program, daemon, agent, shell, session + bin definitions | C44–C45 | user | P0 |
| R95 | Precedence + five states + source refs; launchd domain and shell as separate rows | C44 | user | P0 |
| R96 | Any environment selectable in the view (incl. agents) | C45 | user | P0 |
| R97 | Plane view: sidebar + grouped tree + marks; Tab/↑↓/Enter flow | C46, C48 | user | P0 |
| R98 | Edit modal: before/after, unchanged/changed/unset, pick-list, validation, staged batch, undo/redo | C46, C48 | user | P1 |
| R99 | Writes: file plan or consented API; never /etc; effective at next exec | C45 | user | P0 |
| R100 | Env cells: env.<NAME>@plane/@chain/@doc/@type/@values/@secret | C44 | user | P0 |
| R101 | Per-binary env discovery cards with four tiers | C47 | user | P0 |
| R102 | bin.<name>.env.<VAR> addressable; set via a plane | C47 | user | P1 |
| R103 | Secrets masked, reveal 10 s audited, not a vault; keychain/libsecret at spawn | C44 | user | P0 |
| R104 | Session plane :let/:unlet, ephemeral, journaled by name only | C45 | user | P2 |
| R105 | Licence policy: licence column not filter; candidates all kept; register decides packaging | C49 | user | P0 |
| R106 | NL intent as §10 verb: `?`, `:ask`, intent.plan/run; intent cell; not a chat, not default | C50a | user | P0 |
| R107 | Pipeline understand→ground→capabilities→plan→dry-run→confirm→execute→verify→report | C50g | user | P0 |
| R108 | Selector grounding dictionary; enumeration first; date source+timezone named | C50b | user | P0 |
| R109 | Capability registry: present / unknown-usage (learn) / absent (ensure) | C50c | user | P0 |
| R110 | Ensure order: present → runner → package manager → cannot; install step with consent+undo | C50c | user | P0 |
| R111 | Typed plan DAG; argv arrays; predicates; anchor+CAS; idempotency; no implicit shell | C50d | user | P0 |
| R112 | Dry-run = tool preview + engine diff; confirm shows counts/irreversibles/install cost | C50d | user | P0 |
| R113 | Undo per step/plan; undo:null forces confirm; compensable:false named | C50d | user | P0 |
| R114 | Postconditions on graph; verification by authoritative counts; report with assumptions | C50d | user | P0 |
| R115 | Ask/assume policy; on_fail fallback branch | C50h | user | P0 |
| R116 | Agent surface intent.plan/run/verify/report; bounded evidence; grants; MCP annotations | C50e | user | P0 |
| R117 | txn.<id> record + states + ~undo | C50h | user | P1 |
| R118 | intent composes with §10; plan is a cell | C50a | user | P1 |
| R119 | Toolchain model: system/package/baseline/extension layers; cell toolchain.<id> | C51 | user | P0 |
| R120 | Id grammar platform[-arch][-distro]-pkgset[-ext[...]]; musl; docker nested | C51 | user | P0 |
| R121 | Id stored as event; lock separate | C51 | user | P1 |
| R122 | Baseline curated floor; extensions TOML families | C51b | user | P0 |
| R123 | Capability providers across layers/toolchains | C51b | user | P1 |
| R124 | Enable extension → ensure + consent + lock; disabling doesn't uninstall | C51b | user | P1 |
| R125 | Grounding pipeline discover→acquire→probe→extract→assert→annotate; tool.<bin> card | C52 | user | P0 |
| R126 | Per-field provenance/confidence; deterministic first | C52 | user | P0 |
| R127 | Artifact records + gc + lock | C52b | user | P1 |
| R128 | Learning layer: seed system; grow on demand; invalidate on version | C52c | user | P0 |
| R129 | Model optional; parses/proposes source ranges; never composes | C52d | user | P0 |
| R130 | System cards baseline-specific; simulate modes/rootless recorded | C51 | user | P1 |
| R131 | Toolchain per uid, stored with workspace; session records id+lock | C51 | user | P1 |
| R132 | Attach to launchd/systemd/OpenRC/foreground; one binary, one verb set | C53 | user | P0 |
| R133 | install/load/start/status/stop/unload/uninstall/restart/upgrade mapped; --print | C53b | user | P0 |
| R134 | Modern interfaces; stop vs unload; plist reload rule | C53b | user | P1 |
| R135 | Supervision settings; config changes never restart | C53b | user | P0 |
| R136 | User scope default; system opt-in; only the unit outside user dirs | C53c | user | P1 |
| R137 | Update protocol prepare→drain(60s)→handoff→verify→rollback; two gens | C53c | user | P0 |
| R138 | Client state in client+journal; resume cursor; staged plans revalidated | C53c | user | P0 |
| R139 | Never shadow package manager; self-update only self-installed | C53d | user | P0 |
| R140 | Job adoption pid+txn; artifact accounting; uninstall --purge | C53c | user | P1 |
| R141 | service status --json | C53b | user | P1 |
| R142 | Daemon segment top-bar centre; priority states own work | C54 | user | P0 |
| R143 | Own jobs only; others as (n other); glyph/colour/collapse; click opens view | C54 | user | P1 |
| R144 | Rates 4/10/1 Hz; no redraw idle | C54 | user | P1 |
| R145 | Motion system: what animates; tokens 0/80/120/200/300/600; tick 100 | C55 | user | P0 |
| R146 | Differential render; governor; WCAG flash limits; no full-bar pulses | C55 | user | P1 |
| R147 | motion full/minimal/reduced; auto under dumb/NO_COLOR; deterministic tests | C55 | user | P1 |
| R148 | dev domain with subdomains; container root domain; dev.lsp, dev.pkg | C56 | user | P0 |
| R149 | Domain tree: domain→subdomain→toolset→extension; TOML seeds default/optional | C56c | user | P0 |
| R150 | First-need rule: OS baseline then whole default toolset; optionals never unprompted | C56 | user | P0 |
| R151 | Tiers core/preferred/optional | C56 | user | P0 |
| R152 | Language toolchain rows + default package manager per ecosystem | C56 | user | P1 |
| R153 | PEP 668 detect, don't delete; uv venv fallback | C56 | user | P1 |
| R154 | dev.web/dev.shell/dev.docs/dev.data default sets | C56b | user | P1 |
| R155 | dev.lsp registry with licence/party | C56e | user | P1 |
| R156 | dev.edit.user vs dev.edit.agent; agent needs no editor | C57c | user | P1 |
| R157 | Coverage 60% default / 90% with optionals; default rule CLI<100MB permissive no daemon | C56c | user | P0 |
| R158 | fs bytes vs dev.files.<type> views; boundary rules; .wal never edited | C57 | user | P0 |
| R159 | container root domain; ops through write gate | C57b | user | P0 |
| R160 | dev.db default set whole (sqlite3, psql, duckdb) | C57d | user | P1 |
| R161 | File-type universe: IANA, smi, UTIs, libmagic, mime.types, mime-db, linguist → type.<mime> with provenance | C58 | user | P0 |
| R162 | Union with collisions kept; own rules for gaps (Dockerfile, .db-wal, Parquet) | C58 | user | P0 |
| R163 | Recognition order magic → OS type → extension → unknown with source/confidence | C58 | user | P0 |
| R164 | type.<path> cell; type.<mime> joins language/view/tools/capabilities | C58 | user | P1 |
| R165 | Catalogues ingested per manager (brew, nix, Debian, Arch+AUR, Alpine, Fedora, openSUSE, Gentoo) | C59b | user | P0 |
| R166 | Catalogue record fields + provenance; no field invention | C59b | user | P0 |
| R167 | Popularity dated/sourced, ecosystem-normalised, caveats | C59c | user | P0 |
| R168 | Ranking 0.45 fit/0.20 pop/0.15 maint/0.10 lic/0.10 size; pros/cons | C59c | user | P0 |
| R169 | Intent classification from capability vocabulary | C59c | user | P1 |
| R170 | Nix as declarative resource: meta sweep job, structuredAttrs, options w/ parser, nix-index lazy | C60 | user | P0 |
| R171 | Nix counter-offer: consented reversible (Determinate receipt), footprint stated | C60 | user | P0 |
| R172 | Contract envelope with fixed fields (id, idem_key, from, mode, priority, wait, nodes, postconditions, rollback, satisfiable, report, secrets) | C61 | user | P0 |
| R173 | Modes dry-run/check/apply × silent/report/verbose; wait return/stream/detach; schedule | C61d | user | P0 |
| R174 | Client resolves/previews; daemon arbitrates/executes | C61 | user | P1 |
| R175 | Arbitration: priority classes, write-set leases, blocked presentation fields, dedupe, stale, cancel | C61b | user | P0 |
| R176 | Node kinds incl. nested contract; shared attributes | C61c | user | P0 |
| R177 | Result chain mirroring contract; uncertain state; child chains | C61c | user | P0 |
| R178 | Nix upstream installer (receipted), existing install detected; home-manager/nix-darwin options ingested with writes[] | C62 | user | P1 |
| R179 | Top-down grounding: skeleton + slot kinds | C63 | user | P0 |
| R180 | Constraints: specificity, deny sets, inheritance union, uniqueness rule | C63 | user | P0 |
| R181 | Slot UI: ghost text (Enter never accepts), popup ≤5 + counter, nested slots, preview, escape | C63 | user | P0 |
| R182 | Candidate index from graph, pure/cached, ranked | C63 | user | P1 |
| R183 | Never resolve denied path, never silent pick, grammar first | C63 | user | P1 |
| R184 | net root domain with privileges, partial cells, opt-in public addr | C64 | user | P0 |
| R185 | Linux/macOS source realities (no ip -j route, ss/nmcli no JSON, lsof primary) | C64 | user | P1 |
| R186 | Intermediate response (resolved/alternatives/open slots/partial/next), stable, nothing executed | C66 | user | P0 |
| R187 | Detached dispatch; watch/resume by contract id; exit never kills | C65 | user | P0 |
| R188 | Flag parsing at index time; re-index on install | C70 | user | P1 |
| R189 | Build-time seeding with capable models and distro container images | C73 | user | P1 |
| R190 | Seeds carry default sets and extension families; delta refresh | C73 | user | P1 |
| R191 | sys root domain, uniform across platforms, expensive sources cached | C75 | user | P0 |
| R192 | config.defaults via defaults (read export, write write), managed read-only | C72 | user | P1 |
| R193 | Agent token/grants persist across restart, upgrade, reconnect | C77 | user | P0 |
| R194 | Three-way rollback keeps intervening edits | C81 | user | P1 |
| R195 | nixpkgs base catalogue + native overlay + Repology join hint | Q93 | user | P0 |
| R196 | Model stack tiers 200 MB / 700 MB / 1.5 GB; own ONNX entries; build-time seed embeddings | V278–V285 | user | P1 |
| R197 | Build-time classification by fine-tune or embedding-kNN, not zero-shot | V284 | user | P1 |
| R198 | sys is the root; unified taxonomy; unknown with @why; platform cells marked | C82 | user | P0 |
| R199 | sys populated at initialisation: snapshot pass + watchers | C82 | user | P0 |
| R200 | machine nouns not tool names; extras in @extra; derived cells declared | C82 | user | P1 |
| R201 | extensions attach below a sys branch; id moves are breaking with a decision | C82 | user | P1 |
| R202 | four parts + Annexes A-K; nothing dropped | C83 | user | P1 |
| R203 | core-function elaboration chapters (5, 20, 26-29) | C84 | user | P1 |
| R204 | Annex L is the sys leaf list; §7.14 names are published, mapping in L.5 | Q94 | user | P1 |
| R205 | recall score bands calibrated; capability retrieve-rerank-schema before a node | C86 | user | P1 |
| R206 | slot values sliced from spans (traceable to characters) | C86 | user | P0 |
| R207 | PlanKey + graph anchor gates cache reuse | C86 | user | P0 |
| R208 | ambiguity taxonomy with a per-class policy | C86 | user | P1 |
| R209 | multi-witness verification + no-undeclared-effects check | C86 | user | P0 |
| R210 | PROV-O / OpenLineage provenance export per txn | C86 | user | P1 |
| R211 | per-step cost model, critical path, pre-confirm budget | C86 | user | P1 |
| R212 | slot aliases with provenance; resolution order | C86 | user | P1 |

## Non-functional requirements

| ID | Requirement | Source | Status | Pri |
|---|---|---|---|---|
| NFR1 | Startup: skeleton ready in tens of ms; no network; no package-manager subprocess at boot | T5, T6 (reply) | adopted | P0 |
| NFR2 | Read latency: cached resolve in the sub-millisecond range; first parse of a small config in single-digit ms | T4 "fastly" | user | P0 |
| NFR3 | Write: ack < 5 ms; disk commit bounded (coalesced) and observable; read-your-writes | T4 "async ... but sort of immediately" | user | P0 |
| NFR4 | Fully offline; no cloud call for any feature | T7 | user | P0 |
| NFR5 | Idle memory: small; index mmapped; large model sessions unloaded when idle | T7 | user | P1 |
| NFR6 | Disk: embedding model(s) ≤ ~700 MB total incl. reranker at v1; ≤ 450 MB preferred | T7, T8 | user | P1 |
| NFR7 | Privacy: local config content and env values never leave the machine; secrets redacted before indexing | T7 + spec | user/spec | P0 |
| NFR8 | Cross-platform macOS (arm64, x86_64) and Linux (x86_64, aarch64); no platform-specific build flags | T5, T6 | user | P1 |
| NFR9 | Single static binary distribution per platform; no runtime dependency on Python/JVM/Node | T2 | adopted | P1 |
| NFR10 | Write safety: never corrupt a config; refuse rather than guess; every write re-read and verified | T3, T4 | user/spec | P0 |
| NFR11 | Bounded work: enumeration is depth/entry limited; no unbounded recursive scan of `$HOME` | spec | spec | P0 |
| NFR12 | Determinism: same query + same epoch → same answer; ordering of results is specified, not accidental | T5 (non-determinism complaint) | spec | P1 |
| NFR13 | No per-item round trip for value ops over large sets (stream pages of 500; 100k filter ≤ 100 ms at endpoint) | C5 | user | P1 |
| NFR14 | `lite` model tier ≤ 300 MB RSS, ≤ 300 MB disk | C14 | user | P1 |
| NFR15 | Session isolation: uid A cannot see uid B's files or index | C4 | user | P0 |
| NFR16 | Support matrix is declared and CI-run; anything outside "works if it works" | C2 | user | P1 |
| NFR17 | input → echo ≤ 16 ms p95; 200×50 redraw ≤ 4 ms; idle no frame loop, ≤ 1% CPU | C18, C22 | user | P1 |
| NFR18 | relay: key→child ≤ 2 ms, parse+render ≤ 8 ms/frame, startup overhead ≤ 150 ms, model ≤ 4 MB/pane | C17 | user | P1 |
| NFR19 | bar refresh ≤ 2 ms p95 amortised; no segment blocks > 50 ms | C20 | user | P1 |
| NFR20 | find modal first results ≤ 30 ms p95 over 300k entries | C21 | user | P1 |
| NFR21 | usable with 16 colours; automatic truecolor→256→16 degradation | C22 | user | P1 |
| NFR22 | terminal valid after any exit path (normal, killed child, panic, SIGTERM) | C17 | user | P0 |
| NFR23 | Journal append ≤ 200 µs p95; flush ≤ 250 ms after a step; no fsync per step | C24 | user | P1 |
| NFR24 | Crash loses ≤ 250 ms non-commit steps; readable prefix always valid JSONL | C25 | user | P0 |
| NFR25 | Card read ≤ 1 ms/file; 10k cards ≤ 100 ms warm; 1k-step load ≤ 90 ms | C26 | user | P1 |
| NFR26 | Card ≤ 8 KiB fixed; 1k-step session ≤ 1 MB typical | C25 | user | P1 |
| NFR27 | Metric sampling ≤ 1% CPU at 1 Hz; zero samples without a consumer | C32 | user | P1 |
| NFR28 | Bars stay ≤ 2 ms p95 with the new segments | C28 | user | P1 |
| NFR29 | Closed session evicted by LRU; working set ≤ 200 MB default | C24 | user | P1 |
| NFR30 | Depth compositing ≤ 4 ms p95 at 200×60 truecolour | C33 | user | P1 |
| NFR31 | Hit-test ≤ 50 µs; click-to-focus next frame; never ?1003h | C36 | user | P1 |
| NFR32 | Font payload ≤ 16 MB compressed; no writes unless fonts install | C39 | user | P1 |
| NFR33 | OSC theme probe non-blocking, ≤ 150 ms, skipped off-TTY | C36, C40 | user | P1 |
| NFR34 | Plane view open ≤ 50 ms @200 vars; chain resolve ≤ 1 ms | C46 | user | P1 |
| NFR35 | Discovery card lookup ≤ 20 ms warm; no strings/man at startup; strings capped + opt-in | C47 | user | P1 |
| NFR36 | No secret value in journal/audit/echo/log; reveal ≤ 10 s | C44 | user | P0 |
| NFR37 | launchctl only after consent; never /etc; failed write leaves prior value | C45 | user | P1 |
| NFR38 | intent.plan ≤ 500 ms p95 for ≤10k items without a model call | C50 | user | P1 |
| NFR39 | Agent evidence ≤ 20 items / ≤ 4 KB default, pageable; no file contents | C50e | user | P1 |
| NFR40 | Predicate checks ≤ 100 ms; failing postcondition stops the DAG | C50d | user | P1 |
| NFR41 | Capability probe ≤ 100 ms/tool; runner ≤ 2 s cold else install | C50c | user | P1 |
| NFR42 | No install/destructive step without confirmation; stale plans never run | C50d | user | P0 |
| NFR43 | toolchain id resolution ≤ 5 ms; providers lookup ≤ 20 ms warm | C51 | user | P1 |
| NFR44 | probe ≤ 500 ms p95/tool; assert ≤ 50 ms; no network unless install | C52 | user | P1 |
| NFR45 | first-start probing background, ≤ 2 s baseline, never blocks prompt | C52c | user | P1 |
| NFR46 | optional model never on startup; ≤ 2 GB; graph correct without it | C52d | user | P1 |
| NFR47 | service status ≤ 200 ms cached; install --print ≤ 50 ms | C53 | user | P1 |
| NFR48 | drain ≤ 60 s, ready ≤ 10 s, health ≤ 5 s, reconnect ≤ 30 s; no lost job output | C53c | user | P0 |
| NFR49 | segment 4/10/1 Hz; ≤1 redraw/frame; zero when idle | C54 | user | P1 |
| NFR50 | animations within token ≤600 ms; reduced identical info; ≤3 flashes/s | C55 | user | P1 |
| NFR51 | diff frame ≤ 4 KB; full repaint only on resize; governor > 16 ms | C55 | user | P1 |
| NFR52 | no interrupted job; no lost staged plan; rollback ≤ 30 s | C53c | user | P0 |
| NFR53 | toolset plan ≤ 200 ms; size shown before consent | C56 | user | P1 |
| NFR54 | OS baseline detection ≤ 50 ms cached | C56 | user | P1 |
| NFR55 | dev.lang version ≤ 20 ms warm; dev.files parse ≤ 100 ms/MB | C56 | user | P1 |
| NFR56 | consent lists packages, sizes, licences; install one job; 600 s/tool | C56 | user | P1 |
| NFR57 | type.<path> ≤5 ms warm/30 ms cold; lsregister parsed once per session | C58 | user | P1 |
| NFR58 | compiled type seed ≤2 MB; catalogue seeds ≤5 MB; dumps cached | C58 | user | P1 |
| NFR59 | catalogue refresh ≤60 s p95 per manager, background, incremental | C59 | user | P1 |
| NFR60 | nix meta sweep ≤30 s warm, ≤15 MB dump; never on prompt path | C60 | user | P1 |
| NFR61 | contract schema validation ≤5 ms/100 nodes | C61 | user | P1 |
| NFR62 | conflict check ≤1 ms/node; queue position ≤100 ms | C61b | user | P1 |
| NFR63 | slot candidates ≤30 ms p95 cached, ≤200 ms cold; popup ≤5 | C63 | user | P1 |
| NFR64 | stream ≤10 Hz; full chain ≤1 MB; evidence ≤4 KB/node | C61 | user | P1 |

---

## Decisions carried into the specification

Full rationale in the spec's §14. Status `pending` means the user has not yet confirmed it.

| ID | Decision | Status |
|---|---|---|
| D1 | Rust host, single binary, library core + per-user daemon + thin clients (TUI, CLI, MCP) | user chose Rust; daemon split is spec |
| D2 | Cell-path grammar + fixed verb set + pipelines; no general-purpose language constructs in v1 | adopted (needs user sign-off at review) |
| D3 | `@facet` sigil for metadata; `.` only for children; quoted segments for awkward names | adopted |
| D4 | Source of truth is the OS; memory is a cache + overlay; every write is a compare-and-swap on content hash | spec |
| D5 | Write-behind: coalescing window, bounded max delay, atomic replace, verify-after-write, suppression by content hash | user (T4) + spec |
| D6 | Binaries: native codec when one exists, generic `CommandProxy` otherwise — per-binary choice, never all-or-nothing | adopted (resolves Q1) |
| D7 | Nix/read-only stores: refuse to write through symlinks into `/nix/store`; offer the source-of-truth route | spec |
| D8 | macOS preferences: read the plist file, write through `defaults` (cfprefsd owns the file) | spec |
| D9 | Index build: skeleton eager, content on touch, corpus in a background pass; *no third-party corpus shipped in the binary* | spec (narrows the seed proposal) |
| D10 | Embedding lifecycle: build-time seed for our own corpus, runtime delta, idle unload | adopted (T7) |
| D11 | Embedding model: jina code family, int8/1-bit quantized, lazy; reranker optional and lazy | user preference + spec |
| D12 | One discovery tool (`sys_recall`) instead of two (`sys_search` + `sys_recall`) | spec (resolves the T5/T8 overlap) |
| D13 | Exact (brute-force) vector scan with binary quantization instead of ANN/HNSW at this corpus scale | spec |
| D14 | Index is namespaced by embedding model + dim + quantisation; model change rebuilds into a new namespace | spec |
| D15 | Capability-scoped agent identities; read-only default; plan-then-apply for writes; append-only audit log | spec |
| D16 | Secrets: detected, masked in previews, excluded from embeddings and logs | spec |
| D17 | Elevation is never a root daemon; an optional `sudo`-invoked helper with an argv allowlist | spec |
| D18 | Target MCP spec revision 2026-07-28 (stateless; handles as arguments, not sessions; no sampling; `subscriptions/listen`) | spec, added after verification (V40–V44) |
| D19 | Never re-serialise a file we did not fully parse; refuse on a pre-existing parse error instead of "fixing" it | spec (V56) |
| D20 | History = content-addressed pre-write snapshots plus per-cell re-application intents; rollback re-applies, it does not byte-revert | spec |

## Open questions

| ID | Question | Default in v0.1 |
|---|---|---|
| Q1 | Captured binary or native implementation? (raised T3, left open) | both, per binary (D6) |
| Q2 | Is the invented DSL acceptable, or should the surface stay path-only + embed an engine? | path+verbs v1; Rhai later |
| Q3 | Which formats exactly are in v0.1? (asked T4 twice, never answered) | wave 1 in §9.3 |
| Q4 | On-the-fly vs lazy capture of package descriptions (user's own hedge, T5) | two-stage (D9) |
| Q5 | Naming: "codex" is heavily overloaded (OpenAI Codex CLI/agent) and the `codex` crate is taken (V58) | working name `codex-engine`; crates.io free; final decision deferred |
| Q6 | Is `@desc` auto-generation acceptable as default, or authored descriptions preferred? | generated, authored overrides |
| Q7 | Should writes require explicit confirmation from the agent, or is a write-scoped grant enough? | grant = write; `dry_run` default off for granted roots |
| Q8 | What is the disk/CPU budget for the reranker? | optional, P2 |
| Q9 | Should the daemon journal pending writes for crash durability? | no journal v1; flush on idle/shutdown |
| Q10 | Do we expose `sys_exec` at all in v1 (it is the widest surface)? | yes, allowlisted, argv-only |
| Q11 | Job body syntax for scheduled routines | verb sequences, no control flow |
| Q12 | TUI scope: full-screen 3-pane at v0.1 or REPL first? | REPL first, TUI at P1 |
| Q13 | At what `semantic_coverage` does recall say "semantic not ready" instead of answering? | 60% of tier-2 nodes, configurable |
| Q14 | Does the daemon embed `/etc` by default, or only on request? | read lazily; embed only on request |
| Q15 | How many components get an authored recipe in the seed? | top ~150 by install popularity + every shell/editor/multiplexer |
| Q16 | Which shell-compatibility level is the v1 promise? | L1; L2 roadmap, L3 not promised |
| Q17 | Which model tier is the default when the machine could run either? | `full` on ≥16 GB RAM with the model cached, else `lite` |
| Q18 | Does `machine` mode ship in v1 or after `personal`? | `personal` first; `machine` paths built at M6, not default |
| Q19 | Which focus keys can be promised across terminals? | `Alt+hjkl` primary; `Ctrl+arrows` when delivered; tmux preset |
| Q20 | Which tools are hosted, which native? | host the interaction-first tools; native anything that is a view of cells |
| Q21 | Micro-panes on by default? | on, ≤ 3, never focused, suppress list |
| Q22 | What fits at 80 columns? | top: cwd, git, clock; bottom: state, jobs, load |
| Q23 | Relay scrollback depth? | 2,000 lines/pane, halved over four host panes |
| Q24 | Graphics protocols in relay? | handover only |
| Q25 | Session file location default? | state dir by date; project-local opt-in |
| Q26 | Agent steps capture full args/results by default? | full for own sessions; meta for third-party agents unless `sessions.read` |
| Q27 | Retention default? | 90 days or 1 GB, then compress; pinned kept |
| Q28 | One file per workspace session (mixed actors) or one per actor? | one file; actor on each step |
| Q29 | zstd for archived sessions? | opt-in by default, compress on archive |
| Q30 | Default border preset? | single + heavy focus; double modals; rounded popups |
| Q31 | Embed session cards in the recall index? | no — separate card filter |
| Q32 | Metric samples in the journal? | no — rings are memory |
| Q33 | Echo on by default? | on, compact |
| Q34 | Default glyph tier on an undeclared terminal? | unicode |
| Q35 | Which six default themes? | Catppuccin, Tokyo Night, Gruvbox, One Dark, Nord, Solarized (60–70% is an assumption) |
| Q36 | May the program install fonts? | on request only, never silently |
| Q37 | Nerd tier: whole icon font or just the meaning table? | just the table (~25 glyphs) |
| Q38 | Gradients on text foregrounds? | no, chrome surfaces only |
| Q39 | Pointer on by default? | yes on a TTY (auto), off on non-TTY |
| Q40 | depth.edge on by default? | no |
| Q41 | Is the second view (C44) the NL view of the next round? | deferred |
| Q42 | Approve the 25-theme list (with tron-legacy provenance note)? | yes, pending review |
| Q43 | Which plane does the view open on? | program if it has entries, else user-shell |
| Q44 | Does the view generalise to non-env settings? | model generalises; view env-only for now |
| Q45 | Is a session :let journaled? | name only |
| Q46 | May the view edit user-login (launchctl) without per-write consent? | no |
| Q47 | Is the strings scan on by default? | no, opt-in |
| Q48 | Theme when the palette cannot be read? | vesper |
| Q49 | `?` the only escape? | yes (+ :ask, palette, intent.plan) |
| Q50 | default recent window? | 7 days, printed, one key to change |
| Q51 | install without per-install confirmation? | no |
| Q52 | agent evidence page size? | 20 items |
| Q53 | confirmed plans immutable (CAS)? | yes; stale if graph changed |
| Q54 | NL needs a model? | not for enumeration/plan; model only parses text |
| Q55 | dry-run text is undo journal source? | yes |
| Q56 | install not permitted → stop or nearest capability? | nearest, report cannot for rest |
| Q57 | Is a small model ever required? | no — optional 1.7B-class parser only |
| Q58 | Does the baseline install itself on first run? | no: one consent or opt-in |
| Q59 | Which small model? | model-agnostic via llama.cpp JSON schema, ≤ 2 GB |
| Q60 | Extension families fixed? | shortlist + user TOML |
| Q61 | Toolchain per workspace or session? | workspace; `:toolchain use` per session |
| Q62 | gc removal rule? | unused 30 d and not required by enabled ext |
| Q63 | Default scope? | user; --system opt-in |
| Q64 | Drain budget? | 60 s; defer if exceeded |
| Q65 | Generations kept? | two |
| Q66 | SO_REUSEPORT? | no: manager socket or SCM_RIGHTS |
| Q67 | Motion default? | full; reduced auto on dumb terminals |
| Q68 | Show other users' jobs? | only (n other)/busy when delaying us |
| Q69 | Animate when idle? | no |
| Q70 | Whole default set or named tool on first query? | whole set (consent), optionals never |
| Q71 | Default tool threshold? | CLI <100 MB, permissive, no daemon/login |
| Q72 | Language tiers as written? | yes |
| Q73 | dev.files views without toolset? | no |
| Q74 | container root domain? | yes |
| Q75 | Where do seeds live? | TOML per subdomain shipped with releases |
| Q76 | Terraform default? | optional; tofu default |
| Q77 | Embed mime-db + linguist, parse smi at runtime? | yes |
| Q78 | type.<mime> join node? | yes |
| Q79 | Popularity sources? | brew, popcon, pkgstats, npm/pypi/crates, stars |
| Q80 | Ranking weights fixed? | defaults, tunable per capability |
| Q81 | Nix installed by default? | no, offered once |
| Q82 | Catalogues cached or shipped? | cached; seeds ship |
| Q83 | Parse NixOS option modules for config paths? | lazily |
| Q84 | Intent plan is a contract? | yes |
| Q85 | Who arbitrates conflicts? | daemon only (leases) |
| Q86 | Preempt running nodes? | no; queued only |
| Q87 | uncertain distinct from failed? | yes |
| Q88 | Popup candidates? | ≤5, counter shown |
| Q89 | Enter accepts ghost? | no |
| Q90 | Denied paths ever shown? | no |
| Q91 | net.port.listen partial without root? | yes, marked |
| Q92 | Cache public IP? | no |
| Q93 | Should Nix be the universal package substrate? | research deleg_5c74fba2; default nix-primary with native fallback | — answered by D124

---

## Decisions added in v0.2 (review round 1)

| ID | Decision | Status |
|---|---|---|
| D21 | One machine daemon (unprivileged `_codex`) with broker + T0 cache/index; light per-user session workers; `personal` mode collapses both | pending |
| D22 | Source ops in the worker, value ops and display at the endpoint; one `codex-lang` in both; streams of 500 | pending |
| D23 | Native language (own AST/evaluator, functions as nodes); supersedes D2 | pending |
| D24 | Layer model + single layer-pair table; declarations constrain; writes name their layer | pending |
| D25 | Components = facet + recipe + convention + package list, computed view | pending |
| D26 | Switch schemas from recipe → parsed help → bounded learning; untyped stays `Str` | pending |
| D27 | Model tiers `full`/`lite`, separate namespaces; lite ≤ 300 MB | pending |
| D28 | NG1 seam: `MountResolver`/`ChangeSource` object-safe for a future kernel/FUSE projection | pending |
| D29 | Provider defaults from the C15 survey; **revised in v0.3**: three roles (data/display/host), nothing excluded for lacking JSON, TUIs never spawned for a value but hosted | pending |
| D30 | Carapace specs (~1000 commands) imported as an additional switch-schema source | pending |

---

## Decisions added in v0.3 (review round 2)

| ID | Decision | Status |
|---|---|---|
| D31 | Workspace = pane tree + two bars + modal layer; panes are views; only a host pane's terminal model is extra state | pending |
| D32 | Relay default, handover fallback and alternative; host registry chooses per tool | pending |
| D33 | Prefix-free key map; global set is what a program cannot claim; `Ctrl+\` quotes the next key | pending |
| D34 | Micro-panes as trigger rules (TOML over cells), `(rule, subject)` dedupe, never focus, budgets | pending |
| D35 | Two bars, one segment registry, top = environment, bottom = activity, width-driven layout | pending |
| D36 | Find modal: one query, three fixed sections, Tab cycles, Enter dots, nucleo ranking | pending |
| D37 | Inline editing schema-driven, staged, through the write gate; same calls for the agent | pending |
| D38 | Themes = TOML semantic tokens; built-ins attributed; capability-driven depth/lightness | pending |
| D39 | Progress = job model + presentation (row, sheet, micro-pane, toast) | pending |

---

## Decisions added in v0.4 (review round 3)

| ID | Decision | Status |
|---|---|---|
| D40 | Journal = files (JSONL per session, 8 KiB card head, footer/digest at close); sqlite/tantivy only as caches; catalog.jsonl | pending |
| D41 | Location: `~/.local/state/codex/sessions/YYYY/MM/DD/<hhmm>-<ulid>.session`; project-local opt-in | pending |
| D42 | Card is a fixed 8 KiB slot rewritten in place at close | pending |
| D43 | Closed, versioned vocabulary of step kinds | pending |
| D44 | Flush policy: async ≤ 250 ms / 64 KiB; fsync at commits, close, 5 s dirty | pending |
| D45 | Sessions are cells and the fourth find section; Enter opens, not dots | pending |
| D46 | Capture levels full/meta/off + private; redaction at write; export re-scrubs | pending |
| D47 | Bars grammar (bar+zone+priority); bottom = place+system, top = session+alerts | pending |
| D48 | Glyph + border tokens; unicode/ascii profiles; flat, thin, Plan 9 as reference | pending |
| D49 | Metric widgets from `@hist` rings; hist/gauge/list; not persisted | pending |
| D50 | Submission echo compact/full/off; `#seq` links to the session step | pending |

---

## Decisions added in v0.5 (review round 4)

| ID | Decision | Status |
|---|---|---|
| D51 | Layers bars › notify › modal › popup › dock › grid; scrim α 0.55 / 0.35; bars never dimmed | pending |
| D52 | Depth is tonal: no alpha; scrim blend; SGR 2 only inline; depth.edge off by default | pending |
| D53 | Views as tabs in the top bar (work, sessions, jobs, metrics); fill + bold + `●` | pending |
| D54 | Pointer full input: ?1000/?1002/?1006, click on release, one hit list, raise | pending |
| D55 | Glyphs: nerd → unicode (default) → ascii; rounded default; fine ramps | pending |
| D56 | Font set 15 + Symbols Nerd Font Mono; unpatched ships; patched on demand | pending |
| D57 | Tier cascade + :glyphs test (visual + CPR probe) is final | pending |
| D58 | Theme default six + `theme = terminal` (OSC) + importers + WCAG clamp | pending |

---

## Decisions added in v0.6 (review round 5)

| ID | Decision | Status |
|---|---|---|
| D59 | Theme set 25, rubric-ranked, stars not ranked; MIT/Apache only; muted derived | pending |
| D60 | Planes incl. user-login and user-shell split | pending |
| D61 | Five states + source; precedence chain; env.<NAME>@plane addressable | pending |
| D62 | Plane view: sidebar | grouped tree | centred edit modal; staged batch; undo/redo | pending |
| D63 | Discovery tiers documented › verified › observed › inferred | pending |
| D64 | Writes: plan or consented API; never /etc; next exec | pending |
| D65 | bin plane = definitions, not values | pending |
| D66 | Secrets masked/revealed; vault at spawn | pending |
| D67 | Glyphs in data; bans; blocks tier | pending |

---

## Decisions added in v0.7 (review round 6)

| ID | Decision | Status |
|---|---|---|
| D68 | Licence policy (§4.3): column not filter; register decides packaging; unknown optional | pending |
| D69 | NL compiler not chat; `?`; intent as §10 verb; prompt stays default | pending |
| D70 | Nouns are selectors answered by graph; enumeration shown; date source/timezone named | pending |
| D71 | Capabilities: present/learn/ensure; runner → package manager → cannot | pending |
| D72 | Typed plan DAG; argv arrays; anchor+CAS; idempotency; no implicit shell | pending |
| D73 | Dry-run = tool preview + engine diff; undo per step; compensable:false | pending |
| D74 | Ask/assume policy; on_fail branch; assumptions printed | pending |
| D75 | Agent surface structured + bounded; grants; MCP annotations | pending |
| D76 | txn record linking all records; ~undo | pending |
| D77 | "Cannot" first-class outcome with searched capabilities | pending |

---

## Decisions added in v0.8 (review round 7)

| ID | Decision | Status |
|---|---|---|
| D78 | Toolchain id grammar with arch and musl; docker nested | pending |
| D79 | Baseline = curated floor (modern-CLI catalogue); extensions above | pending |
| D80 | Capabilities are providers across layers/toolchains | pending |
| D81 | Grounding = six acts, deterministic first; man prose, help/completions flags | pending |
| D82 | Per-field provenance tiers; inferred never sole basis for destructive | pending |
| D83 | Artifacts tracked; gc removes only program-installed; lock records versions | pending |
| D84 | Grow on demand; seed system layer only | pending |
| D85 | Optional small model returns source ranges; never commands | pending |
| D86 | System cards baseline-specific; toolchain switch is an event | pending |

---

## Decisions added in v0.9 (review round 8)

| ID | Decision | Status |
|---|---|---|
| D87 | Default scope per-user; system opt-in; OpenRC system or foreground | pending |
| D88 | Config changes are messages; supervision settings fixed | pending |
| D89 | Update = prepare→quiesce/drain(60s)→handoff→verify→commit/rollback | pending |
| D90 | Client state in client+journal; resume cursor; jobs adopted | pending |
| D91 | Never shadow the package manager | pending |
| D92 | Daemon segment priority/format/rates/collapse | pending |
| D93 | Motion serves change only; tokens; differential redraw; reduced mode | pending |

---

## Decisions added in v0.10 (review round 9)

| ID | Decision | Status |
|---|---|---|
| D94 | dev domain with subdomains; toolsets as TOML data; extensions enable subdomains | pending |
| D95 | Tiers core/preferred/optional; preferred = rust, go, node/ts, sql | pending |
| D96 | First query installs whole default toolset; optionals on request | pending |
| D97 | Coverage 60/90; default rule CLI<100 MB permissive no daemon | pending |
| D98 | fs bytes vs dev.files structure; ambiguity→fs; .wal never edited | pending |
| D99 | container is a root domain | pending |
| D100 | dev.edit.user vs dev.edit.agent; no agent capability uses an editor | pending |

---

## Decisions added in v0.11 (review round 10)

| ID | Decision | Status |
|---|---|---|
| D101 | Seeds embedded at build; host sources parsed at runtime (GPL smi not embedded) | pending |
| D102 | Recognition order magic → OS type → extension → unknown, with source/confidence | pending |
| D103 | One type record per MIME with provenance, joins views/tools/capabilities | pending |
| D104 | Catalogues verbatim per manager, normalised; absent stays absent | pending |
| D105 | Intent classification from capability vocabulary | pending |
| D106 | Popularity sourced/dated/normalised; weights; pros/cons | pending |
| D107 | Nix sweep via nix eval as job; structuredAttrs; nix-index lazy | pending |
| D108 | Nix offered once, consented, reversible (Determinate receipt), never required | pending |

---

## Decisions added in v0.12 (review round 11)

| ID | Decision | Status |
|---|---|---|
| D109 | One wire format: the envelope; intent plan is a contract; nested contracts are nodes | pending |
| D110 | Client resolves; daemon arbitrates | pending |
| D111 | Modes/verbosity/wait; daemon records full chain | pending |
| D112 | Write-set leases; blocked fields; drain not kill | pending |
| D113 | Result chain mirrors contract; uncertain; evidence capped; error classes | pending |
| D114 | Candidates from graph; inheritance union; specificity | pending |
| D115 | Silent resolution only when |V|=1 non-inferred read | pending |
| D116 | Ghost/keys rules; Enter never accepts ghost | pending |
| D117 | net root domain; privileges declared; public addr opt-in | pending |
| D108 (rev) | Upstream Nix installer (receipted preferred); nix-darwin owns Nix | pending |

---

## Decisions added in v1.1 (review round 12)

| ID | Decision | Status |
|---|---|---|
| D118 | No backward compatibility between daemon and clients; protocol version checked at handshake | agreed |
| D119 | Build-time seeding is the expensive half; runtime pre-index plus delta | agreed |
| D120 | `sys` root domain; `config.defaults` wraps macOS `defaults` as primary | agreed |
| D121 | Agent token minimal handshake, persisted across restarts and upgrades | agreed |
| D122 | Rollback is a three-way restore preserving intervening edits | agreed |
| D123 | Flag parsing at index time, once per binary; re-index on install | agreed |

D1, D3, D4, D6, D7, D8, D10, D11, D12, D14, D15, D16, D17, D18, D19, D20: status → agreed
(D5 agreed, flexible; D14 explained). D2 reversed in v0.2.

## Decisions added in v1.2 (round-12 research folded)

| ID | Decision | Status |
|---|---|---|
| D124 | Nix is the base catalogue and acquisition route; native managers overlay and fallback | agreed |
| D125 | Model stack as three budget tiers; own ONNX entries; fine-tune/kNN classifier at build time | agreed |

## Decisions added in v2.0 (review round 13)

| ID | Decision | Status |
|---|---|---|
| D126 | `sys` is the single root domain; platform-unified taxonomy, relaxed-fixed, populated at init | agreed |
| D127 | Four-part document + eleven annexes; chapters renumbered on a move, mapping in Annex G | agreed |
| D128 | `sys` snapshot pass at first start; dynamic half watched or polled | agreed |

## Decisions added in v2.1 (round-13 research folded)

| ID | Decision | Status |
|---|---|---|
| D129 | Annex L leaf list; §7.14 names published; `ip -j route` correction | agreed |
| D130 | Score bands calibrated; capability matching retrieve→rerank→schema | agreed |
| D131 | Multi-witness verification; bounded diagnosed repair | agreed |
| D132 | PlanKey + anchor; PROV-O/OpenLineage export | agreed |

## Round 16 additions (v3.0 — implementation research; `2-research/2-10`, `codex-engine-spec-v3.0.md` Annex O)

| Id | Statement | Status |
|---|---|---|
| D141 | The NL target is a bounded IntentFrame (no recursion; objects ≤ 2; candidates ≤ 2; `maxLength`; `minLength: 1`; worst-case document below `max_tokens`) | agreed |
| D142 | Engine pins `ort =2.0.0-rc.15`, `llama-cpp-2 =0.1.161`, static; `PreferCPU` explicit; Metal default with one GPU tenant | agreed |
| D143 | Tier compositions measured: `standard` uses the small int8 embedder; `max` = 2B + small embedder + reranker; reranker lazy | agreed |
| D144 | D139 (LoRA) stays a research switch; gate narrowed to retrieval comparator, replay, 2B, held-out template | agreed |
| D145 | Mount-type refusal for durability, not errno; `FICLONE` where supported (not ext4); no reliance on `RWF_ATOMIC` | agreed |
| D146 | Origin-bound corroboration: k = 2 of 3 independent principals, capped pool, `provisional`, taint | agreed |
| R247 | Manifest `licence.id`, `derived_from`, `licence_text_sha256`; Ed25519 minisign; per-file sha256; Cosign/SLSA optional | new |
| R248 | `learn.ranker` research switch; default calibrated fusion | new |
| R249 | Deletion = six primitives + `VACUUM`; per-deletion receipt | new |
| R250 | Ladder: deterministic repair → one field-scoped re-ask → fallback; `finish=length` is a design error | new |
| R251 | Calibration Platt below ~2,000 pairs, isotonic above; 500-query eval + 4 × 40 zero-flip sets | new |
| R252 | Watch: one inotify watch on Linux; file-level companion on macOS; overflow `wd = −1` | new |
| NFR70 | 0.8B cold load sub-second on Metal (0.64–0.81 s); first-run Metal compile ~10 s is warmed | new |
| NFR71 | Grammar sampler tax +2.3–+5.3 ms/token at 600 rules / 248k vocabulary | new |
| NFR72 | `resident_mb` = `ri_resident_size`/`smaps_rollup`, never `phys_footprint` | new |
| NFR73 | Adapter footprint 2.36 GB RSS / 7.07 GB footprint during training (0.8B, r16, 28.9 MB) | new |

## Round 17 additions (v3.1 — program surface; `21-codex-engine-program-surface-research.md`, `codex-engine-spec-v3.1.md` §32, Annex P)

| Id | Statement | Status |
|---|---|---|
| D147 | The program surface is a first-class part of the graph: every program in the standard directories and package prefixes is a `bin.<name>` node with a `ProgramSpec` | agreed |
| D148 | Documentation = all forms: man (all sections), info, `/usr/share/doc`, `/usr/share/help`, completions, package metadata, `whatis`/`apropos`, language docs, and every help form (`--help`, `-h`, `-help`, `-?`, `--usage`, `-H`, `help`, `h`, `?`, `usage`, `help <subcommand>`, `--manual`); a form counts by its result (output shape, exit status) | agreed |
| D149 | Deterministic parse first (mdoc, `mandoc -T tree`, completions, usage line); LLM only for prose; every name validated against the source; values never from the model | agreed |
| D150 | Harvest = one-off resumable background job; per-OS datasets (macOS arm64; Debian/Ubuntu; Fedora/RHEL; Arch or Alpine) measure which local model (0.8B/2B/4B) is adequate; model choice recorded per host | agreed |
| D151 | Origin attributed with evidence and confidence (`receipt / database / manifest / inferred`) | agreed |
| D152 | Harvest safety: static docs first; help probing under timeout, closed stdin, minimal env, scratch cwd, sandbox; deny list never invoked; documentation is untrusted input | agreed |
| R253 | Enumerate the surface (standard dirs + prefixes, dedupe by inode, classify kind, resolved path, symlink chain) | new |
| R254 | Attribute origin, version, date, source with confidence; inferred where unknown | new |
| R255 | Collect documentation from every form; record path, hash, time; `documentation: none` + `system-internal` flag | new |
| R256 | `ProgramSpec` per program with the field groups of §32.4 and per-field source/confidence | new |
| R257 | Arguments: arity (nullary/1/n), kind taxonomy, acceptance, default, repeatable, required, effect | new |
| R258 | Subcommand trees to a bounded depth, each a `ProgramSpec`; `unknown` rather than guess | new |
| R259 | Harvest job: enumerate → attribute → collect → parse → extract → consolidate, resumable, cost recorded | new |
| R260 | Per-OS/arch dataset snapshots as the model-measurement baseline | new |
| R261 | Measure 0.8B/2B/4B(+) on the dataset; record the chosen model per host | new |
| R262 | Validate every LLM-extracted name against the source; drop what does not appear | new |
| R263 | Incremental refresh on version or documentation-hash change; keep the previous spec | new |
| NFR74 | Full-surface harvest fits a one-off background budget (hours at 0.8B on M1), pausable, resumable | new |
| NFR75 | Help-form detection is exit-status aware (usage error ≠ help) | new |
| NFR76 | The no-LLM path yields a usable partial spec; the LLM only raises coverage | new |
| NFR77 | Harvested record per program stays small (a few KB) | new |
| NFR78 | No harvest step needs the network | new |

---

## Added in v3.4 (round 20 — the language blueprint, R-LANG-1…9)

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

### Decisions D172–D181

| ID | Decision | Status |
|---|---|---|
| D172 | namespace elevation order; tier recorded | agreed |
| D173 | Julia specificity; no first-defined tie-break; ambiguity detected at definition | agreed |
| D174 | aliases as data, never a rename | agreed |
| D175 | lambdas as expressions | agreed |
| D176 | `node` plane; overlay immutable for its node | agreed |
| D177 | `'…'` glob literal; `"…"` string | agreed |
| D178 | builders narrow and immutable | agreed |
| D179 | `job(…)` constructor + `.dispatch()` | agreed |
| D180 | Skeleton / Resolved / Anchored phases | agreed |
| D181 | four-pass lowering in `codex-lang` | agreed |

### Open questions Q95–Q97

| Q95 | Should `files("md")` sniff content types eagerly, or only when the extension is inconclusive? | open | content sniffing has a cost on large directories |
| Q96 | Is contextual elevation triggered by the session focus, by the argument kinds, or both? | both, with focus first (listed) | a wrong guess shows a verb that is not relevant |
| Q97 | Is a shadowing confirmation per session or persisted per user? | persisted per user in `lang.shadowing` | re-asking each session is friction; persisting may surprise |

### Added in v3.5 (round-20 research folded)

R286–R295: load-time ambiguity scan + immutable built-in table (R286, R288); unions without
`where`/diagonal/invariance (R287); six-tier elevation T0–T5 (R289); one glob dialect (R290);
`type` vs `mime` (R291); `@unset`/`@clear`, dispatch-time env snapshot (R292); job handle
(R293); builder AST key (R294); static-kind completion (R295). Decisions D182–D186. Open Q98–Q99.

---

## Rounds 18–22 additions (v3.6 — engine, ladder, extraction, graph, runtime fold; `../codex-engine-spec-v3.6.md` Annex T)

| Id | Statement | Status |
|---|---|---|
| D187 | Alpine is not a baseline family; containers are an extension — the baseline is the eight host families (macOS, Ubuntu, Debian, Fedora, openSUSE, Arch, Gentoo, NixOS) | agreed (r21, v3.5; row added retroactively) |
| D188 | The engine build is broad by default; every knob is measured, not assumed (`sampler`, `openmp`, `dynamic-backends`; runtime adapter trialled) — superseded in part in v3.6 by D189, D190, D195 | agreed (r21, v3.5; row added retroactively) |
| D189 | The decoder engine is `llama-cpp-2 =0.1.161` (`common`, `metal`, `llguidance`; `+openmp` on Linux) with `llguidance 1.11.0` / `toktrie 1.11.0`; the JSON Schema is compiled by LLGuidance per turn; GBNF is a fallback only; `mistral.rs`, `candle`, `mlx-rs`, `ort`-as-decoder rejected | agreed (v3.6) |
| D190 | The runtime profile is measured and pinned; prefix/KV state reuse by `state_seq_get`/`state_seq_set` is mandatory on the runtime path | agreed (v3.6) |
| D191 | The model ladder is closed: 2B standard, 4B thorough (2.2× latency, 3.2 GB, +2.6/+1.7 pp at the matched 50), no light tier; D171 closed | agreed (v3.6) |
| D192 | The extraction pipeline is protocol 23: field-record cards with a content-hash derivation DAG, stages 0–6, gates G1–G8, model on residue only, confidence score + derived bucket, extractive description with gated synth, consensus annotation-only | agreed (v3.6) |
| D193 | The program graph is protocol 24: eleven node types, twelve edge types, operations keyed `(name, label)` for ≥2 hosts, label the only cross-host join key, class on `resolves_to`, resolver errors never substitute, semantic hits are references | agreed (v3.6) |
| D194 | The runtime contract is the per-turn grammar compiled from the retrieved candidates plus an error branch; history N=3; grammar is a UX/safety floor, not the security boundary | agreed (v3.6) |
| D195 | Both adapters are closed no-go (`E-adapter` extraction, `H-runtime-adapter`/`H-neg` runtime); nothing shipped; the revisit conditions are recorded | agreed (v3.6) |
| D196 | The deferred register is restated with status per hook and the remaining open items are named | agreed (v3.6) |
| R296 | The decoder engine is pinned (`llama-cpp-2 =0.1.161` + `llguidance 1.11.0`/`toktrie 1.11.0`); the grammar asset is the Contract JSON Schema compiled per turn and cached by `schema_hash`; `maxLength`/`pattern` grammar-enforced | new |
| R297 | The runtime profile: `n_ctx` 8192 extraction / 4096 runtime, 4 threads, `n_batch` 4096, default `n_ubatch`, flash attention auto, KV f16, mmap on, mlock off, `-ngl 99`, one `LlamaContext` per process reused | new |
| R298 | Prefix state reuse by `state_seq_get`/`state_seq_set` is mandatory on the runtime path; state cached with `state_seq_save_file` keyed by prefix hash + KV type + `n_ctx`; `kv_cache_seq_rm` unusable on the Qwen3.5 hybrid | new |
| R299 | A `ProgramCard` is thirteen field records plus `undocumented_candidates[]`, each an envelope with `record_id` = sha256 of `{field, depends_on, versions, value}` and an append-only `provenance.jsonl`; additive schema within 1.x | new |
| R300 | Stages 0–6 of the extraction pipeline; missing doc = coverage-absent, bad meta = quarantine + log, rejected field = last accepted value or `pending` | new |
| R301 | Stage 5 gates G1–G8 (name in the decoded full document, dash retained, label kebab-case/unique, kind in enum, no invented subcommand, required fields, provenance, description contract); every rejection logged with its gate | new |
| R302 | The model fills residue only; option names never model-only; closed-world gate over the decoded full document; whitespace bounded ≤ 8; chunking over 12,000 chars at 6,000; fill flag; truncation doubles the cap once | new |
| R303 | Confidence `{score, bucket, basis[], calibration, profile}` with the score authoritative and the bucket read from it, per platform and field class | new |
| R304 | `description` = expanded extractive floor, span-exact, filled to `min(target, available_words)`, `short_of_target` flag; `description_synth` present always, populated only where grounded and support-gated | new |
| R305 | Cross-family consensus is an annotation only, never an adoption rule; per-snapshot card authoritative; canonical overlay per (name, implementation class) | new |
| R306 | The graph of protocol 24: eleven node types, twelve edge types; every edge carries method, confidence and `record_id` | new |
| R307 | Operations keyed `(name, label)` for ≥2 hosts; label the only cross-host join key from a versioned `label-map`; class on `resolves_to`; resolver returns the host's argv fragment or an explicit error — no substitution | new |
| R308 | Semantic units are program chunks and per-option units, embedded with bge-small int8 ONNX (TF-IDF fallback); a hit is a node id + score that resolves to a record and its spans | new |
| R309 | The runtime contract is a per-turn llguidance schema compiled from the retrieved host-valid candidates plus an error branch; `args` typed per operation in fill order; `grammacheck` in CI | new |
| R310 | Short-only options carry a `short-<letter>` placeholder; a curated short-label map is built from the 665 evidence-backed proposals (653 unanimous, 12 conflicts) under owner review | new |
| R311 | Adapters are adopted only at +5 pp held out, latency ≤ 1.25×, parity on false-ok and after-gate invented names, surviving the family and doc-kind holdouts; neither adapter is shipped | new |
| R312 | The deferred register is restated with status per hook; the remaining open items are named | new |
| NFR82 | The runtime path reuses the card-prefix state (1.51 s vs 5.68 s, prefill 0.09 s, bit-identical) | new |
| NFR83 | No quality-degrading knob is enabled: KV stays f16; a knob change is kept only after a 20-doc quality run with the text-equality count and after-gate invented rate | new |
| NFR84 | Graph budget: 476-card build ≤ 1 s (0.48 s), exact query < 3 ms, semantic < 5 ms; full-corpus semantic index is a batch job (~37 min single-process) | new |
| NFR85 | An adapter is adopted only at +5 pp held out, latency ≤ 1.25×, parity on false-ok/after-gate invented, surviving the holdouts; else the prompt + grammar incumbent stands | new |

### Open questions Q100–Q102

| Q100 | How does the runtime refuse? The 2B never uses the error branch | open — explicit `abstain`/`confidence` field plus a candidate-set score threshold | a refusal the model can decline to emit is not a refusal |
| Q101 | Should the resolver refuse a low-confidence behaviour? | open — return it and let the caller decide (`score < 0.40` as caller policy) | a floor hides real options on thin documentation |
| Q102 | Is there a third, cross-program behaviour vocabulary above `(name, label)` operations? | open — no third layer yet; cross-program semantic search only | a global verb namespace is a different contract |

## Rounds 23–24 additions (v3.7 — knowledge root, lingual vendor, capability accounting, system landscape; `../codex-engine-spec-v3.7.md` §33, §34, Annex U)

| Id | Statement | Status |
|---|---|---|
| D197 | The root is a ledger of claims — subject — predicate — value with a source line; cards, docs, graph, lingual text and state are views over it (append-only, content-addressed, idempotent) | agreed (v3.7) |
| D198 | Six subject classes (program, system, package, doc, construct, context); `level` and `landscape` are attributes, never classes | agreed (v3.7) |
| D199 | Nine source tiers T1–T9 and authority as a predicate × tier matrix, not a global order; conflicts keep every claim | agreed (v3.7) |
| D200 | Admission rules and the licence ledger; licence gates shipping, never evaluation; no silent overwrite | agreed (v3.7) |
| D201 | T7 external metadata enters as claims on existing subjects through one adapter → mapper → validator → ledger contract per source; never as card fields | agreed (v3.7) |
| D202 | Every documentation page on a family is a doc subject (and lingual subject) with a level — program, system, development — whether or not a card owns it | agreed (v3.7) |
| D203 | Configuration state is three planes (declared, observed, effective) over eight layers L0–L7; a deviation is a relation | agreed (v3.7) |
| D204 | Lingual vendoring: every text the graph ships is produced and gated; span-anchored kinds use `ling-gate-v1.2` | agreed (v3.7) |
| D205 | The extraction design is a context plan (`ctxplan-v1`: main + named additional blocks with role, feed, budget, rule) and a mappable-field inventory; auxiliaries assembled at dispatch | agreed (v3.7) |
| D206 | No long produce before the design is verified on a stratified holdout (`LINGUAL-cases-v2`, 599 cases, 420 dev / 179 holdout) | agreed (v3.7) |
| D207 | The produce model is 4B `card.description` with a sentence-boundary cut at the cap; ultra buys nothing on cards; option texts are not produced | agreed (v3.7) |
| D208 | A capability is a function, not a name or a version; satisfaction as-shipped / by equivalent / gap → package / `no_equivalent`; normalization installs only where a gap exists | agreed (v3.7) |
| D209 | A capability is a record with a level facet L0–L3 per family × host, tied to the state planes; its fields are claims | agreed (v3.7) |
| D210 | The card schema gains the additive `subcommands[]` envelope (v1.2); `[]` + `pending` where none was captured | agreed (v3.7) |
| D211 | The system landscape is the full acquisition surface — 51 classes in 20 groups, 452 enumerators, a mode per class per family; exhaustiveness proved by census, diff and negatives | agreed (v3.7) |
| D212 | The data stores are named by landscape: `data/{programs,development,system,packages,container-extension}`; derived `data/{cards,cards-development,docs,docs-development}`; read as ledger views | agreed (v3.7) |
| D213 | One native Lima VM per family replaces the container harvest; verify fails the build on any loss; containers retired after the cutover audit | agreed (v3.7) |
| D214 | The distillation survey's findings are adopted as named hooks P1–P9; the rejections recorded; each measured before it is enabled | agreed (v3.7) |
| D215 | A capture failure is recorded as a failure, never stored as text; a contaminated card is re-derived from a clean source or left empty pending | agreed (v3.7) |
| R313 | The claim ledger is the root: `data/claims/<source_id>/<release>.jsonl` + a rebuildable SQLite index; `claim_id` = sha256(subject, predicate, value_hash, source_hash); `add`/`query`/`stats`/`validate` | new |
| R314 | The claim record: subject, predicate, typed value, qualifiers, source, method, confidence, status (`active`/`superseded_by`/`conflict(group)`/`proposed`); append-only; a re-run adds 0 | new |
| R315 | Six subject classes and the id grammar (`program:<family>:<name>`, `#<subcmd>`, `option:`, `env:`, `config:`, `knob:`, `package:`, `doc:`, `intent:`, `verb:`, `err:`, `edge:`, `node:`, `ctx:`); alias and equivalence are claims, ids never merged | new |
| R316 | Nine source tiers T1–T9; each claim one tier, with `source_record`, `licence`, `retrieved_at`, `confidence` | new |
| R317 | Authority is a predicate × tier matrix; conflicts keep every claim and the view resolves | new |
| R318 | Admission: anchored pointer + licence; mapped never merged; `proposed` subjects for ambiguity; provenance closure view → claim → source | new |
| R319 | The licence ledger `data/sources/LICENCES.json` per source (licence, claim licence, redistribution, attribution, claims, ledger sha256); licence gates shipping, never evaluation | new |
| R320 | Ingestion contract adapter → mapper → validator → ledger → views; re-ingest by release; idempotent; `_unmapped.jsonl` kept | new |
| R321 | T7 external metadata as claims on existing subjects, never card fields: 17 sources, 797,940 claims | new |
| R322 | Every manual page and documentation file is a `doc` subject with a level and a section; 46,548 records (6,387 / 9,209 / 30,952); 40,248 unattached queued | new |
| R323 | A capture failure is recorded as failed (`help_capture_failed`), never stored as a field string; re-derived from a clean source or empty pending | new |
| R324 | A capability is a function, not a name or a version; four outcomes as-shipped / by equivalent / gap → package / `no_equivalent`; install only where a gap exists | new |
| R325 | The capability record fields and predicates (`provides_op`, `via_subcommand`, `uses_option`, `configured_by`, `acts_on`, `requires_privilege`, `has_effect`, `level_of`, `equivalent_to`, `no_equivalent`, `requires`) | new |
| R326 | The level facet L0 absent, L1 unlocked, L2 configurable, L3 configured — monotone, evidence-backed, per family × host, tied to the state planes | new |
| R327 | Configuration state is three planes over eight layers L0–L7; precedence per knob family; a deviation is a relation | new |
| R328 | Derivation per landscape: evidence → candidates → confirmation → options → config surface → level → equivalence → matrix + claims; prose confirms no subcommand | new |
| R329 | A landscape is claimed only when its census closes (universe, designed, covered, residue, negatives, levels, field completeness) | new |
| R330 | Package-manager operation matrix: 20 ops × 10 families = 200 cells (129 / 49 / 22 / 8), 2,288/2,800 field slots, 1,532 claims | new |
| R331 | Program capability census: 53 classes, 16,881 candidates, 10,135 mapped (60.0 %), 5,094 member records, 1,792 programs, residue 6,746 / 382 pairs, 8,231 claims | new |
| R332 | System action matrices: service 30 cells (22 / 3 / 4 / 1), knob 28 cells (25 / 1 / 2), 8 correspondence domains (30 candidates: 9 / 20 / 1), 283 claims; development and engine are plans | new |
| R333 | The system surface: 51 classes in 20 groups, 452 enumerators (89 root-gated, 57 conditional), a discovery mode per class per family, cross-OS correspondence as claims | new |
| R334 | Exhaustiveness proved: universe census, coverage diff, negative claims, mode declared — the probe fails otherwise; all nine families probed (357 records, 304 with capture, 1,416/1,967 pairs, 662 residue / 109 gaps, 844 negatives, 4,631 claims) | new |
| R335 | The harvest is one native VM per family from a pinned cloud image (URL + sha256), no host mounts, captured booted, verify fails the build on any loss, trimmed, containers retired after the cutover audit | new |
| R336 | Snapshots keep their layout across the container → VM move; `_snapshot.json` gains `source: vm`, `pin`, `capture_date` | new |
| R337 | Card schema v1.2: `subcommands[]` envelope; 8,381 nodes on 716 cards, 65,371 options, 79,288 claims on 5,498 subjects; `[]` + `pending` where none was captured | new |
| R338 | Lingual vendoring and the gate: v1.1 for spans, v1.2 where the anchor is < 200 words (short-anchor leniency, evidence vocabulary, P4 aspects, G-L6); knob assets declare `fields.layer`/`fields.volatility` | new |
| R339 | The context plan per kind (`ctxplan-v1`): main block + named additional blocks with role, feed, source, budget, rule; assembled at dispatch; auxiliaries stay in the store | new |
| R340 | The mappable-field inventory per subject class and the textual sectioning (segmentation, never a per-field prose template) | new |
| R341 | The design is verified on the holdout before any long produce: 599 cases (420 dev / 179 holdout); plan adopted where it gains, main-only where it does not | new |
| R342 | Produce model 4B `card.description` with the cut (30 % → 60 %); ultra card driver 106.4 s/card, 3,539 eligible ≈ 104.6 h, 9/10 pass; option texts not produced | new |
| NFR86 | Ledger validation: 0 schema errors, `claim_id` recomputed, anchors sha-ok, 0 orphans, idempotent | new |
| NFR87 | Ledger parity: every store record reconstructs from its claims, 0 mismatches | new |
| NFR88 | Ledger scale: 2,612,947 claims, ≈ 5 GB JSONL + 1.72 GB index; queries through the index | new |
| NFR89 | Produce cost: 106.4 s/card, 3,539 cards ≈ 104.6 h; design verified before any long produce | new |
| NFR90 | Gate quality: support ≥ 0.80, 0 invented, literal support; the short-anchor rule only below 200 words | new |
| NFR91 | Census closure: a landscape is claimed only when its census is printed by code from the store | new |
| NFR92 | Surface proof: the probe fails the build if census, diff, negatives or mode is missing | new |
| NFR93 | VM verify: non-empty, superset of the container, structural, spot re-read, root-only marked, leak check | new |

### Open questions Q103–Q110

| Q103 | What is the lifecycle of a `proposed` subject? | open — reviewed promotion claim, never automatic | 59,435 proposed claims need a rule |
| Q104 | How does a query show the losing claims of a conflict? | open — a `conflicts` view | 4,458 conflict claims kept |
| Q105 | Is T7 text stored verbatim or as a pointer with a local cache? | open — pointer + cache; verbatim where the licence allows | 17 licence rows, one source unstated |
| Q106 | Claim-id granularity? | content-addressed sha256 — measured idempotent | — |
| Q107 | How does the ledger scale at ≈ 94k options × ~4 predicates × tiers? | open — partition by source and tier | 3–5× the current size |
| Q108 | Do doc pages need an evidence pack, or is the man-page block sufficient? | open — ablate the additional blocks | the holdout covers kinds, not pages |
| Q109 | Is exit-status semantics curated (T5) or parsed from the docs store? | open — 1 of 24 manager pages states it, in prose | no EXIT STATUS section captured |
| Q110 | Does the ultra → 4B corpus take only accepted rows or also failed ones? | open — accepted first, failed kept beside it | P7's first holdout evaluation |

## 2-R78–2-R80 additions (v3.7.1 — measurement only; `../codex-engine-spec-v3.7.1.md` §34.14–§34.17, Annex V)

No new ids. The three rounds measured — the development and engine capability censuses (2-R78), the runtime capability query (2-R79) and its gap fixes plus the paraphrase lexicon (2-R80) — and corrected three v3.7 claims (development and engine built, the ledger at 2,614,915 claims, the query index 194 records / 7,473 members); the errata list is Annex V §V.3.
