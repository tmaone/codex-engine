# Requirements register

Derived from the eight-turn conversation (`../00-source/codex-ai-specification.transcript.md`) and
analysed in `turn-by-turn-analysis.md`. IDs are stable; the specification
(`../10-specification/codex-engine-spec-v0.1.md`) cites them and its §20 maps them back.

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
| NG1 | Kernel module, FUSE filesystem, or anything requiring a kernel extension | T2 says "in systems level sense"; a userspace process reading the same sources is what he described |
| NG2 | Package manager or installer | T6: leverage brew/apt/nix, do not replace them |
| NG3 | General-purpose scripting or a bash replacement | T4 asks for a manipulation grammar, not a language |
| NG4 | Cloud service, telemetry, remote index | NFR7; the corpus is local config |
| NG5 | Running a large (multi-GB) model at runtime | T7 explicit refusal |
| NG6 | Multi-user / multi-tenant daemon | T5 "per-user/and per-agent"; per-user process, per-user state |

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
