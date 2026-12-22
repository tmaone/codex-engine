# Codex Engine — Specification v2.1

**Edition 2.1** — Edition 2 plus the round-13 research: the `sys` taxonomy leaf by leaf (Annex L) and the NL→chain prior art (§27.15, §26.13); new: the root taxonomy (`sys`), the core-ideas chapter, the end-to-end chain and agent chapters, the semantics/fusion/models chapter, the chains chapter, scheduling and implementation notes.

| | |
|---|---|
| **Version** | 2.1 — Edition 2.1 (four parts, annexes A–L; round-13 research folded) |
| **Date** | 2026-12-20 (v0.1–v0.5) / 2026-12-21 r12 / 2026-12-22 r13 |
| **Working name** | `codex-engine` — see Q5, the name is not settled |
| **Source of truth** | design intent: this file · requirement wording: `../01-analysis/requirements-register.md` · external facts: `../02-research/verification-log.md` |
| **Derived from** | the 8-turn conversation in `../00-source/codex-ai-specification.transcript.md`; review rounds 1–13 |

## Contents


**Part I — Conception**

- 1. The project: what it is, why, and the principles
- 2. Purpose
- 3. Goals and non-goals
- 4. Users and surfaces
- 5. The core ideas, one by one

**Part II — Architecture**

- 6. Architecture
- 7. Data model and addressing
- 8. Language (new in v0.2, from C3)
- 9. Subsystem: coherence
- 10. Configuration planes (new in v0.6, from C44–C48)
- 11. Toolchains and the grounding layer (new in v0.8, from C51–C52)
- 12. Domains, subdomains, and development (new in v0.10, from C56–C57)
- 13. Knowing what exists: the file-type universe and the package catalogues (new in v0.11, from C58–C60)
- 14. Top-down grounding: from a sentence to a chain (new in v0.12, from C63–C64)
- 15. Natural language: intent, plan, capabilities (new in v0.7, from C50)
- 16. The execution contract: frontend → daemon → result chain (new in v0.12, from C61)
- 17. Interfaces
- 18. Service attachment, installation and updates (new in v0.9, from C53)
- 19. Security and privacy

**Part III — The system end to end**

- 20. The execution chain, end to end
- 21. The terminal workspace (new in v0.3, from C16–C23)
- 22. Sessions: the journal (new in v0.4, from C24–C27)
- 23. The agent surface, end to end

**Part IV — Implementation and algorithms**

- 24. Subsystem: write path
- 25. Subsystem: discovery (recall)
- 26. Semantics, fusion and the models
- 27. Chains: synthesis, resolution and execution
- 28. Scheduling, arbitration and jobs
- 29. Implementation notes

**Annexes**

- Annex A — Definitions (glossary)
- Annex B — Functional requirements
- Annex C — Non-functional requirements
- Annex D — Milestones
- Annex E — Decisions
- Annex F — Open questions
- Annex G — Traceability
- Appendix H — Where verification changed the design
- Annex I — Performance budgets
- Annex J — Testing
- Annex K — Status and how to read this document
- Annex L — The `sys` taxonomy, leaf by leaf (round 13 research)

### Chapter briefs

Each chapter opens with an **In brief** note — *Concept*, *Basis*, *Stance*, *Implementation*, *Edges* — and each part with an opener saying what it answers and where its boundary lies.

---

---

# Part I — Conception

*Chapters 1–5: the project · purpose · goals · users and surfaces · the core ideas*

**What this part answers.** what the system is for and what it is, at the level of ideas: the problem and its three costs, the four objects that carry the design (cell, gate, request, ground), the fifteen principles, and each core idea — the graph, acquisition, grounding, indexing, recall and fusion, semantics, linguistics, the models, intent and the chain, transactions and sessions — with what it makes possible.

**Boundary.** No mechanism lives here. If a sentence belongs to a chapter in Parts II–IV, this part only names the idea and points at the chapter.

**Commentary.** Part I is the conceptual register the user asked for in round 13 (C82): the functional characteristics gathered at the level of ideas, drawing on all eleven rounds and their research, without re-deriving any of the design.

---


## 1. The project: what it is, why, and the principles

This part did not exist in v0.1–v0.12. It is the entrance: what the project is for, what it is
made of, the principles that hold it together, and four walks through it. The numbered chapters
that follow are the specification proper; everything here is either their summary, their
constitution, or a map between them. Nothing in this part is normative where it conflicts with a
numbered chapter — the chapters win, and this part is corrected when they move.

### 1.1 The project in one paragraph

**Codex Engine** is a local, per-machine runtime, written in Rust, that turns the part of a
computer people actually argue with — the environment variables, the `$PATH` binaries, the
configuration files of every format, the installed shells, the package managers, the toolchains,
the files, the network, the running services — into **one lazily materialised, typed, addressable
graph**, and serves that graph to two clients over one state: an interactive terminal workspace
for the person at the keyboard, and an MCP surface for AI agents. On top of the graph it offers a
language to read and change it, a write gate that makes every change validated, atomic and
reversible, a session journal that records what was asked and done, a grounding layer that turns
tools and package catalogues into known capabilities, and an intent compiler that turns a sentence
into a typed, reversible, verified transaction. It exists to **replace a procedure with an
address** (§2).

### 1.2 The problem

Today, a machine's own state is queried by doing things to it. Want the temp directory? Read four
files and guess. Want to change a path? `grep`, read, edit, hope. Want "the recent photos I
downloaded"? An agent lists directories, checks dates, hashes files, uploads the list to a model,
and still cannot be sure it found the right ones — each step paying tokens and each step a guess.
Three costs follow, and every feature of this project answers one of them:

| Cost | What it looks like | What answers it |
|---|---|---|
| **Discovery** | where is it, which file, which shell, which plane | the graph and its domains (§7), recall (§25), configuration planes (§10), type records and catalogues (§13) |
| **Execution** | how to do it here, with what, in what order | the language (§8), capabilities and toolchains (§11, §15), contracts (§16), top-down grounding (§14) |
| **Risk** | did it work, what did it change, can I undo it | the write gate (§24), postconditions and verification (§15.6), the journal (§22), transactions and undo (§15.9) |

The asymmetry that organises the design: **reads are the contract, writes are the risk** (§2,
principle 2). Reads can be lazy, cached and approximate with a provenance; writes cannot.

### 1.3 The idea

Four objects carry the whole design:

1. **A cell** — one addressable position in the graph: `shell.fish.config.functions.greet`,
   `env.TMPDIR`, `dev.lang.rust.version`, `container.docker.ps`, `net.listeners`. A cell has a
   value, metadata facets (`@source`, `@tier`, `@desc`, `@writable`, …), provenance, and a liveness
   state (§7.1–§7.4). Nothing exists below a resolver until it is asked for: the graph is a view
   over the live machine, not a copy of it.
2. **A gate** — every change is a patch to a real block of a real file (or a consented API call),
   computed against a content hash, validated against the format adapter, snapshotted before the
   commit, and testable by the reader it was written for (§24). There is no "edit and see".
3. **A request** — either a cell path (resolve it), a fuzzy name (recall candidates, §25), or a
   sentence (an *intent*, §15) that compiles to a **contract** (§16): a typed DAG of steps with
   preconditions, postconditions, a dry-run form and an undo, executed by the daemon, returned as a
   **result chain**, and recorded as a **transaction**.
4. **A ground** — the growing map of what this host can do: its toolcards, types, catalogues,
   toolchains, domains and capabilities (§11–§13, §14). Grounding is ours, not a model's: a model
   may parse a sentence or propose a source range; it never writes the command (§11.5).

### 1.4 What it does — the functionality map

| Functionality | What you get | Specified in |
|---|---|---|
| **Live graph** | every cell resolvable, lazily, with provenance and tiers; 14 root domains by v0.12 (`fs env bin config shell pkg comp ctx fn jobs dev container net` + `hist`) | §7 |
| **Prompt and language** | dotted cell paths, postfix pipelines, functions as nodes, typed switch schemas, scripts, an AST, a REPL and a CLI that speak it | §8 |
| **Write gate** | plan → validate → snapshot → commit → undo; anchored plans; compare-and-swap on every write; managed files refused with a reason | §24, §9.4 |
| **Recall** | one discovery op: fuzzy + lexical + semantic, fused into self-sufficient **cards** | §25 |
| **Sessions and journal** | every step of a user or agent session recorded in an append-only, prefaced, digest-checked file; query the preambles first | §22 |
| **Terminal workspace** | panes, hosting external TUIs, contextual micro-panes, two bars, find modal, depth, glyphs, 25 themes, motion | §21 |
| **Configuration planes** | the same variable seen at its system, login, shell, program, daemon, agent and session planes, with a root-tree view and a centred edit modal | §10 |
| **Intent and contract** | a sentence → typed plan → dry-run → confirm → execute → verify → report → transaction; and the wire envelope every frontend uses | §15, §16 |
| **Toolchains and grounding** | named enablement layers; capability → providers; tool cards from man/help/completions; artifacts and cleanup | §11 |
| **Development domain** | `dev.*` subdomains with curated default and optional toolsets, languages, filetype views, LSPs; the `container` root | §12 |
| **Knowing what exists** | the merged type universe (MIME, UTIs, magic) and the package catalogues with popularity and intent classification | §13 |
| **Top-down grounding** | a phrase resolved to a chain, slots filled from the graph or offered as ghost text and popup | §14 |
| **Running on the machine** | launchd/systemd/OpenRC attachment, install scopes, interruption-free updates, the daemon segment | §18, §21.7.2 |
| **Safety, speed, proof** | grants and containment, budgets, a fixture corpus and fuzzing | §19, Annexes I–J |

### 1.5 What it refuses to be

The non-goals of §3 are as binding as the goals. The project is **not** a package manager (it uses
the native ones and offers Nix as an option, never replaces them); **not** a shell that competes
with yours (it hosts TUIs and reads your rc files; it does not become your login shell); **not** an
LLM wrapper (a model is optional, small and bounded to parsing and proposals); **not** a daemon
that takes the machine without asking (two scopes, consent for installs, drains instead of kills);
**not** a chat, and **not** a web search engine. The discipline behind these refusals is three
lines long: **nothing silent, nothing irreversible without consent, nothing guessed.**

### 1.6 Design principles — the constitution

§2 listed six principles from the source turns. Eleven rounds added consequences; here is the
whole constitution, each principle with the move it forbids. Later chapters cite these; a
proposal that violates one is wrong by construction and must amend the principle explicitly.

| # | Principle | Forbids |
|---|---|---|
| **P1** | **Address, not procedure.** A path, not a script of guesses. | making a user loop over files to find what a cell could name |
| **P2** | **Reads are the contract; writes are the risk.** Every write is block-accurate, validated, atomic, reversible. | any edit that is not a validated patch with an anchor |
| **P3** | **Two equal clients, one state.** The person and the agent see the same graph through the same schema. | a TUI-only feature an agent cannot reach (or the reverse) |
| **P4** | **Grounded to this host; the machine is the source of truth.** A live read outranks a remembered value. | reporting a cached config value when the source is reachable |
| **P5** | **Evidence over assertion.** Provenance, confidence and a source with a date on every claim we make about the outside world. | an undated number, an unattributed fact, an "it is known" |
| **P6** | **Reversible by default; defer instead of interrupt.** Snapshots, undo, trash not `rm`; a busy job delays an update. | killing a running job to make room |
| **P7** | **Everything is a candidate; the licence is a column.** Nothing is dropped for its licence; packaging is decided per item. | excluding GPL, CC or unknown-licence options by default (§3.3) |
| **P8** | **Grounding is ours, not the model's.** The model may parse or point into a document; it never composes a command. | letting an LLM write the bash |
| **P9** | **Grow on demand.** Seed the system layer at first start; acquire and ground what a request needs. | a crawl, a speculative install, a silent fetch |
| **P10** | **The user's unawareness is a design target.** Surface the candidates that exist with pros and cons. | answering only with the tool the user named |
| **P11** | **Canonical over ad-hoc.** The documented form of a thing; a workaround is labelled and paired with the canonical path. | inventing a private format where a standard one exists |
| **P12** | **Keyboard first, mouse included; motion serves change.** Every pointer action has a key; nothing moves without a change behind it. | animation as decoration; a mouse-only action |
| **P13** | **Small surface, deep reach; extensibility approaches zero cost.** | a feature that needs code per format where discovery would do |
| **P14** | **Secrets are handles; redaction is at write time and on export.** | a secret in a journal, a plan, a log line or a plane file |
| **P15** | **The document is a contract too.** IDs, provenance marks, dated verification, one review round at a time. | asserting a claim the verification log cannot point to |

### 1.7 Architecture at a glance

```
                ┌────────────── frontends (clients) ───────────────┐
   TUI workspace │  repl / CLI │ MCP server │ scripts / cron jobs   │
                └──────────────┬───────────────────────────────┬───┘
                               │ one schema, one state         │ contracts (§16)
                    ┌──────────▼───────────────────────────────▼───────────┐
                    │                    daemon (per machine)               │
                    │  gate & commit (§24) · graph & epochs (§7, §9)       │
                    │  recall & index (§25) · sessions/journal (§22)        │
                    │  scheduler & arbitration (§16.6) · planes (§10)       │
                    │  grounding & toolcards (§11) · catalogues (§13)       │
                    │  intent compiler (§15) · slot resolver (§14) · net    │
                    └─────┬──────────────┬───────────┬───────────┬──────────┘
                    ┌─────▼─────┐  ┌─────▼─────┐ ┌───▼────┐ ┌────▼─────────┐
                    │ broker    │  │ journal   │ │ caches │ │ store/state  │
                    │ (models,  │  │ files     │ │ (idx,  │ │ snapshots,   │
                    │  rerank)  │  │ (append)  │ │  dumps)│ │ txn, locks   │
                    └───────────┘  └───────────┘ └────────┘ └──────────────┘
```

- **State lives in the user's own directories** (`~/.local/state/codex`; on macOS under
  `~/Library/Application Support/codex`), the socket in the runtime directory, nothing in `/etc`
  or `/usr` unless the user installs a system service (§18.3).
- **The machine's service managers** supervise the daemon (launchd, systemd, OpenRC) or it runs
  in the foreground where none exists (§18.1).
- **One worker per user** in `machine` mode; on a personal machine the daemon is the session (§6.2).

### 1.8 Four walks through the system

### Walk A — a sentence, a move, a verification (the user's path)

> `? move my recent photos I have downloaded to my photos archive`

1. **Intent** (§15.1) — `?` opens the intent endpoint; the sentence is parsed into six intent
   fields: goal *move*, objects *recent + downloaded + photos*, destination *my photos archive*,
   success implied, no fallback.
2. **Grounding the nouns** (§15.3, §14) — *recent* = mtime within 7 days (stated in the dry-run);
   *downloaded* = the disjunction WhereFroms ∪ quarantine ∪ Downloads membership, recorded per
   file; *photos* = magic/UTI `public.image`, not the extension; *my photos archive* =
   `~/Pictures/archive`, proposed because no alias exists.
3. **Capability** (§15.4, §11.3) — `capability.move.files`: `mv` present, so no install. On
   macOS `capability.import.photos` also resolves to `Photos.app` (scriptable import, `skip check
   duplicates`); on Linux only the filesystem route exists and the plan says so.
4. **Plan** (§15.5, §16.3) — `enumerate` → `move` (precondition: destination is a directory) →
   `verify` (`dst.count == before + n`; `Photos.sqlite` `ZASSET` count on macOS) → `report`, with
   `dry_run: mv -n` into a staging path, `undo: move-back`, `compensable: true`.
5. **Dry-run** (§15.5, §16.5) — "14 photos (3.2 GB) in `~/Downloads/trip-2020`, newest
   2026-12-18, 3 with WhereFroms, 0 destinations missing" — the confirmation screen.
6. **Execute** — daemon queues it (priority `interactive`), leases the destination path, runs the
   nodes as jobs, adopts nothing else.
7. **Verify and report** — `dst.count == 14 ✓`, `src.count == 0 ✓`; summary one line; the
   transaction `txn.<id>` links intent, plan, job, audit entry, the snapshot and the session step.
8. **Undo** — `txn.<id>~undo` moves them back (or restores from Trash/Photos' Recently Deleted).

### Walk B — an agent, a capability that is missing, and a report (the agent's path)

> an agent calls `intent.plan({text: "deduplicate ~/Downloads and ~/Pictures/old", dry_run: true})`

1. **Capability search** — `capability.dedupe.files`: `fdupes`, `jdupes`, `rmlint`, `fclones`.
   None installed → the catalogue (`pkg.brew.catalog.*`, `pkg.nix.catalog.*`, §13.5) offers
   candidates ranked by fit 0.45, popularity 0.20 (dated, sourced, ecosystem-normalised),
   maintenance, licence, size; `rmlint` and `fclones` come back with pros and cons (§13.6).
2. **Ensure** — the plan carries an `ensure` step (install via nix; consent or an agent grant for
   `pkg.install`), with its own dry-run and uninstall.
3. **Enumerate** — size → partial hash → full hash (the model never sees contents); evidence is a
   sample of at most 20 items and 4 KB (§15.8).
4. **Act** — hardlink-or-trash with `undo`; the plan runs only after grant.
5. **Verify** — reference unchanged, re-hashes match, redundant count 0; `du` is not used as a
   savings metric (§15.6).
6. **Report** — "duplicated 2 folders; 12 files hardlinked; 0 deleted; verified", returned as a
   structured object plus the user-visible line. The model's whole job was to state the intent and
   read the report; it never ran `ls` once.

### Walk C — a read that is a question about planes (no write)

> `env.TMPDIR@layers` — why is `TMPDIR` different in the app?

The cell's layers show: `system` (nothing set in `/etc/paths`), `user-login` (launchd domain is
empty — `launchctl getenv TMPDIR` returns nothing), `user-shell` (`/bin/zsh` export gives
`/var/folders/…/T`), and the program plane. The planes view (§10.6) draws the root tree of planes
with the variable on the left and the plane on the right; the answer is the chain, and the OS
value is explained by `confstr(_CS_DARWIN_USER_TEMP_DIR)`, not by a file. Nothing is edited.

### Walk D — an update while a job runs (the machine's path)

The user upgrades the package. The daemon prepares the new generation, stops accepting writes,
lets the running job finish inside its 60 s drain budget, hands the listening socket over
(supervisor-owned or `SCM_RIGHTS`), verifies `/health` (10 s ready, 5 s health), flips `current`
and keeps the previous generation. The TUI reconnects with `session.resume(id, since)`, its
prompt buffer and panes untouched; the staged confirmation is re-validated against its anchor; the
user sees one line: *"daemon updated to 0.13.0 · session resumed"*.

### 1.9 How the parts fit

| Part | Question it answers | Chapters |
|---|---|---|
| **0 · The project** | what is this, why, how does it hang together | this part |
| **I · Foundations** | what is promised, to whom, in what terms | 1–5 (status, purpose, definitions, goals, users and surfaces) |
| **II · Requirements and architecture** | what must be true, how the parts are built, what the model is | 6–10 (FR, NFR, architecture, data model, language) |
| **III · Engine subsystems** | consistency, writes, discovery, interfaces | 11–14 (coherence, write path, recall, interfaces) |
| **IV · The workspace and its environment** | what the person works in; what is recorded; where configuration comes from | 15–17 (workspace, sessions/journal, planes) |
| **V · Asking, grounding, executing** | how a request becomes a verified change | 18–23 (intent, toolchains, dev, knowledge, contract, top-down) |
| **VI · On the machine** | install, update, safety, speed, proof | 24–27 (service, security, budgets, testing) |
| **VII · Reference** | decisions, open questions, traceability, lesson appendix | 28–31, Appendix H |

**Reading paths.** *Newcomer:* Part 0, §2, §3, Walk A (0.8), then §21. *Implementer:* §6–§17,
§11, §16, §19–§J. *Reviewer of decisions:* §E–§F with §B. *Agent builder:* §7, §8, §17, §15,
§16, §14. *Operator:* §18, §10, §19. **Status:** §C, §9–§25 and §19–§J have not been reviewed
yet (§K); everything else has at least one round behind it.

### 1.10 Conventions and provenance

- **Marks.** `(binding Tn)` — the user said it in turn *n* of the source and it holds unless he
  changes it; `(adopted)` — proposed and never objected to; `(spec)` — added here because the
  source did not address it or verification showed the source's version would not work.
- **IDs.** `G`/`NG` goals, `R`/`NFR` requirements, `D` decisions, `Q` open questions, `C` review
  comments, `V` verification rows — all in the register (§B, §E–§G) and cited by number.
- **Rounds.** Every round is recorded first as a `review-round-N.md` with C-numbers, answered by
  a fan-out research pass into `docs/1-specification/02-research/` (with host probes where possible), and applied
  as a new cumulative version. Changelog-per-round lives in §K and `CHANGELOG.md`.
- **Citations.** `§N` is a chapter here; `../02-research/<annex>.md` is the research; `Vn` is the
  verification row; host measurements are dated 2026-12-21.

### 1.11 Status, review, and the research agenda

**Reviewed.** Annexes A–H and K, chapters 2–8, 10–19 and 24 have been through at least one
review round. **Not yet reviewed** (review scope stopped at Annex C, and later chapters inherited
the gap): Annex C (NFR prose), §9 (coherence), §25 (recall), §19 (security), Annexes I–J
(budgets, testing). Chapters 5, 20, 23 and 26–29 are new in Edition 2 and unreviewed by nature.

**The main open questions and their candidates**, with the default we would take if forced (all
others are §F):

| Q | Question | Candidates | What would settle it | Default if forced |
|---|---|---|---|---|
| Q1 | How does a routine capture an arbitrary binary — recipe or generic proxy? | recipe per binary; generic `CommandProxy` with parsed `--help`; both, proxy first | a spike on 20 common binaries measuring parse success | both, proxy first |
| Q5 | Is the name `codex-engine` to be kept? | keep; rename to something neutral | a trademark check and the user's preference | keep |
| Q41 | What is the second configuration view? | a graph view (nodes/edges of the plane tree); a diff/timeline view of changes | the next review round | timeline of plane changes |
| Q49–Q56 | Intent endpoint details (`?` syntax, 7-day window, per-install consent, evidence page size, immutable plans, model need, undo journal, nearest capability) | — | user review of §15 | as written |
| Q57–Q62 | Optional model; baseline auto-install; extension families; toolchain per workspace; gc rule | — | a trial on the host | as written |
| Q63–Q69 | Service scope, drain budget, generations, handoff mechanism, motion default | — | a macOS + systemd VM test | as written |
| Q70–Q76 | Toolset defaults and thresholds, container root, terraform default | — | dry-run against the catalogues | as written |
| Q77–Q83 | Seeds, popularity sources, weights, Nix offered, option parsing | — | the catalogues measured | as written |
| Q84–Q92 | Contract and slot details (`uncertain`, popup size, Enter/ghost, deny lists, public IP caching) | — | §16 and §14 review | as written |

**What we still owe research** (known unknowns, not yet a round): the cost of a full Homebrew
analytics join on a slow machine; the size and refresh cost of a merged type seed once translations
are included; whether a tiny model can be dropped entirely after the grammar parser is written
(Q54, Q57); and the second configuration view (Q41).

### 1.12 Inspirations and lineage

| Source | What we take | What we leave |
|---|---|---|
| **Plan 9 / rio / acme** (the screenshot in `docs/1-specification/03-inspiration/`) | everything addressable; a flat, calm, text-first desktop; the tag line as prompt | the research OS; the bitmap-font aesthetic is honoured in spirit, not copied |
| **Nushell** | cell paths, structured pipelines, typed signatures, `oneof` slots | its shell as the host shell — we host shells, not replace them |
| **fish** | completions with descriptions, autosuggestions (the ghost-text model) | — |
| **tmux / zellij** | panes, sessions, a status line as data | a multiplexer: hosting external TUIs is a feature (§21.5), not the architecture |
| **Emacs** | an environment that is extended, not configured; introspection as a first-class command | the Lisp machine; our extension language is the graph language (§8) |
| **Nix** | declarative definitions, content-addressed store, an option system as a map of configuration | making it mandatory: it is offered, never required (§13.8) |
| **Terraform** | plan → apply with a state anchor, a machine-readable plan JSON, stale plans refused | a single cloud-shaped model |
| **git** | content hashing, epochs as a compare-and-swap, `add -p` as granular picking | — |
| **systemd** | unit transactions, job queue and conflict resolution, watchdog | its unit syntax; each manager keeps its own (§18) |
| **btop / htop** | braille histograms, live metrics attached to the thing measured | full-screen monitors as the main view |
| **VS Code** | command palette, settings scopes, the status bar as segments | the GUI and its extension marketplace |
| **jq / yq / miller** | one small query language per format, composable | 14 dialects: one language over the graph (§8) |
| **Ansible / Chef** | idempotent configuration and a recap | remote push orchestration; this is per-machine |
| **The modern CLI class** (ripgrep, fd, fzf, bat, eza, delta, dust, hyperfine, zoxide, tealdeer, …) | the curated baseline toolchain (§11.3) and the aesthetic bar | bundling binaries we do not own: they are acquired through the package manager |
| **macOS LaunchServices / UTIs, freedesktop shared-mime-info, IANA media types** | the type systems we merge into one record (§13.2) | any single one as the authority |

---


## 2. Purpose

> **In brief** — *Concept:* what the project is and the move it makes: from a procedure to an address — resolve, recall, mutate · *Basis:* source turns T2–T5 · *Stance:* the asymmetry: reads are the contract, writes are the risk · *Implementation:* a local Rust runtime, one daemon per machine, two front ends (TUI, MCP) over one state · *Edges:* the name is not settled (Q5)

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

These six are the source's own; eleven review rounds turned them into the fifteen principles of
**§1.6**, which is the constitution this edition is written against — each with the move it
forbids — and which later chapters cite by number (P1–P15).


## 3. Goals and non-goals

> **In brief** — *Concept:* what success looks like — goals with the condition that says each is met — and the non-goals that bound the work; §3.3's licensing policy · *Basis:* C49 for licensing; NG1–NG6 from the source · *Stance:* candidates are not filtered by licence; the licence is a column, packaging is decided per item · *Implementation:* goals carry acceptance conditions that the milestones (§D) refer to · *Edges:* NG1 (the general language) is set aside for now but must stay extensible

### Goals (each with the condition that says it is met)

| ID | Goal | Met when |
|---|---|---|
| G1 | One addressable, typed, live model of the machine's state | `resolve` on any of the seven domains returns a typed node with provenance, for a fresh shell and for a config file, without a prior scan |
| G2 | An agent resolves, recalls and mutates in one deterministic step instead of a search loop | For a stated intent, one `recall` produces cards that name the cell, and one `mutate` succeeds or fails with a reason — no follow-up discovery calls |
| G3 | The human has the same surface interactively | Ghost completion on cell paths, a facet inspector, and the same values the agent sees |
| G4 | Config mutation is block-level, comment-preserving, atomic, reversible | No write changes a byte outside the target block; every write is verifiable and undoable to a prior snapshot |
| G5 | Discovery is at the quality ceiling available locally | Hybrid recall beats BM25-only on the project's own query set, measured (§25.7) |
| G6 | Near zero-cost extensibility | A new binary in `$PATH` is addressable with no code; a new format needs one adapter, not a schema migration |
| G7 | macOS and Linux, multi-arch, multi-endpoint with per-machine defaults | One binary per platform; `shell.default` and `pkg.default` resolve correctly on both |
| G8 | Per-user and per-agent consolidation, grounded to the machine | Each agent has its own grants and audit trail over one shared graph; every node still reports where its value came from |

### Non-goals

| ID | Non-goal | Why |
|---|---|---|
| NG1 | Kernel module, FUSE mount, OS system extension — **for now** (C1) | T2's "systems level sense" describes a userspace process over the same sources; a FUSE layer adds a failure mode (the graph vanishes when the mount drops) and buys nothing the resolver does not already give. It stays a **not-goal, not a closed door**: the resolver and change-source boundaries are traits (`MountResolver`, `ChangeSource`) and stay object-safe so an OS-level projection (FUSE view, EndpointSecurity/kevent sensor, kext) can be added later without touching the model (§7.12, D28). Nothing in v0.2 ships, depends on, or is shaped around one |
| NG2 | A package manager or installer | T6 says leverage brew/apt/nix; Codex Engine reads their state and routes to them, it never installs. Refined by C2: support is *declared* (a default target set, §I.4) but never *demanded* — a machine that lacks the default still works with what it has |
| NG3 | A POSIX-complete shell replacement — **reversed in v0.2** (C3) | v0.1 treated the expression surface as a query grammar (D2). Round 1 rejected that: scripts, user functions and evaluated expressions are first-class. The language now lives in §8 (D23); what remains a non-goal is *POSIX compliance*, not scripting. Shell compatibility grows by declared levels L0–L3 (§8.7) |
| NG4 | A cloud service, telemetry, or remote index | The corpus is a user's local configuration; NFR4/NFR7 |
| NG5 | A multi-gigabyte model at runtime | T7: "I would avoid running a fully blown 8gb+ local model". Refined by C14: the ceiling is a *tier*, not a flat ban — `full` (best available jina, unbounded) or `lite` (≤ 300 MB RAM), (§I.5) |
| NG6 | Multi-user isolation by separate daemons — **revised in v0.2** (C4) | v0.1 said "one daemon per user". Round 1: one core daemon **per machine**, serving many users and many agents through isolated sessions; the per-user cost is a light worker that holds no model (§6.2, D21). Multi-tenancy across machines, and any cross-user visibility, remain out of scope |

### 3.3 Licensing: candidates are not filtered by licence (C49)

A standing policy, because round 6 asked for it explicitly and it applies to everything the spec
compares: libraries, fonts, glyphs, themes, models, dictionaries, data sets, tools and packages.

**Nothing is dropped from consideration because of its licence.** The default is to keep every
option, put its licence in the table beside it, and decide with it in view — "if it is available
and it is the better option, consider it, and figure the licensing afterwards". A licence that is
not permissive is a *fact about the option*, not a reason to pretend the option does not exist.

Three rules follow:

1. **The licence is a column, never a filter.** Every table in this spec that evaluates an external
   thing carries `licence` (or says `unknown`). "No licence stated" is a finding to check, not an
   exclusion; "GPL", "CC BY-NC-ND", "commercial", "proprietary" are noted with what they require:
   attribution, share-alike, source offer, no commercial use, per-seat purchase.
2. **The licence register decides the packaging, after the choice.** For each non-permissive item
   the spec records an entry — what it forbids, what it obliges, and the mitigation — and the
   mitigation is chosen, not assumed: attribution line (CC BY, OFL), optional install rather than
   bundling (commercial fonts, CC BY-NC themes), separate process or separate crate under its own
   licence (GPL libraries), link-and-fetch at build time (Nix), a purchase or the user's own copy
   (SF Mono, Berkeley Mono).
3. **Unclear stays visible and stays optional.** An item with no licence file is listed as
   `unknown`, usable only as a user option and never silently bundled.

This policy supersedes the licence-based exclusions written in v0.5–v0.6 (§21.18.1 fonts,
§21.18.3 themes): those items now sit in the candidate pool with their licence shown, and the
default set is a decision about shipping, not about eligibility. There is one hard limit that is
not about taste: the program's own licence and the licences it links must be compatible for a
*bundled* distribution; an incompatible option is still evaluated and can be used as an optional
component, a separate process, or a user-installed thing.


## 4. Users and surfaces

> **In brief** — *Concept:* who the system is for and through what surfaces: the terminal workspace, the repl and CLI, the MCP server; where the work happens (C5); users, sessions, agents (C4) · *Basis:* C4–C5; §6.2 · *Stance:* three clients, one graph, one schema; an agent acts on behalf of a user · *Implementation:* sessions are per-user; the MCP surface is the agent's only door · *Edges:* a second configuration view is still open (Q41)

Four surfaces, one graph, and a placement rule that says where work happens. The agent is **not** a
lesser client in capability — the same fields, the same operations — but it is narrower in
*authority*: a grant decides what it may touch (§19.2). This section answers C5 (where the
front-end/core split lies) and C4 (who a "user" is when the daemon is shared).

### 4.1 Surfaces

| Surface | What it is | Attaches as | Transport | Sees | May |
|---|---|---|---|---|---|
| **TUI** | Full-screen terminal app (ratatui): viewport, inspector, jobs/IO, status bar (R24) | the user (uid) | UDS to session worker | that user's session | read; write with the user's own authority (still validated, still snapshotted) |
| **REPL / CLI** | `codex get|set|recall|run|plan|apply|rollback|jobs|pkg|daemon` | the user (uid) | UDS, or embedded engine for one-shot reads | that user's session | read; write (same path as TUI) |
| **Agent** | MCP client — Hermes Agent or any other MCP host | (uid, agent id) | stdio bridge → UDS | that user's session, with the extra annotations of §4.3 | read; write within grant; exec within grant; never outside a root |
| **Library** | `codex-graph`, `codex-write`, `codex-lang` as crates | whatever the embedder is | in-process `Session` impl | as embedded | as embedded |

The bridge being a separate process per client is what makes "the same program at the same time"
work under the current MCP revision: MCP 2026-07-28 is stateless (V40) — there is no session to hang
graph state on — while the daemon holds the state and the epoch. The bridge is a translator with no
memory of its own. (MCP's statelessness is at the protocol layer; a *session* here is a daemon
concept, keyed by token and uid, not an MCP session.)

### 4.2 Where the work happens (C5)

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
  a user verb to a provider (`providers.toml`, §7.7), the fzf palette, the preview formatting and
  the per-surface hints are endpoint-side policy over core ops. What is *not* endpoint policy: the
  graph, precedence, adapters, validation, grants, audit.

The consequence for the agent: it sees a *superset* of what the TUI shows for the same node, not a
smaller one — the card fields of §25.1 (`hint`, `ops`, `desc_origin`, `match`, `@stale`) are
attached on the MCP side from the same node. C5's "larger attack surface for the agent" is a
property of the interface, not of a second API.

### 4.3 Users, sessions, agents (C4)

- A **session** belongs to one user (uid). It owns that user's mounts, overlay, write queue, ctx
  (cwd, aliases, history), grants and audit. On a personal machine there is exactly one; on a shared
  machine there is one per logged-in user, all inside the single machine daemon (§6.2).
- **Identity is kernel-verified.** The daemon reads the peer uid from the socket (`getpeereid` on
  macOS, `SO_PEERCRED` on Linux). An agent token subdivides authority *within* a uid; it can never
  move a session to another user. A client cannot claim to be someone else by protocol.
- **No cross-user visibility.** A session sees its own uid's roots plus T0 (§19.9). Another
  account's home is `E_FORBIDDEN` even when the file mode would permit reading it.
- **Agents are equal clients, narrower authorities.** Same fields, same ops, grants decide. What
  differs is what is attached: cards, hints, `@stale`, `ops`. If a future surface wants a different
  projection of the same node, it is a formatter, not a new API.


## 5. The core ideas, one by one

> **In brief** — *Concept:* the conceptual spine: graph, acquisition, grounding, indexing, recall and fusion, semantics, linguistics, the models, intent and slots, contracts and sessions — each in a paragraph, with what it makes possible · *Basis:* Part 0's walks and the research of rounds 6–13 · *Stance:* concept before mechanism; each idea earns its place in combination (§5.11) · *Implementation:* load-bearing: every later chapter elaborates one of these ideas · *Edges:* which of these ideas the review still finds under-specified (the list is §27.14)

This chapter is the conceptual spine of Edition 2. Each section names one idea, says what it is
in a paragraph, why the project needs it, and what it makes possible. Design is Part II;
mechanism is Part IV. Nothing here is new policy: it is the reading that the four parts exist to
support.

### 5.1 The graph

**What it is.** One addressable structure whose root is the machine itself and whose cells are
every value the machine can answer with: a file's parsed setting, an environment variable at its
plane, a binary's options, a package in a catalogue, a running process, a network listener, a
hardware attribute. Addresses are paths — `sys.storage.volumes`, `config.git.user.name`,
`dev.lang.rust.version`, `net.interfaces.en0.addresses`. Nothing is materialised until asked
for; every answer carries `@source`, `@tier`, `@confidence` and its epoch (§7).

**Why.** The alternative is a procedure per question, and procedures are unrepeatable, untestable
and unshareable. An address can be cached, invalidated, traced, cited in a plan, typed into a
prompt or handed to an agent.

**What it makes possible.** The same read from the TUI, the REPL and the MCP surface; a plan that
refers to values by address instead of re-deriving them; coherence rules that know which answers
must be re-read when something changes; and a root taxonomy (§7.14) that stays the same on every
platform even though the leaves are fetched by different commands.

### 5.2 Acquisition

**What it is.** The act of getting a thing that does not exist yet on the host: a package, a
binary, a completions set, a man page, a model. Acquisition is always an explicit step in a plan
(`ensure`), never a side effect of a resolution; it has a preview, a consent (or an agent grant),
an uninstall and an artifact record (§11.6).

**Why.** The graph cannot pretend a capability exists; but it also must not make the user find
and install the tool by hand before a sentence can be answered. The gap between *what could be*
and *what is* is where most agent workflows fail.

**What it makes possible.** "Is there a duplicate-file finder here?" — "Not installed; `fclones`
or `rmlint` would do it; install one?" The counter-offer for Nix (§13.8) is the same mechanism at
a larger scale, and the artifact ledger means everything acquired can be accounted for and
removed.

### 5.3 Grounding

**What it is.** Turning an external thing — a binary, a package, an option, a type, a service —
into a structured record the graph can reason on: a tool card with summary, synopsis, options,
environment, files, exit codes, examples, dry-run form and licence, each field with provenance
(`documented`, `verified`, `observed`, `inferred`). Grounding has six acts: discover, acquire,
probe, extract, assert, annotate (§11.4).

**Why.** Knowing that `mv` exists is not knowing what it does with `-n`, whether it needs `--`,
or what it prints on failure. Without grounding the model fills the gap — and a model writing
argv is exactly what the design forbids (P8).

**What it makes possible.** Deterministic argv synthesis; a `--help`-derived switch schema for
completion; dry-run forms that are real (`mv -n`, `rsync --dry-run`, `brew install -n`); honest
`unknown`s; and a learning layer where a card improves with the version of the binary that is
actually installed.

### 5.4 Indexing

**What it is.** Three overlapping indexes, built from different material: the **cell index**
(what the graph knows it can resolve), the **type index** (the merged MIME/UTI/magic record of
what a file is, §13.2), and the **catalogue index** (packages and their descriptions, §13.5–13.7),
plus the **tool-card index**. Each is a *build-time seed* plus a *runtime delta* (D119).

**Why.** A graph that is only lazy cannot answer "what is there that I have not asked for yet" —
and that is the question behind most discovery. "Find me a tool that does X" is a query over the
catalogue, not a cell read.

**What it makes possible.** Ranking candidates by fit and popularity; recognition of a file
before its extension is trusted; the slot popup that shows not only paths but *installable*
tools; the recall card that names the tool the user did not know existed (P10).

### 5.5 Recall and the fusion of signals

**What it is.** One discovery operation — `recall` — that fuses lexical (BM25 over names,
descriptions and cards), fuzzy (trigram/Levenshtein over identifiers), and semantic (dense
vector over descriptions and cards) retrieval into a single ranked list of **cards**, each
self-sufficient: kind, path or id, a one-line description, provenance, and the handle to resolve
it fully (§25).

**Why.** A user or an agent rarely knows the exact address. Three signals fail differently:
lexical misses synonyms, fuzzy misses paraphrase, embeddings miss exact identifiers. Fusing them
— reciprocal-rank fusion with weights, then an optional cross-encoder rerank of a shortlist —
is the established answer (round-13 research; the pipeline is §26).

**What it makes possible.** "the thing that shows disk usage" → `dust`, `du`, `duc`, `duf`;
"temp dir" → `env.TMPDIR@layers`; a typo-tolerant completion; and the guarantee that a miss is
reported as a miss with the nearest candidates rather than an empty set.

### 5.6 Semantics

**What it is.** The layer between text and cells: an annotation of what a thing *is for* —
capability (`dedupe.files`), category (`fs.disk-usage`), input and output types
(`files → files`, `dir → size`), and intent tags (`free space`, `find duplicates`). Semantics is
stored as facets on cells, cards and catalogue records, never as free text for a model to
re-derive (§13.7).

**Why.** Capability resolution is semantic: the request "find duplicates" must match a
capability, not a string. And the user's unawareness (P10) is exactly a semantic gap — they know
the goal, not the tool name.

**What it makes possible.** Capability → providers tables; candidate sets ranked by fit;
consistent classification across platforms (one taxonomy, many sources); and a taxonomy that is
itself a cell (`capability.*`, `domain.*`) so that "what domains do you know about" is a read.

### 5.7 Linguistics

**What it is.** Four languages, deliberately separated: the **cell-path language** (§8) for the
graph; the **option language** (a tool's switches expressed as a typed schema derived from its
card); the **slot language** (a chain skeleton with named holes, §14.2–14.3); and **natural
language**, which is not a language of the system but an *interface to the slot language*
(§15.1).

**Why.** Mixing them produces the usual mess: a shell string where a typed call was meant, a
regex where an address exists, an LLM writing argv. Keeping them apart gives each a parser, a
type, an error message and a test.

**What it makes possible.** A sentence compiles *down* to slots and a chain, never up from a
command string; the same chain can be shown as a sentence, as a skeleton, as a plan, as a
contract or as a command line; and the parser that understands "recent" is the same that
understands "7 days" because both are the `date` slot kind.

### 5.8 The models

**What it is.** Optional, small, local, bounded: an **embedder** (dense vectors for recall),
an optional **reranker** (cross-encoder over a shortlist), and an optional **parser** (a small
instruct model that turns a sentence into an intent record and a skeleton — JSON-schema
constrained, no commands). Three budget tiers: ≈200 MB, ≈700 MB, ≈1.5 GB (§26.9). Build-time
classification may use larger models; runtime does not need them.

**Why.** The model's job is the part a grammar cannot do: the novel sentence, the unanticipated
noun phrase, the label for a new category. Its job is never deciding what the argv is (P8).

**What it makes possible.** The luxuries of §15 get an extra door; and the door degrades: with
no model, sentences still parse when they match the grammar, and the TUI still completes from
the graph.

### 5.9 Intent, slots, and the chain

**What it is.** An *intent* is a sentence plus the fields that make it checkable: goal, objects,
destination, constraints, success, fallback (§15.2). Top-down grounding maps each field to a
slot (§14.1–14.3): an `enum` for a verb, a `path` or `glob` for an object, a `type` for a file
kind, a `date` for recency, a `tool` for the binary, a `lang` for an expression. Filled slots
become nodes; open slots are offered, never guessed. The result is a **chain** — a DAG of
nodes with preconditions, postconditions, dry-run and undo — the same DAG the bottom-up
parser would have built from a typed call.

**Why.** This is the project's main claim: the natural-language door does not lead to a shell
string, it leads to the same typed plan. "Move my recent photos" and
`fs.move(glob=…, dest=…)` are two spellings of one chain.

**What it makes possible.** Dry-run before anything happens; a plan compared to another plan
("what would change if I said today instead of last week"); a plan saved as a chain and run
again (a macro); a plan nested in another (inception); a plan an agent may propose and a person
may accept slot by slot.

### 5.10 Contracts, transactions, sessions

**What it is.** The **contract** is the wire form of the chain (§16): envelope, nodes, modes,
postconditions, satisfiability. The **transaction** is its record (§15.9): intent, slots,
contract, jobs, commits, snapshots, audit and journal in one id. The **session** is the
durable narrative of who asked what, in which workspace, with which outcomes (§22). Jobs are
the daemon's unit of work (§28); the write gate is how any node changes a byte (§24).

**Why.** Three different questions need three different records: *what was asked* (intent),
*what was executed and how* (contract/result), *what happened and what changed* (txn/session).
Collapsing them loses either replay or explanation.

**What it makes possible.** `~undo` on anything the txn touched; "why did TMPDIR change?"
answered from history; an agent resuming after a disconnect by contract id; a diff between two
sessions; audit for every write; and the journal being a file a human can read.

### 5.11 What the combination enables

Each idea earns its place only in combination. The end-to-end properties — a person types a
sentence, a plan appears, a dry-run shows what would change, one key runs it, verification
proves it, one word undoes it; an agent does the same through MCP with a token and grants; the
same chain runs from cron; a new tool is grounded the first time it is needed; the graph stays
true when the machine changes; the daemon updates while a job runs — are the subject of Part III.


---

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
| **Domain** | A top-level namespace with its own resolver: `env`, `fs`, `bin`, `config`, `shell`, `pkg`, `comp`, `ctx`, `fn`, `jobs` (extensible — §7.12). |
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
| **Toolchain** | A named, ordered set of enablement layers — OS userland, package managers, the curated baseline, extension families — written `darwin-arm64-brew+nix-ext[data]` (§11.1–19.2). |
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


## Annex E — Decisions

> **In brief** — *Concept:* the decisions, D1–D117: what was chosen, why, and whether it still holds · *Basis:* every round; marked `superseded` when replaced · *Stance:* a decision is a dated record with its argument; superseding it means a new row, not an edit · *Implementation:* the register mirrors these rows; the status column is the review's to change · *Edges:* D108 (Nix installer) was revised in v0.12 to the upstream installer

Status is `pending` for every row: none of these has been confirmed by the user in writing since the
conversation, and v0.1 exists to get that confirmation. `Reversal` states what would change the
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
| D108 | Nix offered once as a consented, reversible install (Determinate receipt preferred), footprint stated, recorded as artifact; never required | C60 | If the user declines, catalogues from the manager in use still answer | pending |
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
| D108 | (revised v0.12) Nix offered once via the upstream installer — receipted `NixOS/nix-installer` preferred, scripted installer = manual undo; nix-darwin present → Nix is managed elsewhere, not offered | C62 | None foreseen | pending |


