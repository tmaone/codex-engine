# Codex Engine — Specification v3.6

**Edition 3.1** — Edition 3.0 plus **round 17** (program-surface directive): the host's programs and what can be known about them — the surface assumption, origin and provenance, every documentation form (all help forms, man, info, doc trees, completions), the `ProgramSpec` record, the argument model, subcommands, the harvest job, the per-OS datasets and the model ladder — as **§32** and **Annex P**.
**Edition 3.2** — Edition 3.1 plus **round 18** (model-ladder and exclusion policy): **2B is the standard minimum** for documentation extraction, 0.8B is a *light* tier with reduced features (kept provisionally); output caps are derived from the schema worst case and raised wherever a capture truncates; **nothing is excluded from documentation capture** — deny-listed programs are documented in full and probed only inside a sandbox; the NixOS frame is a full `environment.systemPackages`-sized profile; evaluation set 150 programs with a four-level preamble ablation — as **Annex Q**.
**Edition 3.3** — Edition 3.2 plus **round 19** (the 150-program measurement): 2B with the `role+task` preamble is the standard extractor (P2), the role-only preamble is harmful and the system-context sentence is dropped; the grammar/schema proposals ranked by measured gain; 2B host requirements; NixOS `system` 838 vs `minimal` 481; the sandboxed denied-probe rule and the macOS doc-coverage audit — as **Annex R**.
**Edition 3.4** — Edition 3.3 plus **round 20** (the language blueprint): multiple dispatch over cell kinds (§8.9), three-tier namespace elevation and the prelude (§8.10), the canonical selector IR and its convergent spellings (§8.11), node-scoped environment overlays (§8.12), graph-mounted functions and builders (§8.13), units, broadcast and the hard boundary (§8.14), and Annex S.
**Edition 3.5** — Edition 3.4 plus **round 20 research** (2026-12-24): the dispatch, elevation and completion prior art (Julia, CLOS, extension methods, structured shells, type-directed completion) and the selector, env-scoping and job-dispatch prior art — corrections to §8.9–§8.13, a six-tier precedence, an explicit `mime` predicate, `unset`/`clear`, job handles.
**Edition 3.6** — Edition 3.5 plus **rounds 18–22** (the program-surface fold): the pinned engine and grammar pair (§30.5), the measured runtime knob profile and the mandatory prefix/KV state reuse (§30.7), the extraction pipeline (protocol `23`: card records, stages 0–6, gates G1–G8), the program graph (protocol `24`), the model ladder closed at 2B standard / 4B thorough with no light tier, the runtime grammar and slot evaluation, and both adapters closed no-go — as **Annex T**.

| | |
|---|---|
| **Version** | 3.6 — Edition 3.6 (four parts, annexes A–T; round 20 + its research, rounds 18–22 folded) |
| **Date** | 2026-12-20 (v0.1–v0.5) / 2026-12-21 r12 / 2026-12-22 r13 / 2026-12-22 r14 / 2026-12-22 r15 / 2026-12-22 r16 (implementation research) / 2026-12-22 r17 (program surface) / 2026-12-23 r20 (language) / 2026-12-24 r20 research / 2026-12-25 r18–22 fold |
| **Working name** | `codex-engine` — see Q5, the name is not settled |
| **Source of truth** | design intent: this file · requirement wording: `01-analysis/requirements-register.md` · external facts: `02-research/verification-log.md` |
| **Derived from** | the 8-turn conversation in `00-source/codex-ai-specification.transcript.md`; review rounds 1–14 and the round-15 model/learning directive · the implementation-research round (`2-research/2-R1`…`2-R14`, `2-10`, close-out `P1`–`P8`) · the round-17 program-surface directive and research (`21-codex-engine-program-surface-research.md`, `2-R15`…`2-R24`) · the program-surface extraction, graph, runtime and engine rounds (protocols `23`/`24`, `2-R25`…`2-R38`, close-out `P3`) |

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
- 30. Models and assets: the runtime we own
- 31. Learning: how the system gets better with use
- 32. The program surface: the host's programs and what we can know about them (new in v3.1, from round 17)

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
- Annex M — Round 14 review record (five-lens audit; C87-1–C87-37, accepted Option A)
- Annex N — Round 15 directive record (model runtime, learning, soft memory tiers)
- Annex O — Implementation research: record and amendments (round 16; R-IMPL-1…14, P1–P8)
- Annex P — Round 17 directive record (the program surface)
- Annex Q — Round 18: model floor, caps, and the no-exclusion rule
- Annex R — Round 19: the 150-program measurement
- Annex S — The language reference: grammar delta, aliases, worked examples (round 20)
- Annex T — Rounds 18–22: engine, knobs, ladder, extraction, graph, runtime (v3.6)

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
| **Live graph** | every cell resolvable, lazily, with provenance and tiers; 15 registered root domains (`sys env fs bin config shell pkg comp ctx fn jobs dev container net`; `hist` is the facet `@hist`, not a domain — §7.5, §7.14) | §7 |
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
   `dry_run: null` (computed by the engine's pure diff: stat, collision, `st_dev`), `undo: move-back`, `compensable: true` (round 14, C87-6: `mv -n` is no-clobber, not a dry-run).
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
| **I · Conception** | what is this, why, and the principles | §1–§5 |
| **II · Architecture** | how the parts are built and what the model is | §6–§19 |
| **III · The system end to end** | one request, the workspace, the journal, the agent | §20–§23 |
| **IV · Implementation and algorithms** | the write gate, recall, semantics and models, chains, scheduling, implementation notes | §24–§29 |
| **Annexes A–N** | glossary, requirements, NFR, milestones, decisions, questions, traceability, verification, budgets, testing, status, `sys` taxonomy, round-14 record, round-15 record | Annexes A–M, Appendix H |

**Reading paths.** *Newcomer:* Part 0, §2, §3, Walk A (§1.8), then §21. *Implementer:* §6–§17,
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
- **Citations.** `§N` is a chapter here; `02-research/<annex>.md` is the research; `Vn` is the
  verification row; host measurements are dated 2026-12-21.

### 1.11 Status, review, and the research agenda

**Reviewed.** Annexes A–H, K and L, chapters 2–8, 10–19, 24 and (round 14) the whole document have been through at least one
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
completion; dry-run forms that are real (`rsync --dry-run`, `brew install -n`, `nix build --dry-run`) and `dry_run: null` where a tool has none; honest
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
| `bin` | executables | `$PATH` scan, plus `/opt/homebrew/bin`, `/usr/local/bin` | 0/1 | `bin.sort` (binary), `bin.sort@version`, `bin.<name>.spec.*` (v3.1, §32.4) |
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

**Round-14 (C87-22) root registry.** `sys` is the conceptual machine root; the 15 registered root
domains of §7.5 (`sys env fs bin config shell pkg comp ctx fn jobs dev container net`) are top-level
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
fn_def    := [ "export" ] "fn" mount_path "(" params ")" block
mount_path := ident { "." ident }                    # fn files.markdowns(dir = ".") { … }
if        := "if" expr block [ "else" ( if | block ) ]
for       := "for" ident "in" expr block
while     := "while" expr block
match     := "match" expr "{" { pattern "=>" ( expr | block ) } "}"
assign    := [ "set" ] cellpath ( "=" | "+=" | "-=" ) expr          # mutation, gate of §24
expr      := pipeline
pipeline  := postfix { "|>" postfix }
postfix   := primary { "." segment [ "(" args ")" ] | "." "(" args ")" | facet | action | "[" brackets "]" }
facet     := "@" ( ident | string )
action    := "~" ident [ "(" args ")" ]
primary   := literal | cellpath | ident "(" args ")" | "(" expr ")" | block
literal   := number | size | duration | percent | string | "true" | "false" | "null"
           | "[" [ expr { "," expr } ] "]" | "{" [ key ":" expr { "," … } ] "}" | regex | glob_lit
string    := '"' { char | "{" expr "}" } '"'           # interpolation, fish-style
block     := "{" { stmt } "}"
pattern   := literal | ident | "_" | "_" "if" expr
lambda    := ident "=>" expr | "(" [ params ] ")" "=>" expr      # f => f.ext == "md"
brackets  := env_overlay | expr         # overlay if ENV_IDENT[=expr] list, else an index
env_overlay := env_bind { "," env_bind }
env_bind  := ENV_IDENT [ "=" expr ]     # ENV_IDENT matches ^[A-Z_][A-Z0-9_]*$
cmd_stmt  := verb_ident { arg_atom } { action }   # statement start only (D-2): copy a b
glob_lit  := "'" { glob_char } "'"      # '*.md' — a Query, not a Str (D-3)
```

Not in the grammar, on purpose: modules/packages (an `import` of a source file is enough in v0.2),
exceptions (`Value::Error` + `try`), generics, operator overloading, macros.

### 8.3 Semantics

- **Truthiness**: `null`, `false`, `0`, `""`, empty list/map are false; everything else true.
- **Equality and comparison** are **type-strict partial** relations: `PartialEq`/`TryOrd` per type
  (structural for `List`/`Map`/`Table`; IEEE-754 `totalOrder` or NaN-rejection for `Float`;
  `E_TYPE` for cross-type or cross-dimension comparisons such as `Size` to `Str`, and for
  unorderable `Regex`/`Closure`/`Stream`/`Opaque`).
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

1. After a `.` on a **value**, a segment is **always a child/field lookup**. Verb application is
   spelled `v.name(args)` or `v |> name`: `.` no longer falls back to a verb when no child exists
   (round 14, C87-21; the fallback let untrusted data name a verb and silently change semantics).
2. **Parentheses force the verb.** If a value has a child literally named `sort` and you want the
   verb, write `v.sort()`. If you want the child with an argument, quote it: `v."sort"`.
3. `v |> name args` is exactly the same call. There is one call operator, three spellings.
4. Order is the author's. `ps.sort.top(10)` = `top(sort(ps))`; `ps.top(10).sort` is also legal and
   means the other thing. No verb imposes a stage order; a verb declares which kinds it accepts
   (`@switches` includes the input type), so an inapplicable one is `E_TYPE` with the expected kind.
5. `ps.("fish").cpu` is `cpu(ps, "fish")` — shorthand for the common "filter to matching rows, then
   take a field" pattern.

6. **Call-style invariance (v3.4, D172).** `copy(a, b)`, `a |> copy(b)` and the statement-start
   juxtaposition `copy a b` are one `CallExpr` after parsing; the three spellings are surface
   only. Juxtaposition is allowed **only where a statement begins** with a known verb; inside
   expressions the language stays expression-first, so `copy a b + 1` is a call with three
   arguments, not arithmetic. The lowering pass that fuses the spellings is §29.1's pass 1.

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

**Dotted names (v3.4).** The same `fn` may be defined onto a graph path — `fn files.markdowns(dir)
{ … }` — which mounts it as a method on that path while the definition lives under `fn.*`; the
rules (naming, export path, shadowing, no ambient authority) are §8.13.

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

**`@methods` (v3.4, R-LANG-2).** A callable that is a generic verb carries `@methods`: a table of
`{signature, backend, undo, unit, cost, returns, @origin}` rows, of which `@switches` is the
single-row case. A plain program has one implicit method; `copy` has one per (source kind,
destination kind) pair. Dispatch over the table is §8.9; the derivation of a row from a card is
the same as the derivation of `@switches`.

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

**Round-14 (C87-29) `EffectSignature`.** Every toolcard option schema carries an
`effect: EffectSignature` (`read_path`, `write_path`, `create_path`, `delete_path`, `pkg_mutate`,
`net_io`, `pure`). One pure function `derive_effects(&Contract<Resolved>) -> EffectSummary` feeds
`GraphAnchor` read sets, §28.2 leases, §15.5 risk class, parallel commutativity, and the
no-undeclared-effects check (R209). Effects are derived statically from typed switch schemas
(`ExistingPath`, `CreatablePath`); a node's observed delta outside its declared effect fails the
node.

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


**Round-14 (C87-16) `EvalBudget`.** A script evaluated for an agent runs under
`EvalBudget { max_steps, max_depth, max_heap_bytes: 32 MiB, deadline }`, checked on every
allocation and loop back-edge; exceeding it returns `E_BUDGET` (never OOM). `StreamHandle`s are
capped at 16 per client with a 30 s idle TTL and explicit `stream.close`.

### 8.9 Methods and multiple dispatch (v3.4, R-LANG-2)

An action verb in the prelude is a **generic function**, not a single operation. `copy` is not one
program: it is a small table of **methods**, each keyed by the kinds of its arguments, and the
call dispatches on what the arguments *are* — a path, a config cell, an environment cell, a
table. This is Julia's multiple dispatch applied to the graph's kinds, and it is what lets one
word work across `fs`, `config`, `env` and a table without a sprawling `if` inside `copy`.

**The method row.** Every method has the same shape, and it is the same row whether the backend is
a Rust routine, a tool card or a mounted function:

```
Method := { verb, signature: [Kind, …], input?, backend, undo: UndoClass, unit, cost, returns,
            @origin: prelude | recipe | capability | mounted, @doc }
UndoClass := ExactInverse | CompensableWithResidual { note } | NonCompensable
```

`Kind` is the closed dispatch vocabulary — deliberately small, the same kinds `@switches` already
uses plus the cell kinds of §7: `ExistingPath{file|dir|any}`, `CreatablePath`, `File`, `Dir`,
`Collection<T>`, `ConfigCell`, `EnvCell{plane}`, `Cell<T>`, `Table`, `Stream`, `Builder`, and the
scalars (`Str`, `Int`, `Float`, `Size`, `Duration`, `Percent`, `Regex`, `Bool`). The subtyping is a
lattice: `File < ExistingPath`, `Dir < ExistingPath`, `Collection<File> < Collection<ExistingPath>`,
`ConfigCell < Cell<T>`, `Table < Collection<Record>`.

**The table for `copy` (the example the blueprint gave, spelled in our kinds):**

| Signature | Backend | Undo class | Notes |
|---|---|---|---|
| `copy(ExistingPath{file}, CreatablePath \| ExistingPath{dir})` | `fs.copy` — clone on APFS/ReFS, else `cp`/`rsync` by card | **ExactInverse** (remove the new target) | dry-run: `cp -n` into staging; destination basename or rename rule shown |
| `copy(Collection<ExistingPath>, ExistingPath{dir})` | `iterate` of the file method over the set | per-item `ExactInverse` in one txn | an `enumerate` node first; bound and counted |
| `copy(ConfigCell, ConfigCell)` | write gate patch of the destination block with the source's **typed** value (§24) | snapshot diff restore | source read in the graph, not a text copy; adapter validates both sides |
| `copy(EnvCell{planeA}, EnvCell{planeB})` | plane writer (§10.4): a config-file patch or a consented API call | plane undo | copying a secret copies a handle, never a value |
| `copy(Table \| Stream \| Record, CreatablePath)` | serializer by destination extension (`json`, `csv`, `toml`, `yaml`, …) | snapshot restore | the type decides the format; no implicit `Str` coercion |
| `copy(Table \| Stream, Clipboard)` | sink writer | **NonCompensable** | a clipboard write is never undoable; the contract says so before confirm |

**Dispatch.** `dispatch(verb, args, ctx)` runs one pass, no backtracking:

1. **Arity** — methods whose arity fits the argument count (with defaults filled).
2. **Applicability** — every argument's kind is within the parameter kind (lattice inclusion;
   `Any` accepts all).
3. **Specificity** — Julia's rule, simply stated: a method *A* is more specific than *B* when for
   every position *A*'s kind is a subtype of *B*'s and at least one is strictly narrower. The
   single most-specific applicable method wins.
4. **Ambiguity** — if several applicable methods are more specific than every other one and none
   beats the rest, the call is **ambiguous**: it becomes `SlotValue::Unbound(candidates)` — a
   popup for a person, `alternatives[]` for an agent (§16.12). First-defined order is never a
   tie-breaker (D173). The definition-time pass also checks the table for ambiguous pairs and
   records a warning, as Julia's method-ambiguity detection does.
5. **None** — no applicable method is `E_NO_SUCH_METHOD`, listing the nearest verbs and the kinds
   `copy` would accept.

The chosen method id is written on the contract node (`method: prelude.copy#2`), so the audit
record says *which* backend ran, not only which word was typed. A mounted method adds a row with
`@origin = mounted`; a capability adds rows with `@origin = capability` (its providers are the
methods, §11.3).

**What the round-20 research changed (v3.5, V313–V319).** Julia's manual is explicit that the
order of method definitions does not matter; its ambiguity is found at *call* time, and its
`detect_ambiguities` can be run earlier. We run that scan at **load time** — a table with an
ambiguous pair is reported when it is built (`codex lang check`), and the diagnostic names the
missing tie-breaker ("`copy(Collection<ExistingPath>, ExistingPath)` and `copy(List<Table>,
CreatablePath)` both apply; neither is more specific") — and the call-time path keeps the same
message. Three simplifications from Julia: **no `where` clauses, no diagonal rule, no invariance**
— a kind is a union of its subtypes, and that is all. A **union kind** is allowed in a signature
and beats a supertype by subset, but crossing unions (`Union{File,Table}` against
`Union{Path,Collection}`) create ambiguity, so a signature with non-comparable kinds passes the
load-time scan like any other. **No declared tie-breaker exists** (PowerShell's
`DefaultParameterSetName` is the precedent for one); without one, an ambiguous call is always a
pick. The table has an **epoch**; a contract node records the `table_epoch` it was resolved under
(our replacement for world age, §16.2's anchor includes it), and a later table change does not
re-point a resolved node. And **the built-in table is structurally immutable**: redefining a
prelude method is refused at definition time, not warned about — Julia's type piracy, which
silently replaces a method of `Base`, is the counter-example (in a probe a redefinition of
`Base.:+(Int, Int)` crashed the interpreter).

### 8.10 Namespace elevation and the prelude (v3.4, R-LANG-3)

`copy` has to be spellable without `prelude.copy` or `capability.copy.fs`. Elevation is how
unqualified names resolve, and it has exactly three tiers with a fixed precedence (D172):

| Order | Tier | Contents | Lookup |
|---|---|---|---|
| T0 | **Alias** | the data alias table `lang.aliases` (§8.10, Annex S.2) | a reserved name; cannot be shadowed |
| T1 | **Qualifier** | a written path — `fn.files.markdowns`, `bin.rg`, `capability.copy.*` | always wins; no search |
| T2 | **Cell at the path** | a bare `a.b` that names an existing cell | the **cell** wins over any method (soundness, C87-21); a call `a.b(…)` is T3 |
| T3 | **Mounted method** | `fn.<path>.<name>` overlays (§8.13): session > user > exported; two mounts of the same name at the same path is a parse error | a mounted method sits above a prelude verb — one confirmation, both candidates shown (§8.10, D-4) |
| T4 | **Prelude verb** | the core generic verbs, always in root scope | `copy move remove find list filter sort inspect diff set install run files data job process env`; plus the **contextual** verbs of the active domain (listed, never guessed) |
| T5 | **Capability** | an unqualified name matched against `capability.*` and the catalogue | unique → resolve; several → unbound (popup); none → `E_NO_SUCH_VERB` + nearest three |

**The order is total: T0 alias → T1 qualifier → T2 cell at the path → T3 mounted method → T4 prelude (with contextual verbs) → T5 capability.** The lookup stops at the first tier that has an answer; a lower tier is never consulted when a higher one matched, and the resolution records the tier and the node (`resolved_by: prelude`). The research adds the T2/T3 split: in most languages a member hides an extension (so a mounted overlay would be dead code), which is why D-4 **inverts** it — a mounted method is reachable by name on a call — and why the inversion is enforced structurally (the mount lives in `fn.*`; the built-in table is never edited) and paired with one confirmation plus both candidates shown. A shell's alias > function > builtin > external order (bash/zsh/fish) is the ancestor of this table; fish's `test`/`set` are unshadowable keywords, and zsh refuses a function on an alias name — the same shape as our T0. Contextual
elevation is **listed, not guessed**: the verb appears in completion with a `context` marker and
its origin, so "ps" inside a container domain is visibly that domain's `ps`; outside it, `ps`
does not suddenly mean something else. Capability lookup is the last resort and never a silent
one: a name that matches exactly one capability resolves; a name that matches several is a pick;
a name that matches none is an error with the nearest three by edit distance.

**Shadowing** (D-4). A mounted method (§8.13) with the name of a prelude verb shadows it for the
calling session after one confirmation from the author; the override is recorded in
`lang.shadowing` with its source path and can be removed. A prelude verb is never edited: the
mount is an overlay in `fn.*`, and an explicit `fn.<path>.<name>` (tier 1) always reaches the
mounted one. The prelude itself is a read-only cell — `lang.prelude` (members, `@version`) — so
"what can I type bare" is a read, not a manual.

### 8.11 Selectors and the canonical Query IR (v3.4, R-LANG-4, R-LANG-7)

Five spellings the user thinks of as the same thing lower to **one** structure, the canonical
selector, before anything is grounded or cached:

```
Query<T> := { root: CellPath, predicates: [Predicate], projection?: Field,
              order?: [Key], limit?: Int, recurse?: Bool, source?: NodeRef }
Predicate := ExtEq("md") | TypeIs(file|dir|symlink) | MimeIs("text/markdown") | GlobLit("*.md")
           | Regex(/…/) | NameContains(…)
           | SizeCmp(op, Size) | MtimeCmp(op, Duration) | Eq(field, value) | And([…]) | Or([…]) | Not(…)
```

| Surface spelling | Lowers to |
|---|---|
| `'*.md'` (glob literal, D-3) | `fs.cwd.select(Glob("*.md"))` |
| `files."md"` / `files("md")` | `fs.cwd.select(TypeOrExt("md"))` — extension **or** type `text/markdown` (§13.2) |
| `files.contain("report")` | `fs.cwd.select(NameContains("report"))` |
| `files(mime == "text/markdown")` | `fs.cwd.select(MimeIs("text/markdown"))` — by **content**, explicitly expensive, cached (§13.2) |
| `files(type == file)` | `fs.cwd.select(TypeIs(file))` — the **entry kind** (file, dir, symlink), never the MIME type |
| `name.matches(/\.md$/)` / `filename.matches(/…/)` | `fs.cwd.select(Regex(/…/))` — one segment out of the `where` clause |
| `fs.cwd.children.where(name.matches(/\.md$/))` | same, as a written query |
| `files("*.log", size > 10MB, mtime < 30d)` | `Glob` ∨ `TypeOrExt`, `And([SizeCmp(>10MB), MtimeCmp(< 30d)])` |

**Rules.**

- A **double-quoted** `"*.md"` is a `Str` (D-3); it becomes a selector only in a selector position
  (`files("…")`, `glob("…")`, `.where(name.matches("…"))`). Only the single-quoted **glob literal**
  is a `Query` on its own. This is the one asymmetry, and it is deliberate: a string is data, a
  glob is a query.
- **Time phrases** (`7d`, `24h`, `> 7d`, `last week`, `since Monday`) are parsed to an absolute
  boundary against the evaluation clock and echoed in the dry-run; a relative phrase is never
  silently widened or pinned at parse time.
- **Convergence is observable.** Every form above produces the same `Query` node, so the same
  cache entry, the same deny-set filter (§14.4), the same `(st_dev, st_ino)` resolution, and the
  same dry-run enumeration ("14 markdown files, 420 KB"). Switching spelling never changes
  semantics; a test asserts the pairs are identical.
**One glob dialect, stated (v3.5, V320–V321).** A glob predicate is not fnmatch: `**` recurses,
`*` does **not** cross `/` (Python's `fnmatch` lets it; git's pathspec lets it while `:(glob)`
does not — two dialects in one tool is exactly the confusion named by the research), `?` and
`[a-z]` stay, `\\` escapes, and **no match is the empty set**, never the pattern as a literal
(bash leaves a literal; zsh errors). A regex is always an explicit `Regex` predicate and never
inferred from a string. Nushell removed implicit globbing of string *variables* in 0.91 for this
reason and still carries two dialects (`nu_glob`, `wax`); we carry one.

**Entry kind and content type are two predicates (correction, V322).** `files(type == …)` is the
entry kind, not a MIME type — `ls | where type == file` is the precedent — and content type is
`mime == "text/markdown"`, a separate, explicitly expensive predicate computed from §13.2's
records (magic first) and cached. `files("md")` is the cheap extension form; it matches files, and
directories with that suffix only with `include_dirs`. The two answer different questions and the
research is plain that conflating them surprises: `fd -e md` matches directories, `ripgrep`
types are extension globs, and only magic knows what a file is.

- `Query` is the **value a selector slot holds** — `files(…)` in an argument position is a
  `SlotValue` of kind `Query<Path>` (§14.3), not a string. §14's grounding then decides: if the
  query names one candidate, it resolves; if many, the `enumerate` node is what runs it.

### 8.12 Environment overlays: scoped bindings on a node (v3.4, R-LANG-6)

The environment is already a set of planes (§10). A binding in a call is one more plane, and it is
scoped to the node: **`node`**, between `session` and `program` in the chain, an immutable overlay
attached to a call and inherited by that node's sub-DAG and by nothing else.

| Spelling | Meaning |
|---|---|
| `cargo(RUST_LOG = "debug", "build", release = true)` | an `ENV_IDENT = expr` binding on a callable with an env card; validated against the card's declared variables |
| `pkg[TMPDIR = "/mnt/fast/tmp", CACHEDIR = "…"].install("duckdb")` | bracket overlay on a node — the same overlay, written outside the argument list |
| `pkg[TMPDIR].install("duckdb")` | projection without a value: the resolver reads `env.TMPDIR@chain` (or the card's default) and **offers** the value |
| `job[AWS_PROFILE, AWS_REGION].dispatch { … }` | a projection: only these variables enter the job's overlay |
| `process.env.[PATH, TMPDIR, RUSTFLAGS]` | a read: the current process's values for these names |
| `@env(RUST_LOG = "debug")` | the unambiguous form, for any callable |
| `@unset(NAME)` / `@clear` | remove a variable for this node / start its environment empty |
| `job(…).dispatch()` → `Handle{id, unit, submitted_at}` | a handle with `status`, `wait`, `cancel`, `logs`; re-dispatch is a new handle, the old one kept |

**Unset, clear, and the order of sources (v3.5, V323–V324).** Two forms complete the set:
`@unset(NAME)` removes a variable for the node (applied **last**, as systemd's `UnsetEnvironment=`
is — it undoes any source below) and `@clear` starts the node's environment empty. A job's
environment is fixed **at dispatch**: the handle's record holds the resolved environment (by name,
secret values by handle), and neither a restart nor a later change of the session re-resolves it
(`at`'s snapshot is the precedent). Sources compose as *node overlay < dispatch arguments < the
job's own declared env*, with any unset last. This is what POSIX's `FOO=bar cmd` cannot express:
the prefix is a grammar special case that leaks on special builtins (dash persists `FOO=bar :`),
cannot clear, and cannot dispatch detached; our overlay is an expression, rendered as a child
environment delta and never exported to the parent.

**Rules.** (D-6) An `ENV_IDENT` (`^[A-Z_][A-Z0-9_]*$`) in an argument or bracket position is a
binding **only** where the callable has an env card — a program, `pkg`, `job`, `process`; in a
routine or a config cell call the same token is an unknown switch (`E_NO_SUCH_SWITCH`, with the
nearest three names). A binding a card does not declare is accepted only with `@env(…)` or after
the switch-name check fails, and is then marked `undocumented` in the audit — the card is a map of
what the program documents, not a gate on the user's own environment. A variable whose value
matches a secret shape is stored as a handle (§19.5); the txn records the names and the handles,
never the values. The overlay is **immutable for its node**: a child `tool` or `iterate` node
inherits it (plane `node` is above `program`), sibling nodes never see it, and the host shell is
never written. `pkg[TMPDIR = …]` lowers to an overlay on the install contract; the value must be
an `ExistingPath{dir}` (or creatable with consent) so a typo is caught before the package manager
runs. Validation against the card is what makes `rigid` variable names safer than POSIX
`FOO=bar cmd`, which is a parser special case applied blindly to whatever program comes next.

### 8.13 Graph-mounted functions and builders (v3.4, R-LANG-8)

A function may be defined **onto a path**, so that the graph itself grows verbs. This is the
language's extension mechanism, and it is the same `fn` of §8.5 with a dotted name:

```
fn files.markdowns(dir: ExistingPath{dir} = ".") {
  dir.list |> filter(f => f.ext == "md" || f.type == "text/markdown")
}
export fn net.listening_by_proc(proc_name: Str) { … }
```

**What a definition creates.** The node `fn.files.markdowns` with `@desc`, `@switches` (from the
typed parameters and defaults), `@source` (file and span), `@kind = "routine"`, and an embedding
so `recall("markdowns")` finds it. `export fn` writes it to
`~/.config/codex/fn/files/markdowns.codex` (the same path rule as §8.5, with the mount path as
directories). The call surface is the mount: `files.markdowns("~/docs")` resolves at tier 2/3 of
§8.10 to this method. The built-in namespace is **never edited** — the method lives in `fn.*` and
is overlaid on the path (D-4); `fn.files.markdowns` is the unambiguous spelling, and lookup of
`files.markdowns` without parentheses is still the child cell if one exists (C87-21's rule).

**What stays true.** Parameters unannotated are `Any`, shown as untyped in completion and in the
card; an annotated parameter is a real signature (`ExistingPath{dir}`), and the call is
type-checked like any other. A mounted function carries **no ambient authority**: a `write_to` or
a `set` inside its body still compiles to a contract node, still passes the gate with the caller's
grants, and still carries its undo class. Recursion is bounded as anywhere (§8.3), and a mount
cannot be defined inside itself.

**Builders (D-8).** A fluent builder is sound only as sugar over an immutable ADT (Calcite's
`RelBuilder`, SQLAlchemy's generative `select()`, Polars' `LazyFrame`), and that is what this is:
each call returns a new builder whose equality and serialisation key is the **canonical AST** it
builds (SQLAlchemy's compile-cache key and Polars' `explain()` are the precedents), not its
identity. Captured values — an env value, a glob literal — are data in the node, never a closure;
an env overlay is snapshotted at dispatch (§8.12) rather than resolved when it runs.

**Builders (D-8).** A few verbs return a **builder** — a value with bound transforms, used for
fluent chains on data:

```
data("sales.csv").set("label[1]", "Legend Label").file.out("legend_sales.csv")
```

`data(path)` parses the file and returns a `Builder` carrying the value and its position; `.set(k,
v)`, `.map(f)`, `.where(p)` return a **new** builder (no mutation of the old one); `.file` and
`.out(name)` are declared members of the builder, not fields, so they are callable and
chainable. On a builder, a `.segment` resolves to a declared member first and to a field of the
value second; builders are not serialisable, compare by structure, and a chain always ends in a
value, a `Query` or a `Contract` — there is no open handle. This is a narrow type, not an object
system: no user-defined types, no methods on user values other than mounted functions, no mutable
state. The expected-type completion of §14.5 dispatches on the **static** kind of the
receiver: a member that applies only to a runtime subtype is never offered, because that is the
class named by the research's completion failure mode (Swift's protocol-extension static
dispatch: the completion shows `S.g`, the call resolves the extension).

### 8.14 Values, units, vector operations — and the hard boundary (v3.4, R-LANG-9)

**Types.** `Null Bool Int Float Size Duration Percent Str Regex List Record Table CellPath
Builder Contract Error Stream Opaque` (the last for what a tool returns and we do not parse).

**Units.** `Size` carries a unit and compares only within one dimension: decimal `kB MB GB TB`
(10³) and binary `KiB MiB GiB TiB` (2¹⁰); `Duration` in `ms s min h d w`; `Percent` 0–100.
Arithmetic is dimensional: `Size / Size → Float` (a ratio), `Size * Float → Size`,
`Size / Int → Size`, `Duration / Duration → Float`, `Size * Percent → Size`, `Duration + Duration
→ Duration`, `date + Duration → date`. Mixing dimensions is `E_TYPE` with both units printed
(`500MB + 3h`). This is §8.3's cross-dimension rule given its arithmetic, and the only operations
defined on a unit are the ones in the table — no unit arithmetic is overloadable.

**Vector operations.** A `List` or `Table` column broadcasts against a scalar
(`prices * 1.25`, `sizes > 500MB`) by the same rules as a scalar operation, element-wise; two
collections of equal length operate pairwise; an aggregate (`sum mean min max count`) reduces.
Length mismatch is `E_SHAPE` with the two lengths. `Size` sums to `Size`; `mean` of a `Size`
column yields a `Size`; division of `Size` by `Count` is a `Size`, of `Size` by `Size` a `Float`.
Broadcast is not a general array language: no broadcasting of nested tables, no rank > 2.

**Strings and regexes.** Interpolation is the `"{expr}"` of §8.2; a `Regex` is a literal
(`/…/`), `match` returns captures, `split join replace trim lines` are in the standard library;
no string is ever evaluated as code (§8.8).

**The boundary, restated as a list** (beyond §8.8): no classes, inheritance, metaclasses or
interfaces; no operator overloading (dispatch is on built-in kinds only — §8.9); no FFI, raw
pointers, sockets or direct file descriptors; no dynamic `import` of code; no ambient I/O; no
unbounded loops, recursion or output. Every effect is a node in a contract (§16). The language is
expression-oriented, forgiving at parse time, strict at execution time — a permissive surface
over a small, closed semantic core.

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
| `session` | one workspace session — ephemeral | `:let NAME=value`; dies with the session | user |
| `node` | one call, an overlay on its sub-DAG (v3.4, §8.12) | `ENV=val` in an argument or `[ENV=val]` on the call; a `job[…]` projection | user / agent — in the contract |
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


## 14. Top-down grounding: from a sentence to a chain (new in v0.12, from C63–C64)

> **In brief** — *Concept:* top-down grounding: bottom-up vs top-down, the skeleton and the slots, slot kinds, constraints (specificity, deny sets, inheritance, uniqueness), the slot UI, the candidate index, the `net` domain, what it never does · *Basis:* C63–C64; slot-filling-prior-art and network-and-macos-nix annexes (fish, carapace, Fig→Amazon Q, inshellisense; CLAM, AmbigQA; lsof vs netstat) · *Stance:* a slot resolves silently only when the candidate set is a singleton with non-inferred provenance and read effect; otherwise it is shown; Enter never accepts ghost text · *Implementation:* ghost text + popup (≤5 with a counter), nested slots, `Ctrl+D` dry-run preview, `?` back to the sentence · *Edges:* `net` is a root domain with declared privilege and partial cells; public-address probes are opt-in and never cached

Rounds 7 to 10 built the **bottom-up** side: tools grounded into cards, types into records,
packages into catalogues. Round 11 asks for the other direction: a sentence, a query, a phrase —
"remove the duplicates in my big folders", "serve this directory on 8080", "the csv from
yesterday" — resolved **down** to a chain whose every part is something on this host, or is
offered back as a slot to fill. This is the layer between language and the contract of §16.

### 14.1 Two directions

| | Bottom-up (the index) | Top-down (the resolution) |
|---|---|---|
| question | what exists, what is it, what can it do | what did the request mean, here |
| built by | grounding (§11), types and catalogues (§13) | the resolver: parse → skeleton → slots → constraints → fill |
| output | `type.*`, `tool.*`, `pkg.*.catalog.*`, `capability.*` | a contract (§16) with every slot filled, or a list of candidates |

Both are needed: the bottom-up index is the vocabulary the top-down resolver fills from. The
intent endpoint of §15 is the persona of the top-down resolver for a whole sentence; §14 is the
mechanism, shared by the prompt (dotted cells, switches, arguments), by the intent endpoint, and
by an agent composing a contract directly.

### 14.2 The skeleton, then the slots

A request is parsed into a **chain skeleton**: nodes with a known `op`, and *holes* where the
request names something but does not pin it down:

```
"serve ~/site on 8080"        → tool(scoresite)  [root=~/site] [port=8080] [bind?] [server?]
"the csv from yesterday"      → iterate(filter)   [dir?] [mtime=yesterday] [pattern=*.csv]
"clean duplicates in ~/big"   → tool(dedupe)      [tool?=fdupes|jdupes|rmlint|fclones] [dir=~/big] [by=size-hash]
```

The skeleton's `op`s come from the capability vocabulary (§15.4); a phrase with no known `op`
stays text and goes to the intent compiler (§15), never to a guess.

### 14.3 Slot kinds

Every hole has a **kind**, and the kind says where candidates come from:

| Kind | Where candidates come from | Example |
|---|---|---|
| `enum` | a cell's values (domains, facets) | `--color=auto\|always\|never`; `dev.db.engines` |
| `path` | the graph: cwd, `ctx.history`, completion of `fs` children; constraining prefix | `~/Pictures/archive` |
| `glob` | `fs` pattern matches | `*.csv` |
| `type` | `type.<mime>` and `dev.files` known types | `text/markdown` |
| `date` | our date grammar (§8) resolved to a day/window | "yesterday" → `[2026-12-20T00:00, 2026-12-21T00:00)` |
| `filter` | a cell + comparator + value; regex | `mtime > 2026-12-20`, `name ~= ^trip` |
| `number` / `math` | a scalar, or an `expr` over earlier nodes | `1000` chunks, `count(n1.out) - 5` |
| `tool` | `capability.*@providers` (+ catalogue, installable) | `fclones` (present) · `rmlint` (installable) |
| `lang` | our own expression grammar, nested | `n1.out \| filter(.size > 1MB)` |
| `chain` | a nested contract or a saved plan | a pipeline saved as `plan:…` |
| `condition` | a boolean expression over cells | `dst is a directory` |
| `env` | configuration planes (§10): a variable and the plane it comes from | `TMPDIR@user-login` |
| `arg` / `switch` | the tool card's options (§11.4) | `-c 4`, `--min-size=1M` |
| `choice` | a fixed set offered by the daemon (strategy, mode) | `replace\|trash\|link` |

A kind may be **typed further** by the op that holds it (`path<dir>`, `number<int>`) and may carry
`inherit` (values the operator always needs: `TERM` and `ENV` for an interactive shell tool,
`LC_ALL` for sorted comparison) — resolved from the planes and unioned into the node, not demanded
from the user.

**Type-directed completion (v3.4, R-LANG-1).** In a call's argument position the expected type is
the union of the active methods' parameter kinds at that position (§8.9): after `copy(` the kinds
are `ExistingPath`, `Collection<ExistingPath>`, `ConfigCell`, `EnvCell`, `Table`; once argument
one is typed the active set narrows and argument two is filtered to that method's second kind,
minus read-only cells, deny sets and paths the caller has no grant for. The same rule fills the
ghost text of a typed call and the `Method(argpos)` slot kind of §14.3. A candidate outside the
expected type is never offered; a type with no candidate is an empty popup with the type named.

### 14.4 Constraints: specificity, exclusion, union

The candidates are constrained **before** they are shown:

- **Specificity.** Having a type record does not make every MIME type a candidate: a `type` slot
  is narrowed by its op (a csv transform offers csv-like types only, ranked by frequency and
  toolset support), and a `path` slot is narrowed by `path<dir>`.
- **Exclusion (deny sets).** Some fills are never offered however valid they look: `/bin`,
  `/usr/bin`, `/usr/sbin`, `/sbin`, `/etc` and other package- or system-owned locations are not
  install targets, not delete roots, not write candidates; a path the user cannot write is
  excluded for write slots; a root-level path needs an explicit confirmation even when the user
  typed it. The deny set is data (`slot.deny.read`, `slot.deny.write`) and every refusal says why.
- **Union (what the graph adds).** A slot's fill may **inherit** what the op requires even though
  the request did not say it: a shell tool gets `TERM`, `PATH`, `ENV` from the session planes; a
  build gets `CC`, `PKG_CONFIG_PATH` from the toolchain; an `http` probe gets the proxy from
  `net.proxy`. Inheritance is computed from the graph (§10 planes, §11 cards), shown in the
  preview, and marked `inherited` in the contract.
- **Uniqueness.** A slot is *resolved* only when the candidate set over **parse ∧ type ∧ safety ∧
  domain** is exactly one, its provenance is not `inferred`, and its effect is read-only. Then it
  fills silently. Zero → `unresolved`, with the closest candidates and why they were excluded;
  more than one → always shown with a counter (`2/5`), never a silent pick. (`git` does the same:
  a hex prefix shorter than four characters is ambiguous by rule, four or more resolves only if
  unique, otherwise the candidates are listed.) The daemon re-checks `satisfiable` (§16.2) so a
  stale fill cannot pass. Asking has a cost too — the clarification research (CLAM, AmbigQA)
  counts an unnecessary question as a failure — so the resolver asks only when the set is not a
  singleton, and prefers the popup (a glance) to a sentence.

**Round-14 (C87-3).** Deny sets, grant roots and leases compare **canonical `(st_dev, st_ino)` keys**
for existing objects and case-folded NFC parent `(dev, ino, name)` keys for new ones; grant roots are
canonicalised once at load (`realpath` / `F_GETPATH`, `/tmp` → `/private/tmp`, strip
`/System/Volumes/Data`), and comparisons on case-insensitive volumes use `_PC_CASE_SENSITIVE`.
String prefix checks (`/etc` vs `/ETC`) are removed.

### 14.5 When it is not unique: the slot UI

Only the slot being filled is asked; the rest of the chain stays visible. The interaction, in the
TUI (the same slot grammar is offered by the repl and as structured fields to an agent):

- **Ghost text** — the best candidate is shown inline, dimmed: `~/Pictures/archive──`. The
  invariant is **Enter never accepts the ghost** — Enter takes what was typed (and runs only when
  nothing is left to fill); `Tab` accepts it, `→` accepts to the next component boundary (Alt+→
  / Ctrl+→ accept one word or path component), typing narrows. Ghost text is only for slots with a
  single strong candidate; when the top two are close, the popup opens with no ghost. (`Tab` as
  accept vs open-menu is a platform split — fish opens the menu, zsh plugins accept — so ours is
  Tab = accept-or-menu with the menu shown once more than one candidate exists; `Ctrl+E` inserts
  the raw value and bypasses candidates.)
- **Popup** — a completion list anchored under the slot, at most five visible with a `2/5`
  counter: candidates with their kind, source (`installed` · `installable` · `from cell` ·
  `inherited`) and the evidence needed to believe one (`fclones — 2.5 MB, present; rmlint —
  installable via nix`). Arrows move, `Tab` cycles, `Enter` accepts, `Ctrl+Space` reopens; `Esc`
  steps back — popup → ghost → bare slot.
- **Nested slots** — accepting a candidate that itself has slots (a `chain`, a `lang` expression, a
  `filter`) opens those slots next; the chain renders as text with the filled parts in place.
- **Preview** — at any point `Ctrl+D` asks the daemon for the `dry-run` (§16.5): what the chain
  would do, counts and all, before any confirm.
- **Escape hatch** — pressing `?` at a slot returns to the sentence ("describe what you want in
  words") so the intent endpoint (§15) re-resolves it; a wrong skeleton is never a dead end.
- **Never blocking** — a slot the user leaves unresolved sends the contract with `satisfiable:
  false` only for nodes that do not need it (a `when` that is false); otherwise the contract waits.

**A slot may hold a query (v3.4, §8.11).** Where the expected kind is a `Query<Path>`, the "value"
is the selector itself — the candidates are not files but the spellings that lower to the same
`Query` (one row, marked `query`), and the enumerate node is what runs it.

### 14.6 The candidate index

Candidates come from the graph, not from a call to a model: `fs` and `ctx.history` for paths,
`type.*` for types, `capability.*@providers` and `pkg.*.catalog.*` for tools (present first, then
installable, ranked by §13.6), `dev.lang.*` for language expressions, the plane cells of §10 for
env values, the tool card's options for switches. The candidate set is a pure function of the
graph and cached; ranking is `match × provenance × context × capability fit` (R168), never
alphabetical-only; a model may *propose* a slot value when a phrase does not map to any cell
(§11.4–§11.5's grounding rules apply: a proposal is `inferred`, and an inferred candidate may never be
the single accepted fill). No mainstream completion engine filters candidates by safety (bash,
zsh, fish, carapace, Fig/Amazon Q and inshellisense all complete syntax only — Fig was sunset in
2024-09-01 and its specs now ship inside Amazon Q Developer CLI; inshellisense is Microsoft's MIT
re-implementation with 600+ specs); the deny sets and specificity budgets of §14.4 are ours.

### 14.7 `net` — a root domain (C63)

Round 11 added the domain: the machine's network state is as much a part of "what is on this host"
as files and processes.

| Cell group | Examples | Source (macOS / Linux) | Rate | Permission |
|---|---|---|---|---|
| `net.iface.<dev>` | `addr`, `addr6`, `mac`, `mtu`, `state` | `ifconfig` / `ip -j addr` | 5 s | none |
| `net.link.<dev>` | `rx`, `tx`, `errs` | `netstat -I en0 -b` / `ip -j -s link` | 1–5 s | none |
| `net.route.default`, `net.routes` | gateway, dev | `route -n get default`, `netstat -rn -anv` / `ip -j route` (JSON on current iproute2, text fallback on older releases; §7.14, D129) | 10 s | none |
| `net.dns` | `servers`, `search`, `resolver[]` | `scutil --dns` / `resolvectl status`, `/etc/resolv.conf` | 30 s | none |
| `net.port.listen` | `{proto, addr, port, pid, proc}` | `lsof -nP -iTCP -sTCP:LISTEN` / `ss -tulpn` (no JSON; `ss` text) | 10 s | **own sockets only**; root for others — the cell says `partial` |
| `net.conns` | state, local→remote | `lsof -i -F pcnPT` / `/proc/net/tcp` | 5 s | own only |
| `net.proc.<pid>` | `rx`, `tx` | `nettop -L 1 -P -J` / nethogs | 2 s | none |
| `net.proxy` | `http`, `https`, `socks`, `pac`, `exceptions` | `scutil --proxy` (SystemConfiguration only) / gsettings, `environment.d` | 60 s | none |
| `net.firewall` | state, rules | `pfctl -s info -s rules` / `nft -j list ruleset`, `iptables -S` | 60 s | **root** |
| `net.neigh`, `net.dhcp.lease` | neighbours; lease | `ndp -an`, `arp -an`, `ipconfig getpacket` / `ip -j neigh`, networkctl | 30–60 s | none |
| `net.wifi` | SSID, quality | `system_profiler SPAirPortDataType -json` (**7.5 s — never on the prompt path**) / `iw` | 60 s | SSID may need Location |
| `net.host`, `net.addr.local` | hostname, local address | `scutil --get`, `hostname` | 60 s | none |
| `net.addr.public` | v4/v6, ASN | third-party probe (five services tested; v4 and v6 differ per service) | opt-in, 5 min | **discloses the client** |
| `net.probe.{dns,http,tls,reach}` | A/TXT; timings; cert `notAfter`; open + RTT | `dig` (no `+yaml` on Apple's 9.10.6), `curl -w`, `openssl s_client`, `nc`, ping | on demand | none |
| `net.reconfig.*` (writes) | dns, proxy, hosts | plan: `networksetup -setdnsservers`, `gsettings set` | — | admin for some |

Two platform facts were measured and change the table: on macOS 27.3 **`netstat` has no TCP table**
(389 rows of unix/kernel-event/pfkey sockets only — `lsof` is the source, and it sees only your own
sockets unprivileged), and **`airport -I` no longer exists**. On Linux `ss` and `nmcli` have no JSON
mode; `nft -j list ruleset` and `networkctl --json=` do. The **Local Network privacy prompt**
(macOS 15+) exempts daemons started by launchd, root processes and command-line tools run from
Terminal or SSH — our TUI and daemon are exempt, a GUI bundle would not be — and `pfctl`/`tcpdump`
need root (`/dev/pf`, `/dev/bpf0` are 0600). Certificate facts: `/etc/ssl/cert.pem` holds 123
certs on this host; on Linux `/etc/ssl/certs/ca-certificates.crt` or `/etc/pki/tls/certs/ca-bundle.crt`,
overridable by `SSL_CERT_FILE`/`SSL_CERT_DIR`, `REQUESTS_CA_BUNDLE`, `CURL_CA_BUNDLE`.

Capabilities: `net.fetch` (curl/xh), `net.dns` (dig/dog), `net.probe` (mtr, ping), `net.listen` (nc, a local server), `net.scan` (nmap, optional, licence noted §3.3). Privilege is declared: `net.firewall`,
`net.dns.resolver`, `tcpdump`-grade reads need root or a grant; everything a normal user can see
is visible without it. `net.*` obeys the same rules as the rest: cells are read-only except through
a plan (`set-dns`, `add-proxy` are writes in the plane sense, §10), and an agent sees `net.ports`
before it binds a port.

**Round-14 (C87-35, C87-37).** Linux `net.proc.<pid>` via `nethogs` is `permission: root /
CAP_NET_RAW` (invoked `nethogs -t`), not `none`; unprivileged reads are `unknown` with `@why`.
`hidepid=2` process/port cells are marked `partial`. `ip -j route` is the default with a text
fallback; `sys.memory.effective_limit_bytes` reads `/sys/fs/cgroup/memory.max`.

### 14.8 What top-down grounding never does

- It never resolves a **denied** path, even to suggest it.
- It never fills a slot from a catalogue without saying that the tool would have to be installed
  (the preview shows the `ensure` step, §15.4).
- It never silently resolves an **ambiguous** slot: two candidates means a question, in the popup
  or in words.
- It never treats a phrase as a slot if it parses as §8 grammar — the grammar comes first, the
  intent endpoint is the fallback.

---


## 15. Natural language: intent, plan, capabilities (new in v0.7, from C50)

> **In brief** — *Concept:* natural-language intent: an intent as a first-class request, the pipeline, grounding the nouns, capabilities (resolve, ensure, learn), the typed plan, verification and the report, ambiguity policy, the agent surface, the transaction, the limits · *Basis:* C50; the nl-intent-planning and example-intents annexes (NL2Bash accuracy, LLMCompiler numbers, Photos library counts) · *Stance:* the nouns are enumerated before a command exists; a plan is a revisable DAG; the model states intent and reads the report · *Implementation:* `intent.<id>` cells; `intent.plan/run/verify/report`; evidence capped at 20 items / 4 KB · *Edges:* Q49–Q56 are the open details; the endpoint is optional, the prompt stays the default

The default way to use the program is the prompt — a dotted cell, a switch table, a graph
traversal — and the agent's way is the same calls with structured arguments. Round 6 names the third
entry: a person (or an agent) who can say *what they want* in a sentence the prompt cannot express,
and get the engine to work out the rest. "Move my recent photos I have downloaded to my photos
archive." "Index and organise the recently produced csv dataset in `~/data/project/dump` according
to json format, and by day."

This is not a chat. It is a **compiler**: a sentence goes in, a typed, reversible, verified
transaction comes out, and the engine is accountable for executing it. The chapter is written so the
scope stays bounded: every noun resolves to the host's own state, every verb resolves to a
capability the host can have, and everything that cannot be resolved is said plainly.

### 15.1 An intent is a first-class request

- **Syntax.** `? move my recent photos I have downloaded to my photos archive` at the prompt (the
  `?` distinguishes it from the namespace grammar of §8, which is unchanged); `:ask …`; a palette
  entry; and `intent.plan` / `intent.run` for the agent (§15.8).
- **It is an object.** `intent.<id>` is a cell with facets: `@text`, `@actors` (who asked),
  `@goal`, `@objects`, `@constraints`, `@success`, `@plan`, `@state`, `@report`, `@confidence`.
  An intent is registered before anything runs, so a session journal entry and a transaction exist
  even when the answer is "cannot, and here is why" (§15.9). `intent` is a **verb in §8**, not a
  second language: `intent.plan("…")` and `intent.run(plan)` compose with everything else, and the
  agent surface uses the same schema.
- **What it is not.** Not a conversation: no small talk, no questions answered, no code written
  for its own sake. Not a replacement for the prompt: the user's default stays the prompt with
  autocompletion, graph traversal and environment transparency; the intent endpoint is for the case
  where stating it explicitly is *harder* than saying it.
- **The contract.** Whatever the user or agent asks for is taken as something **to be made doable
  on this host by any means** — fully known, partly known, or unknown until probed — and the
  engine's first duty is to find out which.

### 15.2 The pipeline

```
  text ──▶ understand ──▶ ground ──▶ capabilities ──▶ plan ──▶ dry-run ──▶ confirm ──▶ execute ──▶ verify ──▶ report
              │             │             │            │         │                         │           │
         intent fields   enumerations  availability/  typed     expected                 jobs,       post-
         (§15.3)         as queries    install/learn   DAG       effect                   txn        conditions
```

Six ideas hold the pipeline together:

1. **The nouns are enumerated before any command is composed** (§15.3) — "recent", "downloaded",
   "photos", "archive" are selectors answered by the graph, not guesses.
2. **Every verb resolves to a capability, and a capability can be ensured** (§15.4) — if the tool
   is absent, installing it is a step in the same plan; if it is present but its usage is unknown,
   discovery fills the gap from the cards (§7.7, §10.5).
3. **The plan is typed and reversible** (§15.5) — steps with preconditions, postconditions, a
   dry-run form, an undo, a retry, a failure branch — not a shell string.
4. **Nothing is done that cannot be checked** (§15.6) — each step says how its effect will be
   verified; the report says which checks passed.
5. **Ambiguity is handled by a rule, not by nerve** (§15.7) — ask when two readings change an
   irreversible outcome; assume when the default is reversible and say so.
6. **It is registered** (§15.9) — intent, plan, jobs, commits, audit and session steps all point at
   one transaction id, so undo, replay and retrospective work.

### 15.3 Understanding, and grounding the nouns

An intent is read into six fields, each of which must resolve to something the graph can answer:

| Field | Example (C50) | Resolves to |
|---|---|---|
| goal | "move … to …" | a verb class (§15.4) |
| objects | "my recent photos I have downloaded" | an enumeration: paths + sizes + provenance |
| destination | "my photos archive" | an indexed location, or a proposed one |
| constraints | "by day", "by 1000 file chunks", "json format" | parameters of a transform/grouping step |
| success | implied: the photos are in the archive and not in Downloads | postconditions (§15.6) |
| fallback | "if that fails, do that instead" | an alternative branch (§15.5) |

**Selectors are queries, not adjectives.** The table below is the grounding dictionary; a selector
that is not in it is a question (§15.7).

| Phrase | Selector | Answered by |
|---|---|---|
| recent | mtime/creation within a window (default 7 d; "today"/"this week" narrower) | `fs.<dir>.children` with `@mtime`; macOS Spotlight `kMDItemFSCreationDate`; `find -newer` cross-check |
| downloaded | provenance: the macOS quarantine/WhereFroms xattr, or membership of `~/Downloads`, or a browser's download directory | xattr `com.apple.metadata:kMDItemWhereFroms`; Linux `recently-used.xbel`; `ctx.dirs.downloads` |
| photos | content type, not extension: UTI `public.image` / mime `image/*` / magic bytes, EXIF when present | `fs.<dir>` typed children; `file --mime-type`; exiftool where installed |
| my photos archive | an indexed location: `~/Pictures`, a registered alias (`ctx.aliases.photos`), or a declared archive root | `ctx`; `fs`; if nothing exists, the plan proposes one and says so |
| csv dataset | files with type `csv` + a parse check on the header | `fs`; `bin.<csv tool>` |
| by day | the grouping key is the file's date of record — content date if a column names it, else mtime, declared | step parameter; the plan prints which was chosen |
| by 1000 file chunks | a chunk size in files, not bytes | `split -l 1000` or the tool's equivalent |
| my two folders | **two** of possibly three duplicates | an ambiguity → ask (§15.7) |

The enumeration is the evidence the plan is built on, and it is shown in the dry-run: "14 photos
(3.2 GB) in `~/Downloads/trip-2020` with a WhereFroms xattr, newest 2026-12-18" — the user sees
what "recent" resolved to before anything moves. On macOS the same question can also go to
Spotlight (`mdfind 'kMDItemContentTypeTree == "public.image" && kMDItemFSCreationDate >= $time.today(-7)'`);
the graph's own walk is primary because it is the same answer the rest of the program sees.

**Provenance is a set of weak signals, not one field.** On the host measured for this round, 3 of
8 files in `~/Downloads` carried `com.apple.metadata:kMDItemWhereFroms`, the same 3 carried the
quarantine flag, and a Spotlight query for `kMDItemWhereFroms` returned no more than `xattr` did;
a browser's history had none. So "downloaded" is the disjunction — WhereFroms, quarantine,
downloaded date, membership of a downloads directory, a browser's own record — and the enumeration
says **which signal matched for each file**. `mv` preserves extended attributes (probed), so a
move keeps its provenance. And any grouping by day names its **date source and timezone** in the
plan: file mtime, a date column, or a filename convention — never an implicit guess.

### 15.4 Capabilities: resolve, ensure, learn

A **capability** is a verb the host can do, named independently of the tool that does it:
`capability.move.files`, `capability.import.photos`, `capability.format.json`,
`capability.group.by`, `capability.dedupe.files`, `capability.install.package`. The registry maps
each capability to candidate implementations from the class catalogue (§7.7) and the index cards,
with the facts a plan needs per candidate: present? version, switches, environment, dry-run flag,
undo method, verification method, licence.

Resolution is three-way, and each outcome is a step or a sentence:

| State | Test | What happens |
|---|---|---|
| **present** | `bin.<tool>` resolves and its card has the switches | use it |
| **present, usage unknown** | `bin.<tool>` resolves, but no card / no matching switch | learn: `--help`, man, §10.5 env cards, inference; a `document` step records what was learned |
| **absent** | `bin.<tool>` does not resolve | ensure: a package step (brew/nix/apt), or a non-installing run (`nix shell`, `pkgx`, `mise x`), or report "cannot on this host" with the nearest capability that exists |

"Ensure" is a first-class step kind (`ensure`), so an intent that needs `jq` or `mlr` or `fdupes`
carries the install in the same transaction, with the same dry-run and the same undo (uninstall).
The order of preference, from the provisioning research: a tool already present; an **on-demand
runner** that leaves no global state (`nix run nixpkgs#…`, 1.35 s cold on this host; `uvx`, 0.57 s;
`npx`, 1.40 s); a global install via the package manager; then `cannot`. Before an install the
plan simulates it (`brew install -n`, `nix build --dry-run`, `apt-get -s`) and records version,
size and reversibility; after it, re-probe and rebind the path. A capability with no provider is
reported unsupported, with what was searched — never replaced by an untyped shell string.

**When two tools do the same thing, the plan says why it chose one** — because it was present, or
because it is the only one that can do the step (e.g. only a deduper can hardlink rather than
delete), or because the user named it. It never silently picks the biggest hammer.

### 15.5 The plan: a typed, reversible transaction

A plan is a DAG of **steps**; a step is one declared operation, not a shell string.

```json
{
  "plan": "01jg…", "intent": "01jg…", "risk": "reversible",
  "steps": [
    {"id": "s1", "op": "enumerate", "selector": "recent+downloaded+image",
     "args": {"dir": "~/Downloads", "window": "7d"}, "out": "items"},
    {"id": "s2", "op": "ensure", "capability": "move.files", "tool": "mv", "if_missing": "skip"},
    {"id": "s3", "op": "move", "tool": "mv", "args": {"src": "$items", "dst": "~/Pictures/archive"},
     "pre": ["dst is a directory", "src ∩ dst = ∅"], "post": ["count(dst) += count($items)"],
     "dry_run": null, "undo": "move-back", "on_fail": "s3b"},   # engine diff, never mv -n (C87-6)
    {"id": "s3b", "op": "import.photos", "tool": "Photos.app", "args": {"src": "$items"},
     "on_fail": "s4"},
    {"id": "s4", "op": "trash", "tool": "trash", "args": {"src": "$items"}, "undo": "trash-restore"},
    {"id": "s5", "op": "verify", "checks": ["dst.count == before + n", "src.count == 0"]},
    {"id": "s6", "op": "report"}
  ]
}
```

Field list, fixed: `id`; `op` (`enumerate`, `ensure`, `move`, `copy`, `transform`, `import`,
`trash`, `verify`, `report`, `shell`); `tool`; `argv` — **an array, never a shell string**; `env`
(resolved from the §10 planes); `cwd`; `inputs`/`outputs`; `preconditions`/`postconditions` as
predicates on cells (`{"kind":"count","path":"…","eq":42}`, `{"kind":"absent","path":"…"}`);
`dry_run` (`{argv, expect_empty}`); `undo` (an op or `null`); `retry`; `timeout`; `on_fail`
(another step id, or `ask`/`abort`/`compensate`); `depends_on`; `idempotency_key` (`<plan>/<step>`);
`compensable` (false for an install or an emptied trash — named at confirmation). The plan itself
carries an **anchor** — the graph epoch and hash it was planned against — and `intent.run`
re-validates the preconditions against the current graph before the first step (compare-and-swap,
§9.4): a plan that no longer matches is `stale`, not executed.

- **No implicit shell.** Pipes are expressed as a chain of steps (`transform` → `transform`), not
  as `a | b`; a step that truly needs a shell says `"shell": true` and its argv is escaped by the
  engine, not by the caller. The research is blunt about why: NL→bash systems reach at best ~49%
  correct structure and ~36% fully correct commands (NL2Bash), and "commands often remain
  executable despite semantic errors" — a typed argv with postconditions is what catches that.
- **Dry-run is a property of every step, and it is two things**: the tool's own preview where it
  has one (`rsync -n`, `rmlint -n`, `fclones … --dry-run`, `czkawka -Q`, `git clean -n`,
  `brew install -n`), **and** the engine's own diff computed from the
  enumeration, which is authoritative — counts, bytes, sample paths. Where the tool has no preview
  at all the engine diff is the whole dry-run, and the plan says so. (`cp -n` is no-clobber, not a
  dry-run; BusyBox `find` lacks `-newermt` and GNU's `-printf` is GNU-only, though macOS `find`
  does have `-newerXY`; `fdupes` and `jdupes` have no dry-run and `jdupes -d` really deletes.)
- **Undo is per step and per plan.** A move is undone by moving back; a trash by restoring; an
  install by uninstalling; a transform by restoring the snapshot taken before it. The plan's undo
  is the reverse of the DAG, and the dry-run text recorded at confirmation is the undo journal's
  first line. `undo: null` forces a confirmation, and a step with no inverse is `compensable:
  false` and shown as such.
- **Risk class** is computed, not typed by the model: read-only › reversible › destructive, from
  the ops and the destination (a write under a managed root is reversible; a delete is not unless
  it goes to the trash). The write gate's rules (§24.2) apply unchanged; the MCP `ToolAnnotations`
  the agent surface publishes (`readOnlyHint`, `destructiveHint`, `idempotentHint`) are the same
  classification, so an MCP host sees the risk before it confirms.
- **Fallback is a branch, not a retry**: `on_fail` names the next step to try (the alternative
  tool, the conservative route), and a `failed` step with an `on_fail` does not fail the plan — the
  report says which path ran.

**Round-14 (C87-6, C87-19, C87-28).** The intent plan's `steps[]` is deleted as a second schema:
the plan is a `Contract<Skeleton>` (C87-19) whose nodes carry typed capabilities
(`enumerate`, `ensure`, `move`, `copy`, `transform`, `import`, `trash`, `verify`, `report`, `shell`)
separate from node `kind`. Dry-run is always the engine's pure diff — `mv`, `cp`, `rm`, `fdupes`,
`jdupes` carry `dry_run: null`. `iterate` nodes write a **per-item compensation entry**
`{item_id, inverse_op, pre_state_witness}` to `state.db` before advancing; `txn.<id>~undo` replays
only committed entries in reverse, verifying the witness. Every op carries one `CompensationClass`
(`ExactInverse`, `CompensableWithResidual { note }`, `NonCompensable`), reconciling §24.6's
"rollback does not undo side effects" with §15.5's undo claim.

### 15.6 Verification, and the report that goes back

Every step that changes something declares a **postcondition** the engine can evaluate against the
graph: `dst.count == before + n`, `json.valid(files)`, `src.count == 0`, `file.exists(path)`,
`count(glob("*.json")) == 24`. Checks are cheap queries on the same cells the plan was built from.

- **A plan is verified when its postconditions pass**; the report gives per-step outcomes, the
  counts, the duration, and the verification result — "moved 14 photos (3.2 GB) to
  `~/Pictures/archive`; 14 present, 0 left in Downloads; checks passed" — not a wall of tool output.
- **What was discovered is part of the report**: tools installed, capabilities learned, assumptions
  made ("treated 'by day' as mtime — no date column"), and what was *not* done.
- **Failure reports what state things are in**, and what the undo would do: a partially applied
  plan is `partially-applied`, not `failed`, and the undo runs from the steps that completed.
- **Counts come from the authority, not from a directory listing.** A macOS Photos library on this
  host held 96,008 items in `Photos.sqlite` (`ZASSET`) against 21,759 files under `originals/` — a
  `find … | wc -l` postcondition would certify the wrong number; an import verifies against the
  library's own count (`Photos.sqlite`, or `osascript … count media items`). A CSV transform is
  verified by `jq -e` on every output plus equal row totals; a dedupe by "reference unchanged,
  redundant count 0, survivor re-hashes". And `du` is not a savings metric for clone files: an
  APFS `cp -c` clone is counted in each file's size (19.5 MB each, 39 MB for the pair), so "space
  saved" is reported as bytes not deleted, not as `du`.
- The report is one cell (`intent.<id>.report`), one prompt block, and one session step; the full
  step-by-step log is in the transaction (§15.9).

### 15.7 Ambiguity, questions, and the cost of assuming

The rule, in one table:

| Situation | Action |
|---|---|
| two readings change an **irreversible** outcome ("my two folders", "delete duplicates") | **ask** — a one-line question, the candidates listed, no plan yet |
| two readings but the default is reversible and likely ("recent" = 7 d; "downloaded" = in `~/Downloads`) | **assume**, and print the assumption in the dry-run with one key to change it |
| the capability is missing and installing is required | **plan the install** and mark it; consent at confirmation |
| the capability cannot exist on this host (no Photos.app on Linux) | **say so**, name what exists instead, offer the nearest intent |

The intent itself may carry the answer — "if that fails, do that instead, and report what was
done" is a fallback branch plus a report, and needs no question at all.

The fuller rule, from the planning research: **ask** when the target set is empty or two anchors
tie, when a destructive step has `undo: null`, for a root or global install, when two candidate
roots tie ("photos archive"), when a budget is exceeded, when a postcondition cannot be measured,
or when a flag has no schema to validate it; **assume** when the step is read-only or inside a
declared root with snapshot undo, on one exact name match, or on a re-run of an approved plan with
the same anchor — and print "assumed X" either way.

### 15.8 The agent surface: structured, so the model does not have to explore

This is the second reason the endpoint exists. An agent's LLM that is asked to "deduplicate my two
folders" today walks the filesystem, builds lists, checksums in its own reasoning, uploads file
names as tokens, and still can pick the wrong folders when the evidence is thin — and every step
of that loop is paid for in tokens. The engine should not make the model do the enumeration.

- **`intent.plan({text, constraints?, dry_run: true})`** returns the plan, the enumerated evidence
  (paths, sizes, counts — structured, capped), the capabilities found or missing, and the
  questions; no filesystem output text, only the facts the plan rests on.
- **`intent.run({plan_id, confirm})`** executes under the agent's grants: a grant for `pkg.install`
  decides whether the `ensure` step may run, a grant for writes decides the rest. Without grants
  the agent gets the plan back and the user confirms.
- **`intent.verify({plan_id})`** re-evaluates postconditions; **`intent.report({plan_id})`** returns
  the report object.
- **Evidence is bounded**: an enumeration is a summary (n, bytes, a sample), not the list, unless
  the agent asks for pages of it; the token cost is a handful of structured facts instead of a
  dozen tool outputs. When the agent does need the list, it is a page of `intent.<id>.items`.
- **The engine's deduper example**: the capability `dedupe.files` resolves to an installed or
  installable deduper (fdupes / jdupes / rmlint / fclones — chosen by what exists and what can
  hardlink), the enumeration is by size then partial hash then full hash (so the model never sees
  file contents), the action is hardlink-or-trash with an undo, and the report is "duplicated 3
  of the 3 folders; 12 files hardlinked; 0 deleted; verified". The LLM's job is to state the
  intent and read the report — which is what it is good at.
- **Why this is worth doing, in numbers** from the field: an agentic loop that interleaves thought
  and action re-sends its reasoning on every step (ReAct); a DAG planner that dispatches ready
  nodes in parallel reports up to 3.7× speedup and 6.7× cost saving at comparable or better
  accuracy (LLMCompiler); SWE-agent's interface work alone took results from 3.8% to 12.47% with
  exploration dominating the traces. The endpoint removes that exploration: the model states the
  intent, the engine enumerates and plans.

### 15.9 Registered: one transaction, every record

`txn.<id>` is the transaction — the intent, the plan, the jobs it spawned, the commits it made, the
files it touched, the audit entries it wrote, and the session step — and it is the object undo,
replay and retrospective work on (§22.10). States: `understood` → `planned` → `dry-run` →
`confirmed` → `running` → `verified` | `partially-applied` | `failed` | `cancelled` | `undone`.
The plan is a cell too (`intent.<id>.plan`), so an agent or a person can inspect a plan it did not
create, and an undo is `txn.<id>~undo`.

### 15.10 Limits (kept deliberately)

- **Grounded.** Every noun resolves to the host's own state; the intent endpoint does not answer
  questions, write software, or reach the network except through the package manager or a tool
  the user already has. It is open-ended in verbs, not in subject matter.
- **Bounded evidence.** Enumeration samples the graph; it never loads file contents to reason
  over. If a check needs the content, a tool checks it and reports a boolean.
- **No silent capability.** An install is a step, a consent, and a report line.
- **The prompt is still the default.** A sentence that is a dotted path, a switch table or a
  boolean is not sent to the planner — the parser recognises the grammar first, and `?` is the
  escape into intent.

---


## 16. The execution contract: frontend → daemon → result chain (new in v0.12, from C61)

> **In brief** — *Concept:* the execution contract: who does what, the envelope, the node kinds, composition, modes, arbitration, the job mapping, the result chain, error classes, what the prior art settled · *Basis:* C61; the execution-contract-prior-art annex (ASL, Temporal, Argo, WDL 1.4, systemd, etcd, k8s) · *Stance:* the client resolves, the daemon arbitrates; a nested contract is a node; a result chain mirrors the contract and may say `uncertain` · *Implementation:* write-set leases with a TTL; blocked jobs report holder and lease; streaming progress events at ≤10 Hz · *Edges:* the envelope is the wire format of §15's plan; `satisfiable` is our field, re-checked by the daemon

The TUI, the repl and agents do not run commands; they **compose a contract** and send it to the
daemon. Round 11 asks for that wire to be a specified thing: what the client sends, what the
daemon may do with it (parse, prioritise, resolve conflicts, execute), and what comes back. The
intent endpoint of §15 is one producer of contracts; the prompt, a staged plan, a scheduled job or
an agent are others — they all speak this one envelope.

### 16.1 Who does what

```
 frontend (TUI · repl · agent · MCP)                       daemon
 ───────────────────────────────────────────               ───────────────────────────────────
 analyse, deduce, synthesise, converge   ── contract ──▶   parse · validate · arbitrate · queue
 fill slots, dry-run preview (§14)                          prioritise · dedupe · resolve conflicts
                                                           execute nodes as jobs · register txn
 render result chain, evidence, diffs    ◀─ result ────   verify postconditions · verdict
```

The client is responsible for **what** is asked (resolution, slots, previews); the daemon is
responsible for **how and when** it runs — ordering, concurrency, conflicts with other clients,
persistence, undo. Everything in a contract is data; nothing in it is a shell string (a node that
must invoke a shell says so, §15.5).

### 16.2 The envelope

**Three phases, one envelope (v3.4, D180).** The names the round-20 blueprint uses are adopted as
the canonical labels of the contract's states: a **Skeleton** has nodes with unbound slots and
cannot run; a **Resolved** contract has every slot grounded and `satisfiable` evaluated; an
**Anchored** contract has the plan hash and the graph epoch bound to it, and is the only form
`mode: apply` accepts (D19/P2). `mode: dry-run` may be sent at Resolved; `apply` requires
Anchored.

One JSON object, fixed fields, each optional unless marked:

| Field | Meaning |
|---|---|
| `id` | contract id (uuidv7); `idem_key` — the client's idempotency key, so a resend never doubles a write |
| `from` | sender: `user:<uid>`, `agent:<id>`, `session:<id>`, `cron:<job>`, `tui:<client>` |
| `on_behalf_of` | the human the work is for (agents act for a user) |
| `session` | session id for journal and replay (§22) |
| `mode` | `dry-run` · `check` · `apply` (default); plus verbosity `silent` · `report` (default) · `verbose` |
| `priority` | `interactive` (default) · `foreground` · `background` · `idle`; a lower class shares the queue fairly |
| `deadline` | absolute time or duration after which the contract is cancelled |
| `wait` | `return` (default) · `stream` · `detach` — how the client wants the result |
| `nodes` | the body: an ordered / keyed list of nodes (§16.3) |
| `postconditions` | checks that must hold after the whole contract for it to be `verified` |
| `rollback` | `auto` on failure · `manual` · `never` — and the undo strategy (`reverse`, `snapshot`, `none`) |
| `satisfiable` | the client's claim, from §14, that every slot was resolved; the daemon re-checks |
| `report` | what the result must include: `summary` (default), `evidence`, `diffs`, `full` |
| `secrets` | handles only (`@secret:name` resolvers), never values (§10, §19) |
| `annotations` | free labels: cause, capability, plan id, intent id (§15) |

**Round-14 (C87-19) — one `Contract<S>` ADT.** `Contract<Skeleton | Resolved | Anchored>` lives
in `codex-proto`: `Skeleton` carries `SlotValue` (`Resolved | Literal | Ref | Unbound(candidates)`)
and cannot be sent with `mode: apply`; `Resolved` has every required slot `Resolved | Literal |
Ref`, making `satisfiable` structural (no `Unbound` on reachable branches) rather than a client
boolean; `Anchored` adds `anchor: GraphAnchor`, `budget: Budget`, `schedule: Option<Schedule>`,
`priority: Priority` and `idem_key`. Node `kind` (`cell | tool | expr | contract | condition |
iterate | parallel | sequence | wait | assert | report | ask`) is separate from semantic
`capability`; the redundant `edges[]` of §27.1 is dropped in favour of per-node `depends_on[]`.
One priority enum everywhere: `interactive > foreground > background > maintenance` (§16.2, §16.6,
§28.1). One `ErrorCode` enum in §17.3 with a total `ErrorCode → ContractErrorClass` mapping (§16.9).

### 16.3 Nodes: what a contract can carry

A node is one addressable thing to do; its `op` names the kind, the rest are its parameters.

| Node kind | What it does | Example |
|---|---|---|
| `cell` | read a cell path | `fs."~/Downloads".files`, `dev.lang.rust.version` |
| `tool` | run a grounded binary with argv (from its card, §11.4) | `{"op":"tool","bin":"rg","argv":["pattern","~/src"]}` |
| `expr` | evaluate our language (§8): arithmetic, regex, string, date, comparison | `count(nodes.n1.out) - count(nodes.n2.out)` |
| `contract` | a **nested contract** — an existing chain run as a node (inception) | `{"op":"contract","ref":"plan:01jg…"}` |
| `condition` | branch on a cell or expression | `{"if":"dev.db.engines.sqlite","then":[…],"else":[…]}` |
| `iterate` | map over a set; sequential or parallel with a concurrency cap | `{"over":"$items","as":"f","parallel":4,"do":[…]}` |
| `parallel` | run branches concurrently, join when all finish or at first failure | `{"branches":[…],"join":"all"}` |
| `sequence` | ordered nodes; a failure follows the node's `on_fail` | |
| `wait` | time or event (a watcher cell) | `{"until":"fs.\"~/Downloads\".count > 0","max":"10m"}` |
| `assert` | evaluate a postcondition; fail if false | `{"check":"count(dst) == 42"}` |
| `report` | emit a result node (a summary, a table, a diff) | `{"format":"table"}` |
| `ask` | ask the user a question (§14.5) — only in interactive mode | `{"slots":["<install dir>"]}` |

Every node shares attributes: `id`, `when` (a condition), `timeout`, `retries` (+ `backoff`),
`on_fail` (`next` · `stop` · `rollback` · `ask`), `depends_on`, `evidence` (what to record),
`postcondition`, `undo`, `silent`/`verbose` override, `label`.

### 16.4 Composition rules

- **Chain** — `depends_on` makes a DAG; a node with no dependency runs when ready. Sequential is
  written by depending on the previous node; the daemon is free to run independent nodes in
  parallel.
- **Nesting** — a `contract` node carries its own nodes; the parent sees one result with a child
  chain attached. A nested contract is validated and arbitrated like any other.
- **Conditionals** — `if` is an expression over cells or earlier results; `then`/`else` hold node
  lists. A false `when` makes the node `skipped`, which is a result, not an error.
- **Iteration** — `iterate` over a set (cells list, glob, result list) with `as`, `parallel` (0 =
  sequential), `join` (`all` | `first_failure`), and a `limit` guard (a high count asks before
  fanning out).
- **Parallel** — explicit `branches`, with a `join` policy; the daemon bounds fan-out by the
  scheduler's slots.
- **Timed** — `wait` on a duration or a watcher cell; `deadline` on the envelope; `timeout` per
  node; `schedule` for "run this later" (emits a `cron`-like job).

### 16.5 Modes, verbosity, and what a result must carry

`dry-run` executes only the nodes marked `pure` (reads, enumerations), evaluates conditions and
postconditions symbolically, and returns the planned effect (counts, diffs, installs) — this is
the preview §14.5 shows. `check` runs reads and predicate checks and reports pass/fail without
writes. `apply` executes. Verbosity (`silent` / `report` / `verbose`) controls how much of the
result chain the client receives, not what the daemon records: the daemon always records the full
chain in the transaction (`txn.<id>`, §15.9).

### 16.6 Arbitration: priority, conflicts, queueing

The daemon is the only place that sees every client's work at once, so it — not the client —
decides the order:

1. **Priority classes** — `interactive` first (the user is waiting), then `foreground`, then
   `background`, then `idle`; within a class, FIFO by arrival, with fairness across sessions
   (no session may hold all slots).
2. **Conflict detection** — before a node runs, its write set (paths, cells, packages, containers)
   is compared with the write sets of nodes currently running and queued. Two writers on the same
   path do not run concurrently: the later contract gets `queued (blocked by <id>)`; a
   higher-priority contract may preempt a queued lower one, never a running one (a running node is
   drained, not killed, the §18.5 update handshake as precedent). A **lease** per write set
   (token + TTL, renewed while the node runs, released on end or expiry) is the mechanism — the
   lock pattern of etcd leases and the optimistic `resourceVersion` check of Kubernetes (a stale
   version is a 409, re-read and re-validate), and systemd's own job-conflict rule (when two units
   conflict and neither is required, the conflicting job wins the transaction). A blocked contract
   reports its **presentation fields**: `blocking_key`, `holder` (contract id + label),
   `lease_remaining`, `queue_position` — the daemon segment (§21.7.2) shows them as
   `queued 1 · blocked by #ab12 · ~6s`.
3. **Deduplication** — the same `idem_key` from the same sender within a window returns the
   existing contract, not a new one.
4. **Optimistic re-validation** — a queued dry-run is stale if the graph epoch moved (§15.5): it
   is reported `stale` and not applied.
5. **Cancellation** — `cancel` cancels queued nodes immediately and sends the running node's
   cancellation token; anything with an `undo` is rolled back if the contract was mid-write.

**Round-14 (C87-9, C87-29, C87-20).** All mutation/execution arbitration goes through one
`ResourceCoordinator`: targets lower to canonical `ResourceKey`s (`File(DevIno)`,
`PendingFile { parent, name_folded }`, `CanonicalPrefix`, `PkgManager`, `Container`,
`DefaultsDomain`); multi-key leases are acquired **atomically in strict `Ord` order**
(all-or-nothing `try_acquire_all`) at the contract/stage boundary, never per node in arbitrary
order. Leases are RAII guards with a monotonic `fencing_token: u64` and are not released while the
holder's process group lives (`SIGKILL` + reap first); TTL expiry cannot orphan a running
mutation. `mutate` and contracts share this one lease table and queue.

### 16.7 From contract to jobs

Each runnable node becomes a job row (§28.3–§28.4) with `contract`, `node`, `started`, `ended`, `exit`,
`cpu`, `output`; children of a node's process become its tree for the `procs` segment. A contract is
`accepted` when validated and queued, `running` while any node runs, and ends `verified` (all
postconditions pass) · `succeeded` (no postconditions) · `partially-applied` · `failed` ·
`cancelled` · `rolled-back` · `deferred` (blocked, retry later).

### 16.8 The result chain

The result is a tree with the same shape as the contract, never flatter:

```json
{ "contract": "01jg…", "state": "verified", "started": "…", "ended": "…",
  "nodes": { "n1": {"state": "ok", "out": {"count": 14},
                    "evidence": {"sample": ["…"], "by": "fs.walk"},
                    "duration_ms": 41, "attempts": 1},
             "n2": {"state": "failed", "error": "ENOTDIR", "on_fail": "asked"},
             "n3": {"state": "skipped", "because": "n2"} },
  "postconditions": [{"check": "dst.count == before + 14", "ok": true}],
  "undo": {"available": true, "handle": "txn:01jg…:undo"},
  "summary": "moved 14 photos (3.2 GB) to ~/Pictures/archive; 0 left in Downloads",
  "child_chains": {"n4": {"contract": "…"}} }
```

Fields per node: `state` (`ok` · `failed` · `skipped` · `cancelled` · `deferred` · **`uncertain`** —
the node ran but its postcondition could not be evaluated, which is a result distinct from
`failed` and never retried blindly), `out` (typed
values, referenced by later nodes as `nodes.n1.out`), `evidence` (bounded: counts, bytes, a
sample), `attempts`, `duration_ms`, `started`/`ended`, `error` (message + kind), `postcondition`
results, `undo` handle, `exit`, and `stdout/stderr` only when `verbose` or asked. Results are
streamed when `wait: stream` (progress events keyed by node id — the daemon status segment,
§21.7.2, is the same event stream).

### 16.9 Errors are classified, not stringified

`invalid` (schema) · `unresolved` (a slot the client left open) · `missing` (binary/capability, with
the `ensure` option) · `denied` (grant or scope) · `blocked` (conflict) · `stale` (graph moved) ·
`failed` (the tool returned non-zero; exit and first lines of stderr) · `timeout` · `cancelled`.
The class decides the retry and the message the client shows.

### 16.10 What the prior art settled

The research (2026-12-21) checked eight workflow schemas and their result formats; four findings
went into the design:

- **Postconditions have a precedent, but a weak one**: WDL 1.4.0 (announced 2026-12-09) added
  `validation` blocks on inputs and outputs, and an output-validation failure retries unless
  `retry_on_validation_failure: false`. Nothing surveyed makes *satisfiability* a first-class,
  machine-checkable field — ours (`satisfiable`, §16.2) is new, and the daemon re-checks it.
- **Idempotency keys are a draft, not an RFC**: the IETF `Idempotency-Key` document (Nov 2026)
  carries a fingerprint and an expiry. Our `idem_key` is scoped to sender + window and also
  fingerprinted (the same key with a different body is an error, not a second contract).
- **History sizes are bounded in the big systems** (Step Functions Standard: 25,000 events,
  90 days; Temporal: 51,200 events / 50 MB) — so the result chain is summarized, with `evidence`
  capped (§15.8, NFR39) and the full record in the transaction, not in the reply.
- **Retry action that doesn't burn a retry**: Airflow 3.4.1 (2026) added `RESCHEDULE`;
  `deferred` in our state set is the same idea.
- **Report shapes worth copying**: Terraform's plan JSON `applyable` / `complete` / `errored`
  and detailed exit codes; GitHub check-run annotations capped at 50 per request (so evidence is
  paginated); Kubernetes `status.conditions` as the canonical pass/fail list; Ansible's recap
  (one line per host, counts by outcome) as the shape of our summary line.

**Round-14 (C87-30).** One `PlanDigest(Blake3)` over canonical `(normalized_nodes, card_versions,
resource_base_hashes)` is reused for the `confirm_token` (`ConfirmScope::Mutation | Contract`),
`idem_key` body fingerprint, `PlanKey` cache identity and PROV-O/OpenLineage artifact digest.
`audit.jsonl` and session records gain a 32-byte `prev_hash` (hash chain). Session footers move
from SHA-256 to BLAKE3. Peer identity uses `SO_PEERPIDFD` (Linux ≥ 5.13) / `LOCAL_PEERTOKEN`
(macOS) alongside connect-time `SO_PEERCRED`/`getpeereid`.

### 16.11 Where this sits

- The **intent** endpoint (§15) compiles a sentence into a contract (§15.5) — the contract is the
  wire format of §15's plan.
- **Top-down grounding** (§14) is how a client fills a contract's slots before it is sent.
- **Toolsets and grounding** (§11–§13) supply what a `tool` node's argv may contain and what
  candidates a slot may show.
- The **transaction** (§15.9) is the record the daemon writes for every accepted contract.

### 16.12 The intermediate response (v1.1, from C65–C66)

A client may send what it has and receive back what the daemon *could* resolve — not a refusal
and not a guess. D1's confirmation carried the use case: the TUI may be opened to dispatch a
sentence, a job or a contract and then closed; the daemon converges on its own; the agent is not
blocked if it moves to something else in between (C65). Two pieces make that work.

**Dispatch without attachment.** `wait: detach` returns at once with `contract_id` and the state
`queued`; the job belongs to the daemon, not the connection. A client that comes back asks
`contract.watch(contract_id, since=<cursor>)` and receives the nodes it missed; the TUI's exit
terminates nothing but its own subscriptions. A client that *is* attached and dies is the same
case (§18.5's client retry: reconnect, resume, no re-send).

**The intermediate response** — returned by `intent.plan`, by a contract in `mode: dry-run`, or
on request (`contract.resolve`) — has four lists and one rule:

| Field | Content |
|---|---|
| `resolved[]` | what converged, with the value, provenance and the constraint that let it through (`~/.Pictures/archive` from `fs.alias`, `renamed-from`? no — `source: alias`) |
| `alternatives[]` | for each resolved slot that had runners-up, the candidates considered with rank and the reason they lost; never empty when the winner was not unique |
| `open_slots[]` | what did not resolve: the slot id, the question it answers, the candidates with their evidence, and what the daemon would pick if the caller says "your choice" |
| `partial` | the contract as far as it is built: nodes whose all slots are filled, ready to run; nodes held back behind an open slot |
| `next[]` | the moves open to the caller: `accept(choice)`, `edit(slot, value)`, `ask(more)`, `run(partial)` |

The **rule**: the response is stable — the same contract resolved against the same graph epoch
gives byte-identical lists, so an agent may diff two responses to see what changed. The response
is for **observation and selection** by an LLM, an agent or the person alike (§14.5's UI is the
TUI's presentation of exactly these lists: resolved → ghost text, alternatives → popup,
open slots → the second-tier question). An agent that wants to select programmatically sends the
chosen values back as a new contract with those slots pinned; a person picks them in the popup.
Nothing in the intermediate response is executed, and no open slot is filled by the daemon on its
own (D115).

---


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


## 19. Security and privacy

> **In brief** — *Concept:* who may do what: the trust boundary, agent identity and grants, path containment, execution, secrets, audit and reversibility, elevation, out-of-scope, multi-user sessions, hosted programs · *Basis:* C4; the source's security constraints; the environment variable visibility probes · *Stance:* least privilege per agent; path containment by root; secrets are handles; every change audited and reversible · *Implementation:* grants as records (roots, operations, exec, network); 10-second audited reveal for a secret in the UI · *Edges:* not yet reviewed; the trust model of hosted TUIs is the newest subsection

### 19.1 Trust boundary

The daemon is a same-user process. That is a *convenience* boundary, not a security one: any process
running as the user can read the files directly. The boundary that matters is between the **agent**
(an untrusted client by default, because its instructions come from a model and from content it
reads) and the **user's files**. Everything below is about that boundary.

| Asset | Threat | Control |
|---|---|---|
| Config files | an over-eager agent edits the wrong key, or clobbers the file | grants, dry-run, anchored patches, CAS, snapshots, undo, audit (V56 is the failure record: a 1.9 KB settings file replaced by `{"env":{}}`, 15 bytes, valid JSON, silent) |
| Secrets in configs | leaked into the index, a preview, a log, or an embedding | `@secret` classification before indexing (§19.5) |
| The machine's execution surface | `exec` used as a shell | argv-only, allowlist, no interpolation, timeout, cap (§19.4) |
| Path containment | `..`, absolute paths, symlinks out of a root | canonicalise then prefix-check, directory-anchored open (V45), `E_UNSAFE_PATH` |
| The user's attention | confirmation fatigue | confirm only where a grant requires it; everything else is audited and reversible |
| Untrusted file content | prompt injection via file text | content is data: returned masked or as strings, never executed, never interpreted as an instruction (§19.3) |

**Round-14 (C87-11).** A mandatory **TUI Output Sanitizer** sits at the render boundary: every
non-hosted string (paths, config values, comments, tool stdout, `--help`) is stripped of C0/C1
control bytes, ESC sequences and Unicode Bidi overrides (`U+202A–U+202E`, `U+2066–U+2069`) or
visually escaped before ratatui placement. OSC 8 hyperlinks are re-emitted only from validated
`{scheme ∈ {http, https, file}, percent-encoded URI without C0/C1/ST, id}` structs; in a relay pane
they are stripped. `display`-role tool output (`bat`, `delta`, `glow`, `eza`) goes through an
SGR-only parser into `Span`s; all other CSI/OSC/DCS/APC is removed.

### 19.2 Agent identity and grants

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
  own `~/.config/codex/agents/`, so a token can only ever name an agent *of that user* (§19.9).
- Defaults for an unknown agent: `write = false, exec = false, network = false`, roots = none
  (nothing readable outside `fn.*`). A first-time client gets a refusal naming the file to create.
- `write = true` grants writes **inside** the roots only; a write outside is `E_GRANT_DENIED`, and
  `confirm = "outside_roots"` is what turns a refusal into a confirmation request for a specific
  path instead.
- The user's own TUI/CLI is not grant-limited (it is the user), but still goes through validation
  and snapshotting — the safety is in the write path, not in the caller.

**The handshake is cheap and durable (v1.1, from C77).** One token in a per-agent file, obtained
once, is what keeps arbitrary processes out of the daemon; it is *preserved* across a daemon
restart, an upgrade, a dropped connection and a client restart — the token, the agent name and
the session survive, so a killed client comes back and asks for its jobs (`contract.watch`,
§16.12) without a fresh handshake. Re-authentication is not requested on reconnect; it is
requested when the token is unknown, expired or revoked (D15's grant model, unchanged). The grants
that go with the token persist the same way.

### 19.3 Path containment

```
1 reject if the path is not under one of the granted roots, lexically.
2 canonicalise: resolve every symlink component (realpath).
3 reject if the canonical path is not under canonical(root).  (V45: escapes via symlink are refused)
4 open the parent directory, then the final component with O_NOFOLLOW | O_CLOEXEC (no TOCTOU).
5 fstat: reject non-regular files, nlink > 1 without --break-link, size over cap.
6 classify the target against the managed rules (§24.8) before touching it.
```

The ordering matters: canonicalising after opening is a TOCTOU hole, lexically checking before
canonicalising lets `~/link → /nix/store` through. Both mistakes are common; both are in the tests.

**Round-14 (C87-3).** Containment is descriptor-anchored: each granted root is opened once as an
`OwnedFd`; traversal is component-by-component `openat(dirfd, seg, O_NOFOLLOW | O_DIRECTORY |
O_CLOEXEC)` (or Linux `openat2(RESOLVE_BENEATH | RESOLVE_NO_SYMLINKS)`), ending at
`openat(parent_fd, leaf, O_NOFOLLOW | O_CLOEXEC)`. Canonical paths come from `F_GETPATH` (macOS) /
`/proc/self/fd` (Linux); deny sets and leases key on `(st_dev, st_ino)` + NFC case-folded parent on
case-insensitive volumes. The lexical pre-check is removed. Refusal is **by mount type**, not by errno (v3.0, D145): a network or
FUSE mount is identified from the mount table and fails closed with `E_UNSAFE_PATH` unless
`--allow-network-fs` (CAS-only) is passed. A `flock` returning `ENOLCK`/`EOPNOTSUPP` still fails closed,
but on Linux NFS `flock` returns `EAGAIN` on contention exactly as a local lock does and the directory
`fsync` is a no-op, so the errno test alone never fires (P4).

### 19.4 Execution

- `exec` and `bin.*` take argv, never a shell string. There is no `sh -c`, no `eval`, no globbing by
  us.
- The child gets an environment built from a fixed list (`PATH` from the daemon's own, `HOME`,
  `LANG`, `TERM` when a TTY is requested) — not the caller's, not the graph's.
- Binary allowlist per grant; `max_output` (default 256 KB) truncates with a marker; timeout kills
  the process group.
- Output that is returned to the model is labelled as untrusted text in the card (`@desc_origin =
  "tool_output"`), because a tool's stdout is a classic injection vector.

**Round-14 (C87-4, C87-11, C87-37).** The child environment is the toolcard-declared allowlist
(§14.4 plane values for the toolchain, `LC_ALL=C` for parsing-sensitive calls) minus every
`@secret` cell unless the contract explicitly binds an `@secret:<handle>` with matching grant;
`max_output` is `min(grant cap, global 256 KB)`. Every agent-initiated `exec`/`tool` runs in an OS
sandbox: Linux Landlock + `PR_SET_NO_NEW_PRIVS` + seccomp net-deny when `network = false`; macOS
restricted `posix_spawn`/Seatbelt and an fd-inheritance allowlist. Children spawn in their own
process group (`setpgid(0, 0)`) under the job shim; tree kill uses cgroup-v2 `cgroup.kill` (Linux)
or `proc_listchildpids`/kqueue (macOS). Outputs for generic `CommandProxy` prefer `-z`/`-0`/JSON
codecs; relative names starting with `-` are prefixed `./` when a card lacks verified `--` support.

### 19.5 Secrets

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

**Round-14 (C87-5, C87-4).** Every chunk (parsed or unparsed), journal record, snapshot and audit
line passes the shared `SecretScrubber` before indexing/logging; the denylist covers `.netrc`,
`.pgpass`, `*.pem`, `*.key`, `id_*`, `.aws/credentials`, `.docker/config.json`, `kubeconfig`,
`*.kdbx`; matches become `<REDACTED:secret>` and the chunk is marked non-embeddable. Raw `fs.*`
reads by an agent run the same redaction over files that have a writable config adapter and are
masked unless the caller is the user with `--reveal`; an agent needs an explicit `fs.raw` grant to
read plaintext. `@secret:name` handles are delivered by inherited read-only fd/`memfd`, never argv;
env injection only when the card declares it and the user consents. State and cache roots are
`0700`, files `0600`, checked at startup.

### 19.6 Audit and reversibility

Append-only JSONL at `state/audit.jsonl`, one line per attempt (allowed or refused):
`{ts, agent, op, path, base_hash, new_hash, result, code, duration_ms, warnings}`. Rotated at 16 MB,
five kept. `codex audit --since 1h --path config` reads it. Combined with snapshots (§24.6), every
successful write is undoable and every refused one is explainable after the fact. This is the
answer to "why did my config change at 3am" — a question the source never asks but which the
agent-facing design makes inevitable.

**Round-14 (C87-30).** `audit.jsonl` and `.session` records carry `prev_hash` (BLAKE3), making
both tamper-evident hash chains verified by `codex audit --verify` / `codex session check`.

### 19.7 Elevation

Never a root daemon (D17), and in the default case nothing is elevated at all: the daemon runs in
user space, the agent never holds root, and the one place `sudo` is expected is the one-time
installation the user runs (the Nix installer) — after which package management works rootless;
the second is a deliberate choice to install as a system service (§18.3). At most one elevation,
at most once (C78). `codex-elevated` is a separate small binary invoked through `sudo` with
an argv allowlist (a fixed set of subcommands: `set`, `append`, `remove`, `file-replace`), no shell,
no path wildcards, every argument validated by the same `codex-write` gate. It writes the audit
line through the user's daemon when it can (identifying itself as `agent="elevated"`). This gives
`/etc` writes a path that is auditable and still refuses blindly following symlinks.

**Round-14 (C87-4).** `codex-elevated` loses `file-replace`: it accepts only validated adapter
edits on a compiled-in system-path allowlist (`/etc/shells`, `/etc/paths.d/*`, `/etc/manpath.d/*`,
`/etc/hosts`, `/Library/LaunchDaemons/dev.codex.*`, `/etc/systemd/system/codex.*`), scrubs all
`CODEX_*`/`XDG_*` env, refuses symlinks on every component, never loads user config/plugins, and
never connects to the user's daemon socket as root. It emits its audit record to stdout or a
root-owned `/var/log/codex-elevated.jsonl` for the unprivileged caller to ingest.

### 19.8 Out of scope

No network listener in v1 (stdio + UDS only, V44). No sandboxing of the daemon itself. No protection
against a same-user process that reads the files directly — it does not need us for that.

### 19.9 Multi-user sessions (C4)

The isolation rule for the machine daemon, stated so that the `machine` mode of §6.2 is not a hole:

| Between | Rule |
|---|---|
| a worker and its user | the worker runs as that uid, socket `0600` in a `0700` dir; nothing else can connect to it |
| a worker and `codexd` | `codexd` accepts only peers whose uid is not root and matches the worker's declared uid; the check is on every request, from the kernel, not from a header |
| user A's session and user B's files | `E_FORBIDDEN`: a session's roots are its own uid's home plus T0. Another home is outside roots even when the mode bits would allow reading it (§19.3 rule 1) |
| user A's session and user B's index | T2 entries never leave the worker that built them; `codexd` indexes T0 only and holds no user text |
| an agent and its user | grants are stored under that user's config, keyed `(uid, agent_id)`, and cannot be copied to another uid |
| the audit log | per user, in that user's state dir; `codexd`'s own log holds only machine-level events |

The T0 index is shared because it is identical for everyone — and because it contains only system
content, sharing it reveals nothing about any user. That is the whole reason the split is by tier.

No cross-user queries, no "list all users", no shared aliases, no shared history. If a later version
wants a shared component view it is an explicit, opt-in export, not a default.

**Round-14 (C87-18, C87-30).** `machine` mode's `_codex` broker is retired everywhere: each user's
daemon `mmap`s read-only shared model weights and T0 seed indexes from a machine cache (populated
by package install or an optional `codex seed-sync`), so sharing goes through the OS page cache with
no broker process or cross-user IPC; `D21`'s broker split and `Q18` are closed (D21 amended). Peer
credential checks are connect-time `SO_PEERCRED`/`getpeereid` plus `SO_PEERPIDFD`/`LOCAL_PEERTOKEN`,
not per-request identity claims. The `Epoch { t0, user }` split keeps user mutation rates private.

### 19.10 Hosted programs (C17)

A host pane (§21.5) runs a third-party program as the user — `lazygit` on the user's repo, `fresh`
on a file, `htop` on the machine. That program is **outside the write gate**: its edits are not
planned, snapshotted or reversible by §24, and the pane says so (`unmanaged` badge on its header).
Four rules keep that honest and bounded:

1. **Launch is audited.** `(tool, argv, cwd, start, exit, duration)` is one audit record, even
   though the file effects are the tool's own.
2. **No secret passes through by default.** A `@secret` value is not injected into a host pane's
   environment; the tool resolves its own credentials from the same files it would read anyway.
3. **The relay is a terminal, not an interpreter.** Keystrokes go to the child's pty verbatim
   (subject only to the global key map, §21.3); nothing typed into a host pane is evaluated by the
   graph or by `codex-lang`.
4. **The host registry may opt a tool back in.** A recipe can declare `tools.<x>.wrap = true` and
   route the tool's writes through the gate only when the tool has a hook that allows it — off by
   default, per tool, recorded.


---

# Part III — The system end to end

*Chapters 20–23: the execution chain end to end · the terminal workspace · sessions and the journal · the agent surface*

**What this part answers.** the system as it runs: the twelve stages of one request from entry to undo, the workspace the person works in (panes, bars, find, glyphs, themes, motion), what is recorded and how it is queried, and the agent's turn end to end.

**Boundary.** Narrative and interface, not mechanism. The algorithms are Part IV; the components' contracts are Part II.

**Commentary.** Read chapter 20 first: it is the one place where the parts meet, and the stage table says which chapter answers each row.

---


## 20. The execution chain, end to end

> **In brief** — *Concept:* one request walked through the twelve stages from entry to undo, then a table of what each component provides, assumes and enables, and the failure paths · *Basis:* the rounds 6–12 synthesis; the paragraph is the integration view · *Stance:* the sentence and the typed call meet in the middle at one chain structure · *Implementation:* the stage table is the map; Part IV is the algorithm behind each row · *Edges:* the cost model is a proposal (§27.14)

Part II described the pieces each on its own terms. This chapter walks one request through all of
them, in order, naming at every step what enters, what leaves, which component owns it and what
the step exists to make possible. It is the integration view; the algorithms are Part IV, the
interfaces Part II §17 and the workspace §21.

### 20.1 The twelve stages

| # | Stage | Input | Output | Owner | Makes possible |
|---|---|---|---|---|---|
| 1 | **Entry** | a sentence (`?`), a typed call, a contract, an MCP tool call, a cron hit | a request with a client identity, session and mode | frontend (§17) | one door per surface, one state |
| 2 | **Understanding** | text (optional) | intent record: goal, objects, destination, constraints, success, fallback; or `unparsed` | intent (§15.1–15.2) | a checkable request; the model, if present, only here |
| 3 | **Slot skeleton** | intent fields | chain skeleton with typed slots (enum, path, glob, type, date, tool, lang, …) | top-down (§14.2) | knowing what is missing before anything runs |
| 4 | **Grounding the nouns** | slots with phrases | candidates per slot: cells, paths, types, expressions, with provenance | graph + candidates (§14.6) | "recent" = 7 days; "photos" = `public.image`; "my archive" = `~/Pictures/archive` |
| 5 | **Candidate resolution** | candidates, constraints | filled / ambiguous / unresolved per slot; constraints applied (specificity, deny, inheritance) | §14.4 | silence only when the set is a singleton |
| 6 | **Capability resolution** | verbs and object types | capability ids with providers: present binaries, else catalogue candidates | toolcards (§11.3) | "dedupe" finds `fclones` or `rmlint`, not a name |
| 7 | **Acquisition (if needed)** | a capability with no provider | an `ensure` node: install plan, preview, uninstall | §5.2, §11.6 | a missing tool is a step, not a failure |
| 8 | **Chain construction** | filled slots, capabilities, rules | node DAG: `enumerate → act → verify → report`, with pre/postconditions, dry-run, undo, evidence budget | §27 | a plan that can be inspected before it exists as effects |
| 9 | **Contract** | the DAG | envelope: id, idem_key, mode, priority, wait, satisfiable, rollback | §16.2 | a wire format any frontend can send, any daemon can check |
| 10 | **Arbitration & execution** | contract | jobs, leases on write sets, streamed progress, result chain | §28 | safe concurrency; blocking instead of clobbering |
| 11 | **Verification** | result chain, postconditions | each node `ok`/`failed`/`uncertain`; the report | §15.6 | the difference between "ran" and "worked" |
| 12 | **Record & undo** | txn record | `txn.<id>` linking intent, contract, jobs, commits, snapshots, audit, journal; `~undo` | §15.9, §22, §24.6 | everything can be explained and reversed |

### 20.2 The same walk, in words

*Entry and understanding.* A sentence arrives at the `?` prompt; `intent.plan` is called. The
parser — grammar first, then the optional small model — produces an intent record. Nothing has
been resolved, let alone executed. If the sentence was already typed as a chain (`fs.move …`),
stages 2–4 are skipped and the typed arguments are the filled slots.

*Skeleton and grounding.* The skeleton is the shape of a chain for the verbs it recognised:
`move` needs a source, a destination, a selector. Each slot has a kind; each kind has a resolver:
`path` from `fs` and `ctx.history`; `type` from the merged type records; `date` from a small
grammar ("recent", "last week", "since Monday") mapped to an absolute range shown in the
dry-run; `tool` from the capability table then the catalogue; `lang` from the `dev.lang.*` cells.
Grounding is where the machine's own state enters: the user's `~/Downloads` has fourteen
matching photos *on this host*, and the plan says so.

*Capabilities and acquisition.* Verbs map to capability ids. A capability resolves to providers:
binaries with a tool card, shell builtins, graph routines (pure Rust functions in the daemon:
`fs.copy`, `json.format`, `archive.tar`), or catalogue entries if nothing present can do it. If a
provider must be installed, an `ensure` node is added at the front; the dry-run shows the
install and its size (§11.6), and the rest of the plan is marked "pending acquisition".

*Chain, contract, arbitration.* The DAG is fixed up with the universal stages every chain
carries: `enumerate` (with a bound), `act`, `verify`, `report`, and `undo` metadata per node. It
becomes a contract with `mode: dry-run` first. The dry-run is two things at once: the argv each
tool would receive (with the tool's own dry-run flag where one exists) and the authoritative
change list (paths created, moved, bytes written). Confirmation sends the same contract with
`mode: apply`; the daemon arbitrates against running contracts' write sets, leases the
destinations, and schedules (§28).

*Execution, verification, record.* Each node is a job with a timeout, retry policy and output
capture. Postconditions are evaluated by routines on the result, not by asking the tool:
counts before and after, hashes, the existence of the destination. `uncertain` is a first-class
outcome. The result chain mirrors the contract; the transaction records everything; the session
journal gets its preamble and its steps; `~undo` re-applies the undo of each node in reverse
through the same gate.

### 20.3 What each component enables, assumes, provides

| Component | Provides | Assumes | Enables |
|---|---|---|---|
| graph & cells (§7) | addresses, provenance, epochs | adapters resolve live state | everything downstream by reference |
| language (§8) | typed expressions over cells | the grammar of §8.1 | plans written by hand, tests, scripts |
| write gate (§24) | validated atomic reversible writes | parsers per format | "undo" being true, not hoped |
| recall (§25) | fused discovery into cards | an index, a model tier | finding what you did not name |
| planes (§10) | per-plane environment truth | launchd/systemd/shell sources | explaining any variable |
| toolchains (§11) | named enablement layers, tool cards | managers present or installable | deterministic argv |
| domains (§12) | curated toolsets, languages | first-need consent | a working dev environment on request |
| knowledge seeds (§13) | types, catalogues, classifications | build-time pipeline | candidates before a query |
| top-down (§14) | skeleton and slots | intent records | the sentence as a typed request |
| intent (§15) | intent records, pipeline, txn | stages 1–14 | the natural-language door |
| contract (§16) | a wire format, modes, result chain | arbitration | agents and TUIs on one protocol |
| interfaces (§17) | MCP tools, CLI, schema | the contract | parity (P3) |
| service (§18) | supervision, updates, the daemon segment | the OS managers | always-on, non-interrupting |
| security (§19) | tokens, grants, containment, audit | the trust boundary | an agent that cannot exceed its grant |

### 20.4 The paths that do not succeed

The design names the failure modes because they are where a system like this loses trust:

- **Unparsed** (stage 2): the sentence does not produce a skeleton. The answer is the closest
  plans by recall, and "say it as: …" examples — never a shell string invented on the spot.
- **Ambiguous** (stage 5): two candidates survive. The popup (or an agent's `alternatives[]`)
  settles it; Enter never accepts a guess.
- **No capability** (stage 6): no provider, no catalogue candidate. The report says what is
  missing and what *would* do it, with sizes and licences.
- **Refused** (stage 12/24): the write is denied by a gate rule (managed file, deny path, grant).
  A refusal is a result, not an error: it names the rule and the owner.
- **Blocked** (stage 10): another contract holds the write set. The contract waits, shows the
  holder and the lease, and proceeds when freed.
- **Uncertain** (stage 11): the node ran; the postcondition cannot be evaluated. No retry by
  default; a report that says exactly what could not be checked.
- **Interrupted** (any stage): client gone, daemon restarted, machine slept. The contract is
  keyed; a returning client watches from its cursor; the daemon decides completion from
  postconditions, not from what the client saw.

### 20.5 What the integrated view shows

Three properties only appear when the stages are laid end to end. First, **the sentence and the
typed call meet in the middle**: both produce a skeleton with slots and a DAG, so an agent that
can speak the language needs no model, and a person who cannot remember the path needs no
language. Second, **acquisition is never special**: a install is a node in the same chain, with
the same dry-run, the same undo and the same record (§20.1 stage 7), which is why "install it and
do the thing" is one transaction. Third, **verification is what makes the chain a chain rather
than a sequence**: every node names what it should have achieved, which is what lets a run be
judged after an interruption, and what makes `uncertain` distinguishable from success or failure.


## 21. The terminal workspace (new in v0.3, from C16–C23)

> **In brief** — *Concept:* the terminal workspace: its commitments, geometry and focus, keys and passthrough, four pane kinds, hosting external TUIs, micro-panes, the two bars, themes, the find modal, physics, progress, discoverability, glyphs and borders, metric widgets, the submission echo, depth, the pointer, fonts and themes, motion · *Basis:* C16–C23, C24–C38, C42–C55; six research annexes (tui-paradigms, visual-language, metric-widgets, depth-and-mouse, fonts-and-themes, terminal-motion-status) · *Stance:* keyboard first, mouse included; depth is tonal not shadowed; glyphs degrade by tiers; motion serves change · *Implementation:* ratatui + crossterm with a braille glyph tier and a differential renderer; mouse via `?1000h?1002h?1006h` · *Edges:* the second view (Q41) and the Q40 grid holding remain open

This chapter describes what a person sees and does: the window that opens when the program starts.
It exists because round 2 was almost entirely about it — that user-facing tools are worth keeping
(C16), that they should run *inside* the workspace (C17), that multiplexing must cost the user
nothing (C18), and that the screen should volunteer what is happening (C19–C22). A research annex
(`02-research/tui-paradigms.md`) is behind every recommendation here; claims that rest on it say
so.

### 21.1 What the workspace is, and the commitments it keeps

The workspace is a **view of the graph**. A pane shows a cell, a projection of cells (a listing, a
table, a diff, a recall card), a job, or a hosted program. It holds no fact of its own: what it
shows can always be asked for in the language and answered the same way by an agent.

Six commitments; each is a requirement or an NFR in §B–§C and a design decision in §E.

| # | Commitment | Why |
|---|---|---|
| W1 | **Zero-config first.** Every key, pane, segment, theme and trigger has a working default; the user's file overrides it. A first run with no config is a complete experience | C18: any setup step is a barrier; tmux's barrier is its config, not its features |
| W2 | **Nothing is sidelined.** The best tool for the job is in the workspace whether it speaks JSON or only has a good screen (§7.7 roles) | C16 |
| W3 | **Native in behaviour, not in imitation.** Hosted programs keep their own look and keys; what we give them is the workspace — focus, saving, resizing, theming, the bar | C22: "as if they are native … (not in appearance sense)" |
| W4 | **Quiet by default.** No focus stealing, no updates when idle, no counters that tick with nothing to say | C19, C22 |
| W5 | **Everything visible is attributable.** A pane's header names what it shows, where it came from and whether it is live, stale, masked or unmanaged | §9, §19.10 |
| W6 | **Honest about the terminal.** Capabilities are probed and degraded: truecolor → 256 → 16, graphics refused or handed over, mouse optional, `NO_COLOR` respected | C22; §21.8 |

Layout at a glance:

```
┌─ top bar ─────────────────────────────────────────────────────────────────────┐  ← environment
├──────────────────────────────┬────────────────────────────────────────────────┤
│ view pane                    │ host pane      lazygit          [relay ●]      │
│ fs.~/.config/fish            │                                                │
│  ├─ config.fish        142 B │   (the program's own screen, framed)           │
│  ├─ conf.d/           4 files│                                                │
│  └─ fish_variables     1.2 KB│                                                │
├──────────────────────────────┴────────────────────────────────────────────────┤
│ prompt  ❯ comp.fish.layers                                                    │  ← input (always)
├───────────────────────────────────────────────────────────────────────────────┤
│ ⠋ running pueue 3 · load 1.4 · idx lag 2 s · fish · nix             12:04:31   │  ← activity
└───────────────────────────────────────────────────────────────────────────────┘
```

### 21.2 Geometry, layers, focus (D31)

Four layers, in z-order: **bars** (top and bottom, fixed), the **pane grid** (a binary split tree
of panes), the **dock** (micro-panes, §21.6), and **overlays** (find modal §21.9, editor, palette,
jobs sheet, help, confirm).

- **The grid** is a binary tree: a node is either a leaf (a pane) or a split (horizontal or
  vertical) with two children and a ratio. Default split is 50/50; the ratio is the only thing a
  drag changes. Minimum pane size is 20×4; a split whose child would go below that refuses to move
  (the border flashes, no layout change).
- **The prompt is a pane** (kind `input`) and takes part in Tab cycling. It is the only pane whose
  content is a command in our grammar — everything else is a view.
- **Focus** is one pane. Focus is shown by the border colour *and* a `●` glyph in the header (W6:
  never colour alone). `Tab` moves in reading order; directional keys move by adjacency — the
  neighbour is the pane whose edge is nearest in that direction, not a fixed we/they order.
- **Zoom** (`Alt+z` or palette) makes the focused pane occupy the grid without destroying the tree;
  any focus change or the same key restores it.
- **Layout is state, not session**: the tree, the ratios and each pane's cell path are written to
  `~/.local/state/codex/workspace.toml` on change (debounced 500 ms) and restored at start; a pane
  whose cell no longer resolves opens on its nearest surviving ancestor, never blank.
- **Bars** are one row each; if the terminal has fewer than 12 rows, the top bar is dropped and the
  bottom bar collapses to the state segment. Overlays may cover the grid but never the bars (the
  bottom bar is where a modal's key hints live).

This is deliberately *not* tmux behind a curtain (C17's "not necessarily tmux"): there is no server
socket to configure, no session to attach to, and no prefix to learn. tmux's control mode remains an
option for one program at a time (`host.tmux`, §21.5), not the substrate.

### 21.3 Keys, focus and passthrough (C18, D33)

The rule that makes zero-config possible: **a key means what it means in the focused program unless
the program cannot sensibly claim it.** Globals are the small, reservable set below.

| Keys | Scope | Action |
|---|---|---|
| `Tab` / `Shift+Tab` | native panes and the prompt | next / previous pane (reading order) |
| `Ctrl+Tab` / `Ctrl+Shift+Tab` | everywhere | next / previous pane — inside a host pane, where `Tab` belongs to the program |
| `Alt+h j k l` | everywhere | focus the pane to the left / below / above / right |
| `Ctrl+←↑↓→` | everywhere | same, as an alias (where the terminal delivers it, §21.3.1) |
| `Alt+Shift+h j k l` | workspace | move the focused border (resize); `Ctrl+Shift+←↑↓→` as alias |
| `Alt+z` | workspace | zoom / unzoom the focused pane |
| `Ctrl+C` | host pane | sent to the program (its SIGINT), always |
| `Ctrl+C` | prompt | cancel the line; on an empty line, step focus back |
| `Ctrl+F` | everywhere | the find modal (§21.9) |
| `Ctrl+Space` | everywhere | recall palette (as in §17.7) |
| `Ctrl+Shift+P` | everywhere | command palette (every action by name) |
| `Ctrl+Shift+J` | everywhere | the jobs sheet (§21.11) |
| `Ctrl+Shift+O` | host pane | hand this pane over to the full terminal (§21.5), and back |
| `Ctrl+\` | everywhere | quote the next key literally — the escape hatch for any stolen key |
| `Ctrl+g` | everywhere | lock: every key, globals included, passes to the focused program; press again to unlock |
| `?` | prompt | help for where you are (§21.12) |
| `Esc` | overlay | close the top overlay; otherwise focus the prompt |
| `Ctrl+Shift+Q` | everywhere | leave the workspace (asks once if jobs or unsaved edits exist) |

Notes on the design:

- **No prefix key by default — and a prefix when the terminal insists on one.** tmux's `Ctrl+b`
  (zellij's `Ctrl+g`, screen's `Ctrl+a`) exists because a terminal program cannot otherwise
  distinguish its own chords from the programs it runs. We avoid that by default: the global set is
  chosen to be keys that shells and TUIs almost never bind for themselves (the Alt layer,
  `Ctrl+Tab`), and `Ctrl+\` is the universal escape hatch. But the research (tui annex §A.2) found that
  no Alt-based map is universally deliverable: **macOS Mission Control owns `Ctrl+arrows`** and never
  delivers them; **Terminal.app sends `CSI A` for Ctrl+Up and has Option ≠ Meta by default**; kitty
  defaults `macos_option_as_alt = no`; VS Code catches `Ctrl+F`/`Ctrl+P` unless configured.
  So: a startup probe (kitty-keyboard query, then an Alt-delivery test) runs once; if it fails, the
  first run offers the `Ctrl+b` prefix preset with the same second keys, and `Ctrl+g` locks the
  workspace either way, so nothing is ever unreachable. The probe result is stored in config and
  re-testable with `codex tui --probe-keys`.
- **`Tab` is intentionally not global inside host panes.** `Tab` completes in shells, `htop`, `tig`,
  `yazi`; stealing it would be the first thing a user curses. It switches panes where we own the
  pane (prompt, native views) and `Ctrl+Tab`/`Alt+hjkl` always do (tui annex §A).
- **Passing `Ctrl+C` through is a requirement, not a courtesy** (R47): the interrupt must reach the
  program even while a micro-pane or a bar is redrawing.
- **Mouse** is optional: click to focus, wheel scrolls a native pane or a host pane's scrollback
  (or is forwarded when the program enabled reporting), dragging a border resizes, `Alt+click` sends
  a click to the program as a mouse event. With no mouse, every action above has a key or a palette
  entry.
- **Legacy presets** ship as data: `keymap = "tmux"` (prefix `Ctrl+b`, `%`/`"` split, `o` next,
  `h/j/k/l` sized) and `keymap = "zellij"` for muscle memory; the default preset is `codex`.

#### 21.3.1 What the terminal actually delivers

A terminal does not send "Alt+h": it sends `ESC h`. It does not send "Ctrl+←": most modern terminals
send `CSI 1;5D` (xterm modifier parameter 5 = Control), and **some never send it at all** — macOS
Mission Control owns `Ctrl+arrows` system-wide; Terminal.app sends `CSI A` for Ctrl+Up and needs a
manual keyboard mapping for the rest; kitty defaults `macos_option_as_alt = no`; VS Code forwards
`Ctrl+←/→` but catches `Ctrl+F`/`Ctrl+P`/`Ctrl+T` unless told otherwise (tui annex §A.2). That is why
`Alt+hjkl` is primary, `Ctrl+arrows` an alias that appears only when the startup probe sees the
sequence arrive, and the prefix preset (or `Ctrl+g` lock) is the fallback when it does not.
Terminals that honour the *kitty keyboard protocol* (kitty, foot, WezTerm, Ghostty, iTerm2, Windows
Terminal) report modifiers explicitly and separate `Ctrl+I` from `Tab` — the key encoder uses that
when it is negotiated, which is also what makes `Ctrl+Tab` reliable there. Legacy encoding cannot
tell `Ctrl+I`/Tab, `Ctrl+M`/Enter or `Ctrl+[`/Esc apart; the protocol is the only fix.
`Ctrl+arrows` being unavailable is not a defect to work around silently — it is a question (Q19) and
the reason for three paths: Alt keys, the prefix preset, and the palette.

### 21.4 Panes are of four kinds

| Kind | Shows | Source | Focusable |
|---|---|---|---|
| **view** | a cell's children, a table, a recall card, a value's facets | the graph (resolved in the session worker, §4.2) | yes |
| **host** | an external program's own screen (§21.5) | a pty | yes |
| **micro** | one live subject: ports of a PID, IO on a device, a search's progress (§21.6) | a trigger rule + the graph | only when pinned |
| **input** | the prompt, one line, with ghost completion | the grammar | yes |

Every pane has a one-row header unless it is bare (a user setting, default off):

```
 fs.~/.config/fish · 9 children            [live ●] [◈ 142 B]
 comp.fish                                 [6 surfaces] [@stale 2 s]
 lazygit (relay)                           [●] [unmanaged] [exit 0]
 ports · node (pid 51233)                  [micro] [pin] [×]
```

Badges are data, not decoration: `live`/`@stale` from the epoch (§9.5), `@secret` masked, `unmanaged`
from §19.10, `relay`/`handover` from §21.5, `exit n` from the last run, `◈` when a pane is zoomed.

### 21.5 Hosting external TUIs (C17, D32)

The rule from §7.7 step 2 stands — **a TUI is never spawned to answer a value query.** Hosting is
the opposite situation: the program's own screen *is* the answer the human wants. Two modes, one
pane type, a registry that picks per tool.

#### 21.5.1 Relay (default)

```
 ┌ pane (w × h) ──────────────────────────────┐
 │ header row (1)                             │
 │ inner grid (w × h−1) ← the program's screen│
 └────────────────────────────────────────────┘
        ▲ rendered from an emulator model           ▲ bytes in
        │ parse → damage rows → ratatui buffer      │ key events, paste, mouse
   ┌────┴─────────┐                            ┌────┴─────────┐
   │ pty (master) │◄────────── output ─────────│ child (slave)│
   └──────────────┘                            └──────────────┘
```

1. **Spawn.** A pty pair per pane via `portable-pty` (`openpty` + `setsid` + `TIOCSCTTY`; the child
   gets a controlling terminal and its own session). The child's window size is the pane's *inner*
   grid via `TIOCSWINSZ`, not the terminal's: the pane's chrome is a border of one column each side
   and a one-row title, so `cols = max(2, w − 2)`, `rows = max(1, h − 2)`; `LINES`/`COLUMNS` agree.
   Environment: `TERM=xterm-256color`, `COLORTERM=truecolor` when we can render it,
   `TERM_PROGRAM=codex`, and the user's env otherwise — with `@secret` values stripped (§19.10).
   The `TERM` claim is a contract: if we advertise it, we honour it (tui annex §K.7).
2. **Model.** Output is parsed by a VT emulator — `alacritty_terminal` (scrollback, reflow, two
   screens, hyperlinks, mode bits, and messages written back to the pty) behind our own ratatui
   `Widget`; `vt100` was rejected because it cannot answer device queries, which makes programs
   that ask hang (tui annex §K.2). The model is a cell grid per screen buffer (main and alternate),
   attributes, cursor, scroll region, modes. Modes that matter are tracked because behavior depends
   on them: alt screen (1049), auto-wrap (7), application cursor keys (DECCKM, 1), bracketed paste
   (2004), mouse reporting (1000/1002/1003 with SGR 1006), focus events (1004), cursor visibility
   (25), insert/overwrite (4), cursor shape (DECSCUSR), synchronized output (2026 — without it a
   full-screen repaint tears). Scrollback exists only for the main screen (Q23).
   **Replies are part of the model**: DA1, DSR/CPR and XTGETTCAP answers must be written back into
   the child's pty, or the program waits forever for a terminal that already answered.
3. **Render.** Damage rows are copied to a ratatui buffer with their styles; the buffer is drawn
   with the rest of the frame, so the pane needs no separate terminal. Style mapping (SGR → our
   theme) is the only place where the hosted program's colours meet ours (§21.8).
4. **Input.** A `KeyEvent` becomes the bytes the program expects *given the current modes*: `ESC [`
   vs `ESC O` for arrows under DECCKM; `Ctrl+C` → `^C`; paste as a bracketed paste when 2004 is on,
   else raw; mouse events as the SGR sequence when reporting is on; focus in/out as `CSI I`/`CSI O`
   when 1004 is on.
5. **Resize.** The pane's inner size changes → `TIOCSWINSZ` → the kernel sends `SIGWINCH`. Debounced
   at 30 ms, coalesced, never more than one ioctl per frame. If the program does not repaint after
   a SIGWINCH (a handful don't), the model keeps the old grid and the pane shows a one-line hint
   "resized — press Ctrl+L".
6. **Exit.** The pty closes; the modes the child set are dropped with it and ours are re-asserted
   (a child that died while in mouse-reporting mode must not leave the terminal sending mouse
   events); the last screen stays frozen in the pane with `exit n` in the header (frozen, focusable,
   scrollable, closeable). A clean exit can close the pane automatically if the preference is set.

**What relay cannot do, and refuses rather than fakes:**

| Capability | Relay policy | Why |
|---|---|---|
| 256 / truecolour, Unicode, wide chars, combining marks | yes | the model is a cell grid with styles |
| mouse reporting, drag, wheel | yes (§21.5.1.4) | sequences are reconstructible |
| bracketed paste | yes | mode is tracked |
| focus events | yes | mode is tracked |
| window title (OSC 0/2) | mediated: becomes the pane header, not the terminal title | that would be a second writer to the tab title |
| hyperlinks (OSC 8) | passed through as-is where the terminal supports them | we keep them in the model |
| clipboard write (OSC 52) | **mediated** by policy: allowed, refused, or written through our own clipboard call | blind OSC 52 is a leak vector; §19.5 |
| notifications (OSC 9 / 777 / 99) | mediated: become a toast and a bar badge | the program does not know we are a pane |
| bell | mediated: optional visual flash | |
| sixel / kitty graphics / iTerm inline images | **refused** → offer handover | a graphics image is placed by the terminal, at the terminal's cursor; the relay does not own that (Q24) |
| `TERM`-dependent features (it reads `$TERM`) | announced truthfully (`xterm-256color`, not `tmux-256color`) | a program that asks for what we cannot render must see the real answer |
| job control — the child suspending itself (Ctrl+Z → SIGTSTP) | forwarded when the program asks for it, but *suspend* is not offered: a pane has no parent shell to `fg` it; the pane's "stop" is a palette action that sends SIGSTOP/SIGCONT | |

#### 21.5.2 Handover (fallback and alternative)

Some programs are better served by owning the terminal. Handover is plain and total, and it is the
answer whenever relay is unsure:

1. Save our terminal state: termios, cursor visibility, alternate screen, mouse mode, title.
2. Leave the alternate screen and reset the modes our UI installed; show cursor; `tcsetattr` back to
   the saved termios with `TCSADRAIN` — `TCSAFLUSH` would throw away input the user already typed
   (tui annex §K.5).
3. Spawn the program on the *real* terminal (stdin/stdout/stderr inherited; its own process group
   made foreground with `tcsetpgrp`, so `Ctrl+C`/`Ctrl+Z` and job control work natively) and **wait**.
   Never `exec`: a successful `exec` makes restoring our UI impossible.
4. Wait. Our UI is suspended but its state (pane tree, scrollback, jobs) is untouched.
5. Restore everything from the saved state, re-enter the alternate screen, force a full repaint,
   report the exit in the pane header.

The guard is the requirement (NFR22): one RAII object owns the save/restore, and restore also runs
from a `SIGTERM`/`SIGHUP` handler and the panic hook. If any of those fail, the fallback is the
terminal's own "reset" — documented in the help.

Handover is also a *verb*: `Ctrl+Shift+O` on any relay pane hands the same program over and back
(same process, re-attached) — so a user can enlarge a pane to full screen, or answer "this tool
needs graphics — hand over?" with a key.

#### 21.5.3 The host registry

Per-tool policy is data, in `~/.config/codex/hosts.toml`, shipped with ~40 entries:

```toml
[host.lazygit]
mode   = "relay"           # relay | handover | auto
mouse  = true              # the program uses mouse reporting: our wheel belongs to it
alt_screen = true
min_size = [80, 24]        # below this the pane refuses the program and says so

[host.tmux]
mode   = "handover"        # it needs a real tty for its own server/client job control
reason = "nested multiplexers need the terminal"

[host.fresh]
mode = "auto"              # try relay; if it exits < 300 ms with status != 0 and no output, hand over
```

Selection: registry → `auto` probe (relay; if the child dies immediately or never draws, offer
handover; remember the answer for that tool) → unknown tools default to `relay` (the honest default:
`xterm-256color` is what they were written for). A pane's header always says which mode is in use and
the palette can switch it for the session.

#### 21.5.4 The host pane is the same pane

A hosted program is not a special region: it splits, resizes, zooms, focuses and themes like any
other pane (W3). What it does not get is our write safety: the `unmanaged` badge and §19.10's four
rules apply. Hosted programs never run in the background they do not start themselves: a pane that
has no reader loses its pty buffer at the kernel's pace, not at a growing cost, and panes are never
auto-opened for them beyond the trigger rules of §21.6.

**Round-14 (C87-11) — corrected PTY handover.** `Ctrl+Shift+O` is split: *fullscreen relay zoom*
works live on an existing relay pane (chrome hidden, PTY resized to the whole terminal, raw bytes
forwarded), while *true TTY handover* is available only at spawn time (or by explicit tool restart);
a running child's fds/controlling terminal cannot be migrated in POSIX. `SIGTTOU` is ignored around
`tcsetpgrp`. `SIGTERM`/`SIGHUP` are delivered through `signalfd`/`kqueue`/self-pipe; only a
lock-free raw `termios` + static `write(2)` reset runs from a fatal handler. Each relay has a reader
task draining the pty into the emulator and pushing replies into a bounded queue (cap 64, ≤ 50/s)
and a separate non-cancellable writer draining atomic `InputFrame`s, so bidirectional traffic
cannot deadlock and cancellation cannot split an escape sequence. `mode: "auto"` never escalates to
handover silently — it prompts the user.

### 21.6 Contextual micro-panes (C19, D34)

The observation behind this section is that the terminal's expensive moments are not the commands —
they are *finding out what the command is doing*. `lsof | grep` needs the port first; `iotop`
needs root; knowing whether the copy is finished needs a second terminal. The workspace already
knows the process, its sockets, the mount it writes to and the job it started. Micro-panes are that
knowledge made visible **at the moment it is true**, without asking.

A micro-pane is a small docked pane, spawned by a **rule**, showing one subject. Rules are data:

```toml
[[trigger]]
id       = "ports.new_listener"
when     = "proc.new && proc.has_listen_socket"      # codex-lang over the graph
show     = "ports.for_pid(proc.pid)"                 # a cell path or a call
title    = "ports · {proc.name} ({proc.pid})"
dock     = "bottom-right"
size     = "40% x 8"
ttl      = "on_subject_exit"     # on_subject_exit | 30s | manual (pinned)
focus    = "never"
priority = 60
cooldown = "30s"
suppress_when = "proc.name in ['codex', 'codexd']"    # never show for ourselves
```

**Built-in rules** (the ones that ship enabled; each names its source and its cost class):

| Rule | Trigger | Shows | Source (macOS / Linux) | Refresh |
|---|---|---|---|---|
| `ports.new_listener` | a process starts listening | its TCP/UDP sockets, addresses, ports | `lsof -nP -i -a -p PID` (both) or `/proc/PID/fd` → `/proc/net/tcp` | 1 s |
| `ports.conflict` | a `bind` failure in a spawned job | who holds the port | same | once |
| `proc.exit` | a job's process exits | status, duration, last lines of stderr | our job table | event |
| `mount.io` | a copy / rsync / delete is running | read/write throughput of the device and mount | `/proc/diskstats` (Linux), `iostat -d -w 1` (macOS), delta of mount free space | 2 s |
| `fs.busy` | a walk is scanning a big tree | entries/s, bytes, matches so far | our own counters | 4/s |
| `search.progress` | `rg`/`fd`/`recall` running | files scanned, matches, elapsed | child statistics or our parser | 4/s |
| `git.state` | a repo of the cwd becomes dirty or changes branch | branch, ahead/behind, staged/unstaged/untracked/conflict counts | `git status --porcelain=v2 --branch` | 5 s + on write |
| `diff.pending` | a write is staged at the gate (§24.2) | the colour diff of what will change | the plan | event |
| `proc.net` | a job's process opens connections | local↔remote, bytes | `lsof -i -a -p PID` | 2 s |
| `disk.fill` | a mount crosses 90% used | free space, largest recent writers | `statvfs`, our walk cache | 30 s |
| `index.lag` | indexing is behind | queue depth, ETA | indexer counters | 1 s |
| `watch.changed` | a watched config file changes on disk | which file, what changed (diff), by whom (if known) | watcher events (§9.3) | event |

**What it costs, measured (tui annex §B.1).** The listener table is polled, not evented — there is no
kernel event for `listen()`: on this machine `lsof -nP -iTCP -sTCP:LISTEN` took 40 ms, bare `lsof`
302 ms (1 Hz of it is 0.3 of a core), `nettop -L 1` 19 ms without root. Plan: poll the *table* every
2–5 s, diff on `(proto, addr, port, pid)`, resolve the owner lazily for the new rows. macOS has no
`/proc`; per-process disk IO is available unprivileged through `proc_pid_rusage` (~2 µs per pid, but
readable for only 542 of 842 processes — the rest are root or system), and `fs_usage` needs root;
`iostat -d -w 1` gives per-device throughput. On Linux `/proc/diskstats` and `/proc/PID/io` are the
sources (own processes only without capabilities), `ss -ltnp` the listener table. And on macOS 27.3
`/usr/bin/rsync` is **openrsync**, which has no `--info=progress2` — the rule detects the flavour
before trusting a progress line (tui annex §B.1).

**Lifecycle rules that keep it from nagging (W4):**

- One micro-pane per `(rule, subject)`; a repeat updates in place, never stacks.
- Never takes focus; never blocks input; the dock holds at most 3 (`max_docked`), the oldest
  un-pinned one yields.
- Default `ttl`: leave when the subject ends (process exits, search finishes). Pinning (`p`)
  converts it to a normal pane; dismissing (`d` or `×`) suppresses the rule for that subject for
  the session; `D` suppresses the rule entirely.
- Budget: total sampling across all rules ≤ 5% CPU and never on the UI thread — sampling is a
  provider call in the session worker, results arrive as an epoch delta; while the workspace is
  hidden or idle the samplers are paused (§21.10).
- Permission honesty: a source that needs root (`fs_usage`, `nettop` on other users' sockets) is
  replaced by the best unprivileged proxy, and the pane's header says `partial` rather than lying.
- A user formula in `when`/`show` may read any cell (`proc.*`, `ports.*`, `mount.*`, `job.*`,
  `git.*`) and call any `fn.*` — the same language, the same resolver as §8 (R56).
- Discoverable, not mysterious: the first time a rule fires for a user, the pane's header carries a
  `?` that opens the rule's text; and `codex tui --triggers` lists them.

**Round-14 (C87-25).** `sys.storage.volumes` exposes APFS `container_id` and
`purgeable_bytes`/`available_important_bytes` so shared container free space is not double-counted;
Linux `disk.fill` computes used from `f_bavail`:
`1 - f_bavail / (f_blocks - (f_bfree - f_bavail))`; `df` subprocesses are replaced by direct
`statvfs(2)`/`getfsstat(2)`. macOS preference reads use `defaults export` with a 1–5 s TTL (cfprefsd
buffers writes; plist `mtime` lags) and nested writes use `defaults import <domain> -` after a CAS
check; sandboxed `~/Library/Containers/...` and ByHost domains are marked. Linux mount IO reads
`/proc/diskstats`; `iostat -d -w 1` is macOS-only.

### 21.7 The two bars (C20, C28, D35 revised)

Round 2 split the bars by rate of change; round 3 gave the split a direction and a left edge:

- **Bottom bar — where you are and what the machine is doing.** Left, immediately after the state
  glyph: the place cluster — `cwd`, then the file-tree counts, then the directory size, then git.
  Right: the machine cluster — process tree, queues, filesystem usage, package manager, kernel,
  session, clock.
- **Top bar — what this session is, and what the daemon is doing for it.** Left: session,
  project, shell, toolchain, host. **Centre: the daemon segment (§21.7.2).** Right: alerts only
  (index lag, daemon degraded, stale panes, pending confirmations).

The state glyph is the first cell of the bottom bar and the anchor of the layout: `●` idle, `⠋`
running, `⌛` evaluating, `⚠` attention (§21.13 has the glyph table).

| Segment | Bar · zone | Text (default) | Source | Class |
|---|---|---|---|---|
| `state` | bottom · left (first) | `● idle` · `⠋ running pueue` · `⌛ evaluating` | job table + prompt state | 100 ms |
| `fg` | top · left (first) | `◆ build · ch 3 · node 38% · 12s` — only while a job is watched (§21.11); absent otherwise | job table + the root's process tree | 1 s |
| `dir` | bottom · left | `~/codex-engine` | `ctx.cwd` | event |
| `tree` | bottom · left | `▸ 6 ds · 14 fs` | `fs.<cwd>` children: dirs, files, links (one level, cached) | 5 s / event |
| `dirsize` | bottom · left | `2.3 MB` | recursive size from the walk cache | 30 s / manual |
| `git` | bottom · left | `main ⇡2 ⇣1 !3 ?2` | `git.state` (§21.7.1) | 5 s / event |
| `procs` | bottom · right | `ps 3 ch · 34%` | the shell's process tree (`ps.*`, `@cpu` summed) | 1 s |
| `queue` | bottom · right | `▸▸▸▸▁ 2 ops` | job table, drawn as progress blocks | 100 ms |
| `fs` | bottom · right | `fs 62%` | `mount.<cwd>.used` | 30 s |
| `pkg` | bottom · right | `nix` · `brew+nix` | `pkg.default`; both when both are active | 30 s |
| `kernel` | bottom · right | `Darwin 27.3` | `sys.kernel` | boot |
| `session` | bottom · right | `sess 01jg7k · 12 steps` | `session.<id>` card (§22.4) | event |
| `clock` | bottom · right | `12:04` | time | 30 s |
| `project` | top · left | `codex-engine` | git root basename | event |
| `shell` | top · left | `fish 4.8` | `shell.default` | event |
| `toolchain` | top · left | `rust 1.83 · clang 19` | `dev.*.default` | 30 s |
| `host` | top · left | `mds@mac·ssh` | `ctx` | event |
| `alerts` | top · right | `idx 2 s` · `! grant` | status, index, gateway | 1 s |
| `daemon` | top · centre | `index 42% · 2 jobs` · `queued 2 · ~6s` · `●` | daemon scheduler for this client (§21.7.2) | 4 Hz active |

**Placement is data.** A segment declares `bar` (`top` | `bottom`), `zone` (`left` | `center` |
`right`) and `priority`; the layout above is only the default. `:bar hide fs`, `:bar show pkg`, `:bar move fs
top` and the palette move or toggle any segment for the session; `segments.toml` persists it.

**Widths.** ≥ 160 cols: all. 120–159: drop `dirsize`, the kernel detail and `host`. 80–119: bottom
is `state · dir · tree · git` | `queue · fs · clock`; top is `project · shell · toolchain`.
< 80: `state · dir` | `clock`. A segment that does not fit is omitted, never truncated into
something untrue; `dir` truncates from the left to its last two components.

**Numbers are capped, not rounded into lies**: `tree` counts cap at `99+`; sizes to three
significant figures; percentages to whole numbers; the queue is five block cells, not a percent.

**User segments** are the same shape as built-ins (R56):

```toml
[[segment]]
id       = "pueue.queue"
bar      = "bottom"        # top | bottom
zone     = "right"         # left | right
priority = 60              # higher survives longer when the bar is narrow
text     = "queue {pueue.queue.depth}"
refresh  = "5s"
when     = "pueue.queue.depth > 0"     # absent when false
style    = "accent"                    # a theme token, not a colour
```

#### 21.7.1 What keeps the bars cheap

- A segment is a **cell or a call** evaluated at most once per its refresh class — never per frame.
- The scheduler is per-class (`event`, `100 ms`, `1 s`, `5 s`, `30 s`, `60 s`) with jitter and a
  coalescing window so that the default set never aligns into one expensive tick.
- Each segment is counted in one of four cost classes (tui annex, 2.2): **µ** a graph read (< 0.05 ms),
  **s** a syscall (< 0.2 ms), **p** a spawn or `/proc` read (1–20 ms — `git status`, `lsof`), **X**
  > 50 ms (worker only). A `p`-class segment is cached: `git status` per repo at most once per 2 s
  with `--no-optional-locks` (a status that takes a lock stalls the user's own git), `pkg` scans are
  TTL'd in the graph (§17.5 `ttlMs`), and `dev.*` defaults come from the resolver, not from running
  `rustc --version`. This is the trick starship uses in its own way: it does *not* cache across
  prompts, it runs modules in parallel under a 30 ms scan timeout and a 500 ms command timeout
  (tui annex, 2.1) — we take the time-box and the parallel scan, and add the event-first cache because
  our bars are always on screen.
- **Idle:** after 15 s without input and no running job, ticks drop to 1 s and the bars redraw only
  when a displayed value actually changes (NFR17, §21.10).

#### 21.7.2 The daemon segment — top bar, centre (new in v0.9, from C54)

One segment, in the middle of the top bar, says what the daemon is doing **that concerns this
client**: the client's own work, the work it is queued behind, and a one-word summary when the
daemon is serving someone else. It is a view of the daemon's scheduler made for a status line, not
a log.

| Priority | State | Text (example) | Glyph | Motion |
|---|---|---|---|---|
| 1 | blocked on us | `awaiting confirm` · `auth needed` | `◇` | none, accent |
| 2 | our foreground job | `build ▸ ch 3 · 38% · 12s` | `◆` | progress, 4 Hz |
| 3 | our background job | `index 42% · 2 jobs` | `◐` | progress, 4 Hz |
| 4 | acquiring (ours) | `install mlr 2/3` · `fetch taplo 40%` | `↓` | progress, 4 Hz |
| 5 | queued behind others | `queued 2 · ~6s` · `queued (2 other) · ~6s` | `⧗` | glyph only |
| 6 | serving other clients | `busy (shared queue)` — no user or job counts (NFR15) | `◦` | none, dim |
| 7 | idle | `●` (or nothing at ≥ 120 cols) | `●` | none |

Rules:

- **One line, one state, highest priority wins; the rest are counts.** `index 42% · 2 jobs` is
  enough; the full queue is a click away (`daemon` view; `d` from the prompt).
- **The daemon speaks for the asking client.** "3 jobs" without an owner is never shown for jobs
  that are not ours; other users' load appears only as `busy · n jobs` when it delays us, and the
  wait estimate is `queued 2 · ~6s`.
- **Colour roles**: accent while working for us, muted for other-client load and idle, warning for
  "awaiting confirm". Glyphs follow the tier ladder (§21.13.2); a braille spinner turns only while
  something of ours is actually progressing.
- **Rates**: percent at 4 Hz, spinner at 10 Hz (a braille cell cycling at most ten times a second —
  the research puts spinner cadence at 5–20 Hz and Card's response-time table requires ≥ 10 Hz for
  a perceived animation), wait estimate at 1 Hz; state changes are events. Nothing redraws when
  idle.
- **Width**: at < 100 cols the segment collapses to the glyph and a percentage; at < 70 it is
  dropped and the bottom-bar state glyph carries the busyness.
- **Click / `g` prefix**: the daemon view opens; the segment is an entry point to occupancy,
  workers, queue, jobs, rates and recent activity.

### 21.8 Themes and colour (C22, C40, D38, D58)

A theme is a TOML file of **semantic tokens**; built-ins are ports of community palettes with
attribution, so nothing is invented. The default set is curated in §21.18.3 — six families, nine
variants, plus `terminal` derived from the terminal's own palette — and a theme may also define the
depth tokens of §21.16 (scrim alphas, `depth.edge`, surface gradients):

```toml
# ~/.config/codex/themes/mine.toml
extends = "catppuccin-mocha"          # optional; a built-in or another file

[ui]
bg         = "#1e1e2e"
panel      = "#181825"
border     = "#313244"
border_focus = "accent"
text       = "#cdd6f4"
muted      = "#6c7086"
accent     = "#89b4fa"
ok = "#a6e3a1"; warn = "#f9e2af"; err = "#f38ba8"; info = "#89dceb"
selection  = "#313244"
cursor     = "#f5e0dc"

[ui.diff]
add = "#a6e3a1"; del = "#f38ba8"; mod = "#f9e2af"

[ui.syntax]                          # optional; tree-sitter scope → token
keyword = "mauve"; string = "green"; number = "peach"; comment = "muted"

[ui.glyphs]
focus = "●"; ok = "✔"; warn = "⚠"; err = "✖"; stale = "◌"    # ASCII fallback: "*", "v", "!", "x", "o"
```

- **Ship:** the curated 25-theme set of §21.18.3 (`tokyo-night-night`, `catppuccin-mocha`, `catppuccin-latte`, `gruvbox-dark`, `one-dark`, `nord`, `solarized-dark`, …),
  `tokyonight-night`, `rose-pine`, `gruvbox-dark`, `nord`, `solarized-dark` — each a small file and a
  line of attribution (licence of the palette is the palette's own; the token names are ours).
- **Detect:** depth from `COLORTERM` = `truecolor`/`24bit` (case-sensitive), else 256 when `TERM`
  contains `256color`, else 16 (tui annex §3); light-or-dark from the terminal's background reply
  (OSC 11) with a timeout, else a config key, else dark; `NO_COLOR` (present and non-empty) → the
  monochrome theme, where meaning survives by glyph and weight (W6, NFR21).
- **Degrade:** truecolor → 256 (nearest in the xterm cube) → 16 (role → ANSI 0–15). The role mapping
  for 16 colours is part of the theme, not computed, because ANSI slots are the user's terminal
  palette and cannot be assumed.
- **Apply:** `:theme <name>` in the prompt or the palette, live, with preview; the choice persists in
  config; the same tokens feed bars, panes, hosted-program chrome, diffs, tables and charts.
- **Contrast:** the theme linter checks every role against `bg` and `panel` at WCAG AA — 4.5:1 for
  body text, 3:1 for large text and UI borders (`codex theme check`, tui annex §3) — and the tests assert
  meaning is never carried by colour alone.

### 21.9 The find modal: one query, four sections, narrowing, editing (C21, C27, D36–D37)

`Ctrl+F` opens the centred modal over the grid. One input line, one query. **Four** sections
beneath it, always in this order: **executables**, **configs**, **paths & files**, **sessions**.
The order is the workflow: the thing you type is usually a binary, the thing you then want is its
config, the evidence is a file, and the precedent — if you have done this before — is a session.

```
┌ find ─────────────────────────────────────────────────────────────────────────┐
│ ❯ ripg                                                     12 matches · Tab ▸ │
├────────────────────────────────────────────┬──────────────────────────────────┤
│ ▾ executables                              │ rg   /opt/homebrew/bin/rg        │
│   ● /opt/homebrew/bin/rg      finish       │ ripgrep 14.1.1 · MIT/Apache      │
│ ▾ configs                                  │ ripgrep configuration files      │
│   ◆ comp.ripgrep → ripgrep.toml toml       │ ~/.ripgreprc          (json)     │
│ ▸ paths & files               (4)          │ Enter dot · e edit · p pin       │
│ ▸ sessions                    (2)          │                                  │
├────────────────────────────────────────────┴──────────────────────────────────┤
│ Tab section · ↑↓ move · Enter dot · e edit · p preview · Esc close            │
└───────────────────────────────────────────────────────────────────────────────┘
```

**Sections are populated by the same query**: `bins` (executables on `$PATH`, plus a switch table for
a command already dotted), `configs` (every `comp.*` and every config cell whose name,
description or facet matches — including configs for binaries you have *not* dotted: the row
`comp.ripgrep → ripgrep.toml` is reachable from typing `ripg` alone), `paths & files` (matches in
the path dictionary, then a bounded `fs` walk of the cwd), and `sessions` (§22) — matches in the
cards: id, tags, topics, summary, entity names, cwd, dates ("`fish` + `path`" finds the session
whose card says so, and a session is opened, not dotted).

**Namespaces complete as you type.** The prompt and the modal both complete a namespace prefix to
its dotted form and then complete the segment after it against the graph: `bi` → `bin.` (then the
executables), `pa` → `path.` (the `fs` path form; `path.` is an accepted alias of `fs.`), `confi`
→ `config.`, `ses` → `session.`, `comp` → `comp.`, `env`, `pkg`, `ps`, `ctx`. When a namespace is
active the modal filters its sections to it, states the namespace in the query line (`in bin.`)
and shows every row as a completion against that context — the list you see is exactly the set the
prefix would complete to. Typing `session.` puts the cursor in the sessions section.

**Narrowing is the dot.** `Enter` on a row does not execute — it *dots*: the prompt becomes
`bin.rg` (or `comp.ripgrep`), the sections re-query under that prefix, and the modal stays open on
the narrower set (facets first, then config values, then switches). `Esc` pops one dot level; `Esc`
at the start closes the modal. This is the same grammar as everything else (§7.2): the modal is not a
second system, it is the resolver with a palette.

**Ranking** is nucleo (the engine Helix uses; already in the dependency set for recall, V23):
smart-case, separator bonuses, path-aware; ties broken by section order then by `@recent`. Latency
target: first results in ≤ 30 ms p95 over 300k entries (NFR20), results stream per section.

**Preview** (right side): bins → path, resolved version, provider role, first lines of `--help`,
which facets exist; configs → the value with type and source span, the doc comment above it, and a
`@layers` summary; files → bat-style preview with the syntax highlighter; switches → the typed
argument list with derived types (§8.6).

**Inline editing** (R51, D37): from a config row or a value in the preview, `e` opens the editor
*in place*. What editor is shown is decided by the schema, not by the user:

| Kind | Editor | Keys |
|---|---|---|
| bool / toggle | switch, shows both words | `Space`, `y`/`n` |
| enum / union | option list with the schema's description for each | `↑↓`, `Enter` |
| number with unit | numeric field with stepper, unit suffix | `↑↓`, digits |
| string | single line, completion from pool if one exists | `Tab` completes |
| list | one row per item, add/remove | `a`, `d` |
| map / object | drill into the key list — the same modal, one level down | `Enter` |
| path | path completion from the graph | `Tab` |
| secret (`@secret`) | masked, edit requires `--reveal` semantics and a confirm | `Ctrl+R` reveal |

The doc line under the field is the value's `@doc` — the comment above the key in the file, or the
schema's description; this is where "the documentation above the value dictates so" (C21) becomes a
type: an enum's options *are* the documentation. The edit is **staged**: the row is marked, the
footer shows `1 change pending`, and `Ctrl+S` opens the plan (§24.3) as a unified diff with
`Apply? y/n`; `Esc` cancels the field, `Esc` twice discards all staged edits, `E` opens `$EDITOR`
at the value's line for anything the inline editor cannot express, and `u` after commit is undo
(§24.6). The agent uses the *same* call (`resolve` → `set` with the typed argument); there is no
modal-only path (R51).

**Ghost completion in the prompt** is a different, smaller mechanism: as you type at the prompt, the
resolver offers one completion — from the path dictionary, from history (`@recent`), from a command's
switch schema when the last token is a flag — drawn in the `muted` token, accepted word-by-word with
`Alt+→` / `Ctrl+→` and wholly with `Tab` at the prompt. It is never a suggestion you have to dismiss:
`Esc`ing on the line erases the ghost, and it is computed from the resolver, not from a model.

**Round-14 (C87-11).** The find modal, inline edit, previews and confirmation diffs render only
through the §19.1 sanitizer: untrusted text cannot emit ESC/OSC/Bidi or spoof a diff.

### 21.10 Physics: fluency, animation, idle (C22, R54, NFR17)

Fluency is a scheduling contract, not a feeling. Named classes, one scheduler:

| Class | When | How |
|---|---|---|
| **input** | a key arrives | handled on the next loop turn; the frame is drawn within 16 ms p95 (NFR17) |
| **stream** | a pty or job produces output | read into a bounded ring; parsed and rendered at most once per frame; frames only while something changed |
| **watch** | an inotify/kqueue event | coalesced over 50 ms, then one refresh of the affected panes; on macOS the directory watch alone misses in-place content writes and `utimes` (kqueue gives no event) — add a file-level companion; on Linux one inotify watch suffices (`IN_MODIFY` fires for same-size pwrite); an inotify overflow event carries `wd = −1` (v3.0, R252) |
| **tick** | a segment or a sampler is due | per its class (§21.7.1), jittered, coalesced |
| **slow** | 30 s and 60 s polls | never on the UI thread; results arrive as epoch deltas |

- **A frame is drawn only when something changed.** No empty animation loop: the TUI blocks on
  input/pty/timer with a computed deadline, and the deadline is "never" when nothing is due. Idle
  means a tick per second or slower and no redraw at all (NFR17).
- **Animation is for state changes, never decoration**: an overlay fades/slides ≤ 120 ms, a micro-pane
  docks in 80 ms, a progress bar advances only on measured progress, a spinner exists only while a job
  is running. Nothing loops while the machine is quiet. `motion = "full" | "reduced" | "none"` in
  config; automation in tests runs with `none`.
- **Work never blocks the frame.** Parsing a big file, walking a tree, hashing, sampling: all off
  the UI thread, returning via a channel; a pane shows `◌ working` not a frozen border.
- **A limit on layout storms.** A resize drag debounces at 30 ms; a pane's reflow is computed once
  per size; nested splits do not recompute children until drawn.
- **Idle does not mean blind**: watchers keep running (a file that changes appears), the state
  segment stays true, and the workspace wakes on the next event — it just does not paint to say so.

### 21.11 Operations carry progress (C22, R53, D39)

Every long thing the workspace can start is a **job** — the same `jobs.*` domain the language and the
agent see (§7.6): `{id, op, subject, phase, progress, cancellable}`. Presentation is one model, four
views: a row in the bottom bar (`⠋ 2 jobs`), a **jobs sheet** on `Ctrl+Shift+J`, a micro-pane for the
subject (§21.6), and a **toast** when one finishes.

The sheet is the Finder's copy dialog, in text: a centred list — each row a job, its subject, a
determinate bar when totals are known else a measured counter (`files/s`, `bytes/s`), an ETA only
when it is calm enough to be honest (at least 10 samples and a stable rate), `x` to cancel, `h` to
hide. `Esc` hides it; it comes back if a job errors. Completion toasts are one line, take no focus,
and carry the undo key for anything that wrote.

- **Totals come from the graph**: a copy/delete knows the source's size and item count (stat and a
  cached walk); a search knows nothing, so it shows counts, not a percentage; an install delegates to
  the manager's own progress lines (§7.7) and shows those parsed.
- **Cancel is real**: SIGTERM → 2 s → SIGKILL, partial results recorded, the sheet says `cancelled`.
- **Estimating is optional**: an operation may be `indeterminate` from start to finish; the sheet then
  shows elapsed and rate. No fake progress bars.
- **The agent sees the same jobs**: a job's progress is a cell (`jobs.<id>.progress`), so an agent can
  ask `jobs.(wait)` rather than poll.
- **A job's output opens as a floating pane** (C34–C36): `Enter` on the sheet's row, a job that asks
  for attention, or `--watch` at dispatch, floats a pane over the grid (§21.16). Its frame is
  `border.focus`; the **top-left border region** carries the job's attribute strip, bounded to the
  pane's width —
  `◆ build · pid 4821 · ch 3 · 42% · 12s · ▉▉▉▌░`. Fields drop from the right when narrow (first the
  elapsed time, then cpu, then children, then pid); the job's name never drops. The strip is part of
  the border, not a second header row: it sits in the frame's top-left corner, like a title with
  data. The pane is movable (`Alt+←→↑↓`), resizable from its bottom-right corner, closed with `q` —
  closing stops *watching*, not the job.
- **Foreground jobs tone the workspace down** (C34): when the floating pane is focused and the user
  is waiting on it — the job is in `foreground` — everything below it in the workspace is dimmed by
  the §21.16.2 recipe; the two bars are **not** dimmed. A job running in the background while you
  work elsewhere does not dim anything; it lives in its bar row and its micro-pane.
- **The top-left indicator** (C35): while a job is watched or waited on, the top bar's first
  cluster becomes the job's **rolling summary** — the root process and a concise account of its
  children: `◆ build · ch 3 · node 38% · 12s`. The root is the job's name and pid; `ch N` is the
  live child count; the named child is the busiest one right now, and it changes as children come
  and go (that is the *rolling* part — one line, refreshed at the 1 s class, never a list). When no
  job is watched, the first cluster is the session segment (§21.7).

### 21.12 Discoverability, help, first run (C22)

- **The bottom bar is a keyboard hint line while an overlay is open**: `Tab section · ↑↓ move · Enter
  dot · e edit` for the find modal; the normal bar returns when it closes. The hint is generated
  from the same key map the keyboard handler reads — it cannot go stale.
- **`?` at the prompt** opens a searchable help overlay: this screen's keys, with the meaning, and
  the same list the palette shows. `?` inside a host pane is passed to the program (W2 rules).
- **The palette** (`Ctrl+Shift+P`) lists every action with its name and its current binding: focus
  left, split down, hand over pane, pin micro-pane, theme: nord, jobs, triggers, index. It is the
  discoverability of last resort and the reason no hidden feature ever needs a manual.
- **Empty states are written**: a pane with nothing to show says what it is and what to type
  (`no match in configs — Ctrl+F ser`), never a blank region.
- **First run** is one screen, not a tour: "Tab moves, Ctrl+F searches, Ctrl+\\ sends a key through.
  ? shows everything." — dismiss once, never again.
- **`codex tui --print-keys`** emits the active key map (a test artifact and a debugging aid).

---

### 21.13 Glyphs, borders, and the visual language (C30, C31, C37, C38, C41; D48 revised, D55)

Round 3 asked for honest glyphs; round 4 corrected the reading — the **glyphs are the point**,
ASCII is the floor, and the taste is fine detail: rounded corners, braille spinners, hairline ramps,
nothing heavy where something finer will do.

**1 · Three tiers, one meaning table.** Every semantic glyph has three forms and the table below is
the single source: `nerd` (a curated Nerd Font icon, §21.18), `unicode` (box, block and braille
characters — the default), `ascii` (the last resort, for a terminal that has nothing else). The
`glyph_profile` setting picks the tier; the default is `unicode`; `nerd` is used when the user has
confirmed it on `:glyphs test` or the terminal declares one of the curated fonts (§21.18.2). A tier
never renders a missing-glyph box: an absent glyph degrades to the next tier's. Nerd codepoints are
**generated at build time** from the Nerd Fonts glyph-name table, not typed by hand into the source.

**2 · Elegant by default.** Rounded corners `╭ ╮ ╰ ╯`; braille spinners `⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏`;
hairline separators; fine ramps — `▏▎▍▌▋▊▉█` (left eighths) for a progress fill with `░` as the
track, `▁▂▃▄▅▆▇█` only inside the `blocks` profile, and **braille** for sparklines everywhere
(§21.14) rather than stacked blocks. Fine means more steps and fewer heavy cells: `▉▉▉▌░░░░`
rather than `███───`, `┄` for a provisional rule, `┄┄` for a drop target.

**3 · Flat and quiet, with depth only where §21.16 puts it.** Frames are one cell; surfaces are
flat; colour comes from tokens and never carries meaning alone (NFR21); the only depth effects are
the ones §21.16 defines (backdrop tone, surface gradients, frame weight).

**4 · The Plan 9 hint** (screenshot in `docs/1-specification/03-inspiration/plan9-rio-desktop.jpg`, notes
in `docs/1-specification/03-inspiration/README.md`): rio itself draws a thin uniform frame and a scrollbar and
nothing else — "no title bar, no icons"; the filled strip that reads as a title bar in the photo
is acme's tag line, and the small strip of stacked traces is `stats(8)`, a rolling graph updated
once a second. What we take: frame = border token, a filled tag row carrying the pane's name,
focus = a heavier frame and a darker accent token, flat surfaces, overlays rather than re-layout
(modals float, the grid stays), and metric widgets that look like `stats` strips. What we drop:
the fixed palette, per-window scrollbars, the mouse-first feel, rio's lack of any title at all.
(`02-research/visual-language.md` §K.)

#### 21.13.1 Border families and tokens

A *family* is a character set; a *token* names where a family is used. The default family is
`rounded`; the others are selectable per token in a theme.

| Family | Corners | Edges | Belongs |
|---|---|---|---|
| `rounded` (default) | `╭ ╮ ╰ ╯` | `─ │` | widgets, popups, the find modal's input |
| `round-heavy` | `╭ ╮ ╰ ╯` with `━ ┃` | heavy | the focused pane's frame |
| `double` | `╔ ╗ ╚ ╝` | `═ ║` | modals, confirmations |
| `plain` | `┌ ┐ └ ┘` | `─ │` | when a theme asks for sharp |
| `heavy` | `┏ ┓ ┗ ┛` | `━ ┃` | focus in the `plain` theme |
| `block` | `▗ ▖ ▝ ▘` | `▄ ▐ ▌ ▀` | notifications, the job badge |
| `dashed` | `┌ ┐ └ ┘` with `╌` edges | `╌` | previews and drop targets — never a primary frame |
| `ascii` | `+ + + +` | `- \|` | the `ascii` profile, which maps every family to it |

| Token | Default family | Where |
|---|---|---|
| `border.widget` | `rounded` | every pane frame |
| `border.focus` | `round-heavy` | the focused pane's frame |
| `border.modal` | `double` | find modal, sheets, confirms |
| `border.popup` | `rounded` | menus, value editor, help |
| `border.notify` | `rounded` | toasts, micro-panes |
| `border.rule` | `─` | separators inside a pane |
| `border.dashed` | `dashed` | drop target, provisional split preview |

`BorderType` in ratatui has `Plain`, `Rounded`, `Double`, `Thick`, the multi-dash lines and four
quadrant sets — **no single-dash dashed border**; single-dash `┄` (U+2504) exists in Unicode, so the
`dashed` family is drawn by our own frame code where the library's set does not reach. Focus is
carried by three channels together: the family change (`rounded` → `round-heavy`), the `●` marker in
the title row and a reverse-video title; the accent token is a fourth, never the only one
(`02-research/visual-language.md` §2, §4).

#### 21.13.2 Glyph table

Coverage was measured across 13 fonts (Menlo, Monaco, Courier New, Symbols Nerd Font Mono and nine
NFM faces): braille (U+2800–28FF) exists in all the open fonts and in **none** of Menlo, Monaco and
Courier New; `✓` is in 6/13, `✕` 4/13, `▸▾` 5/13, `⚠` 3/13 — so the table below uses the glyphs
that are actually present, and every tier has a column (`02-research/themes-and-glyphs.md` §3).

| Meaning | `unicode` (default) | `blocks` | `ascii` |
|---|---|---|---|
| collapsed / expanded | `›` `v` | `›` `v` | `>` `v` |
| directory / file | `●` `○` | `●` `○` | `d` `f` |
| symlink | `→` | `→` | `->` |
| clean · modified · untracked | `✓` `●` `?` | `✓` `●` `?` | `+` `!` `?` |
| ahead · behind · stash | `↑` `↓` `*` | `↑` `↓` `*` | `+` `-` `*` |
| idle · running · evaluating | `·` `●` `⠿` | `·` `●` `◌` | `.` `>` `@` |
| spinner (while running) | `⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏` | `▘▀▝▐▗▄▖▌` | `\| / - \` |
| ok · warn · error | `✓` `!` `✕` | `✓` `!` `✕` | `+` `!` `x` |
| stale · partial · unmanaged | `◌` `…` `◇` | `◌` `…` `◇` | `o` `.` `o` |
| pinned | `◆` | `◆` | `!` |
| scroll indicators | `▲` `▼` `▐` | `▲` `▼` `▐` | `^` `v` `#` |
| sparkline cell | braille `⣀⣤⣶⣿` | `▁▃▅▇` | `_.-=+*#@` |
| progress fill + track | `▏▎▍▌▋▊▉█` + `░` | same | `#` + `.` |
| tree branch | `├─` `└─` `│` | same | `\|-` `` `- `` `\|` |
| session / step | `≡` `#12` | same | `=` `#12` |
| job root | `◆` | `◆` | `*` |
| prompt chevron | `❯` | `❯` | `>` |
| provisional / drop | `┄` `╌` | `┄` `╌` | `~` |
| separators | `·` `—` `…` | same | `- ...` |
| key hints (Mac) | `⌘ ⌥ ⌫ ⏎` | same | `Cmd Opt BS Ret` |

The `blocks` tier is the fallback when braille is absent — the usual case on macOS, where the
default terminal font is Menlo (no braille) — and the spinner and sparkline columns are the only
ones that change. The spinner is the only animation and only while a job runs (§21.10).

**Bans, from the emoji and width data:** no emoji-presentation characters — the 33 BMP ranges
(e.g. U+231A–231B, U+23F0, U+25FD–25FE, U+2614–2615, U+26A1, U+26AA–26AB, U+2705, U+274C, U+2B1B–2B1C,
U+2B55) and the supplementary pictographs U+1F300–1FAFF including the clock faces U+1F550–1F567.
That removes `⌛` (the old "evaluating" glyph), `⏳`, `⏰`, `⌚`, and every 🕐. `⚙`, `⚠`, `⚑`, `▪▫`,
`↔↕`, `↩` are *text by default* and turn into two-cell colour emoji where the font lacks them —
avoided for the same reason. No `①②`, no `ⅠⅡⅢ` (0–1/13 coverage); no ZWJ sequences, no VS16, no
keycaps, no flags, no skin-tone modifiers — every glyph is **one** codepoint. Almost everything here
is East-Asian **ambiguous width**; assume narrow, never enable the "ambiguous = double" setting, and
let `:glyphs test` confirm widths with its CPR probe. Powerline separators stay excluded (Private Use
Area, patched fonts).

#### 21.13.3 Glyphs everywhere: the grammar

C43 asks for the Unicode sets used as far as they carry meaning — not decoration. The rule: **a
datum that has a kind or a state gets a glyph from §21.13.2, in data as well as in chrome**, and
the glyph degrades with the tier. Where they go:

| Where | Glyphs | Example |
|---|---|---|
| timestamps | none — a leading `·`, an em-dash for a range | `· 12:04:31 — 1.42s` |
| prompt echo (§21.15) | `·`, `#`, `✓`/`✕` | `· 12:04:31  ~/codex-engine  #12  0.42s  ✓ exit 0` |
| log lines | a level glyph column, aligned | `✕ error  E_PATH  …` · `! warn` · `● info` · `· debug` · `○ trace` |
| job lines | `◆` root, `├─`/`└─` children, spinner, fill | `◆ build · ch 3 · node 38% · 12s · ▉▉▉▌░` |
| process panes | family tree, cpu ramp, state | `◆ 4821  node  38%  ▉▉▍░░` |
| session steps (§22.2) | `+` add · `~` amend · `✕` unset · `✓` commit · `◇` refused · `≡` step | `#12 ~ plan  comp.fish` |
| git | `↑` `↓` `●` `?` `✓` | `main ↑2 ↓1 ●3 ?2 ✓` |
| search results | section marks, match count | `▾ executables (3)` |
| tables | `✓`/`✕`/`—` in cells | `✓ enabled` |
| file trees | `├─ └─ │` + collapsed `›` | `▾ src ├─ main.rs` |
| notifications | `✓` done · `!` warn · `✕` failed · `⠋` running | `✓ copied 42 files` |
| titles / headers | `◆` for the active surface, nothing for the rest | `◆ planes ─ …` |

Three rules keep it professional: **one glyph per meaning, everywhere** (the table is the only
source); **one column wide, always followed by a space** when it precedes text; and **no glyph is
required to read the line** — it repeats what the word or the position already says, so `NO_COLOR`
and the `ascii` tier lose nothing.

### 21.14 Metric widgets: histograms that attach (C32, D49)

The bars say *what* the state is; a metric widget says *how it got there*. When the user attaches a
metric — from the palette (`metric cpu`), the prompt (`sys.cpu.widget`), or by clicking a bar
segment — a small **docked pane** appears on the edge of the workspace, stays visible until closed,
and draws the metric's history. "Dropped but evident" (C32): it docks in 80 ms, takes no focus,
and its header is the only thing it needs to say what it is.

```
┌ cpu ──────────────┐   ┌ mem ──────────┐   ┌ disk io ───────────┐
│ ▁▂▁▃▂▅▃▂▁▂▃▅▂▁▁▂▃ │   │ 62% · 9.8/16G │   │ r ▁▂▁▁▂▅▃▂▁▁▂▁     │
│ 34% · peak 71%    │   │ ▃▅▂▁▂▃▆▂▁▂▃    │   │ w ▁▁▂▁▃▂▁▁▂▁▁▁     │
└───────────────────┘   └───────────────┘   └────────────────────┘
```

- **Scope.** A widget can be system-wide or scoped: `metric cpu`, `metric cpu --core 3`,
  `metric procs --pid 51233` (a process and its descendants), `metric disk --mount /`,
  `metric net --if en0`, `metric gpu`. Scoped widgets are what the micro-pane rules (§21.6) show
  when they ask for "the IO of that process".
- **Three views, one key.** `hist` (default) is a **braille** sparkline-area: two samples per cell
  horizontally and four levels vertically (`⣀⣤⣶⣿`), auto-scaled to the series' ceiling (CPU 100%,
  others to the observed peak or the last minute's max) — fine-grained, not a one-block-per-sample
  bar chart (C41); in the `blocks` profile it falls back to `▁▂▃▄▅▆▇█`, one sample per column.
  `gauge` shows the current value, its peak and a hairline fill bar (`▉▉▉▌░`); `list` is the
  activity-monitor view (one row per core, per process, per device, per interface). `Space` cycles;
  `↑↓` selects a series in `list`; `x` closes (and stops sampling); `p` pins it into the layout
  file; the widget's header is a normal pane header (`cpu`, `▸ 34%`).
- **Series and sources.** `sys.cpu` (total + per core), `sys.mem` (used, available, compressed,
  swap), `sys.disk` (bytes/s read+write per device), `sys.net` (rx/tx per interface), `sys.gpu`
  (utilisation, where the platform exposes it — otherwise the widget says `unavailable`),
  `sys.load`, `sys.battery`, `sys.power`, `sys.temp`. Each is a cell with a `@hist` ring
  (§21.14.1) so a widget and the language see the same numbers. Sources and costs are measured in
  `02-research/metric-widgets.md` §C: the whole 1 Hz set costs about **250 µs/s on macOS**
  (`host_processor_info` 9.6 µs, `host_statistics64` 1.3 µs, `getifaddrs` 38.5 µs,
  `IOBlockStorageDriver` 96 µs for 10 drivers) and **23 µs/s on Linux** (`/proc/stat` 5.9 µs).
  Per-process figures come from `proc_pid_rusage` (~1.2 µs/pid). `sysinfo` 0.40 (MIT) already
  wraps the right macOS calls (per-core processor info, `NET_RT_IFLIST2`, `IOAccelerator`
  "Device Utilization %"); the gaps it leaves — memory *pressure*, per-process disk IO, GPU memory —
  are read directly. Two things are excluded by cost and entitlement, not by taste: `powermetrics`
  needs root, and sensor temperature through IOHID costs **~49 ms per scan** using private
  symbols, so `sys.temp` is class D: off by default, refreshed at most once a minute, and absent
  wherever it needs an entitlement. `stats(8)` on Plan 9 is the ancestor of this widget: one
  rolling graph per series, updated once a second.
- **Sampling.** One sample per second by default (config 0.5–4 s), driven by the scheduler class
  `1 s`; no widget open and no bar segment using the series → **no sampling at all** (NFR27).
  Samples are deltas for counters, so the first two samples are needed for a rate; the widget
  starts after its second sample and says `sampling…` for the first second rather than showing a
  fake zero.
- **History.** The ring holds 120 samples (2 min at 1 Hz) of one `u8` percent (or a small fixed
  record for byte counters) and one ring-level start time — timestamps are implicit, `t0 + i·dt`.
  With `u8` percent per core that is 960 B for 8 cores × 120 and 19 KB for 64 cores × 300; five
  widgets stay under 32 KB. Rings are **not** persisted and **not** written to the session journal
  (§22.8); closing a widget drops the ring.
- **It is a micro-pane.** A metric widget is the `metric.*` family of §21.6 with `ttl = manual`:
  docked, not focus-stealing, closed with `x` (which also stops its sampler), pinned with `p`.
  That reuses the micro-pane rules rather than inventing a second widget mechanism.
- **Layout.** Widgets live in a dock column on the right edge (or left, per theme) of the grid,
  each 18–24 columns wide and stacked; they participate in the layout store like panes, never
  in Tab order unless focused by click; a narrow terminal (≤ 100 cols) turns them into a
  full-width strip above the bottom bar. More than four widgets open → the dock scrolls with
  `Alt+↑↓`.

#### 21.14.1 The history ring is the contract

`sys.cpu@hist` is a value: a bounded array of the last N samples with timestamps, exposed to
`codex-lang` (`sys.cpu@hist.mean(60)`, `sys.cpu@hist.max`), to the agent (same call), and to the
widget. One source, three readers: the bar's `procs` segment, the widget's histogram, and a query.
The ring is written by a sampler owned by the session worker, batched per tick; a `@hist` read is
µ-class (no syscall).

**Round-14 (C87-32) — `eng.metrics.*`.** Read-only engine telemetry cells reuse the `@hist` ring:
`eng.metrics.resolvers.<domain>` (`p50_ms`, `p99_ms`, `cache_hit_pct`, `errors`, `last_slow_cell`),
`eng.metrics.watchers` (`active_watches`, `events_per_sec`, `dropped_events`, `suppressed_own_writes`),
`eng.metrics.leases` (`active`, `contended_count`, `max_wait_ms`), `eng.metrics.recall` (`qps`,
`lexical_ms`, `dense_ms`, `rerank_ms`, `model_rss_mb`), `eng.metrics.tui` (`frame_p95_ms`,
`diff_bytes_p95`, `governor_drops`). Existing metric widgets and `codex-lang` profile the engine live.

### 21.15 The submission echo (C29, D50)

Because the bars carry the ambient facts, the transcript does not need to repeat them — but a
submitted line should be distinguishable from its result. After `Enter` the prompt line stays in
the scrollback as an **echo block**:

```
12:04:31  ~/codex-engine  #12                                   0.42s  exit 0
  total 142
  -rw-r--r--  1 mds  staff  4.1K  config.py
  …
```

- **Compact form** (default): `time · cwd · #step` on a dim rule line, duration and exit at the
  right; output indented **two spaces**. **Full form** adds the pid, the shell, the git branch and
  the step's id; **off** shows the raw prompt. `echo = "compact" | "full" | "off"` in config.
- The right-hand metadata is omitted when it is zero-valued (no `0.42s` on an instant query; no
  `exit 0` if the echo is configured compact and the exit was 0; an `exit 1` always shows).
- `#12` is the session step's `seq`, so the transcript is addressable: `session.<id>.step.12`
  resolves to the same record, and the echo line is clickable in the TUI (focus the step in the
  session pane).
- Output longer than the pane collapses the middle: `… 42 lines (z to expand)`.
- Hosted programs (§21.5) do not get an echo — their own screen is their output; the pane header
  shows the command that was run.

---

### 21.16 Depth: front, back, and how the workspace shows it (C33, C34, D51–D53)

Round 3 said "no shadows"; round 4 corrected what was meant: not a cast shadow, but a **depth that
reads** — the fronted thing evident, what is behind it visibly behind. A terminal has no alpha and
no compositor, so depth here is **tonal**: a scrim over what is behind, a subtle gradient on the
surface in front, and a heavier frame. That is what Textual does (`ModalScreen` with a
`$background 60%` scrim), what Neovim does with `winblend`, and what Material calls elevation drawn
in tones instead of shadows (`02-research/depth-and-mouse.md` §2, §B).

#### 21.16.1 Layers

Every drawable surface belongs to exactly one layer. Top first:

| Layer | What lives there | Scrim |
|---|---|---|
| `bars` | the two bars (§21.7) | **never** — always at full strength (C34) |
| `notify` | toasts and notices | never; click-through |
| `modal` | find modal, confirms, value editor, sheets | over everything below, α 0.55 |
| `popup` | menus, completion, inline help | over everything below, α 0.35 |
| `dock` | metric widgets, floating job panes (§21.11), a floating session pane | over the grid, α 0.35 |
| `grid` | the pane tree, the prompt, the echo | — |

Within `dock` and `popup`, "front" is z-order: a click moves the region to the top of its own layer
(C36) — tmux's "front" behaviour. A `modal` is singular and holds one. The bars are not a layer
anything can cover.

#### 21.16.2 The scrim

When a layer is open, everything below it is re-rendered with foreground **and** background blended
toward the theme's base background by the layer's α: `c' = round(c + (bg − c)·α)`, glyph unchanged.
The glyphs stay readable as *context*; the colours stop competing for attention. In the default
theme, body text at α 0.55 drops from about 11:1 contrast to about 3.4:1 — legible grey, no longer a
focus cue (and focus never rests on colour alone anyway, §21.13.1).

- The bars are excluded **by rule**: C34 asked for them to stay "primarily evident", and they are
  the only thing on screen that names the session.
- In 16-colour mode or under `NO_COLOR` there is no arithmetic on the user's palette slots: a
  theme-declared **dim set** (`text` → `muted`, `border` → `bg`) plus reverse video on the modal's
  frame does the same job.
- **SGR 2 is never used for a scrim.** It dims foreground only, so a selection or a diff fill
  stays loud; it darkens toward black rather than toward the theme's background; and `SGR 22`
  clears bold along with it. It is kept for inline secondary text only (ghost completion) and
  never combined with bold.
- **Shadow** is an optional token, `depth.edge`, off unless a theme turns it on: one blank cell on
  the `modal`'s or `popup`'s right column and bottom row, background `blend(scrim_bg, #000, 0.22)`
  (`#1e1e2e` → `#171724`), corner omitted — a band, not `░▓` dithering, and no shadow at rest.
- The scrim is applied by the **compositor**, not by widgets: each region carries its layer; the
  frame pass blends the style of every cell under an open scrim. One linear pass over the cell
  grid, inside the existing budget (NFR30).

#### 21.16.3 Foreground jobs

When a job holds the prompt and the wait outlasts 100 ms (so a quick command does not flash), the
grid takes the same scrim at `depth.job_alpha` — default **0.35**; a theme may set it to the modal
recipe, 0.55. **Never dimmed**: the bars, the prompt/echo pane, the job's own floating pane or
sheet, hosted programs. It is **not modal**: `Ctrl+C` still reaches the job, `Ctrl+Shift+J` still
opens the sheet, a click on a dimmed pane is swallowed, the wheel passes. A background job — one
dispatched and walked away from — dims nothing.

#### 21.16.4 Surfaces and gradients

Depth is also texture: a surface may carry a **gradient**, a token pair and a direction, nothing
more.

```toml
[theme.ui]
bar          = { from = "surface.raised", to = "surface.bar", dir = "h", max = 40 }
modal.header = { from = "surface.panel",  to = "bg",          dir = "h", max = 40 }
focus.ring   = { from = "accent",        to = "accent.85",   dir = "h", max = 30 }
```

- **Chrome rows only**: the top bar, a modal's header row, the focused pane's title tab. Never a
  content area and never text foregrounds (Q38) — a gradient behind content fights the content.
- **Subtle, or flat.** The threshold comes from the colour arithmetic: a ramp earns its keep at
  ΔE ≥ 8 over at most 40 cells; closer than that the steps are invisible and it is a banded flat
  colour, so a stop pair with ΔE < 8 is rendered flat, by rule. No dithering: over ≤ 40 cells a
  24-bit ramp has about one step per cell — banding is a property of length, not of bit depth.
- **Degradation**: 16 colours or `NO_COLOR` → no gradient is computed (the surface is its `from`
  token); 256 colours → quantised to the nearest palette index; `motion = none` → static anyway.
- **Cost**: a 200×60 truecolor repaint is ~240 KB of escapes and sits inside the frame budget; the
  ramp is computed on resize or theme change, not per frame.

#### 21.16.5 Views and the tab strip (C33, D53)

The program's main components are **views**, and the top bar's left cluster doubles as their strip:

```
● 1 work   2 sessions   3 jobs   4 metrics
```

`work` (the pane grid) is first and never closable; `sessions` (§22), `jobs` (§21.11) and `metrics`
(§21.14) are views, `planes` (§10) is the fifth; a surface a command opens full-width becomes one
with a name. The active tab is
marked on three channels and colour is never one of them alone: **fill** (`theme.ui.surface.raised`
behind the label), **weight** (bold; inactive labels are `text` blended 50% toward `bg`), and a
**glyph** (`●` before the active label, `*` in ASCII, nothing on inactive ones). The index digit is
printed so `Alt+1`–`Alt+9` is learnable. Underline is rejected for tabs — the bars are one row high
and underline is this interface's link cue.

Switching: `Alt+1…9`, `Ctrl+Tab` / `Ctrl+Shift+Tab`, `:work` / `:view <name>`, or a click on the
label. A switch repaints the strip and the view in one frame, no animation, and each view keeps its
own state (scroll position, query, selection), so returning to it is instant. A view is not a modal:
the bars stay, the prompt is still reachable from `work` with `Esc`.

### 21.17 The pointer: keyboard first, mouse included (C36, D54)

C36 settles the policy: every action is reachable from the keyboard, and the pointer is a full
input — clicking a pane focuses it, clicking a backgrounded thing brings it forward, dragging moves
and resizes. This is what tmux, zellij and Textual all do; the work is in the details
(`02-research/depth-and-mouse.md` §4, §B).

- **Reporting.** `mouse = "auto"` (default) enables mouse reporting only on a TTY, and enables
  exactly `?1000h ?1002h ?1006h`: click, button-drag, SGR encoding. It does **not** use
  crossterm's `EnableMouseCapture`, which also turns on `?1003h` — any-motion reporting, an event
  for every cell the pointer crosses. The mode is restored on exit and re-asserted after a hosted
  program that turned its own reporting off has exited. SGR 1006 is the only encoding that carries
  release-button identity and columns beyond 223.
- **A click fires on release**, and only if press and release hit the same region; a drag starts
  after one cell of movement. This is what stops a selection from also being a click.
- **Hit-testing** uses one list built during render — `Hit { rect, layer, z, id }` — searched from
  the top layer down (`modal` › `popup` › `dock` › `grid`; the bars last), with the topmost match
  winning (`Rect::contains`). A click never activates a control in a layer that is not the topmost
  at that cell, and a click on the scrim outside a modal is the modal's **backdrop action**.
- **Raising.** A click inside a `dock` float or a `popup` moves that region to the top of its layer;
  a modal is alone. Clicking a region that is *behind* the scrim brings it forward only if the
  current top layer allows it — a `popup` closes on an outside click, a `modal` in the `find` or
  `jobs` family closes (`dismiss_on_outside`), a confirmation never does.

| Target | Click | Drag | Wheel |
|---|---|---|---|
| native pane body | focus it | select text | scroll 3 lines |
| pane border / splitter | focus, arm resize | resize the split on that axis (min 20×4) | — |
| popup item | activate | — | scroll list |
| popup, outside | close | — | scroll list |
| modal inner | focus field or row (never closes it) | move a float by its header | scroll list |
| scrim outside a modal | backdrop action if `dismiss_on_outside` | — | scroll the modal |
| hosted pane, program reporting on | forwarded to the program | forwarded | forwarded |
| hosted pane, reporting off | focus only | select text | scroll scrollback |
| bar segment | open its object (session, job, dir) | — | — |
| view tab | switch view | — | cycle views |

Every row has a §21.3 key equivalent; `Esc` is always close. A mouse event is never required for any
state to be reachable.

### 21.18 Fonts and themes: the curated sets (C39, C40, D56–D58)

Round 3 settled that the program does not depend on a patched font. Round 4 adds the other half:
it *does* ship one, curated, for users who want icons — and curates themes the same way
(`02-research/fonts-and-themes.md`).

#### 21.18.1 The font set

- **The set: 15 families plus one symbols face.** Primary: JetBrains Mono (OFL 1.1, 331k downloads,
  13.3k stars, ligatures, italic, variable). With it: Fira Code, Cascadia Code, Hack, Source Code
  Pro, IBM Plex Mono, Commit Mono, Monaspace Argon, Geist Mono, Maple Mono, Victor Mono, Fantasque
  Sans Mono, DejaVu Sans Mono, Noto Sans Mono — all OFL/MIT, all embeddable, all with
  a current Nerd Font release. Also candidates, with their licence shown (§3.3), not bundled by
  default: SF Mono and Menlo (Apple licence — usable from the user's own install, never
  redistributed), Berkeley Mono (commercial, per-seat), Monoid (no licence file — `unknown`),
  Iosevka (14.4 MB — offered on demand).
- **What ships**: `Symbols Nerd Font Mono` (2.6 MB, one glyph set for every icon — the Nerd Fonts
  project's own recommended fallback) plus the 15 families **unpatched** (Regular, Bold, Italic
  where they exist; 11–12 MB together), compressed in the binary and never touched unless the user
  asks. Patched NFM families are **not** shipped: 15 × 3 styles would be 90–110 MB. They are
  installed on request.
- **Why Symbols Only**: one face covers every icon codepoint, works as a fallback alongside any
  primary font, and avoids shipping 15 patched megafonts. It ships under OFL 1.1; the patcher and
  scripts are MIT. Two icon sets inside it — Codicons and Font Awesome — are CC BY 4.0, so the
  About screen carries the attribution line.
- **Width is not negotiable**: only the `NFM` (mono) forms are used, one cell per glyph. `NF`
  icons are ~1.5 cells wide, PUA glyphs are East-Asian ambiguous-width, and terminals disagree —
  so an icon is always one cell plus the space that follows it, and the layout never measures a
  glyph.
- **Installing** (`codex fonts install`) copies the chosen faces to `~/Library/Fonts` on macOS or
  `~/.local/share/fonts` + `fc-cache -f` on Linux, verifies with `fc-list` or CoreText, and writes a
  marker block into the terminal's own config only with consent — kitty (`symbol_map`), Ghostty
  (`font-family`), WezTerm (`font_with_fallback`), foot (`font`) — or an iTerm2 Dynamic Profile.
  `codex fonts uninstall` removes the files and the block from the backup. Nothing is installed
  silently (Q36).
- **Some terminals need none of this**: kitty, WezTerm and Ghostty (≥ 1.2.0) ship a Nerd Symbols
  fallback; foot falls back through fontconfig. iTerm2 needs Non-ASCII Font set; Alacritty has no
  symbol map and needs a patched face; Terminal.app relies on CoreText and needs a patched face
  selected.

#### 21.18.2 Choosing the tier

No terminal API reports whether a glyph was rasterised — tofu and a space look identical. So the
tier is decided by a **cascade** and confirmed by the user:

1. `glyph_profile` set explicitly → use it.
2. `NERD_FONT` in the environment, or a terminal known to bundle a Nerd fallback → propose `nerd`.
3. A parse of the terminal's config for a curated family → propose `nerd`.
4. Otherwise → `unicode`.
5. `:glyphs test` renders the tier's table on screen and asks "do you see icons or boxes?"; it also
   runs a CPR width probe (`ESC[6n` fenced by DA1, 150 ms timeout) to see whether a sample glyph
   advances one cell or two. The user's answer is final and is written to config. The prompt, the
   bars and the modal all carry a `glyphs` command so the test is one keystroke away.

The three tiers and the single meaning table are §21.13.2. `nerd` never replaces a glyph that
`unicode` draws better: the spinner stays braille, sparklines stay braille, borders stay box
drawing — icons are for nouns (folder, file, git, warning, session), never for the ramps.

#### 21.18.3 The theme set — 25, curated for how they look

C42 sets the target: about 25 themes to cover roughly nine in ten preferences, chosen for **how
they look** — soft colours, pastel palettes, an even distribution of colour, a consistent character,
professional and minimal, plus the neon register of the reference photo — with GitHub stars as a
soft, reported but not ranked signal. The set was scored on a rubric (aesthetic fit .30, coherence
.25, contrast headroom .20, distinctiveness .15, licence .10) and the top 25 kept; the whole bench
of 69 palettes is in `02-research/data/theme-palettes.json`.

| # | id | character | mode | licence |
|---|---|---|---|---|
| 1 | `vesper` | minimal | dark | MIT |
| 2 | `kanagawa-wave` | classic dark | dark | MIT |
| 3 | `flexoki-light` | minimal | light | MIT |
| 4 | `flexoki-dark` | minimal | dark | MIT |
| 5 | `synthwave-84` | neon | dark | MIT |
| 6 | `rose-pine` | pastel | dark | MIT |
| 7 | `everforest-dark` | pastel | dark | MIT |
| 8 | `catppuccin-mocha` | pastel | dark | MIT |
| 9 | `synthwave-everything` | neon | dark | MIT |
| 10 | `gruvbox-dark` | classic dark | dark | MIT |
| 11 | `rose-pine-moon` | pastel | dark | MIT |
| 12 | `rose-pine-dawn` | pastel | light | MIT |
| 13 | `oxocarbon` | minimal | dark | MIT |
| 14 | `tron-legacy` | neon | dark | MIT port, palette CC BY-NC-SA (credited) |
| 15 | `gruvbox-light` | classic light | light | MIT |
| 16 | `catppuccin-latte` | pastel | light | MIT |
| 17 | `cyberpunk` | neon | dark | MIT |
| 18 | `nord` | classic dark | dark | MIT |
| 19 | `kanagawa-lotus` | light | light | MIT |
| 20 | `neon` | neon | dark | MIT |
| 21 | `tokyo-night-night` | classic dark | dark | Apache-2.0 |
| 22 | `tokyo-night-day` | light | light | Apache-2.0 |
| 23 | `everforest-light` | pastel | light | MIT |
| 24 | `solarized-dark` | classic dark | dark | MIT |
| 25 | `one-dark` | classic dark | dark | MIT |

18 dark and 7 light; by character 6 classic dark, 5 neon, 4 minimal and 7 that touch the pastel
register. A theme id is the `[theme] name` value; `theme = terminal` (below) is the default when
the palette can be read.

**Licence is a column, not a filter (C49).** Under §3.3 no candidate was dropped for its licence.
The 25 above are MIT or Apache-2.0 because those are the ones the rubric ranked at the top; the
non-permissive candidates stay in the bench with their licence shown and their mitigation written
down: Modus and Zenburn (GPL — separate theme file, not linked into the binary), City Lights
(CC BY-NC-ND 4.0 — optional download, no modification, no commercial terms), Monokai Pro
(commercial — user purchase), Seoul256 (no licence stated — `unknown`, user option only). They
are one `theme install` away like any bench theme. `tron-legacy` carries the CC BY-NC-SA provenance
of the Tron palette in the credits line.

**Muted is derived, never copied.** Of 36 measured palettes, 31 publish a comment colour that fails
WCAG AA on the background (12 below 3:1); only Vesper (7.28:1), Flexoki (5.19 / 4.97), Solarized
Light (4.99) and Synthwave '84 (4.66) pass. So `muted` is computed as the theme's foreground blended
toward the background until it reaches 4.5:1, and `theme check` fails any built-in whose body text
dips under 4.5:1 (Solarized Light 4.13 and Cyberpunk 4.09 are clamped, not shipped failing).

**`theme = terminal`** stays the default when the palette can be read: `OSC 10;?`, `OSC 11;?` and
`OSC 4;0..15;?` in one write, fenced by DA1, 150 ms timeout (tmux answers itself since 3.3 / 2.6;
Terminal.app does not reply), then the terminal's config file, then `AppleInterfaceStyle` and
`COLORFGBG`, then the nearest curated theme by background. The derivation clamps to WCAG AA and
derives `muted` the same way. A user's TOML theme always wins; contrast is enforced at import.

### 21.19 Motion: transitions and ambient state (new in v0.9, from C54–C55)

The research on the daemon segment applies to the whole workspace: when the TUI changes state — a
job starts, an index finishes, a pane opens, a selection moves — the change is *shown*, briefly
and consistently, never decoratively.

**What may animate.** (1) Machine progress that is genuinely in progress: a spinner glyph, a
progress percentage, a queue bar. (2) Transitions the user caused: focus moving between panes,
an overlay opening or closing, a modal appearing. (3) Arrival of new data in a live view: a metric
widget's histogram advancing, a session step appearing. **What never animates**: text content
itself, values while they are being read (no rolling digits), the bars, anything at rest, anything
that would move without a change behind it. If nothing changed, the frame did not move.

**Tokens** (durations; effects are one of: dim→normal, highlight then release, glyph cycle, wipe):

| Token | Duration | Applied to |
|---|---|---|
| `instant` | 0 ms | prompt echo, cursor moves, filter keystrokes |
| `fast` | 80 ms | selection movement, inline result swap, tab underline |
| `quick` | 120 ms | overlay fade of the scrim, glyph step |
| `base` | 200 ms | modal/overlay open and close, pane focus change, job start queued→running |
| `slow` | 300 ms | pane split/resize settle, view switch (`Alt+N`), job finish flash |
| `hold` | 600 ms | a finished job's final glyph and a changed value's highlight stay this long |
| `tick` | 100 ms | spinner cadence (10 Hz); percent text at 4 Hz, not on the tick |

Easing is the same everywhere: ease-out on arrival (fast start, gentle settle); no bounce, no
elastic, no looping decorative motion. **Rendering must be differential**: a 160×50 true-colour
frame is ~296 KB, so a full repaint at 60 fps would be 17.4 MB/s while a one-cell diff is 61 B
(measured here, 4,858× smaller); the renderer draws only changed cells and a governor drops the
spinner to a static frame when a frame cycle slips. Flashes follow WCAG 2.3.1 — at most three per
second, no large-area luminance swing — a braille cell is safe, a full-bar inverse pulse is not. Progress glyphs cycle through a fixed, legible braille set;
a finished job shows its final glyph for `slow` and then stops. Colour transitions interpolate the
theme's accent toward the rest colour over `fast`; a finished job flashes the accent at most once.

**Reduced motion.** There is no terminal standard for it (`NO_COLOR` is colour only, `TERM=dumb`
has no cursor addressing; VS Code's terminal-tab animation toggle is the nearest prior art), so
it is ours: `motion = reduced` (config, plus automatic when `TERM=dumb`, `NO_COLOR`, a non-tty, or
a slow link) turns every animation into a state change: spinners freeze on a static frame (never
a new glyph — `◌` stays "stale", `⧗` stays "queued"), transitions become instant, pulses become a
single highlight. `motion = full` is the default;
`motion = minimal` keeps only spinners. The daemon segment and every other animation obey it.

**Determinism.** Animations are driven by a virtual clock in tests: a snapshot at tick *n* is
reproducible, and the test suite includes the before/after frames of each transition. No animation
is allowed to change what information is on screen — only when it appears and how it is shaded —
which is what makes the reduced mode a drop-in replacement.

---


## 22. Sessions: the journal (new in v0.4, from C24–C27)

> **In brief** — *Concept:* sessions: what a session is, the record, the file, the preamble card, the write path and crash recovery, redaction, query-first-preambles, what is not stored, permissions, relations to other records, format stability · *Basis:* C24–C27; the session-journal research (Claude Code, Codex, JSONL practice) · *Stance:* files are the source of truth; the index and SQLite are rebuildable caches; the preamble is self-sufficient · *Implementation:* append-only JSONL with an 8 KiB card, digest footer, `F_FULLFSYNC` at commits, torn-tail recovery · *Edges:* capture levels full/meta/off; private sessions; re-scrub on export

The program keeps three records of what happened: the **audit log** (§24.6) records mutations, the
**snapshot store** (§24.6) records file bytes, the **index** (§25.4) records the machine. None of
them records the *conversation* — what was asked, what was looked at before the answer, what an
agent tried and abandoned, which plan failed and which succeeded. Round 3 asked for that record,
and for it to be rich enough to be useful later without the program running: **sessions**
(`02-research/session-journal.md` is the research behind the format).

A session is an ordered journal of **steps**. A step is one act by one actor — the person at the
prompt (`user`), an agent over MCP (`agent:<id>`), or the system itself (a watcher firing, a job
finishing). A session is the unit of memory: it is what a human re-reads, what an agent is given
as context, and what the find modal's fourth section searches.

### 22.1 What a session is, and what is in one

| Property | Value |
|---|---|
| Identity | `session.<id>` — a cell (§7.4), with facets: `@started`, `@ended`, `@cwd`, `@project`, `@steps`, `@tags`, `@topics`, `@outcome`, `@size`, `@path` |
| Kinds | `repl` (a TUI session), `agent` (a session driven over MCP), `mixed` (both actors in one stream — the normal case: an agent works while the person watches) |
| Actors | `user`, `agent:<id>`, `system`; each step names one |
| Lifetime | opened when a workspace session starts (`codex tui`, an MCP connection, `codex session new`); closed on exit, idle timeout, or explicitly |
| File | one file per session, append-only while open; the source of truth (§22.3) |
| Scope | one machine, one uid, one cwd at open (the cwd may change during the session; each step records its own) |
| Unit | the **step** — the only thing a step never is: a bare keystroke (a hosted program's keys are never stored, §22.8) |

**Steps are the harness part.** Everything that happens between the question and the answer is
recorded: the resolve that found nothing, the recall that found three, the plan that was refused
by the gate, the retry. A session that contains only prompts and outputs would be a chat log; a
session that contains the steps is a trace — what an agent's retrospective needs, and what a
person means by "what did I actually do here".

### 22.2 The record

The record's kinds, and what each carries:

| Kind | Written by | Carries |
|---|---|---|
| `session.open` / `session.close` | the session itself | id, cwd, project, uid, host, tty size, reason for close, outcome |
| `prompt` | user or agent | text, mode (prompt/modal/script), context (cwd, shell, cwd-epoch) |
| `eval` | system | the parsed form, the cell addressed, the value type |
| `output` | system | the rendered text's digest and length, rows, truncated flag, the envelope error (if any) |
| `call` / `result` | agent | tool name, typed arguments, `ttlMs`, grant used; the result envelope's status, error code, row count |
| `plan` / `refuse` | agent or user | plan id, target file/layer/anchor, the diff's digest; on refusal the gate's reason |
| `confirm` / `commit` / `undo` | user or system | who confirmed, the confirm token (never the token bytes — its id), commit id, the snapshot id |
| `exec` (job) | system | job id, argv, pid, cwd, duration, exit, bytes (progress samples are **not** recorded, §22.8) |
| `host.start` / `host.exit` | system | tool, argv, mode (relay/handover), exit, duration |
| `note` | user | free text attached to the session at a point in time ("this is the one where fish PATH broke") |
| `annotate` | user or agent | tags, topics, a summary paragraph — the human/agent layer over the machine one |
| `error` | system | code, message, span (if a parse), the call that produced it |

Common fields on every record: `seq` (monotonic per session), `ts` (RFC 3339, ms), `actor`, `kind`,
`cwd`, `pid`/`ppid` (for `exec`/`host.*`), `epoch` (the graph epoch at that moment, §9.2), `dur`
(ms, where the kind has a duration), and `refs` (ids of plans/commits/jobs this step points at).
Large payloads are referenced by digest, not inlined: a preview, a diff, a snapshot.

The schema is a **closed vocabulary of kinds**. A reader that meets an unknown kind skips it (and
says so); a writer never invents one without a format bump.

### 22.3 The file

```
<id>.session
┌────────────────────────────────────────────────────────────────┐
│ line 1: the preamble (card) — fixed 8 KiB slot, JSON, padded   │ ← read this and you know what
│         {"format":"codex-session/1","id":…,"status":"open"}    │   the session is about (§22.4)
├────────────────────────────────────────────────────────────────┤
│ line 2..n: records, one JSON object per line, appended         │ ← stream; a torn last line
│ {"seq":1,"ts":"2026-12-20T17:02:11.412Z","actor":"user",…}     │   is discarded, not fatal
├────────────────────────────────────────────────────────────────┤
│ footer: {"end":<offset>,"records":<n>,"sha256":"…"}           │ ← written at close; absent if
└────────────────────────────────────────────────────────────────┘   the session never closed
```

- **Where.** Default: `~/.local/state/codex/sessions/YYYY/MM/DD/<hhmm>-<ulid>.session` — under the
  user's state directory, partitioned by date, named by start time and a ULID, one file per
  session, permissions `0600` in a `0700` directory. Optional project-local
  `<project>/.codex/sessions/` when the user sets `sessions.location = "project"` or runs
  `codex session new --here` (D41; Q25). The machine daemon never reads a user's session directory.
- **The preamble is rewritten in place.** It is written at open with what is known (who, when,
  where) plus placeholders, and rewritten at close with the full card — same fixed length, so the
  rewrite is an `pwrite` of 8 KiB at offset 0, and the records after it are never moved. A session
  read while still open has a coarse card and `status:"open"`. An open session that runs long also
  **appends a `preamble` checkpoint record** (counts, latest outline, current summary) every 64
  steps or 5 minutes; the head card names the newest one in `checkpoint`, so a reader of a still-open
  session can see the fresh summary without parsing the tail — last valid checkpoint wins, exactly
  the pattern the research recommends (`02-research/session-journal.md` §8).
- **Rotation.** A session that reaches 64 MiB, or crosses UTC midnight, continues in
  `<id>.1.session` (then `.2`); the first file's card carries `next: "<id>.1.session"` and the
  continuation's card carries `resumed_from`. Most sessions never rotate; an agent left running for
  a day does. A resumed session never replays its own records: the writer continues at the last
  `seq` and a duplicate `(session, seq)` is rejected, which is the lesson from harnesses that
  re-append a transcript on resume (Claude Code) and therefore need a `uuid` dedupe.
- **The footer is the close record.** `end` is the byte offset of the end of the records, `records`
  the count, `sha256` the digest of the record bytes. A missing footer means "did not close
  cleanly" — the session is still readable up to the last complete line. A reader opens by
  truncating a torn tail (last byte not `\n`) to the last newline, treats an unterminated parseable
  tail as provisional, and — if a line in the middle is corrupt or a `seq` is missing — keeps
  reading, flags `corrupt_at`, excludes the damaged records from counts, and never rewrites history.
- **Compression is a setting, not a default.** `sessions.compress = "zstd"` (seekable frames, one
  frame per 1 MiB of records) for archived sessions; the default is plain JSONL because the
  files are meant to be `grep`-able and human-readable (D40).
- **Size.** The card is at most 8 KiB; a 1,000-step session is ~0.3–1 MB of JSONL. A session
  directory of 10,000 sessions is ~2–6 GB — the reason for a retention default (Q27) and for the
  catalog (§22.7).

**Round-14 (C87-30).** Session records carry `prev_hash` (BLAKE3) and the close footer is
`{end, records, sha256→blake3}`; the digest is one footer at session close (§22.3), not per record
(§29.4 corrected).

### 22.4 The preamble — the index card

The card is the answer to "what is this session about?" without opening it. It is the unit that a
query reads first, and the only part that is indexed eagerly.

| Field | Example | Purpose |
|---|---|---|
| `format`, `version` | `codex-session/1` | compatibility (§22.11) |
| `id`, `status` | `01jg7k…`, `open`→`closed` | identity, completeness |
| `created`, `closed`, `duration_s` | RFC 3339, seconds | time filters |
| `identity` | `{uid, user, host}` | whose, where |
| `actors` | `{user: 12, agent:claude: 40, system: 9}` | user vs agent vs both filter |
| `cwd_start`, `cwd_end`, `project` | `/Users/mds/codex-engine`, `{root, git_branch, head}` | location filter |
| `shells`, `toolchain` | `fish 4.8`, `rust 1.83` | context |
| `agents` | `[{id, kind, model, version}]` | who the agent was, if any |
| `counts` | `{steps, prompts, evals, calls, plans, commits, errors, hosts}` | "how much", and filters |
| `outcome` | `ok` · `error` · `refused` · `incomplete` | last step's status; the first thing to look at |
| `tags` | declared + derived (`fish`, `path`, `edit`, `recall`) | slice by intent |
| `topics` | top-N terms with weights, from the step text | what it was about, without a model |
| `entities` | top cells, files, components, domains touched | "the session that changed `comp.fish`" |
| `mutations` | `{n, files, layers, undoable}` | did anything change |
| `summary_short` | one line, ≤ 200 chars | the list row |
| `summary_long` | ≤ 1,500 chars | the preview pane |
| `outline` | `[{heading, seq, offset}]` | jump into the file without scanning |
| `digests` | `{records_sha256, size}` | integrity |
| `redactions` | count | honesty about what was removed (§22.6) |
| `location` | path of the file | index entry |

How the fields are produced: counts and entities are **computed** from the records (not
prose); tags are declared (the user's `annotate`, a recipe's domain tag) plus derived from entities;
topics are the top terms of the session's text under the same tokenizer the index uses; summaries
are either **heuristic** (first prompt line + outcome + mutation counts) or **model-written**
(if the user enabled it, and then `summary_src:"model:<id>"` is recorded — a card never claims a
model summary is a computed fact).

The card must be **self-sufficient**: an agent that is given only the card can decide
whether the session is worth loading, and a person can recognise "that was the fish PATH one" from
`summary_short` alone.

### 22.5 Write path: memory, flush, crash

The live session lives in the worker; the file is a sink, not the working state.

| Aspect | Rule |
|---|---|
| Buffer | steps are appended to an in-memory ring as they happen; the interactive path never touches the disk |
| Flush | a writer task batches: **≤ 250 ms** or **≤ 64 KiB** of records, whichever first, one `write` per batch (NFR23) |
| fsync | at turn end, at `commit` (the write gate already fsyncs, §24.5), at `session.close`, and at most once a second or 1 MiB while a long turn streams — **not** per record; `F_FULLFSYNC` is the turn-end barrier on macOS; the directory is fsynced once when the file is created; fsyncs are grouped per wakeup |
| Crash | the last batch may be lost (≤ 250 ms of steps); a torn last line fails JSON parse and is truncated by the reader; the digest footer is checked by `codex session check`; a session without a footer is `incomplete`, which is a normal state, not an error |
| Concurrency | one writer per file; user and agent steps share the stream and are ordered by `seq`; the order is what happened, not two logs interleaved by wall clock |
| Durability of mutations | unaffected: a committed write is in the audit/snapshot path already; the session records the *interaction*, and a lost tail never loses a commit's facts |

An intentionally simple rule, because the journal is a record: **the session is best-effort, the
mutation is not.** A crash may lose the last quarter second of what you typed; it will not lose
the write you confirmed.

**Round-14 (C87-1).** The durability inversion is fixed: routine 1 s journal flushes use
`fsync`/`F_BARRIERFSYNC`; `F_FULLFSYNC` applies on `commit` and `session.close` only. The write gate
(§24.5) — the authoritative path — uses `F_BARRIERFSYNC` on the temp file and `F_FULLFSYNC` on the
parent directory after rename.

### 22.6 Redaction and capture levels

- **`@secret` values are never written** — the same rule as the audit log (§19.5), applied at the
  record boundary. A step that used a secret records that a secret was used, not which.
- Patterns for things the program does not know are secrets (token-shaped strings, private keys,
  `Authorization:` headers) are redacted by the shared scrubber; the card's `redactions` count
  says how many.
- **Capture levels** (`sessions.capture`): `full` (default: text, values by digest, timings),
  `meta` (kinds, timings, counts — no text), `off` (no file). A session can be started private:
  `codex tui --private` writes `status:"private"` and no records beyond counts.
- Exporting a session re-applies the scrubber to the exported file — an export is a second chance
  to leak, so it is not a trust boundary that inherits.

### 22.7 Query: preamble first, load second

The query flow round 3 asked for, stated as a contract:

```
1  enumerate          read catalog.jsonl (one line per closed session) — or, if absent,
                      read the first 8 KiB of each .session file
2  filter on cards    dates · actor (user | agent | both) · location (cwd, project, path)
                      · tags · topics · counts · outcome · text (substring/regex over the card)
3  rank               recency, match quality, optionally semantic (same embedder as §25)
4  select             k sessions, or all matching
5  load               stream only the chosen sessions; use outline offsets to jump
6  interrogate        show in a session pane; or hand to an agent as context, bounded
```

- **The catalog** is a derived convenience: `sessions/catalog.jsonl`, appended with one card-lite
  line per session at close (`id`, dates, cwd, project, counts, outcome, tags, topics,
  `summary_short`, path). It is rebuildable from the files by one pass (`codex session reindex`), and
  it is never the source of truth. A `sqlite` or `tantivy` index over cards is a cache in the same
  sense (D40): allowed, never required, always rebuildable.
- **The surface is the language.** Sessions are cells (§22.1), so `session.find(…).take(5)` and
  `session.<id>.steps` are ordinary expressions (§8) and ordinary agent calls (§17.2) — the same
  resolver, no second query language. The find modal's fourth section (§21.9) calls the same
  function.
- **What a query returns** is a list of cards, not text — a UI decides what to show; an agent
  decides what to read. Loading a session is a second, explicit call, so a `session.find` never
  accidentally streams megabytes into a context window; the agent's `sessions.get` takes
  `{id, range?}` or `{id, kind?}` or `{id, around: seq}`.
- **Cost**: reading a card is a single 8 KiB read (~50 µs warm); 10,000 cards is under a second
  cold and well under 100 ms from the cached catalog (NFR25).
- **Full text** is the one filter that cannot use cards alone. Until a derived index exists, the
  implementation is `rg -F --json` over the path/date-filtered JSONL (the `rg` provider is already
  the plan for `fs` search, §7.7), then `jq`-style reduction inside the worker — no new index, no
  corpus to keep warm. A rebuildable **SQLite FTS5** (external-content) index is added only when
  cards or `rg` pass roughly 1–2 GB, thousands of sessions, or need ranked/faceted analytics;
  Tantivy if BM25 matters (`02-research/session-journal.md` §8).

### 22.8 What is deliberately not stored

- **No keystrokes into hosted programs** and no screen bytes: a host pane's session is its
  `host.start`/`host.exit` records. Optional `--record-pty` on that pane writes a separate
  sibling `.cast` file (asciinema's format, so other players can read it) and says so in the card.
- **No progress samples for jobs**: a job's record is its `exec` step with the final counts. The
  metric history ring (§21.14) is memory, not a journal.
- **No full file contents**: digests, diffs and snapshot ids. The snapshot store has the bytes.
- **No metric samples, no terminal frames, no index internals.**
- **Nothing typed before `Enter`** — a prompt line is recorded when submitted, not as it was edited.

### 22.9 Permissions, privacy, grants

The journal is the most personal artefact the program in the machine: it contains commands, paths
and mistakes. Three rules:

1. **Owner-only.** Files are `0600` in a `0700` tree under the user's state directory; the machine
   daemon (`codexd`) never opens them; a worker reads only its own uid's directory (§19.9 applies).
2. **Querying is a granted capability.** An agent may read sessions only if its grant says so
   (`sessions.read`), and the grant is per agent and per sid — the default is none. The user's own
   prompt (TUI, CLI) needs no grant.
3. **Loading is bounded and visible.** When an agent is given a session as context, the step
   records the ids and byte counts it received, and the card of the *current* session records
   what was read — a journal that reads other journals is still a journal.

### 22.10 Relationship to the other records

| Record | Holds | Link |
|---|---|---|
| session steps (§22.2) | interactions: prompts, calls, plans, notes | `refs` → plan/commit/job ids |
| audit log (§19.6) | mutations: what changed, by whom, when | each entry names its session and seq |
| snapshot store (§24.6) | file bytes before and after | a `commit` step names the snapshot |
| recall index (§25.4) | machine content, searchable | untouched: sessions are not embedded into it by default (Q31) |

A session card that lists `mutations: 3` is a promise that three audit entries say so; that is
checkable, and `codex session check --links` checks it.

### 22.11 Format stability and import

- **Versioned, additive.** `format: "codex-session/1"`; a reader ignores unknown fields and unknown
  kinds; a breaking change bumps to `/2` and the reader understands `/1` forever.
- **Import is first-class.** Sessions from other harnesses (Claude Code's `projects/*.jsonl`, Codex
  CLI `sessions/**/rollout-*.jsonl`, asciinema `.cast`) can be imported as read-only sessions with
  `provenance: "import:<tool>"`, their card computed and their records mapped best-effort. Imported
  sessions are searchable and loadable like any other; they are never written to again (R74).
- **Export** writes the same JSONL (or `.cast` for recorded host panes) so a session can be read by
  `jq`, `ripgrep`, or another tool: the format's first audience is not this program.

---


## 23. The agent surface, end to end

> **In brief** — *Concept:* an agent turn end to end: connect, discover, ask, read, write, follow, report; what the agent is given and denied; where the person's path differs · *Basis:* C4, C77, D15, D121; the MCP revision of D18 · *Stance:* the agent is a client with a token and grants, not a shell · *Implementation:* one code path with the TUI; JSON instead of ghost text · *Edges:* delegation with a budget is sketched, not specified

The agent is not a special mode of the system; it is a client with a token, grants and a session
(§19.2). This chapter follows one agent turn through the surfaces, and lists what the agent is
given, what it is denied, and where a human would do something different.

### 23.1 The turn

1. **Connect.** The client presents its token over the local socket (or stdio for an MCP client
   launched by the harness). The daemon looks up the agent record: identity, grants, session
   binding. A token from another host is refused; an unknown token is refused without a hint
   (§19.2).
2. **Discover.** The agent lists tools, resources and prompts (§17.2). The tool list is the same
   schema the TUI uses; the resources are cells, cards and saved chains.
3. **Ask.** For a sentence the agent calls `intent.plan({text, session})` and receives the
   intermediate response (§16.12): resolved slots, alternatives, open slots, the partial plan. It
   may then call `intent.run` with chosen values pinned — or answer an open slot with `ask` if its
   grant allows the read.
4. **Read.** Typed calls (`fs.find`, `sys.memory`, `net.ports`) are cheaper and more precise than
   language for an agent that knows the schema; the tool list is the grammar.
5. **Write.** Any write is a contract in `mode: apply` with the agent's grant checked per root and
   operation. A write outside the grant returns `E_GRANT_DENIED` with the grant that would be needed; the
   agent can surface that to the user (who may issue a one-shot token) rather than ask for a
   password.
6. **Follow.** `contract.watch(id, since)` streams node states; a dropped connection is resumed by
   id, never by re-sending. The result chain is the agent's evidence: per-node state, `out`, the
   evidence sample, the postcondition, and the undo handle.
7. **Report.** The agent's own reply is its prose; the daemon's record is the txn and the journal
   entry, which the agent may cite by id.

### 23.2 What the agent is given, and what it is not

| Given | Not given |
|---|---|
| the same tool schema as the person, plus `intent.plan/run` | a shell on the host by default |
| the result chain with `uncertain` distinguished from failure | the contents of files outside its grants |
| the intermediate response: alternatives and open slots | permission to fill an open slot silently |
| a session id and a resumable contract id | an unbounded loop: chains carry budgets and `E_TOO_MANY` |
| `capability.*` and `pkg.*` as ordinary reads | a licence-filtered view: licences are columns (§3.3) |

### 23.3 Where the person's path differs

A person at the TUI types a sentence at `?` and sees ghost text and a popup; the agent receives
the same lists as JSON. A person confirms a write with a key; an agent confirms with its grant or
with a one-shot confirmation token bound to the plan hash (§19.2). A person can watch the chain in
the workspace's progress pane; an agent gets the stream. Everything else — the graph, the
candidates, the plan, the verification — is the same code path, which is P3 made concrete.

### 23.4 What this enables that was not obvious

- **Audit for free**: every agent action is a contract, so the journal is a complete record of what
  it did, in a form a human can replay.
- **Agents as users of chains**: an agent that has seen `chain.photo-import` succeed can propose it
  by name for a new folder, with the chain's parameters typed.
- **Delegation with a budget**: a contract can carry a spend/attempt budget and a deadline, so a
  parent agent handing work to a child gets a bounded job rather than an open-ended shell.

---


---

# Part IV — Implementation and algorithms

*Chapters 24–31: the write gate · discovery and recall · semantics, fusion and the models · chains · scheduling · implementation notes · models and assets · learning*

**What this part answers.** how each mechanism actually works, in the order a build needs it: the write path's steps and commit sequence, the recall pipeline, the semantic and model layer, chain synthesis and slot resolution, the scheduler and arbitration, the implementation facts (crates, state layout, IPC, durability), the model and asset runtime we own, and learning as a subsystem that improves the system with use.

**Boundary.** Algorithm and implementation only; the reasons for the design are Part II, the ideas Part I.

**Commentary.** Chapters 26 and 27 are the deepest of the edition (they carry the round-12 and round-13 research); §27.14, §28.1–§28.4 and §26.10 are the places where the design is still a proposal.

---


## 24. Subsystem: write path

> **In brief** — *Concept:* the write path: the operations, the gate, anchored plans, validation, the exact commit sequence, history and rollback, coalescing, and refusals · *Basis:* C12 on anchors; the fsync probes (fsync vs F_FULLFSYNC) · *Stance:* no byte reaches disk unvalidated; a snapshot precedes every commit; status `committed` means durable, status `accepted` means validated in the overlay (bounded commit ≤ 250 ms) · *Implementation:* write to temp, fsync, rename, then record the snapshot and the intent (D20) · *Edges:* managed files (nix store, Homebrew kegs, cfprefsd, apt units) are refused with a reason

This is the only subsystem that can destroy user data, and the only one the source called
"complexity" (T3). It is specified as an ordered gate: each step either produces the next artifact
or refuses with a reason.

### 24.1 Operations

| Op | Meaning | Example | Refusals specific to it |
|---|---|---|---|
| `set path = value` | replace the value at the cell | `set shell.fish.config.paths = [...]` | value fails the node's declared type |
| `set path += value` | append to a list value (or add a key to a map) | `set shell.fish.config.paths += "/opt/homebrew/bin"` | value not a list/map; key already present (map: use `=`); duplicate element (warning, no write) |
| `set path -= value` | remove from a list / delete a key | `set shell.fish.config.paths -= "/usr/local/bin"` | element absent (warning, no write) |
| `rollback path` | re-apply the previous value (`-n` steps) | `rollback shell.fish.config.paths` | no history; file changed since (conflict) |

Not in v1: creating a new file (`fs.x = …` → `E_NOT_WRITABLE` with hint: `codex new`), renaming,
chmod/chown (hint: `bin.chmod` through `exec`), writing to binary plists, deleting files.

### 24.2 The gate

```
1 resolve      cell path → node, source file, adapter, anchor            or E_NOT_FOUND
2 recognize    op supported by the adapter for this node kind            or E_UNSUPPORTED_FORMAT
3 authorize    grant covers root + op + value size (+ confirm if asked)   or E_GRANT_DENIED
4 plan         adapter.plan → Patch{anchor, base_hash, replacement, warnings}  or E_ANCHOR_GONE
5 validate     adapter.validate(old, new, patch) — see §24.4             or E_VALIDATION
6 overlay      value visible to reads immediately; state = Dirty          (ack returns here)
7 commit       §24.5, serialised per file, coalesced
8 publish      snapshot, history, epoch++, index delta, audit line
```

Steps 1–5 are synchronous and must fit in the ≤ 5 ms ack (NFR3) for config files under 1 MB. A
file above the parse cap (default 4 MB, configurable) is refused with `E_TOO_LARGE`; the cap is a
performance boundary, not a correctness one.

**Round-14 (C87-2, C87-6).** The acknowledgement is explicit: `status: "committed"` means durable;
`status: "accepted"` means validated in the overlay (bounded commit ≤ 250 ms). Single-cell
MCP/CLI `mutate` defaults to a synchronous `committed` reply (≤ 50 ms p50, ≤ 250 ms p99); the 25 ms
async coalescing window is restricted to explicit batch contracts. Dirty overlay entries are
isolated per `(client_id, patch_id)` (Read Committed for peers, Read-Your-Writes for the writer);
a failed async commit emits `write.failed`. `NFR3` now distinguishes `plan+validate ≤ 5 ms` from
`durable commit ≤ 50 ms p50 / 250 ms p99`.

### 24.3 Plans are anchored, not positional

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
existing `=` spacing; YAML — refused in v1 (§7.3).

### 24.4 Validation before any byte reaches disk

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

### 24.5 Commit: the exact sequence

*(Round 14, C87-1, C87-3, C87-37 — the corrected sequence. The previous target-`flock` ordering is
withdrawn.)*

1. **Take the sidecar lock**: a never-unlinked lockfile under `state/run/locks/<blake3(canonical
   path)>.lock` keyed by `(parent_dev, parent_ino, NFC-folded basename)`, `O_CREAT` + `flock`
   (non-blocking retry 250 ms). `flock` on the target inode is not used: `rename` would unlink it.
2. **Re-read and hash.** If `!= base_hash` → `E_CONFLICT` (§9.4). Re-verify `(st_dev, st_ino)` of
   the target against the open fd.
3. **Create the temp in the same directory** with `openat(parent_fd, ".codex.<pid>.<rand>.tmp",
   O_RDWR | O_CREAT | O_EXCL | O_NOFOLLOW | O_CLOEXEC, 0600)`. A non-writable parent is
   `E_DIR_NOT_WRITABLE` (opt-in `--in-place` snapshots first); stale dead-PID `.codex.*.tmp` files
   are swept at startup and on commit error.
4. **Write the new bytes first**, then copy metadata — a 0600 creation mode must not win, but
   `fchmod` must not follow `system.posix_acl_access`:
   - Linux: fd-based `fchown` (best-effort, ignore `EPERM`) → **`fchmod` first** →
     `flistxattr`/`fgetxattr`/`fsetxattr` only `user.*` and `system.posix_acl_access` **last**;
     `EOPNOTSUPP` is a clean no-op; `security.*` failures warn, never abort.
   - macOS: check `st_flags & (UF_IMMUTABLE | SF_IMMUTABLE)` (refuse with `E_FORBIDDEN` + `chflags`
     hint); `COPYFILE_STAT | COPYFILE_ACL`; copy xattrs skipping `com.apple.provenance`,
     `com.apple.decmpfs`, `com.apple.macl`.
5. **Durability**: `fcntl(tmp_fd, F_BARRIERFSYNC)` on macOS (~0.5–1 ms ordering barrier; **v3.0 measured**: `F_BARRIERFSYNC` 432 µs p50 vs `F_FULLFSYNC` 3,805 µs; APFS write 4.95/7.99 ms p50/p99; Linux commit ext4 3.136/4.230 ms, xfs 0.830/1.795 ms, NFS 2.746/9.073 ms with a no-op directory `fsync`) /
   `fdatasync` on Linux.
6. **Snapshot both** `old_hash` **and** the post-commit `new_hash` content-addressed in
   `state/snapshots/` (a CoW `clonefile(2)`/`FICLONE` fast path for files > 1 MB on APFS/Btrfs/XFS (**v3.0 measured**: ext4 returns `EOPNOTSUPP`; `RWF_ATOMIC` is `EOPNOTSUPP` on every Linux device tested),
   falling back to `.zst` on `EXDEV`/ext4). The post-commit bytes are the ancestor required by the
   three-way rollback of §24.6.
7. **`renameat(parent_fd, tmp, parent_fd, leaf)`**, then `F_FULLFSYNC` on the parent directory
   (macOS) / `fsync` (Linux).
8. **Verify**: re-read, hash, compare to `result_hash`. A post-rename mismatch is an **external
   concurrent modification**: emit `overwritten_by_other` + `E_CONFLICT_POST_COMMIT` with the
   snapshot handle — never auto-restore over the third party's file (the old auto-clobber is
   withdrawn).
9. **Publish**: record `{epoch, old_hash, new_hash, agent, ts, op}`; `epoch += 1`; insert
   `(canonical_path, new_hash, expires_at = now + 2 s)` into `own_writes` **before step 7** (the
   insertion is part of the commit contract; step 9 only publishes); invalidate the node and its
   ancestors; enqueue the index delta; append the audit line; emit a change event.

### 24.6 History and rollback

- `@history` is per cell: `[{epoch, value, agent, ts}]`, ring depth 8 in memory, older entries
  read from the snapshot log on demand.
- `rollback path` computes a patch that sets the cell back to the previous value — a *re-application
  intent*, planned against current content (D20). If the previous value no longer fits the file's
  current shape, it fails with `E_CONFLICT` rather than writing.
- `rollback --file path@hash` restores whole-file bytes from a snapshot, through §24.4 validation and §24.5 steps 1–9
  so that the restore is as safe as any other write. It is a **three-way** restore (v1.1, from
  C81): the base is the snapshot, the current file is compared with it, and edits made by anyone
  else since our write are kept — a revert of *our* change, not a wipe of the file. If the three
  versions conflict on the same hunk, the rollback stops with `E_CONFLICT` and shows the hunk.
- Rollback does not undo *side effects* (a `brew` install, an `exec`). It is stated in the CLI help
  because the word "rollback" carries an expectation the graph cannot meet for commands.

**Round-14 (C87-1, C87-6) — the three-way rollback is well-defined.** `rollback --file path@hash`
runs the full §24.4 validation (`W1–W7`) and §24.5 steps 1–9, including the sidecar lock and CAS.
Its inputs are `merge3(ancestor = new_bytes, ours = old_bytes, theirs = disk_now)` — the ancestor is
the **post-commit** snapshot of step 6, `ours` the pre-commit snapshot, `theirs` the file now; the
merged bytes must re-parse through the adapter (`E_VALIDATION` on structural corruption even when
`diff3` finds no hunk conflict). If a hunk conflicts, stop with `E_CONFLICT` and show it. Undo/rollback
of side effects follows the `CompensationClass` of §15.5; `txn~undo` replays only committed per-item
compensations. The old "steps 4–9" and "base is the snapshot" text is superseded.

### 24.7 Coalescing, ordering, and what the ack means

The reply to `mutate` is:

```json
{"ok": true, "status": "accepted", "patch_id": "p_7f3", "path": "shell.fish.config.paths",
 "new_value_preview": ["./local/bin", "/opt/homebrew/bin"], "commit_by": 1734700000,
 "warnings": []}
```

`status` ∈ `accepted` (acked, not yet on disk) · `committed` (on disk and verified) · `unchanged`
(target already had this value; no write) · `conflict` · `rejected`. Single-cell `mutate` now replies `committed` synchronously by default (≤ 50 ms p50); `accepted` is
returned only for explicit batch contracts (round 14, C87-2).

### 24.8 Refusals, and what the caller is told instead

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


### 24.9 §24A File Write Gate and §24B Resource/API Mutation Gate (round 14, C87-20)

§24 is two gates sharing one envelope (authorization, audit, txn, compensation):

- **§24A File Write Gate** — the anchored CST patch pipeline of §24.2–§24.8: content-hash CAS,
  metadata-preserving atomic rename, snapshot, three-way rollback.
- **§24B Resource/API Mutation Gate** — for imperative OS mutations (`container.*`, `defaults
  write`, `launchctl`, `net.reconfig`, `pkg` installs, `dev.edit.agent` transforms): state-query
  precondition, logical resource lease (`container:docker:<name>`, `defaults:<domain>:<key>`,
  `net:dns:<service>`), read-only diff/simulation, consented argv under a child sandbox,
  postcondition verification, and a compensating inverse (or explicit `compensable: false`).
  §12.7, §10.4, §14.7 and §11.6 route through §24B; `mutate`/`exec`/script assignments are
  single-node `Contract` sugar through the same §28 lease table. §24B refusals use the §17.3 error
  taxonomy (`E_UNSAFE_PATH`, `E_DIR_NOT_WRITABLE`, `E_TCC_DENIED`, …).

## 25. Subsystem: discovery (recall)

> **In brief** — *Concept:* discovery: what a card is, the retrieval stages, the query shapes the router recognises, index layout and versioning, our own vector store, maintenance and evaluation · *Basis:* T6 ('no compromises'); V21; D9 (seeds cover our material only) · *Stance:* one recall operation fuses fuzzy, lexical and semantic results, annotated and self-sufficient · *Implementation:* an embedded index (tantivy-style lexical + vector namespace per model); embedding budget stated · *Edges:* not yet reviewed; the freshness rule for package descriptions is explicit (D9)

### 25.1 What a card is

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
surface takes structured arguments (this is the prompt-injection boundary, §19.3).

### 25.2 Retrieval stages

```
intent ─┬─▶ fuzzy      nucleo over the path dictionary            (O(paths), no index)
        ├─▶ lexical    tantivy BM25F over path/key/value/desc    (inverted index)
        └─▶ semantic   query embed → vector scan                 (sidecar, see §25.5)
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
  per node: `path + " " + desc + " " + value_text` truncated to 64–128 tokens (§26.3); config files that have
  no parseable nodes get file-level chunks of ~40 lines. Large files, binaries, `@secret` values
  and anything > 64 KB are not embedded.
- **Fusion** by rank, not by score (V46): `score = Σ 1/(k + rank_i)`, `k = 60` by default,
  per-source weights in config. Qdrant's default of 2 and Weaviate's `alpha` blending are noted
  (V46 adjacent) — both are knobs, not a reason to deviate from RRF in the first version.
- **Rerank** (optional, off by default): a cross-encoder over the top 25 (`bge-reranker-base` is
  1.1 GB fp32 — the reason it is optional and lazy, V22). The decision to turn it on belongs to a
  measurement (§25.7), not to taste.
- **Dedupe and group** by cell path, then by file; a file that contributes more than 3 hits is
  collapsed to one card with `more: 4`.

**Round-14 (C87-5, C87-28).** Every chunk — parsed or unparsed — passes the `codex-redact`
`SecretScrubber` before tantivy tokenisation and before ONNX embedding; unparseable files are
chunked at 64–128 tokens (§26.3), not 512, and are excluded from embedding when flagged.
`§25` and `§26` are one discovery chapter in two halves: §25 owns cards, store, fetch; §26 owns
signals, fusion, models and ranking; duplicated text in §25 is superseded by §26.

### 25.3 Query shapes the router recognises

| Shape | Example | Route |
|---|---|---|
| literal path | `shell.fish.config.paths` | resolve, no search |
| path prefix / partial | `shell.fish.config` | fuzzy over dictionary, filtered by prefix |
| name-ish query | `worker_processes` | lexical + fuzzy |
| natural language | "where does my PATH get set" | semantic + lexical, RRF |
| package intent | "terminal file manager" | `pkg.search` over manager metadata + corpus, then semantic if enabled |
| flag lookup | "sort by numeric reverse" | authored command/flag corpus (seed, D9) |

### 25.4 Index layout and versioning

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

### 25.5 The vector store is ours (V21)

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

**Round-14 (C87-12, C87-15).** Mutable mmapped sidecars are forbidden: the vector store is
strictly immutable read-only (`0400`) base segments (write temp → `fsync` → atomic rename, swapped
with `ArcSwap<VecSnapshot>`) plus an in-memory/WAL delta buffer merged into a fresh segment on
compaction. This removes the `SIGBUS`/aliasing UB of concurrent compaction. `NFR6` is reconciled
to **≤ 400 MB at 300k nodes** (1-bit 28.8 MB + int8 230 MB + tantivy 60–120 MB + paths 15 MB); a
1-bit-only lite default is ≤ 165 MB with int8 opt-in.

### 25.6 Index maintenance and the embedding budget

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

**What the round-12 research settled (v1.2).** The stack is configurable in three points (V285):
≈ 200 MB (bge-small / arctic-xs / jina-code **int8** only), ≈ 700 MB (jina-code int8 + Qwen3.5-0.8B
Q4 + a lazy jina-turbo reranker), ≈ 1.5 GB (EmbeddingGemma-300M Q8 + bge-reranker-v2-m3 int8 +
0.8 B Q4). Three corrections to the earlier numbers: jina-code's 162 MB is the **int8** file —
fastembed-rs registers the 641 MB fp32 one, so NFR6's 200 MB budget holds only for a custom
quantised entry (V278); fastembed-rs 8.0.0 lacks Qwen3-Embedding, Qwen3-Reranker and
EmbeddingGemma-2, and the Python package dropped its zero-shot classifier (V279), so the models we
pick get their own ONNX entries; and `embeddinggemma-300m` is a 2025 model — **EmbeddingGemma-2**
(2026-09-14, Apache-2.0, 270 M, 8 K context, 78.68 code MTEB) is the successor (V280). Licences
improved in 2026: Gemma 4 and Qwen3.5 are Apache-2.0, so a fine-tune on those bases may ship
(V281); Llama 3.2's community licence and the CC-BY-NC rerankers may not.

Timings on the M1/16 GB host, 1,000 chunks warm: MiniLM 8.5 s, bge-small 13.4 s, nomic-Q 16–20 s,
jina-code 44.8 s, embeddinggemma-300M 47.7 s, Qwen3-Embedding-0.6B-Q 166–187 s (V282) — which is
why **seed embeddings are a build-time job** (300 k nodes at 0.6 B would be ~14 h at runtime).
Reranking costs 9.1 ms/pair for jina-turbo and 76 ms/pair for bge-v2-m3-int8: a shortlist only,
≤ 20 (V283). And the weak link — zero-shot classification into a ~200-label taxonomy — is weak
everywhere it was measured: 0.61–0.62 macro-F1 at ≤ 77 labels for the best zero-shot method
(BTZSC, ICLR 2026) and 7 % for a small instruct model on BANKING77; a LoRA fine-tune lifts an
0.8 B model to 74–78 % on the same tasks in ~42 min on 4 GB (V284). Build-time classification is
therefore a **fine-tuned or embedding-kNN classifier over our own labelled seed**, with a
capable build model (Qwen3.5-9B Q4, or hosted at ≈ $1–4 per 10k items) producing the labels and
the taxonomy, not a runtime prompt.

**Round-14 (C87-28) / round-15 (D134).** The model tiers are the three of §26.8 / §30.6 (`slim`
400–700 MB, `standard` 2.0–2.5 GB, `max` 4–5 GB soft, all including optional local-LLM budget) with
one runtime backend per tier; `D27`/`R41`/Annex I.5's `full`/`lite` pair and §11.5's separate 1.7B
`llama.cpp` tier are superseded. §25.5's int8/1-bit sizing stays as the vector-store arithmetic
inside `max`.

### 25.7 Package descriptions: an explicit, freshness-stamped acquisition (D9)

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

### 25.8 Evaluation, so "no compromises" (T6) is measurable

- A 250-query set, versioned in the repo: 100 "I know the name" (fuzzy), 80 "I know a word in the
  file" (lexical), 70 "I know what I want" (semantic), each with the expected cell path(s). Built
  from the fixture corpus (§J), so it is reproducible on any machine.
- Metrics: recall@5, recall@10, MRR, and median latency per route. Gates: hybrid must beat
  BM25-only by a margin stated *before* the model is shipped (proposed: +8 points recall@10 on the
  semantic subset); a route that does not clear its gate is not enabled by default.
- Hybrid weighting is tuned on this set only, and the numbers are recorded with the index version.


## 26. Semantics, fusion and the models

> **In brief** — *Concept:* the retrieval algorithm: three signals and their failure modes, what is embedded, rank fusion and rerank, query understanding, the index, the model tiers and timings, the build-time classifier, measurement, and what the model may never do · *Basis:* round-12 model research (V278–V285) and round-13 prior art · *Stance:* fusion of lexical, fuzzy and dense; rerank a shortlist; the model supplies labels and vectors, the resolver decides · *Implementation:* BM25 via tantivy with code-aware tokens; 1-bit codes + int8 rescore; namespaced vectors; seed embeddings at build time · *Edges:* the evaluation set does not exist yet; the synonym table is a seed

The discovery stack is where the project's "natural language" claim is either earned or lost. This
chapter sets out the algorithm of recall and the role of every signal in it: what is indexed,
how a query is expanded, how lexical, fuzzy and dense results are fused, when a reranker is worth
its milliseconds, which models are candidates and at what size, how the index is built and rebuilt,
and how the whole thing is measured. The concept is §5.4–5.8; the data model §7; the contract that
consumes results §16.

### 26.1 The problem, stated precisely

A query is a short, underspecified description of something the user or agent believes exists:
`the thing that shows disk usage`, `temp dir`, `last week's csv`, `dupes`, `~/Dowloads`. A record
is one of four kinds: a **cell** (path + value), a **tool** (a binary card), a **package** (a
catalogue entry), a **chain** (a saved plan). They differ in what a good match means — a cell
matches on address segments and description, a tool on name, summary, capabilities and options, a
package on name and description, a chain on its intent sentence — and in what a miss costs
(resolving a wrong cell is cheap; running the wrong tool is not). Recall therefore ranks within
kind and returns kind-tagged cards; it never mixes a file with a package in one undifferentiated
list.

### 26.2 Three signals, three failure modes

- **Lexical (BM25)** over names, paths, summaries and cards. Strong on identifiers, flags and
  rare words (`fclones`, `--one-file-system`, `TMPDIR`); blind to synonymy (`dedupe` ≠
  `duplicate finder`) and to paraphrase.
- **Fuzzy** — trigram similarity and bounded edit distance over identifier-shaped tokens. Strong
  on typos and truncation (`Dowloads`, `jdupe`); useless for meaning; fast enough to run over
  all candidate names as a prefilter.
- **Dense (embeddings)** over the descriptive text. Strong on paraphrase and intent (`remove
  duplicate files` ≈ `dedupe`); weak on exact strings, identifiers and numbers; needs an index
  and a model.

Fusion is not optional in a system where the same user writes `fclones` one minute and "find
duplicate files" the next: each signal covers the others' blind spots.

### 26.3 What gets embedded, and how it is cut

The unit is a **card** — the smallest self-sufficient thing — not a file. For cells: address
segments + `@desc` + facet values. For tools: name, summary, capability labels, the option
summary (not the whole man page). For packages: name, description, categories. For chains: the
canonical sentence + node verbs. Text is cut at ~64–128 tokens with a small overlap when a record
exceeds the model's window; long records produce several chunks under one card id, and a hit on
any chunk returns the card once (deduplicated by id, best score kept). Chunk provenance is
stored so the card can show *which part* matched (`matched: "options: -n, --no-clobber"`).

### 26.4 Fusion: reciprocal ranks, then a rerank

Two families of fusion exist and the design uses both in order:

1. **Rank fusion** — Reciprocal Rank Fusion, `score(d) = Σ w_s / (k + rank_s(d))` with `k = 60`
   (Cormack et al., 2009), weights per signal (lexical 1.0, fuzzy 0.4, dense 0.8 by default,
   tuned per kind). RRF is chosen over score normalisation because BM25, edit distance and cosine
   live on incomparable scales and RRF is robust to that without a calibration set. Ties break on
   provenance and recency, never alphabetically.
2. **Cross-encoder rerank** — the top 20–30 fused candidates are re-scored by a reranker against
   the original query, when one is loaded. It is the only component that sees query and candidate
   *together*, and it is also the only one that costs tens of milliseconds per pair (9.1 ms/pair
   for jina-turbo, 76 ms/pair for bge-reranker-v2-m3 int8 — shortlist only, §26.8).

A third element sits before both: **query analysis** (§26.5) decides which signals are worth
running (an identifier-shaped query with a flag token skips the dense pass and goes straight to
lexical + fuzzy; a sentence runs all three).

**Round-14 (C87-15) — calibration and rerank budget.** Raw RRF scores (`max 2.2/61 = 0.0361`) are
never reported as `0.8/0.5` bands. A calibration stage maps `(rrf_norm, top1_margin,
signal_agreement, rerank_logit?) → p_relevant ∈ [0,1]` by isotonic/Platt regression fitted on the
eval set (§25.8/§26.9); `strong/plausible/weak` apply to `p_relevant` (§26.13 corrected). The
interactive rerank shortlist is `K = 8` with `jina-turbo` (async-streamed after RRF cards render in
≤ 35 ms); `bge-v2-m3` is reserved for `--deep`/offline. `§26.10` aligns to Annex I.2
(≤ 90 ms p50, ≤ 200 ms p99).

### 26.5 Query understanding before retrieval

A short, typed pre-pass classifies the string and rewrites it for each signal:

- **shape**: an address (`env.TMPDIR@planes`), a path (`~/Downloads/x.csv`), a flag (`-n`), an
  identifier (`fclones`), a sentence (`remove duplicate files`), a glob (`*.csv`), a
  natural-language date phrase (`last week`). Each shape routes to its resolver first; recall is
  the fallback, not the first move.
- **expansion**: plural/stem (`dupes` → `dupe`, `duplicate`), case folding, separators
  (`one_file` ≡ `one-file` ≡ `one file`), and a small synonym table seeded with the capability
  taxonomy (`dedupe` → `duplicate`, `free space` → `disk usage`) — expanded terms get a lower
  weight, not equal weight.
- **date and number phrases** are parsed to absolute ranges/values and echoed in the dry-run
  ("recent" → `mtime >= 2026-12-15`), never silently widened.

The parser is a small grammar and table; the model is not involved. When the shape is not
classified — a novel sentence — the dense pass carries the query and the optional parser model
may produce a structured intent (§15.2).

### 26.6 The index: one store, three kinds

- **Lexical**: tantivy per corpus (cells, tools, packages, chains), fields weighted (name 3.0,
  summary 1.5, body 1.0), a tokenizer that does not split `snake_case`, `kebab-case`, `camelCase`,
  path segments or `--flags` (split *and* keep the whole token — both are indexed).
- **Dense**: vectors in a sidecar keyed by `(model_id, dim, quant, chunker)` (D14) — a model change
  never mutates an index in place. Default v1: exact scan over the corpus with 1-bit codes for the
  first pass and int8 rescoring of the top candidates (V49: 100k f32 scan 10.5 ms; 500k chunks or
  p95 > 100 ms → HNSW, D13).
- **Build & rebuild**: the index is blue-green — build new namespace, validate a probe set against
  it, swap, delete old. Queries carry the model id they were embedded with; a mismatch refuses
  and triggers a re-embed rather than serving incomparable distances.
- **Seeds**: the seed corpus (types, packages, tool cards for the baseline) is embedded at build
  time — not at first run — because CPU embedding is slow at the sizes that matter (1,000 chunks:
  8.5 s MiniLM, 44.8 s jina-code fp32, 166–187 s Qwen3-Embedding-0.6B, V282). A runtime delta
  embeds only what changed.

### 26.7 What an embedding may never see

Secrets are excluded before embedding, not redacted after: an embedding is a fingerprint that
survives redaction (D16). Cell text under a secret facet is not chunked; package descriptions and
man pages are public; paths are embedded by basename and depth, not by full literal content where
a path may carry a token. The index is local, the vectors are not exported, and `recall` refuses
to search anything the caller has no grant to read.

### 26.8 The models, sized and timed

The stack is one embedder (always), one reranker (optional, lazy), and one parser (optional, for
sentences outside the grammar). Candidates from round-12 research (V278–V285):

| Tier | Embedder | Reranker | Local LLM | Soft runtime target (round 15, D134) | What it buys |
|---|---|---|---|---|---|
| **slim** | bge-small-en-v1.5 / arctic-xs / jina-code **int8** (32–162 MB) | — | optional slim companion LLM (0.35–0.5 GB, e.g. Qwen3.5-0.8B Q4) | **400–700 MB** | lexical+dense fusion, fuzzy, grammar; a slim LLM for parsing and companionship when it fits |
| **standard** (default) | jina-code int8 (162 MB) | jina-turbo (lazy, 80 MB) | Qwen3.5-0.8B/2B Q4 (≈0.5–1.3 GB) | **2.0–2.5 GB** | code-aware recall, reranked shortlist, fluent NL → contract |
| **max** | EmbeddingGemma-300M/EmbeddingGemma-2 Q8 | bge-reranker-v2-m3 int8 | Qwen3.5-2B/4B Q4 or 0.8B + LoRA adapter (≈1.3–2.7 GB) | **4–5 GB soft upper bound** | stronger multilingual/code, deeper rerank, a capable local LLM for NL, structured output and companionship; may become the default when NL fidelity warrants (D134) |

**Measured (v3.0, round 16 — Annex O.3).** Q4_K_M at 4K context, Metal: **0.8B 793 MiB, 2B 1,485 MiB,
4B 3,000 MiB** (files 508 / 1,222 / 2,614 MiB); CPU-only adds ~500 MiB at the same context. ORT
embedders and rerankers (CPU EP, peak): bge-small int8 **442 MiB**, EmbeddingGemma-2 Q8 **1,484**,
Qwen3-Embedding-0.6B int8 1,913, bge-reranker-v2-m3 int8 **1,696** (Annex I.6 charged 0.60 GB — 2.8×).
Tokenizers: 35 MiB at 30k vocabulary, **353 / 382 / 150 MiB** at 250k / 262k / 152k (charge 0.05 GB).
With these numbers `standard` holds **only at its ceiling and only with the small int8 embedder**
(2.19 after load / 2.51 peak; with EmbeddingGemma-2 it is 3.60 GB and fails), and `max` at 4B@8K +
EmbeddingGemma-2 + reranker is **7.07 GB** — it holds at 4.20 GB (4B@8K, small embedder, reranker
off), 4.28 GB (2B@8K, small embedder, reranker on) or 4.47 GB (4B@16K, small embedder, no reranker).
D143 applies. 

**The tiers are soft constraints** (revised in round 15, D134; §30.6): each is an *aim*, sampled as
the process resident set (weights + runtime arenas + KV cache + resident index pages), reported
against its target, and never a hard OOM gate. When loading an asset would cross the target, the
governor degrades in a fixed order — reranker first, then the LLM to the next smaller size or off,
the embedder last — emits `model.degraded`, and the caller keeps working. `max` may become the
default if the local model demonstrably carries the NL and structured-output path; that is an
accepted configuration, not a failure. `D125` is revised to these names and targets; the round-14
"minimal/balanced/generous ≈200 MB/700 MB/1.5 GB" table is superseded.

Notes that constrain the choice. jina-code's 162 MB is the *int8* file; fastembed-rs registers
the 641 MB fp32 one, so the minimal tier fits NFR6 only with our own ONNX entry (V278).
fastembed-rs 8.0.0 lacks Qwen3-Embedding, Qwen3-Reranker and EmbeddingGemma-2, and the Python
package dropped its zero-shot classifier (V279) — chosen models get their own ONNX entries and
their own preprocessing. EmbeddingGemma-2 (2026-09-14, Apache-2.0, 270 M, 8 K context, 78.68
code MTEB) is the current best small embedder candidate; Gemma 4 and Qwen3.5 are Apache-2.0,
so a fine-tuned classifier on those bases may ship; Llama 3.2's community licence and CC-BY-NC
rerankers may not (V281). Models load lazily and unload when idle (D10); the embedder is loaded
first and stays.

### 26.9 Building the semantic layer — the build-time pipeline

The expensive work happens once per release, not per query:

1. **Labels.** A capability taxonomy (~200 categories, two levels) and a tagging of a seed set
   of descriptions by a capable build model (Qwen3.5-9B Q4 locally or a hosted model at ≈
   $1–4 per 10k items, V286), reviewed by hand to a few thousand clean examples.
2. **Classifier.** Zero-shot classification of 200 labels is weak — 0.61–0.62 macro-F1 at best
   for the strongest method and 7 % for a small instruct model (V284). So the build trains a
   classifier: a LoRA on an 0.8 B base (74–78 % in 42 min on 4 GB, V284) or an embedding kNN over
   the labelled seed — the cheaper option to try first, with the fine-tune as the upgrade.
3. **Seed pass.** Every catalogue record and tool card gets labels, embeddings and a one-line
   summary; the result ships as data (D119, §13.1).
4. **Evaluation set.** 200–500 real queries per kind with judged answers, kept in the repo; every
   model or weight change is scored on it before shipping (§26.10).

### 26.10 Measuring it

Recall@5 and nDCG@10 per kind, and — more important — the **end-to-end rate**: the share of
natural-language requests that reach a correct, verified chain without an extra question.
Failure cases are kept as tests (a query that returned `du` instead of `dust` stays in the set).
Latency is budgeted per stage (query analysis 1 ms, lexical 5 ms, dense scan 10–20 ms, rerank
≤ 30 ms), and the whole recall is under the 90 ms p50 target of §I.2.

### 26.11 Where it fails, and what the design does about it

- **The synonym gap** (user says "big files", card says "disk usage"): the capability taxonomy
  seeds the synonym table; a miss is reported with nearest cards, not an empty result.
- **The identifier/word split** (`dupes` vs `fdupes`): fuzzy and the whole-token rule.
- **Model drift** (embedder changed): namespaced namespaces, blue-green swap, probe set.
- **Too many candidates** (>500 cards): pagination with a stable cursor; the top 20 are reranked,
  the rest keep RRF order.
- **A stale index**: `@stale` on the index; recall says how old; a rebuild is queued, not waited
  for.

### 26.12 What the model is never asked to do

Not choose the command; not write argv; not decide a write; not rank on its own without the
fusion of the other signals; not see a secret; not be required (every path above degrades to
lexical + fuzzy + grammar when no model is loaded). These are P8 restated as an algorithm: the
model supplies *labels and vectors*, the resolver supplies the *decision*.

### 26.13 Calibration, and matching capabilities before a step exists

Two additions from the round-13 prior-art pass (§27.15). First, **score bands are documented and
calibrated**: the fused score is not shown raw; `recall` reports `strong ≥ 0.8`, `plausible
0.5–0.8`, `weak < 0.5` **on the calibrated probability `p_relevant`** (§26.4), with the boundaries set on the evaluation set (§26.10) and revisited when
the weights change — so a caller can tell "this is the thing" from "this is the nearest thing".
Second, **capability matching is the same pipeline as recall**: candidate capability labels are
retrieved (lexical + dense), reranked, and only then schema-checked (`capability.*@providers`,
option arity) before a node exists. No step is created from a label that has not passed the
schema check (the round-13 list's item 15), which is the rule against a capability surface
becoming an attack surface: a description grants nothing, declared effects only.

## 27. Chains: synthesis, resolution and execution

> **In brief** — *Concept:* chains from both directions: slot kinds and their resolvers, the resolution algorithm, deterministic argv synthesis, universal stages, postconditions, dry-run, cost, saved chains and the plan cache, repair, composition · *Basis:* §14, §15, §16 and the round-13 research on planning and provenance · *Stance:* one chain structure with two front doors; no shell string is ever assembled · *Implementation:* each slot kind has one resolver; the synthesizer is table-driven from the tool card · *Edges:* cost model uncalibrated; plan cache key untested; parallel prefix leases (§27.14)

A **chain** is the project's unit of doing: a directed acyclic graph of nodes where every node is
a typed operation on values the graph already resolved, carrying what must be true before it runs,
what must be true after, how to preview it, and how to undo it. The contract (§16) is its wire
form, the intent (§15) its sentence, the transaction (§15.9) its record. This chapter is the
algorithm: how a chain is built from either direction, how slots resolve, how argv is composed,
how cost is estimated, how chains are cached, repaired and composed.

### 27.1 The shape

```
Chain := { id, skeleton?, params[], nodes[], edges[], postconditions[], rollback?, budget }
Node  := { id, kind, when?, op, args{name: SlotValue}, timeout, retries, on_fail,
           depends_on[], evidence[], postcondition?, undo?, dry_run? }
SlotValue := resolved(v, prov) | literal(v) | ref(node.cell) | unbound(candidates[])
```

Node kinds are those of §16.3: `cell` (a read), `tool` (a binary invocation), `expr` (§8), `contract`
(nested chain), `condition`, `iterate`, `parallel`, `sequence`, `wait`, `assert`, `report`, `ask`.
Every chain is closed by three nodes the synthesizer always adds: an **enumerate** (bounded,
counted), an **act**, and a **verify** whose postcondition is the chain's claim (§27.7).

### 27.2 The two directions meet in one structure

**Bottom-up** starts from the typed call the user or agent writes:
`fs.move(glob="~/Downloads/**", types=["public.image"], mtime=">=2026-12-15", dest="~/Pictures/archive")`.
Arguments are typed at the call site; each maps to a slot already resolved (or unbound and
offered). The call is a chain with the verb's default body.

**Top-down** starts from the sentence: `move my recent photos I have downloaded to my photos
archive`. The understanding stage (§15.2) produces an intent record; the skeleton stage produces
`move {selector: ?recent, ?downloaded, ?photos} → {dest: ?my photos archive}`; the resolution stage
fills the slots from the graph. The *result* is the same chain, with `prov` on each slot recording
whether the value came from the sentence, the graph, a default or a choice.

That identity is the design's centre of gravity (§5.9): one chain structure, two front doors, and
a plan that can be rendered as a sentence, a typed call, a table or argv.

### 27.3 Slots and their resolvers

| Kind | Resolves against | Evidence shown | Example |
|---|---|---|---|
| `enum` | the verb table / option enum of the capability | the verb's description | `move`, `copy`, `link` |
| `path` | `fs` cells, `ctx.history`, aliases, mounts | exists? type? size? last touched | `~/Pictures/archive` |
| `glob` | the same + the pattern grammar | the expansion count | `~/Downloads/**/*.jpg` (14 matches) |
| `type` | the merged type records (§13.2), by magic first | MIME/UTI, magic match | `public.image` |
| `date` | the date grammar + today's date | the absolute range | `recent` → ≥ 2026-12-15 |
| `number` / `math` | literal, `expr`, or a cell | the value and unit | `-newermt`, `--max-size 50M` |
| `tool` | capability providers: present binaries → catalogue | present/installable, size, licence | `fclones` vs `rmlint` |
| `lang` | `dev.lang.*`, `dev.build` | interpreter + version | `python3` 3.14.2 |
| `filter` | a predicate over the enumerated set | what it keeps/drops | `mtime`, `size > 1M`, `ext in` |
| `env` | planes (§10) | plane and value | `TMPDIR@user-shell` |
| `arg` / `switch` | the tool card's option schema | the option's summary | `--no-clobber`, `-n` |
| `chain` | the chain library, by intent | what it does and its parameters | `chain.photo-import` |
| `condition` | a predicate the graph can evaluate | the truth now | `sys.power.source == ac` |

Each kind has one resolver with a fixed contract: `(slot, context) → candidates[]` where a
candidate is `{value, label, prov, score, why}`. The **context** is the partial chain, the graph
epoch, the caller's grants and the session's working directory.

### 27.4 Resolution: from candidates to a value

1. **Generate** the candidate set by kind (bounded: ≤ 50 for paths, ≤ 20 for tools, ≤ 200 for
   types).
2. **Filter** by hard constraints: deny sets (never `/bin`, `/usr/bin`, `/etc` for a destination),
   path containment for the grant, type compatibility with the slot, platform availability.
3. **Rank** by `match × provenance × context × fit` (§14.6): a value from the sentence (match
   1.0) outranks a same-named value inferred from context; an installed tool outranks an
   installable one; a path under the current directory outranks one elsewhere.
4. **Decide** by the singleton rule (D115): exactly one candidate after *parse ∧ type ∧ safety ∧
   domain*, with non-`inferred` provenance and a read-only effect, resolves silently; otherwise the
   slot stays `open` and the candidate list is returned (ghost/popup for a person, `alternatives[]`
   for an agent, §16.12). `unresolved` (zero candidates) names the closest misses and why they
   were excluded.
5. **Record** the decision on the slot with provenance, so the plan can be audited: "dest =
   `~/Pictures/archive`, from the sentence; did not exist, proposed; count 14, from glob".

The algorithm never loops: one pass, one candidate set per slot, no re-generation on user
hesitation (a second pass is the user's edit).

### 27.5 Synthesis: from slots to argv

For a `tool` node the synthesizer builds argv deterministically from the tool card:

- **Positional arguments** from the slot ordering the card declares (`mv SRC… DEST`), with `--`
  inserted before any operand that begins with `-`.
- **Switches** from the option schema: `switch(args.no_clobber) → "-n"`, `option(args.max_size) →
  "--max-size=50M"`; an option's arity and syntax come from the card (`[=`-joined vs separate
  token) and are recorded with the card's version.
- **Mode mapping**: the node's `mode: dry-run` sets the tool's dry-run form where the card has one
  (`rsync --dry-run`, `brew install -n`, `nix build --dry-run`); tools with no true dry-run
  (`mv`, `cp`, `rm`, `fdupes`, `jdupes`) carry `dry_run: null`; where there is none the
  node is not run in dry-run mode — the daemon computes the authoritative diff instead (a
  `plan` routine for the capability).
- **Environment**: the tool's `env` slot defaults to the planes' values for the toolchain, plus
  `LC_ALL=C` for parsing-sensitive calls, never a secret (secrets are handles).
- **Binary choice**: the provider picking rule — native system tool if present, the modern
  baseline tool if the capability prefers it, else the catalogue candidate the user chose.

No shell string is ever assembled. When a capability *is* a pipeline (e.g. `json.format` →
`jq`), the chain has one node per stage; the synthesizer does not glue them with `|`.

**Round-14 (C87-6, C87-37) — path materialization.** Before argv synthesis every `Path` slot is
expanded (`~` → resolved `$HOME`) and normalised to an absolute path — a literal `~/` in a
shell-less `argv` would `ENOENT`. A cross-device move (`src.st_dev != dst.st_dev`) is detected at
plan time and flagged as non-atomic copy+verify+unlink (xattr-loss warning; `._*`/`.DS_Store`
excluded from count postconditions). Relative names beginning with `-` are prefixed `./` when a
card has no verified `--`; generic proxy output prefers `-z`/`-0`/JSON codecs, since POSIX
filenames may contain `\n`.

### 27.6 Universal stages and the shape of a synthesized chain

A selector that arrives as a `Query` (v3.4, §8.11) becomes the chain's `enumerate` node directly —
the `Query` is not re-parsed, and its predicates are the node's filters; a bare glob argument to a
tool node is lowered to a `Query` before the node exists, so every selector spelling reaches the
same node shape.

Every synthesized chain gets the same skeleton around the verb's body:

```
enumerate  (selector, type, filters)      -> count, list (bounded; evidence sample)
ensure?    (capability → provider)        -> only when a provider must be installed
act        (for each item | parallel)     -> per-item results, undo record
verify     (postcondition over results)   -> ok | failed | uncertain
report     (summary, counts, evidence)     -> the card the user/agent reads
```

`iterate` wraps `act` when the verb applies per item; `parallel` overlaps independent branches;
`wait` is for the cases needing settling time (a mount, a service restart). Bounds are explicit:
`max_items` (default 1000, error `E_TOO_MANY` with a narrowing suggestion), `max_bytes`, and a
timeout per node with a chain budget.

### 27.7 Postconditions, and `uncertain`

A postcondition is a predicate over cells and results, evaluated by a routine after the node —
not by trusting the exit code. For `move`: `dst.count == before + n`, `src.count == 0`, and on
macOS a spot-check of the Photos library count where the import path was used. Three outcomes are
recorded: `ok` (the predicate held), `failed` (it did not — with the measured value), `uncertain`
(it could not be evaluated — no counter, unreadable path). `uncertain` is never retried blindly
and never reported as success; the report says which check could not be made.

### 27.8 Dry-run, two forms

The dry-run of a chain is both (a) the argv each tool node *would* receive, with the tool's own
dry-run flag applied when it exists, and (b) the **authoritative change list** computed by the
daemon from the plan: paths created, modified, deleted, services touched, packages added, bytes
moved. Where the two disagree — a tool's dry-run omits an effect — the authoritative list is what
confirmation shows and what `satisfiable` is checked against.

### 27.9 Cost, before running

Each node carries an estimate: `tool` nodes from the tool's benchmark table and the result count
(`mv` 14 files ≈ 20 ms; `fclones` over 2 GB ≈ 6 s), `ensure` from the catalogue's download size and
the measured install time, `iterate` as count × per-item estimate, `parallel` by critical path.
The chain's cost is the critical path plus the slowest branch; the dry-run shows it ("≈ 8 s, 41 MB
download"). Estimates are calibrated from the session journal's actual durations per
(message) tool and size class.

### 27.10 Saved chains, parameters, the cache

A chain can be **named and kept**: `chain.<id>` with typed parameters (the slots that were
chosen), its intent sentence, the version of the cards it was synthesized against, and the
evidence of when it last verified. This is the recipe/macro layer: `chain.photo-import()` runs the
walk-A chain on a new folder; `chain.repo-clean()` prunes merged branches. Two rules: a saved chain
re-validates its cards on use (a binary upgrade invalidates the argv form, not the chain), and a
**plan cache** keys on `(intent sentence normalised, graph epoch, card versions)` so an identical
request inside the same epoch returns the same plan without re-synthesis — and a different epoch
forces a fresh check rather than a stale reuse.

**Round-14 (C87-14) — the plan-cache key.** `PlanKey = (normalised_intent, normalised_slots, uid,
grant_digest, cwd, aliases_digest, toolchain_id, card_versions, temporal_bucket:
Option<(NaiveDate, Tz)>)`; a hit is valid only when a scoped `GraphAnchor { read_cells,
enumerated_dirs }` still matches (per-directory `DirListingHash`, never the global epoch). The
cache is never shared across agents or across midnight; `temporal_bucket` is present iff a
date/relative-time slot exists.

### 27.11 When the plan cannot be executed

- **Fallback branches** (`on_fail`) are first-class: a node may carry an alternative sub-chain
  that runs when it fails, and the report says which branch ran.
- **Repair** is bounded: a failed postcondition with a known cause (a destination missing, a
  permission refused) is offered a single amendment as a *new* plan, never patched in place.
- **No silent retry** on a node whose effect is not idempotent; retries apply to transport-like
  failures only (`E_TIMEOUT`, `E_LOCKED`).

### 27.12 Composition: nesting, iteration, inception

`contract` nodes let a chain contain a saved chain (with its own id, parameters and result); a
saved chain may itself contain another — inception is just recursion with a depth limit (3) and
a cycle check on chain ids. This is what lets a user build "shoot my export chain, then the
publish chain" without writing either, and what lets an agent propose a plan composed of chains
it has seen succeed before.

### 27.13 One worked chain, written out

```
chain photo-import-2026-12-22  (intent: "move my recent photos I have downloaded to my photos archive")
  enumerate  kind=cell  args: dir=~/Downloads depth=1, type=public.image,
                              mtime>=2026-12-15, source∈{wherefroms,quarantine,downloads}
             out: items[14], bytes=3.2G        prov: graph (fs + type records)
  act        kind=tool  tool=/bin/mv  argv=["--", "<item>", "~/Pictures/archive/"]
             iterate over items; on_fail: fallback branch (copy then remove)
             postcondition: dst.count == before+n ∧ src.count == 0
             undo: move-back per item; dry_run: null (engine diff: stat/collision/st_dev)
  verify     kind=assert  expr: fs.count(~/Pictures/archive) == 15
  report     summary: "14 photos (3.2 GB) moved; verified", evidence ≤ 20 items / 4 KB
  modes: dry-run → apply;  budget: 60 s;  cost est: ≈ 0.3 s
```

### 27.14 Open edges

The cost model is a v2.0 proposal (no calibration data yet). The plan cache's invalidation key
must be tested against a card-changing upgrade. Saved chains as a distributable artifact (signed,
versioned, sharing) is sketched in §27.10 but not specified. Parallel branches touching the same
directory need the lease semantics of §28 to be stated per path prefix, not only per file. These
are the questions a round-14 review should press.

### 27.15 What the round-13 prior art adds

The round-13 pass (`nl-chain-core-prior-art.md`, 2026-12-22) surveyed semantic parsing, entity
linking, hybrid retrieval, option extraction, provenance, recipes, LLM planning and agent-tool
security. Eighteen candidate additions were listed; twelve are adopted here as requirements or
design notes, six stay as research:

1. **A typed `IntentFrame` with span provenance** — the model returns *spans* into the sentence,
   the text is sliced by the parser; a slot value is always traceable to characters (adopted,
   R206).
2. **`slot.aliases` per cell and entity, with provenance** — synonyms stay type-checked; alias
   before fuzzy before embedding in the order exact → normalised → alias → prefix → fuzzy →
   embedding → ask (R212).
3. **NIL is first-class** — an unresolved slot is a value, not an exception; no argmax on ties
   (already D115, restated).
4. **`PlanKey` for the plan cache** — structural key (intent, normalised slots, card versions) +
   graph anchor; a cache hit is valid only when the anchor matches; otherwise re-ground (R207).
5. **Per-step cost model with a critical path and a budget** — `Cost{io_bytes, io_files,
   spawn_ms, install_bytes, tokens, risk}`, checked before confirmation; the estimate is a range,
   and `assumed[]` is structured with a handle to change it (§27.9 extended).
6. **An ambiguity taxonomy with a policy per class** — referential, lexical, scope, temporal,
   tool-choice, value, intent; each class says whether to ask, to pick the unique safe candidate,
   or to refuse (R208).
7. **Multi-witness verification** — a postcondition is necessary, not sufficient; a second
   witness (hash, count, the file's own reader) is required where the action is destructive, and
   "no undeclared effects" is checked against the declared effect set (R209).
8. **Bounded diagnosed repair** — a failure is classified, then one of: branch, compensate, or
   replan once; after `uncertain`, probe state before any retry (§27.11, refined).
9. **Provenance export** — PROV-O mapping and OpenLineage `RunEvent` facets per transaction, so a
   txn can be exported as lineage (R210; the record already carries the fields).
10. **Saga-like semantic locks on declared effects** — no 2PC; precedence and commutative-effect
    rules decide whether two branches can run together (§28.2 extended).
11. **An option ladder that stores the source per field** — card → completion spec → `--help` →
    man → observation → model span, and the version of the source recorded (the tool card already
    does this; the ladder names the order).
12. **An evaluation harness with counterfactual and anchor variants** — exact-valid plan rate,
    execution success, postcondition pass, clarification rate, cost; a query set with altered
    state to check that reuse re-grounds.

Left as research: the ontology alignment to schema.org Action and SosA (optional profile), the
recipe library's distribution format, model-side plan search (ReWOO/ToT class), deferred
capability search with untrusted descriptions, the refinement-type encoding of postconditions, and
the contract of a hosted reference evaluator.

The top risks the pass names, and where each is answered: *schema-valid ≠ value-right* (span
slicing, card validation, no inferred sole fill — §27.4); *unsound reuse* (`PlanKey` + anchor —
item 4); *weak oracle* (multi-witness — item 7); *grounding recall and drift* (alias-first, NIL,
blue-green index — §26.6); *capability surface as attack surface* (declared effects, descriptions
grant nothing, deny sets, consent for non-compensable steps — §19).

## 28. Scheduling, arbitration and jobs

> **In brief** — *Concept:* the scheduler: queues and priority classes, leases over path prefixes, job states and retries, restart adoption, deadlines and scheduled contracts · *Basis:* §16.6–16.7 and the round-8 service research · *Stance:* fair between sessions, strict across classes with aging; never clobber a write set · *Implementation:* a lease table in memory, writes in state.db before a node starts · *Edges:* aging threshold and concurrency defaults are proposals

### 28.1 Two queues, three classes

The daemon runs a **foreground queue** per client session and a **background queue**; every job
carries one of four priority classes: `interactive` (a person is waiting) > `foreground` (an
agent or a saved chain) > `background` (a detached contract) > `maintenance` (index refresh, seed
delta, cache pruning, artifact gc). Scheduling is
weighted fair queuing between sessions inside a class, strict priority across classes with aging
(a maintenance job that waits more than 60 s is promoted once). Concurrency is bounded: one write
lease per path, up to N CPU-bound tool jobs (N = cores − 1), unbounded cheap reads.

### 28.2 Leases

A write-set lease is `(token, fencing_token, resource_keys[], ttl, holder contract, node)` keyed by
canonical `ResourceKey` (`File(DevIno)`, `PendingFile { parent, name_folded }`, `CanonicalPrefix`,
`PkgManager`, `Container`, `DefaultsDomain`) — not by string path. Acquisition is **all-or-nothing
in strict `Ord` order** (`try_acquire_all`) at the contract/stage boundary so nested or parallel
nodes cannot AB-BA deadlock. A lease is an RAII guard renewed while its holder runs; on expiry or
cancellation it is **not** released until the holder's process group is confirmed dead (`SIGKILL` +
reap), and the write gate verifies `fencing_token`. Conflict → the contract is
`queued (blocked by <holder>)` and the daemon segment shows it (§21.7.2). Prefix leases cover
directory operations; the same coordinator serves `mutate` (§24) and contracts.

### 28.3 Job states, retries, cancellation

`queued → running → (ok | failed | uncertain | cancelled | deferred)`. Retries only for the
transport classes (`E_TIMEOUT`, `E_BUSY`, `E_UNAVAILABLE`), with exponential backoff and the
chain's budget; a node with a non-idempotent effect is never retried without an explicit
`idempotency_key`. Cancel is cooperative: a running node is asked to stop, then killed only after
its grace period; the undo of a partially-run node is recorded.

### 28.4 Restart, adoption, deadlines

The daemon writes a job record before starting a node (intent, argv hash, txn id, shim pid); on
restart it adopts shims whose `(pid, start_time)` and control lock match, reads `.status` when a
shim exited during handoff, marks the rest `deferred`, and resumes
chains by re-evaluating the pending nodes' preconditions. A contract with `deadline` is cancelled
at expiry, not half-run. A `schedule` field defers a contract to a time or a condition (`on:
sys.power.source == ac`), which is the cron surface used by saved chains (§27.10).

---


**Round-14 (C87-7, C87-9, C87-31).** Restart adoption is via `codex job-shim` (§18.5): the shim is
the parent of the tool's process group, writes `{pid, start_time, exit_code, signal, ended_at}` to
`jobs/<id>.status`, holds `jobs/<id>.lock` and serves a control socket; the daemon verifies
`(pid, start_time)` and never `waitpid`s a reparented child. Process trees are tracked natively —
transient `systemd --user` cgroup-v2 scopes (`cgroup.procs`, `cpu.stat`, `cgroup.kill`) on Linux,
`kqueue EVFILT_PROC NOTE_TRACK` + `proc_listchildpids` on macOS — so `setsid()`-escaped descendants
are killed and 1 Hz polling is unnecessary. Clocks are explicit: security/deadline expiries use
sleep-inclusive time (`CLOCK_BOOTTIME` Linux, `CLOCK_MONOTONIC` macOS); lease heartbeats and idle
timers use awake time (`CLOCK_MONOTONIC` Linux, `CLOCK_UPTIME_RAW` macOS), with sleep/wake hooks
(`IORegisterForSystemPower` / `login1.PrepareForSleep`) pausing lease expiry during suspend.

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
§30) and `codex-learn` (learned stores, ranking, distillation, evals, §31). `codex-recipe` is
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

## 30. Models and assets: the runtime we own

**In brief** — *Concept:* the engine's models and assets as a first-party runtime: a content-addressed store under the app's cache dirs, manifests that name role, revision, hash, licence and parameters, our own loaders, a memory governor over soft tiers, and grammar-constrained output; no package manager, no Ollama-style daemon, no Python at runtime · *Basis:* round-12 model research (V278–V285), round-15 runtime research (V300–V312), fastembed/Ollama/HF cache prior art · *Stance:* assets are inputs we verify, load and parameterise — fetched, not installed; the store is auditable and disposable · *Implementation:* `codex-models` crate (`AssetStore`, `Manifest`, `ModelRuntime`, `MemoryGovernor`, `ParamRegistry`) · *Edges:* CPU-only hosts; licence terms; download egress; a model that does not fit degrades, never blocks.

### 30.1 Assets are inputs, not packages

A model, tokenizer, grammar, reranker, vector seed or lexicon is an input to the engine, not a
package installed by Homebrew, apt, nix or a Python wheel. The engine downloads the exact files a
manifest names into its own cache directory (macOS `~/Library/Caches/codex/models`, Linux
`~/.cache/codex/models`, honouring `$XDG_CACHE_HOME`), verifies them, and loads them in-process.
There is no external model server to configure, no Python runtime, and no hidden environment for
the user to maintain. This is the fastembed philosophy extended to every role: we are the loader,
the tokenizer caller, the batching policy and the parameter registry — so pooling, prefixes,
normalisation, quantisation, context length, sampling and grammars are ours, recorded and
tunable, not delegated to a provider.

The store is deliberately disposable and rebuildable: every byte is content-addressed and
re-fetchable from its declared source, so `gc` and `remove` are safe, and the store is excluded
from Time Machine like the rest of the cache (§29.2).

### 30.2 The catalogue and the manifest

`codex-models` keeps a small built-in catalogue of *roles*; a role names an asset the engine can
load, not a file the user maintains:

| Role | Kind | Example | Notes |
|---|---|---|---|
| `embed.code` / `embed.text` | ONNX encoder | jina-code int8, bge-small-en-v1.5 | dim, pooling, prefixes, max tokens |
| `rerank.shortlist` | ONNX cross-encoder | jina-turbo, bge-reranker-v2-m3-int8 | shortlist only, never whole corpus |
| `classify.*` | fine-tuned ONNX head | taxonomy classifier | build-time or shipped adapter |
| `llm.parse` | GGUF/ONNX decoder | Qwen3.5-0.8B/2B/4B Q4 | constrained output only |
| `llm.companion` | GGUF/ONNX decoder | same family, larger ctx | user-facing conversational surface |
| `adapter.*` | LoRA | user-trained adapter | offline, eval-gated (§31.6) |
| `grammar.*` / `schema.*` | text | Contract schema | compiled, cached per hash |
| `seed.vectors` | binary | seed embeddings | build artifact, not downloaded |

The manifest is a TOML/JSON document beside each snapshot:

```toml
[asset]
id = "embed.code/jina-v2-base-code/int8@2026-12-01"
role = "embed.code"
family = "jina-embeddings-v2-base-code"
revision = "hf:jinaai/jina-embeddings-v2-base-code@<40-hex>"
quant = "int8"
dims = 768
context = 8192
licence = "Apache-2.0"
[runtime]
engine = "ort"            # ort | llama.cpp | genai
file = "model_quantized.onnx"
opset = 17
[params]
pooling = "mean"
normalise = true
query_prefix = "Instruct: retrieve code\nQuery: "
doc_prefix = ""
max_length = 512
[files]
"model_quantized.onnx" = { sha256 = "…", bytes = 161900000 }
"tokenizer.json" = { sha256 = "…", bytes = 711000 }
[source]
url = "https://huggingface.co/jinaai/jina-embeddings-v2-base-code/resolve/<rev>/"
fetched_at = "2026-12-22T10:00:00Z"
[eval]
dataset = "seed-embed-v1"; ndcg10 = 0.74
```

Every asset has one `AssetId(role, family, revision, quant)`; two assets with different
`(family, revision, quant, params-hash)` are different assets and never share an index (§26.6).
The `params-hash` is part of the **embedding contract** version.

### 30.3 Store layout

```
<CACHE>/codex/models/
  blobs/sha256/<hex>          the bytes, 0444, content-addressed (one copy across snapshots)
  snapshots/<asset-id>/       manifest.toml + symlinks to blobs (HF-style) or small copies
  refs/<role>                  current asset id (flip is a rename; the alias is blue-green)
  assets.db                    sqlite index: id, role, bytes, sha256, licence, added, last_used, pinned
  grammars/<schema-hash>.gbnf  compiled grammars, content-addressed by schema hash
```

The layout borrows the two things that work: HF's `blobs/` + `snapshots/` content addressing and
Ollama's human-readable manifest → digest layers (V305–V307). Downloads land in
`blobs/tmp/<pid>.<rand>.part`, resume by `Range`, verify `sha256` and size, `fsync`, then rename
into `blobs/sha256/<hex>`; a snapshot is a directory of manifest + symlinks; `refs/<role>` points
at the active snapshot. Nothing is written outside the cache, state or a temp dir the user
chooses.

### 30.4 Acquisition and verification

- **Pinned by default.** A manifest names a revision (commit hash), not a branch. An `update`
  fetches a new pinned revision into a new snapshot; it never overwrites the old one.
- **Explicit egress.** No ambient background download. `codex models ensure <role>` (or the
  first-run consent prompt, or an `ensure` step in a contract the user confirmed) is the only
  trigger; size, licence and source are printed before consent; `--offline` forbids all network;
  egress follows the §19 rules (no secrets, no captured collections).
- **Verification before load.** Size and `sha256` of every file are checked on download and again
  on every load (a cheap first/last-MiB check plus full hash when the file's mtime or inode
  changed; full hash by default). A mismatch is `E_MODEL_VERIFY` and the snapshot is quarantined.
- **Licence is a field.** The licence and NOTICE file are stored in the snapshot and shown on
  first use; an asset whose licence forbids the requested use (e.g. a non-commercial reranker in
  a company context) is refused by policy, not silently avoided.
- **Mirrors and hosts.** A manifest names one canonical URL and may name mirrors; the fetcher
  tries them in order over HTTPS, with no custom headers carrying secrets.

### 30.5 Runtimes: what loads what

One abstraction, two engines behind it (`ModelRuntime` in `codex-models`; D140):

- **`ort` (ONNX Runtime 2.0 RC, pinned exact version)** for embedders, rerankers and
  classifiers: CPU execution provider by default, optional CoreML/DirectML/CUDA EP, deterministic
  threading (`intra_op` ≤ tier budget), fixed sequence length padding class, batched encode.
  ONNX files are loaded with custom ops disabled and a bounded metadata reader.
- **llama.cpp bindings (GGUF)** for decoders: one process, one model loaded at a time per
  process; sampling parameters pinned by the caller (`temperature 0` for parsing, seed, max
  tokens); optional **LLGuidance or GBNF grammar** compiled from the Contract JSON Schema (V302).
  ONNX Runtime GenAI is a secondary backend behind the same trait (its `SetGuidance` also
  constrains with JSON Schema; V301). `mistral.rs` is evaluated as a fallback engine, not a
  requirement (V303).
- **Constrained structured output is the default for anything the engine parses**: the caller
  passes a JSON Schema; the runtime compiles it to a grammar (cached by schema hash), decodes
  with the grammar, then the engine validates semantically (types, ranges, enums, ID
  existence) and applies a deterministic repair ladder (one **field-scoped** re-ask maximum, never a blind or free-form
  retry loop; v3.0: deterministic repair → field-scoped re-ask → deterministic fallback). The system prompt describes the schema too; grammars constrain structure, not
  meaning (V300).
- **The schema is bounded by construction (v3.0, D141)**: no recursion, `objects ≤ 2`,
  `candidates ≤ 2`, `maxLength` on every string, `minLength: 1` on required strings, compact
  serialisation, and a `max_tokens` above the grammar's worst-case document. Measured: with that
  bound, Qwen3.5-0.8B decodes 200/200 schema-valid ∧ non-empty with 0 truncation at 1.3–1.7 s/prompt,
  where the unbounded frame truncated in 89 % of prompts — `finish_reason = length` is a design error,
  not a model property. The grammar tax is a **sampler** cost: +4.5 / +2.3 / +5.3 ms/token for
  0.8B / 2B / 4B at 600 rules and a 248k vocabulary (NFR71). JSON-Schema → GBNF is lossy on six
  keywords (number ranges, `pattern` + length, `patternProperties`, `uniqueItems`, `if`/`then`,
  closed-by-default `additionalProperties`): lint the schema before compiling it.
- **No free-form shell.** The LLM's tool calls are typed `Contract` fragments; only §27
  resolution turns them into argv. A model may emit a JSON `IntentFrame`/`Contract<Skeleton>`,
  never a shell string.

**v3.6 — the engine pair is pinned, and it is a measured pair (D189; `2-R33`).** The decoder
runtime is **`llama-cpp-2 =0.1.161`** (features `common`, `metal`, `llguidance`; `+openmp` only
on a Linux host whose toolchain has OpenMP) with **`llguidance 1.11.0` / `toktrie 1.11.0`**, using
the crate's own LLGuidance sampler (`LlamaSampler::llguidance_tok_env` / `From<Matcher>`): one
`TokEnv` and one `ParserFactory` per loaded model, one `Matcher` per request, chained before
greedy. The grammar asset is the **JSON Schema itself**, compiled per turn and cached by
`schema_hash`; `maxLength` and `pattern` are grammar-enforced (maxLength 7000 exactly; pattern
15/15), which closes the two GBNF gaps of V302–V303, and the semantic validator stays as defence.
Measured on 2B Q4_K_M / Metal: compile **0.27 ms** fixed card / **0.68 ms** 50-card host schema
(GBNF 5.4–8.1 ms); sampler tax **+0.7–1.3 ms/token** over plain greedy, where GBNF in the same
crate build is **+20 ms/token** (the +2.3 ms/token figure of NFR71 was Homebrew `llama-server`
1.2.0 and does not carry over — errata in Annex T.11); tokenizer parity 0 byte mismatches over all
248,320 tokens, 5/5 EOG ids, 58/58 tricky strings; quality **byte-identical to GBNF 40/40** and
39/40 to the incumbent server run; binary **+3.23 MiB** (13.30 vs 10.07 MiB), build +8.6 s, cold
load 0.43–0.46 s, one-time factory ≈0.55 s. **GBNF remains only as a fallback.** Rejected on
measurement: `mistral.rs` 0.8.1 (its GGUF architecture enum has no `qwen35`; the pinned crate's
Metal build fails on this host and the CPU build fails to resolve) — the earlier "evaluated as a
fallback" sentence is withdrawn; `candle` (a tensor framework — we would own the serving stack);
`mlx-rs`/MLX (Apple-only, Python runtime); `ort` (embeddings/rerank only); `outlines-core` 0.2.14
(recorded fallback, never needed — the tokenizer gate passed). `llama-cpp-4` stays the escape
hatch. A contradictory schema compiles without error, so schema sanity stays a manifest-time
validation rule.

### 30.6 The memory governor and soft tiers

The governor is the only component that loads or unloads a model. Before a load it estimates
`weights_bytes + runtime_arena + kv_cache(ctx, layers, heads, bytes_per_elem) + tokenizer` and
compares it with the tier's **soft** working-set target (§26.8, Annex I.6): `slim` 400–700 MB,
`standard` 2.0–2.5 GB, `max` 4–5 GB. Crossing a target is not an error: the governor chooses the
next lower degrade step (reranker off → LLM to 0.8B → LLM off → embedder only; **v3.0 measured**, for `max`: reranker off → EmbeddingGemma-2 to the small int8 embedder → LLM to 2B → LLM off, because 4B@8K + EmbeddingGemma-2 + reranker = 7.07 GB), marks the session
`model.degraded { reason, tier, would_need_bytes }`, and the caller continues on lexicons,
grammar and fuzzy recall. Falling below 90 % of the target for 60 s re-loads in reverse order.

- **Estimates are measured, not guessed**: each asset's manifest carries `rss_warm_mb` from the
  build; `status` reports `target_mb`, `resident_mb` (sampled from `smaps_rollup` on Linux / `ri_resident_size` on macOS — **not** `phys_footprint`, which overstated the 0.8B process 5.9× in the R-IMPL-1 measurement: 1,532 vs 260 MiB),
  `degraded`, `loaded[]`.
- **Idle unload**: a 5-minute idle timer per component unloads the LLM first, then the reranker;
  the embedder stays while a session is open. Reload latency (cold 3–11 s) is the price and is
  reported as `model.loading`.
- **Memory tiers are soft** because machines share memory with everything else: the daemon never
  argues with the OS. If the OS swaps, degradation goes one step further; nothing is ever OOM-
  killed for a model.
- **`max` may become default** (D134): the tier is a setting; a machine that can carry the local
  LLM and whose NL fidelity measurably improves may run `max` as default without a spec change.

### 30.7 Parameterization: we own the knobs

Every role has named presets in the parameter registry; user overrides live under
`[models.<role>]` in `config.toml`. The knobs are explicit and recorded in the embedding
contract: `pooling`, `normalise`, `query_prefix`/`doc_prefix`/`instruction`, `max_length`,
`batch`, `truncation`, `distance`, `dims` (MRL slice where supported), `quant`, `ctx`,
`kv_cache`, sampler (`temperature`, `top_p`, `seed`, `repeat_penalty`), grammar and max tokens.
Changing any of them mints a new contract version; indexes are namespaced by the contract
(§26.6) and swapped blue-green (D14): build the shadow, backfill, shadow-evaluate, flip
`refs/<role>`, keep the old snapshot N-1 for rollback. A tier switch therefore never re-embeds
silently: it asks, or uses the existing namespace.

**v3.6 — the runtime profile, measured (D190; `2-R37`).** The knob values are a pinned profile, and
two of them are load-bearing:

| Knob | Value | Measured |
|---|---|---|
| features | `common, metal, llguidance`; `+openmp` on Linux only | `sampler` is an empty feature (no-op); `openmp` is inert on macOS (0 B, no `libomp`, 147 vs 158 tok/s); `dynamic-backends` fails to build (deps hard-link before `deps/` exists; `install_name_tool` rpath failure) |
| `n_ctx` | **8192** extraction, **4096** runtime | 4096 saves 47 MiB, latency flat; extraction prompts reach ~3,300 tokens + ~600 generated |
| `n_threads` | **4** | Metal is GPU-bound (2/6/8 identical); CPU-only 4 = 6 (157.7 tok/s), 8 −4.5 %, 2 −38 % |
| `n_batch` / `n_ubatch` | **4096** / default (512) | totals flat 5.35–5.55 s for batch 128–1024; `ubatch 4096` is +5.6 % and +162 MiB |
| flash attention | **auto** (== on) | off is identical on 20/20 docs and +2.4 % slower |
| KV type | **f16** | `q8_0` keeps recall but changes 3/20 docs and adds an invented name (13.7 vs 13.5 %) for −43 MiB; `q4_0` is rejected: 2/20 docs identical, invented **31.0 % vs 13.5 %** |
| mmap / mlock | **on / off** | mmap off: load 696 vs 345 ms, RSS +815 MiB; mlock: load +23 %, no RSS gain |
| `n_gpu_layers` | 99 (0 on a CPU-only host) | `2-R27` |
| contexts | **one `LlamaContext` per process, reused** | context creation costs 56–73 ms; state restore 2–6 ms |

**Prefix/KV state reuse is mandatory on the runtime path.** `kv_cache_seq_rm` — the cheap trim —
**fails on the Qwen3.5 hybrid** (`Couldn't remove partial sequence`). The working path is the
sequence state: decode the card prefix once, `state_seq_get` it (43.8 MB for a 1,915-token
prefix), and `state_seq_set` into the one long-lived context before the suffix (persist with
`state_seq_save_file` / `state_seq_load_file`; the key is the prefix hash + KV type + `n_ctx`). A
runtime turn drops from **5.68 s to 1.51 s (−73 %)**, the prefill from **4.28 s to 0.09 s**, and
the six measured outputs are **byte-identical** to the cold run. A runtime path that re-prefills
the card prefix on every turn is a defect (NFR82). Never-enabled knobs: `dynamic-backends`,
`dynamic-link`, `sampler`, `vulkan`, `mkl`, `opencl`, `cuda`, `rocm`, `mtmd`. D188's "broad build
by default" is superseded: the build is the pinned set above. The Linux-host `openmp` value is
still to be measured on a host that has an OpenMP runtime.

### 30.8 Lifecycle verbs

`codex models status | ls | ensure <role> | verify <id> | update <role> | upgrade | gc | remove
<id> | export <id> | import <archive>`. `gc` removes snapshots not referenced by `refs/` and not
pinned and older than the last N-1 per role; `remove` refuses a pinned or active asset; `export`
writes a manifest + blobs archive (for an offline machine or a repo artifact); `import` verifies
and registers. Scheduled housekeeping is a §28 `maintenance` job (monthly gc, daily size
report), and `eng.metrics.models` exposes `total_bytes`, `tier`, `resident_mb`,
`degraded_count`.

### 30.9 The local LLM's roles

A local model is optional at every call site (the grammar/lexical path must stand without it).
Where it is used, the input and output are typed:

1. **NL → `IntentFrame` / `Contract<Skeleton>`** (§15, §27): the sentence and the slot list are
   given; the model returns a schema-valid frame with spans into the sentence (R206–R212); the
   resolver does slot grounding, the model never invents a value.
2. **Slot filling / clarification**: when resolution has several candidates, the model may rank
   or phrase the question from typed candidates; the chosen value still comes from the resolver.
3. **Card and description drafting** (build-time or a low-priority background job): man/help
   text → structured fields with schema + validator; never used raw in an argv path.
4. **Companionship**: a `llm.companion` role for the TUI's conversational surface — explain a
   cell, describe a diff, draft a contract in words, answer "why did this change?". It reads the
   same typed graph through read-only tools and produces text; any command it proposes is still
   a `Contract<Skeleton>` that passes §27 resolution and confirmation.
5. **Output interpretation**: turning structured tool output into summaries (never into facts
   the engine treats as verified without a witness).
6. **Documentation → program spec** (v3.1, §32.7): man page or help text → `ProgramSpec`
   fields under a bounded grammar; every name validated against the source text; values are never
   taken from the model.

Every call records `{asset_id, params_hash, grammar_hash, prompt_digest, prompt_tokens,
completion_tokens, seed, latency}` in the journal; `temperature > 0` is never used for a change
that reaches the write gate.

### 30.10 Safety of model files and model outputs

Model files are untrusted bytes: only ONNX and GGUF are accepted (no pickle, no Python, no
custom operators unless an allowlisted op is declared), metadata parsing is bounded, and the
loader runs with a file-size cap and a no-exec mapping. Downloads are HTTPS with pinned hosts
from the manifest; a source that cannot serve TLS is refused. Model output is untrusted text:
it is constrained by the grammar, validated by the engine, sanitised for display (§19.1) and
can never write a preference or a learned entry without the §31 gate. A model that fails its
eval gate is a `model.failed` event, never a silent downgrade of correctness.

### 30.11 Rust blueprint

```rust
// codex-models
pub struct AssetId { role: Role, family: String, revision: String, quant: Quant, params_hash: Hash }
pub struct Manifest { id: AssetId, files: Vec<FileRef>, licence: String, runtime: RuntimeSpec, params: Params, eval: Option<EvalRow> }
pub struct AssetStore { cache: PathBuf, index: AssetIndex, verifier: Verifier }
pub trait ModelRuntime: Send + Sync {
    fn load(&self, m: &Manifest, budget: &MemoryBudget) -> Result<LoadedModel, ModelError>;
    fn embed(&self, m: &LoadedModel, batch: &[Chunk]) -> Result<Vec<Vec<f32>>, ModelError>;
    fn rerank(&self, m: &LoadedModel, q: &str, docs: &[&str]) -> Result<Vec<f32>, ModelError>;
    fn generate(&self, m: &LoadedModel, req: &GenRequest, grammar: Option<&Grammar>) -> Result<GenResponse, ModelError>;
}
pub struct MemoryGovernor { tier: Tier, loaded: Vec<LoadedModel>, metrics: Arc<Metrics> }
pub struct ParamRegistry { presets: BTreeMap<Role, Params>, overrides: ConfigMap }
```

### 30.12 Non-goals

Not a package manager (no dependency resolution, no system installs); not a model hub (no
publishing, no sharing); not a training engine (training is offline and out of the engine, §31.6);
not a provider router (the engine is local-first; a user may still point a separate client at a
hosted API, but the engine's own path has no external provider dependency).

---

## 31. Learning: how the system gets better with use

**In brief** — *Concept:* the platform learns from use — from the user and the agent — through four scoped, inspectable stores: preferences, cases, procedural recipes and calibrated statistics; the journal is the evidence, the stores are the distilled conclusions, and everything can be shown, exported, deleted or switched off · *Basis:* round-15 research (V308–V313), §22 journal, §26–§28; the owner's directive that machine learning is a core function, not an add-on · *Stance:* learn locally, learn explainably, learn reversibly; no hidden parameter change; no cloud model trained on the user's data · *Implementation:* `codex-learn` crate; stores in `state.db` + tantivy; distillation and evals on the idle CPU budget · *Edges:* poisoning, drift, deletion propagation, scope leakage; the eval set does not exist yet (a research task, §20-implementation).

### 31.1 What learning is allowed to be

Learning in codex-engine is a **memory of decisions and outcomes**, not a silent reweighting of
the model's weights. Three kinds, in increasing weight: (1) *recording* (the journal already
records every step); (2) *distillation* into reviewable artifacts (preferences, cases, recipes,
calibrated statistics); (3) *parametric adaptation* (a small LoRA adapter, offline, opt-in,
eval-gated). The first two are always on unless the user turns `learn` off; the third is an
explicit choice. The engine never uploads, never trains a shared model on one user's data, and
never changes a ranking without a versioned artifact that can be compared and rolled back.

The system learns *to resolve, select, compose and explain* — not to invent facts. A learned
item is a suggestion with provenance and confidence, subject to the same resolvers, validators
and write gate as any other suggestion.

### 31.2 Signals

Signals are small typed events, extracted by a deriver from the journal and from direct commands,
never stored raw without scope:

| Signal | Source | Meaning | Example use |
|---|---|---|---|
| `accepted` | contract result / user confirm | the proposed choice was taken | ranker positive |
| `overridden` | user picks another candidate | preference between two candidates | alias / default learning |
| `edited` | user edits a patch before apply | card or field refinement | card construction |
| `undone` | `txn~undo`/rollback within 24 h | negative outcome | recipe deprecation |
| `failed` / `failed_repair` | postcondition, `uncertain`, repair | outcome quality | case retrieval weights |
| `clarified` | user answers `ask` | slot preference | default / phrasing |
| `repeated` | the same chain runs again within a short window | habit / routine | recipe promotion |
| `explicit` | `codex learn` pin/teach/forget | strong label | direct preference |

Rules: a signal is attributed to a scope (`user`, `project`, `machine`, `session`) and is
redacted before storage; a signal from an untrusted tool output is never a label by itself
(§31.9); an explicit `undone` dominates an implicit `accepted` for the same transaction.

### 31.3 The four learned stores

All four live under `<state>/codex/learn/` in a sqlite database (`learn.db`) with a tantivy
sidecar for text; every row is `{id, scope, subject, value, confidence, provenance,
created_at, last_used_at, uses, expires_at, superseded_by}`. They are versioned artifacts: a
schema version and a compaction id stamp every row, so rollback is a restore.

1. **Preferences** (`pref`): defaults, aliases, option rankings, style/tone, confirmation habits,
   never-ask list, per-root overrides. Keyed by subject (`slot:editor`, `domain:dev.lang.rust`,
   `root:/Users/x/proj`, `kind:clarify`). Read by §14 (slot defaults/aliases), §15 (clarification
   policy), §16 (risk/cost), §27 (defaults, saved chains).
2. **Cases** (`case`): `{situation_hash, features, action, outcome, witness, context_signature,
   ttl}` — one episode or a repaired failure. Retrieved by the same hybrid recall pipeline
   (§26) with feature-aware rerank; a case is evidence, never a rule.
3. **Recipes** (`recipe`): a distilled, parameterised chain or fragment — preconditions,
   steps (as `Contract` fragments), postconditions, exceptions, provenance (which cases/txns
   produced it), success/failure counts, a Skill-like activation/execution/termination
   signature (V308–V309). Recipes are suggested in §27, never auto-executed; a recipe with a
   failed witness is demoted.
4. **Statistics** (`stat`): calibrated probabilities and durations — per-resolver p50/p99,
   rerank weights per kind, plan cost coefficients, per-tool success rates, admission thresholds,
   calibration curves. These are the numeric parameters the scheduler and recall consult;
   they are fitted offline and eval-gated.

The **journal** remains the raw evidence and is not a learned store; a compaction job distils
cases/recipes/stats from it, respects retention, and writes receipts for what it derived.

### 31.4 Case-based and procedural learning

- **Case extraction** runs on idle CPU over recent sessions: a transaction that succeeded with a
  non-obvious slot resolution, a repair that recovered a failed node, a user override, or a
  clarification answer becomes a candidate case with a feature vector (intent kind, slots,
  toolchain id, root kind, error class, time bucket) and an outcome label. Deduplication by
  feature hash + semantic similarity (cosine > 0.9) merges restatements; contradiction is
  resolved by recency + confidence and the older row is marked `superseded` (not deleted).
- **Recipe distillation** turns a cluster of successful similar contracts into a parameterised
  fragment (like Memp's step/script levels, ReMe's refine/forget, Skill-Pro's activation/
  termination signature; V308–V309). A recipe is promoted only when it has ≥ 3 independent
  successes, ≥ 90 % postcondition pass and a replay on the current graph; failures demote it,
  and a recipe with a `NonCompensable` step is never promoted without an explicit user pin.
- **Retrieval** is the §26 pipeline restricted to the learned store, with features mixed into
  the rerank; a case or recipe that is retrieved is shown with its provenance and a one-click
  "not this" (negative signal).
- **Never a free hand**: a recipe fills slots and proposes a `Contract<Skeleton>`; the resolver,
  the confirmation and the write gate still decide.

### 31.5 Learned ranking, selection and calibration

Ranking preferences are a **contextual bandit** over the candidate set (V310): the arm is the
candidate (or ranker weight vector), the context is the feature vector, the reward is derived
from the signal table (accept +1, edit +0.5, override −0.5, undo −1), and exploration is an
ε-greedy/Thompson schedule bounded by the eval gate. Concretely the learned parameters feed:

- §14.4 the slot resolver's candidate order (a learned re-rank on top of the deterministic
  evidence tiers — evidence never disappears, it is re-ordered);
- §25.6/§26.4 the recall fusion weights per kind and the isotonic calibration curve
  (`p_relevant`);
- §27.4 the chain/slot candidate order and recipe suggestion;
- §28.1 the admission thresholds from observed duration distributions.

Scores stay calibrated: `p_relevant` is fitted on held-out pairs; a band is shown only when it
passes coverage/accuracy checks; a model with a worse Brier score than the deterministic baseline
is not adopted.

### 31.6 Parametric adaptation (LoRA) — optional, offline, opt-in

A user who wants the model to internalise their vocabulary, card conventions or language can
train a small LoRA adapter offline (Qwen3.5-0.8B/2B, r ≤ 16, 20–100 MB; the round-12
measurements: ≈ 4–45 min on Apple Silicon, 3 GB peak, 20–30 MB adapters — UNVERIFIED for our
task; V278–V285). Constraints: only with explicit opt-in and a written data scope; trained from
the same redacted cases (never secrets); the adapter is an asset under §30 with its own
manifest, `params_hash` and **deletion lineage**; it is loaded only on top of its base asset and
never merged in place; an eval gate (the same held-out set, plus a counterfactual replay) must
show a gain and no regression, or it is not adopted; the base manifest and the adapter version
are recorded in the journal for every call. Parametric adaptation is a tier-`max` feature by
budget; `slim` and `standard` rely on the stores only.

### 31.7 Where learning hooks into the architecture

| Chapter | What it reads | What it writes / learns |
|---|---|---|
| §9 coherence | epochs, commit hashes | case outcome labels; invalidation on graph change |
| §14 grounding | candidate sets, overrides | alias/default preferences; slot ranker features |
| §15 intent | clarification answers | clarification policy; phrasing preferences |
| §16 contracts | costs, failures, repairs | cost/duration statistics; recipe fragments |
| §22 journal | the raw events | the only source of signals (after redaction) |
| §25–§26 recall | clicks/accepts, rerank outcomes | fusion weights, calibration curves, case retrieval |
| §27 chains | saved chains, repairs, runs | recipes, PlanKey hit/miss statistics |
| §28 scheduling | queue/lease waits, durations | admission thresholds, duration models |
| §30 models | asset params, eval rows | model/adapter selection, prompt presets |

Every learned artifact is exposed as a cell (`learn.<scope>.<kind>`, read-only for agents unless
granted) and an MCP read; writes are only through the engine's learner, never a direct
`mutate` of a learned file.

### 31.8 Governance: consent, inspection, export, deletion

- **Consent** is per store and per scope, asked once with a plain description; `learn.off`
  disables all derivation (existing stores remain readable until deleted). The default for
  `case`, `recipe`, `stat` is on for the user's own scope; cross-project or cross-user sharing
  is off (NFR67).
- **Inspection**: `codex learn show <scope> | cases | recipes | stats | why <cell>` prints the
  provenance, the confidence, the signals and the last uses; the TUI has the same view
  (§21). An agent may read its own scope only.
- **Export/import** is JSONL with the schema version and IDs; an import is dry-run first and
  never merges silently.
- **Deletion** (§31: D138, NFR68): `codex learn forget <scope|item>` writes a tombstone, removes
  or salts the row, recomputes features/embeddings that carried it, drops derived cases/recipes
  whose lineage includes it, invalidates shadow evals and adapters trained on it, and records a
  deletion receipt. Because derived artifacts carry lineage (a `derived_from[]`), the
  propagation is mechanical, and a nightly audit verifies that no live artifact still references
  a tombstone id. Deletion of an adapter deletes its files and its manifest; deletion of a
  trained vector set re-embeds the affected namespace.
- **Retention**: per-store TTL defaults (cases 180 d, preferences until superseded, statistics
  90 d rolling, recipes until demoted), configurable; an expiry is a soft forget (tombstone +
  gc) and is recorded. The user sees every receipt.

### 31.9 Poisoning, drift and evaluation gates

- **Untrusted input never writes learning directly.** A tool output, a web page, a repo README or
  a model completion is evidence only through a case with a witness; a preference requires an
  explicit user action or corroboration from ≥ 2 independent signals (e.g. the same override in
  two scopes/sessions). Prompt injection that reaches the companion LLM cannot create a
  preference: the write path is `codex-learn`, which accepts only typed signals with a source
  and a scope, never free text from a model.
- **Drift**: every learned store carries a graph/asset/toolchain fingerprint; a change in any of
  them marks dependent rows `stale` and re-grounds rather than trusting them; a recipe that
  fails twice in a row on the current epoch is demoted.
- **Eval gates**: a learned change (ranking weights, calibration curve, recipe promotion,
  adapter) is evaluated on the frozen set and a counterfactual replay (the same query with the
  learned artifact on/off) before adoption; shadow mode reports, never applies, for one
  session; a regression beyond a set threshold rolls the artifact back (the previous version is
  kept). Metrics are themselves `stat` rows and visible in `eng.metrics.learn`.
- **No silent promotion**: a learned artifact is a versioned row with a `promote` verb and a
  receipt (who/what/why), visible in the TUI and `codex learn log`.

### 31.10 Budgets and storage

`learn.db` (sqlite) is capped per user (NFR69, default 150 MB); cases/recipes are compressed
and deduplicated by feature hash; distillation runs only on the idle CPU budget (nice/IO
schedule, §28.1 `maintenance`) and never on a path the user waits for. `eng.metrics.learn`
reports store bytes per kind, distillation time, hit rate of cases/recipes, acceptance delta and
the eval last-run. A store over its cap drops lowest-salience rows first (TTL, uses, confidence),
with a receipt.

### 31.11 Rust blueprint

```rust
// codex-learn
pub enum Signal { Accepted { txn: TxnId, choice: Choice }, Overridden { .. }, Edited { .. },
                  Undone { .. }, Failed { .. }, Clarified { .. }, Repeated { .. }, Explicit { .. } }
pub struct LearnedRow { id: Ulid, scope: Scope, subject: String, value: Value, confidence: f32,
                        provenance: Vec<Provenance>, derived_from: Vec<Ulid>, expires_at: Option<Time> }
pub trait Store { fn put(&self, row: LearnedRow) -> Result<(), LearnError>;
                  fn retract(&self, id: Ulid, reason: RetractReason) -> Result<Receipt, LearnError>;
                  fn query(&self, q: &CaseQuery) -> Result<Vec<LearnedRow>, LearnError>; }
pub struct Distiller { cases: CaseStore, recipes: RecipeStore, stats: StatStore, budget: IdleBudget }
pub struct Bandit { arms: Vec<ArmId>, alpha: Vec<f32>, beta: Vec<f32> }
pub struct EvalGate { dataset: DatasetId, thresholds: Thresholds }
pub struct AdapterRegistry { base: AssetId, adapters: Vec<Manifest> }
```

### 31.12 Non-goals

No cloud training, no cross-user learning, no hidden re-ranking, no fine-tuning without consent,
no model that rewrites its own prompt silently, no learning from secrets or from untrusted
output without a witness. The user remains the author of their machine.



---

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
| **Subcommands** | `subcommands[]` — recursive `ProgramSpec` nodes (§32.6) |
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
subcommands only on a TTY is recorded as `subcommands: unknown` rather than guessed.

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

# Annexes

*A–T: glossary · requirements · milestones · decisions · questions · traceability · verification · budgets · testing · status · `sys` taxonomy · round-14 review record · round-15 record · round-16 implementation research · round-17 program surface · round-18 model floor · round-19 150-program measurement · round-20 language reference · rounds 18–22 fold*

**What this part answers.** the ledger: every term, requirement, milestone, decision, open question, traceability link, verification that changed a fact, budget, test strategy and the document's own status — the constraints and references kept out of the main parts so that each part stays self-contained.

**Boundary.** The annexes are cited by letter (Annex A, Annex E) and their sections as §A.1, §E.3.

**Commentary.** Annex E and Annex F are the first place a reviewer should look: decisions D1–D133 and open questions Q1–Q94, each with its reason and its reversal condition.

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


## Annex C — Non-functional requirements

> **In brief** — *Concept:* the non-functional requirements in prose: the qualities the system must have beyond function · *Basis:* probes from the research annexes; the numeric budgets live in §I · *Stance:* each NFR is measurable and cites the bench that would show it · *Implementation:* NFR1–NFR64, the newest from the grounding, plane, motion and contract rounds · *Edges:* this chapter has not been reviewed; its numbers are inherited from host measurements

Budgets are stated with the point at which they are measured, because a latency number without a
measurement point is decoration.

| ID | Requirement | Target | Measured at |
|---|---|---|---|
| NFR1 | Cold start | daemon: skeleton answering `resolve env.PATH` in ≤ 80 ms p50 · CLI one-shot `get env.PATH` ≤ 25 ms wall | process start → first response |
| NFR2 | Read latency | cached `@value` ≤ 1 ms p50 · first parse of a 50-line config ≤ 5 ms | inside daemon, after warm-up |
| NFR3 | Write latency | plan+validate ≤ 5 ms p99 · synchronous `committed` ≤ 50 ms p50 / ≤ 250 ms p99 · `accepted` ack ≤ 5 ms | ack = tool reply; commit = rename complete |
| NFR4 | Offline | every feature works with no network except explicit opt-ins: description fetch (D9), `ensure` installs (§15.4), `net.addr.public`/`net.probe` (§14.7), catalogue refresh (§13.9), model download (§29.2), `self-update` (§18.5) — all off by default in a sandboxed config | air-gapped run of the test suite |
| NFR5 | Footprint at idle | private RSS ≤ 60 MB (index pages mapped, not resident); no model session held when idle > 30 s | 5 min after last query |
| NFR6 | Disk | model ≤ 200 MB (jina code q ≈ 162 MB, V22); reranker optional and separate (≥ 1.1 GB); index ≤ 400 MB at 300k nodes (1-bit-only lite ≤ 165 MB; int8 rescore opt-in) | `du` of the cache dir |
| NFR7 | Privacy | no config value, env value or path leaves the machine unless the user enables the description fetch; secrets never enter the index, the audit log or a preview (V56, §19.5) | grep of index/audit artefacts for planted secrets |
| NFR8 | Portability | macOS arm64/x86_64, Linux x86_64/aarch64; one self-contained binary per platform linking only OS base libraries (macOS dynamic system libs are unavoidable; mirror `dlopen`-free builds where possible, replace `libudev` with pure-Rust netlink); optional `codex-elevated` helper; no Python/JVM/Node at runtime | CI matrix |
| NFR9 | Distribution | single binary; subcommands `daemon`, `mcp`, `tui`; no config file required to start | fresh-machine run |
| NFR10 | Safety | no write that corrupts a file, no write we could not parse, no blind overwrite, refusal instead of guessing | property tests P1–P5 (§J) |
| NFR11 | Bounded work | every enumeration has a depth and entry cap (default depth 6, 5,000 entries per directory) and reports truncation; no unbounded recursive scan of `$HOME` | code review + a synthetic 1M-entry tree |
| NFR12 | Determinism | same query + same epoch → same answer bytes; wildcard fan-out ordered by path; recall ordered by fused rank then path | repeat-run equality test |
| NFR13 | Endpoint-side composition (C5) | a value op over a 100k-item set costs no per-item round trip: filter/sort/take on 100k rows at the endpoint ≤ 100 ms p50, after one stream; pages of 500 | endpoint bench against a 100k listing |
| NFR14 | Lite model (C14) | `lite` tier RSS ≤ 300 MB and disk ≤ 300 MB; `full` tier is uncapped by policy but must still load lazily | RSS after first query, per tier |
| NFR15 | Session isolation (C4) | a session of uid A cannot read, list, recall or mutate any path of uid B: 0 leaks over the adversarial suite | test: two uids, planted file in B's home |
| NFR16 | Supported configurations | the matrix of §I.4 is what CI runs; a configuration not in the matrix is "works if it works", not supported | CI matrix |
| NFR17 | Workspace responsiveness (C18, C22) | input → echo ≤ 16 ms p95 while a host pane streams; full redraw of 200×50 ≤ 4 ms; idle: no frame loop, ≤ 1% CPU, tick wakes only | test rig with a synthetic 60 Hz pty producer | 
| NFR18 | Host pane overhead (C17) | keystroke → child write ≤ 2 ms p95; pty parse + render ≤ 8 ms p95 per frame; startup overhead over running the tool in a bare terminal ≤ 150 ms; emulator model ≤ 4 MB per pane at 2,000 lines of scrollback | bench, 80×24 and 200×50 panes |
| NFR19 | Bar budget (C20) | a bar refresh ≤ 2 ms p95 amortised, no segment blocks the UI thread > 50 ms; every segment's worst-case cost stated in its registry entry | bench at 1 s tick with the default segments, 10k-file repo |
| NFR20 | Find modal (C21) | keystroke → first results ≤ 30 ms p95 over 300k index entries; no typing stall on a cold index (results stream per section) | bench with the 300k fixture |
| NFR21 | Colour fidelity (C22) | every screen is usable with 16 colours (meaning never carried by colour alone); truecolor → 256 → 16 degradation is automatic | golden tests at the three depths |
| NFR22 | Restore after handover (C17) | the terminal is left in a valid state after any exit path: normal exit, child killed, our process panicked, our process received SIGTERM | scripted kill at each stage, then `stty sane` check and a fresh TUI start |
| NFR23 | Journal append (C24) | step → memory ≤ 200 µs p95; batch flush ≤ 250 ms after a step; no fsync on the interactive path except at commit and close | bench with a 1 kHz step generator |
| NFR24 | Journal crash (C25) | at most the last batch (≤ 250 ms of non-commit steps) lost; the readable prefix is always valid JSONL; recovery is deterministic | SIGKILL at random points; `session check` reports one truncation |
| NFR25 | Journal query (C26) | card read ≤ 1 ms per file; 10k cards filtered ≤ 100 ms warm; a 1k-step session loads ≤ 90 ms | fixture of 10k sessions |
| NFR26 | Journal size (C25) | card ≤ 8 KiB fixed; a 1k-step session ≤ 1 MB of JSONL typical | size of the fixture sessions |
| NFR27 | Metric sampling (C32) | ≤ 1% CPU at 1 Hz for the default set; zero samples when no widget or segment reads the series | idle vs widget-open measurement |
| NFR28 | Bars after C28 | bar redraw with the new segments stays ≤ 2 ms p95 amortised (extends NFR19) | bench with the default layout |
| NFR29 | Session memory (C24) | a closed session is evicted by LRU; working set capped at 200 MB by default | 10 sessions loaded, then a new query |
| NFR30 | Depth compositing (C33) | with a scrim and gradients on, a 200×60 truecolour frame stays ≤ 4 ms p95; gradient ramps recomputed on resize/theme change, not per frame | frame-time bench, full screen |
| NFR31 | Pointer (C36) | hit-test ≤ 50 µs over the hit list; a click's focus change is visible in the next frame; never enables `?1003h` any-motion reporting | input bench + escape-sequence capture |
| NFR32 | Fonts (C39) | embedded font payload ≤ 16 MB compressed; no font bytes are written unless `fonts install` runs; tier resolution ≤ 5 ms at startup | binary size check; strace-style write audit |
| NFR33 | Theme query (C36, C40) | the OSC 4/10/11 probe is non-blocking with a ≤ 150 ms fence, skipped on a non-TTY; the UI never waits on it to draw | startup trace on kitty/iTerm2/tmux/Terminal.app |
| NFR34 | Plane view (C46) | opening the view with 200 variables ≤ 50 ms; resolving one variable's chain ≤ 1 ms; a staged edit reflected in the tree in the next frame | bench on a 200-var environment |
| NFR35 | Env discovery (C47) | card lookup ≤ 20 ms warm; no `strings` scan or man parse at startup; a `strings` scan is capped (default 32 MB) and opt-in | cold-start trace; card index benchmark |
| NFR36 | Env secrets (C44) | no secret value appears in the session journal, the audit log, the echo or any log line; reveal ≤ 10 s | grep of a session that used a secret; audit inspection |
| NFR37 | Env writes (C45) | `launchctl` is called only after explicit consent; no write ever targets `/etc`; a failed write leaves the previous value and says so | audit log review; fault injection |
| NFR38 | Intent planning (C50) | `intent.plan` for ≤ 10k enumerated items, without any model call, ≤ 500 ms p95; the model, if used, only parses text | bench on a 10k-file fixture |
| NFR39 | Intent evidence (C50e) | an agent-visible enumeration is ≤ 20 items and ≤ 4 KB by default, pageable via `intent.<id>.items`; no file contents in evidence | token count of a plan response |
| NFR40 | Intent verification (C50d) | count/predicate checks over the enumerated set ≤ 100 ms; a failing postcondition stops the DAG before the next step | bench with 10k items |
| NFR41 | Capability probe (C50c) | `command -v` + `--version` + `man -w` per candidate ≤ 100 ms; an on-demand runner is budgeted ≤ 2 s cold, else install | probe timing; runner measurement |
| NFR42 | Intent consent (C50d) | no `ensure` install and no destructive step without confirmation (a human or an agent grant); `stale` plans never run | audit log; fault injection |
| NFR43 | Toolchain (C51) | id resolution ≤ 5 ms; capability→providers lookup ≤ 20 ms warm | bench on a 100-capability registry |
| NFR44 | Grounding a tool (C52) | probe (version + `--help` + man + completions) ≤ 500 ms p95 per tool; asserting the card ≤ 50 ms; no network unless install | bench on 20 tools |
| NFR45 | First start (C52c) | system-layer probing runs in the background, ≤ 2 s for the baseline set, never blocks the prompt | startup trace |
| NFR46 | Optional model (C52d) | never on the startup path; ≤ 2 GB resident; only invoked when the grammar parser fails or a field is missing; the graph is correct without it | run with model disabled; schema validation |
| NFR47 | Service install/status (C53) | `codex service status` ≤ 200 ms (one manager query, cached); `install --print` ≤ 50 ms | bench |
| NFR48 | Daemon handoff (C53c) | drain ≤ 60 s default; ready ≤ 10 s; health ≤ 5 s; client reconnect ≤ 30 s; job output never lost (journal file) | fault injection at each step |
| NFR49 | Daemon segment (C54) | 4 Hz percent, 10 Hz spinner, 1 Hz wait; ≤ 1 redraw/frame diff; zero redraws when idle | frame counter; CPU sample |
| NFR50 | Motion (C55) | every animation completes within its token (≤ 600 ms); reduced mode produces identical information; no flash > 3 Hz | snapshot tests on a virtual clock |
| NFR51 | Rendering (C55) | a diff frame ≤ 4 KB; full repaint only on resize; governor degrades animation if frame budget > 16 ms | probe measurement (61 B one-cell diff) |
| NFR52 | Update safety (C53c) | no interrupted job, no lost staged plan, rollback ≤ 30 s | chaos test killing the new generation |
| NFR53 | Subdomain toolset (C56a) | a default toolset plan is produced ≤ 200 ms from the TOML seed; install commands shown with size before consent | seed parse + install dry-run timing |
| NFR54 | Dev detection (C56a) | OS baseline presence detected in ≤ 50 ms (`xcode-select -p`, `cc --version`, `dpkg -s`); cached per toolchain id | bench |
| NFR55 | Dev cells (C56c) | `dev.lang.<id>.version` ≤ 20 ms warm (cached from the tool card §11.4); `dev.files` views parse ≤ 100 ms per MB | bench |
| NFR56 | Toolset install (C56) | consent screen lists every package, size and licence; install is one job; timeout 600 s per tool | audit log |
| NFR57 | Type recognition (C58) | `type."<path>"` ≤ 5 ms warm, ≤ 30 ms cold (magic first 4 KB only); `lsregister -dump` parsed once per session (4.3 s), never per file | bench on 1,000 files |
| NFR58 | Seed size (C58) | compiled type seed ≤ 2 MB; catalogue schema + seeds ≤ 5 MB; full Homebrew/nixpkgs dumps live in cache, evictable | build artifact size |
| NFR59 | Catalogue refresh (C59) | per-manager refresh ≤ 60 s p95 (Homebrew formula.json 32.9 MB, nixpkgs sweep 15 s); background job, incremental | bench |
| NFR60 | Nix sweep (C60) | full meta sweep ≤ 30 s warm, ≤ 15 MB memory for the record dump; never on the prompt path | bench |
| NFR61 | Contract validation (C61) | schema validation ≤ 5 ms per 100 nodes; a contract is rejected before queueing if invalid | bench |
| NFR62 | Arbitration (C61b) | conflict check ≤ 1 ms per node against active write sets; queue position visible ≤ 100 ms | bench |
| NFR63 | Slot suggestion (C63) | candidate list for a slot ≤ 30 ms p95 from cache, ≤ 200 ms cold; popup ≤ 5 candidates | bench on 100k-entry fs fixture |
| NFR64 | Result delivery (C61) | streamed events at ≤ 10 Hz; full chain in the txn ≤ 1 MB; evidence ≤ 4 KB per node by default | bench |


| NFR65 [round 15] | Runtime memory tiers | soft targets: `slim` 400–700 MB, `standard` 2.0–2.5 GB, `max` 4–5 GB including a local LLM; aim, report, degrade in order, never a hard gate | resident-set sample after 5 min; `model.degraded` events |
| NFR66 [round 15] | Asset integrity | every asset verified by sha256 from a manifest before load; atomic store; licence recorded; no executable model formats; offline-first | manifest verification test + offline run |
| NFR67 [round 15] | Learning locality | learned data stays on the machine by default; export/import only on explicit action; no telemetry upload | egress audit; export test |
| NFR68 [round 15] | Deletion | user delete propagates to cases, preferences, recipes, embedding caches, shadow evals and adapters by the next compaction (≤ 24 h); a deletion receipt is recorded | planted-fact test across stores |
| NFR69 [round 15] | Learning budgets | learned store ≤ 150 MB per user by default; distillation runs only on the idle CPU budget; interactive latency unaffected | store size; idle-CPU tracer |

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


**Round-14 (C87-17) — three concentric rings.** Milestones ship in three rings with strict IPC
seams: **Ring 1 (v1.0 Headless Kernel)** — graph, write gate, `codex-lang`, contracts/scheduler,
journal, CLI/REPL, MCP (M0–M4, M1.5, M8.5); **Ring 2 (v1.1 Grounding & Intent)** — toolcards,
`dev`/`container`/`net`, seeds/Nix, hybrid recall, NL→Contract; **Ring 3 (v1.2 Replaceable
Workspace)** — TUI, PTY relay, micro-panes, themes/fonts/motion. No Ring 1/2 requirement depends on
Ring 3. (Milestone table rows are ordered by ring in Annex D; the week totals are unchanged.)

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


## Appendix H — Where verification changed the design

Full evidence in `02-research/verification-log.md`. Fifteen claims were corrected; five changed a
decision:

1. **Homebrew keeps only names locally** (V28) and **nixpkgs has no local descriptions at all**
   (V32) → the "50k-description seed" is withdrawn; descriptions become an explicit, timestamped
   fetch (D9, §25.7).
2. **`brew search --formulas` is not a valid flag** (V29) → the example command is fixed to
   `--formula --cask`, and the cache is preferred over a subprocess.
3. **The reranker is 1.1 GB fp32, jina base code is 162 MB quantised** (V22) → the earlier "450 MB
   total" budget was wrong; the reranker is optional (D11, NFR6).
4. **tantivy has no vector field** (V21) → the vector store is our own sidecar, with 1-bit codes
   and an exact scan (D13, §25.5).
5. **MCP's stable revision is stateless 2026-07-28** (V40–V44) → tools take handles as arguments,
   confirmation is a bound one-shot token, subscriptions go through `subscriptions/listen`, and
   `ttlMs`/`cacheScope` are mandatory (D18).

Round 3's verification corrected a description rather than a decision: what looked like a Plan 9
title bar is acme's tag line and the histogram window is `stats(8)` (V67) — the spec's Plan 9 hint
was reworded accordingly. Rows V72–V78 record the session-format and metric facts (§22, §21.14) and
the host probes they rest on (`02-research/data/metric-widget-probes.json`).

Also corrected without changing a decision: Nim's YRC has no Lean proof (V2); "Nushell 0.117 made
cell paths first-class" is false (V8 — the model predates it); the nu crates are not practical to
embed (V16); `serde_yaml` is archived (V18); fastembed has no `jina-code-embeddings-0.5b` and no
binary quantisation (V22); nucleo's 6× is against skim, not fzf (V23); `tui-textarea` is
unmaintained (V26); `atomic-write-file` does not carry xattrs (V27, V36); JDK 27's structured
concurrency is a preview (V7); `codex` is taken on crates.io and GitHub (V58).

---



## Annex I — Performance budgets

> **In brief** — *Concept:* what is eager, lazy and background; targets by operation; footprint arithmetic; supported configurations; model tiers · *Basis:* host probes (process counts, walk speeds, embedding costs, frame costs) · *Stance:* no number is quoted without its measurement; the machine's idle cost is zero redraws · *Implementation:* targets are per operation; the default target set is stated for the supported configurations · *Edges:* not yet reviewed; §I.5's model tiers are the oldest part

### I.1 What is eager, what is lazy, what is background

| Phase | Work | Budget |
|---|---|---|
| **Boot (eager)** | read env, `$PATH` entries, directory listings of mount roots, `/etc/shells`, `$SHELL` | ≤ 50 ms; never parse a file, never spawn a manager |
| **On touch (lazy)** | adapter parse of one file; a facet that needs the parse; `--help`/man one-liner for one binary | single-digit ms to ~50 ms |
| **Background** | package metadata scan; index build; embedding of the priority queue; stat-cache refresh | must not block a read; yields to foreground |

The transcript's shortest summary of this is "lazy load lots of things … captured by default upon
program initiation" (T3/T5) — the resolution is: the *skeleton* is default and eager, the *content*
is not.

### I.2 Targets by operation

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
| index build, 300k nodes | background, hours | — | why §25.6 prioritises |

These are **targets to be demonstrated**, not measurements: the first milestone carries a
`benches/` harness and the numbers are replaced by readings at M1 (criterion, M1 mac + an x86
Linux box). Where a target is missed, the target is amended with the measurement next to it, not
quietly relaxed.

### I.3 Footprint arithmetic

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

### I.4 Supported configurations and the default target set (C2)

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
| nix | supported (reference) | degraded — brew-primary (nixpkgs 26.11 dropped x86_64-darwin; §13.8) | supported (reference) | supported |
| brew | supported | supported | supported (Linuxbrew) | supported |
| apt | — | — | supported | supported |
| no manager | works (degrades) | works | works | works |

So there are two layers of defaults — the *target* (nix, macOS/Linux, fish exemplar) and the
*fallback chain* (detect and degrade) — and a machine logs which one it got in one place: `status()`
reports `support = {os, arch, pkg_manager, mode}`, and every capability query answers against what
was detected. A test for this is cheap and non-negotiable: with `pkg.managers` all absent, every
read path still answers and every `pkg.*` cell is a typed absence rather than an exception.

### I.5 Model tiers (C14) — **superseded by §26.8 / §30.6 / D125 / D134** (round 14–15)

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
- Reranker stays optional in both tiers (§I.3's 1.1 GB line is why).


### I.6 Runtime memory tiers (round 15, D134)

Soft targets for the whole resident working set (weights + runtime arenas + KV cache at the
configured context + resident index pages), sampled after 5 minutes of use; never a hard limit.

| Tier | Soft target | Composition | Degrade order on pressure |
|---|---|---|---|
| `slim` | **400–700 MB** | small int8 embedder (32–162 MB) + optional slim LLM (0.35–0.5 GB) | LLM off → embedder only |
| `standard` (default) | **2.0–2.5 GB** | code embedder 162 MB + lazy reranker 80–150 MB + 0.8B/2B Q4 LLM (0.5–1.3 GB) | reranker off → LLM to 0.8B → LLM off |
| `max` | **4–5 GB upper soft bound** | EmbeddingGemma-2 Q8 (~0.3 GB) + bge-reranker-v2-m3 int8 (0.57 GB) + 2B/4B Q4 LLM or 0.8B + LoRA (1.3–2.7 GB) + runtime | LLM 4B → 2B → 0.8B → off; reranker last |

- The numbers are **targets with hysteresis**: crossing a target emits `model.degraded` and
  applies the next degrade step; falling below 90 % for 60 s restores it. `status` and
  `eng.metrics.models` report the tier, the sampled working set and the target.
- The **max tier may become the default** when the NL/NLI fidelity of the local model justifies it
  (§30.9, D134); the tier is a configuration, not a statement about the machine.
- The base daemon without a model still obeys NFR5 (≤ 60 MB idle), which is therefore not the
  runtime tier figure.

## Annex J — Testing

> **In brief** — *Concept:* how the invariants are proved: the invariant list, the fixture corpus, fuzzing and conformance tests · *Basis:* the verification log's format work; the adapter contract of §7.3 · *Stance:* every adapter has fixtures; every invariant has a test that would notice its violation · *Implementation:* a fixture corpus per format, differential fuzzing against the real tool, conformance for the language · *Edges:* not yet reviewed

The write path is tested as a set of invariants over properties, because example-based tests will
not find the case where a comment shifts by one byte. Every invariant below is a `proptest`
property over the fixture corpus plus generated mutants.

### J.1 Invariants

| # | Invariant | Test |
|---|---|---|
| INV1 | A write whose value equals the current value produces a byte-identical file, and reports `unchanged` | property + every fixture |
| INV2 | After any `set`, re-parsing yields exactly the requested value at the cell (type-strict) | property |
| INV3 | No byte outside the patch range differs; a reparse gives the same node shapes outside it | property, token-level diff |
| INV4 | `rollback` after `set` restores the prior value and leaves a file that still parses | property |
| INV5 | Two concurrent `set`s to two keys of one file both land; neither overwrites the other's key | interleaving test with a barrier |
| INV6 | An external edit between plan and commit yields `E_CONFLICT`, file unchanged (or one re-plan, per §9.4) | injected race |
| INV7 | Paths with `..`, an absolute path, a symlink out of the root, a device node, a hardlink are each refused with `E_UNSAFE_PATH`/`E_MANAGED` and no file is opened for write | table of adversarial paths |
| INV8 | A planted secret (AWS key, PEM block, `sk-…`, `ghp_…`) appears in no index file, no audit line, no preview; a grep of the cache/state directories returns zero hits | fixture + filesystem grep |
| INV9 | `recall` with a fixed index and epoch returns identical ordering across runs and across threads | repeat-run equality |
| INV10 | `set x v` twice equals `set x v` once (idempotent commit; second is `unchanged`) | property |
| INV11 | `codex-lang` evaluation is deterministic and bounded: step, depth, heap (32 MiB) and deadline limits return `E_BUDGET` instead of diverging or OOM | property + adversarial script |
| INV12 | No plane or scope value on a `@secret` cell is ever written to a journal, snapshot, index, log or preview; precedence is a poset and `UserLogin`/`UserShell` are incomparable | planted-secret grep + precedence matrix |
| INV13 | Two contracts writing overlapping canonical `ResourceKey`s never run concurrently; no AB-BA deadlock under virtual-clock stress; no lease is released while its holder lives | scheduler stress model |
| INV14 | A three-way rollback preserves third-party hunks and its merged bytes pass `W1–W7`; `E_VERIFY` after rename never clobbers | injected race + adapter round-trip |
| INV15 | A destructive action is verified by two independent witnesses, and any effect outside the declared `EffectSignature` fails the node | fixture + fault injection |
| INV16 | A session file torn at any byte recovers by truncation to the last valid record; a digest footer at close detects tampering | truncation sweep |
| INV17 | A plan-cache hit re-validates its `PlanKey` + `GraphAnchor`; a stale anchor always re-grounds | anchor-mutation test |
| INV18 | `sys.*` has one schema and one published ID across macOS and Linux; a missing source is `unknown` with a reason, never 0 or absent | cross-platform fixture table |
### J.2 Fixture corpus

Real files, checked in with their licences: fish/zsh/bash rc files (fish functions, `fish_add_path`
chains, abbrs, multi-line strings, comments inside blocks), TOML (dotted keys, arrays of tables,
inline tables), JSON (nested, unicode, escapes), JSONC (must be refused), plist XML and binary,
INI with repeated sections, dotenv with quotes and `export`, YAML with anchors. Plus generated
edge cases: CRLF, mixed endings, BOM, no trailing newline, 1 MB file, 10,000-line file, a key
appearing twice, a file with a syntax error at byte 400, a 300-byte single line, and paths with
spaces, `@`, `"` and non-ASCII in the name.

The corpus is the evaluation set's source (§25.8) — the same files answer "does the parser handle
it" and "does recall find it", which keeps the two honest about each other.

### J.3 Fuzzing and conformance

- `cargo-fuzz` targets: the cell-path grammar (must never panic on arbitrary bytes), each adapter's
  `parse`, each adapter's `plan`+`validate` (must never produce bytes that fail validation), the
  MCP JSON layer.
- Conformance per adapter: for every fixture, `parse → plan(no-op) → validate` succeeds and the
  bytes are identical (P1). A fixture whose adapter cannot round-trip is either fixed or marked
  `read_only`, never silently skipped.
- Platform behaviour is tested where it can be: cfprefsd and the Nix store cases are simulated with
  a temp tree and a read-only bind file; macOS-only tests are gated on `cfg(target_os)` and run in
  CI on both platforms (V33, V34).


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
repeated here.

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

## Annex M — Round 14 review record (five-lens audit, v2.5)

> **In brief** — *Concept:* the complete record of review round 14: five lens reports over the 645,435-byte specification, 62 lens findings and a 37-item master decision menu, all **Option A accepted** · *Basis:* `docs/1-specification/04-review/out/lens1_soundness_formalism.md` … `lens5_master_synthesis.md`, run on `google/gemini-4-neon` at the Google AI Studio Flex tier (session `codex-spec-v2-1-round14`, 2026-12-22, ~$2.32) · *Stance:* every finding is absorbed in the body; nothing is rejected; what is scheduled later is named · *Implementation:* each C87 item is applied where its `Affected Slice & §` column points; the body blocks carry the reference `(round 14, C87-n)` · *Edges:* the verbatim reports (including evidence quotes) are the evidence record in `docs/1-specification/04-review/out/`

### M.1 Method and disposition

Five sequential cached passes sent the canonical specification (five chunks concatenated in
`MANIFEST.json` order) with a fixed `system` prompt and the static `session_id`
`codex-spec-v2-1-round14`: four lens passes (Lens 1 formalist soundness, Lens 2 OS/platform,
Lens 3 concurrency/security/Rust, Lens 4 elevation/enablers/horizon) and a synthesis pass that
received the four reports appended after the spec prefix. **All 37 master decision items (`C87-1`
to `C87-37`) are accepted at Option A.** Every Option B in the menus below is recorded but not
taken. No finding was rejected. Items that Option A itself places later are noted in §M.6.

### M.2 Executive cross-pass reflection (verbatim from Lens 5)

#### Cross-pass reflection

Four independent audit passes across all five specification slices converge on four systemic fault lines, three decisive architectural unifications, and four high-leverage enablers.

1. **Bare-Metal & Concurrency Soundness Fractures (`[SOUNDNESS]` `[BLINDSPOT]` `[CROSS-LINK]`):** Every lens independently flagged fatal POSIX/kernel bugs inside the two subsystems that carry `P2` and `P6`: the write gate (`§24.5`) and daemon lifecycle (`§18.5`, `§28.4`). `flock(target_fd)` loses mutual exclusion across atomic `rename(2)`; `mv -n` is prescribed as a dry-run (`§1.8`, `§15.5`, `§27.5`, `§27.13`) even though it mutates disk; macOS durability is inverted (`F_FULLFSYNC` on the best-effort journal in `§22.5`, plain `fsync` on the authoritative write gate in `§24.5`); three-way rollback (`§24.6`, `D122`) lacks the post-commit ancestor bytes required for a 3-way merge and skips `§24.4` validation; `launchd` `KeepAlive.SuccessfulExit=false` parks the daemon on exit-0 upgrade handoff (`§18.4`–`§18.5`); reparented live jobs return `ECHILD` to `waitpid` (`§18.5`, `§28.4`); forward `state.db` migration bricks two-generation rollback (`§18.5`); and PTY live handover (`§21.5.2`) assumes an impossible POSIX fd migration while invoking non-async-signal-safe teardown from signal handlers. None of these can be patched locally during implementation without rewriting the underlying contracts.
2. **Accretion Schisms Across Editions 1 → 2.1 (`[SOUNDNESS]` `[INTRA-LINK]` `[CROSS-LINK]`):** Thirteen cumulative rounds plus the Edition-2 re-cut left five core subsystems specified twice or thrice under mutually incompatible contracts: (a) workspace crates, binaries (`coded` vs single binary `NFR9`), config format (`config.toml` vs `config.yaml`), and macOS paths (`§6` vs `§18.3` vs `§22.3` vs `§29`); (b) execution IR (`Plan` `steps[]` in `§15.5` vs `Contract` `nodes[]` in `§16.2`–`§16.3` vs `Chain` in `§27.1`, disjoint priority enums in `§16.2` vs `§28.1`, 12 uncatalogued `E_*` codes, and an incomplete 7-tool MCP table in `§17.2`); (c) precedence (`@layers` total order in `§7.8` vs `@planes` branching poset in `§10.1` vs `env.*` write refusal in `§9.6`); (d) root taxonomy (`sys` single-root mandate in `§7.14`/`D126` vs 22 peer roots and three divergent `sys` path tables across `§7.13`, `§7.14`, and `Annex L`); and (e) retrieval (`§25` vs `§26` chunk sizes, 2 vs 3 model tiers, `NFR6` disk overflow, 6×–50× rerank latency overflow, and mathematically unreachable RRF score bands `max 0.0361` vs `0.8/0.5` in `§26.4`/`§26.13`).
3. **Security Trust-Boundary Bypasses at Subsystem Seams (`[SOUNDNESS]` `[CROSS-LINK]` `[BLINDSPOT]`):** Locally sound controls fail under composition. Allowing `exec` on `git`/`jq` with raw `argv`/`stdin_path` (`§17.2`, `§19.2`) bypasses path containment (`§19.3`), `@secret` masking (`§19.5`), and the write gate (`§24`); raw `fs.*` reads bypass config-level `@secret` masking (`§7.5`); unparsed 40-line config chunks (`§25.2`) leak secrets into embeddings (`D16`); snapshots/`state.db` lack `0600`/`0700` modes (`§24.5`, `§29.2`); eager index-time `--help` probing executes untrusted T2 `$PATH` binaries (`§11.4`); `§21.7.2` leaks other users' job counts (`busy · 3 jobs · 2 users`, violating `NFR15`); `PlanKey` omits `uid`, `grant_digest`, `cwd`, and `date` (`§27.10`, `§27.15`); and macOS TCC (`LaunchAgent` lacks Terminal's Full Disk Access/Automation grants) plus APFS case-insensitivity/NFD normalization break Walk A and string-keyed deny/lease tables (`§1.8`, `§14.4`, `§19.3`, `§28.2`).
4. **Structural Elevations & Near-Zero-Cost Enablers (`[ELEVATION]` `[ENABLER]`):** Four architectural consolidations dramatically shrink complexity while increasing capability: (a) partitioning the 70+ week roadmap (`Annex D`) into three concentric rings (Headless Kernel → Grounding/Intent Pack → Replaceable Workspace Client); (b) replacing the `_codex` multi-user broker daemon (`D21`) with read-only OS page-cache `mmap` sharing; (c) unifying `mutate`, leases, and contracts behind one phased `Contract<S>` ADT, one `(DevIno)` `ResourceCoordinator`, and split File/API mutation gates (`§24A`/`§24B`); and (d) harvesting already-paid primitives — typed toolcard `EffectSignature` (`derive_effects`), universal `BLAKE3` `PlanDigest` + hash-chained logs, kernel-native cgroup v2/`kqueue` process trees + `clonefile`/`FICLONE` CoW snapshots, `eng.metrics.*` self-observability over `@hist` rings, and graph/journal workflows (`sys.diff`, `session~extract-chain`, `chain.check_portability`, `comp@doctor`, and a CI Spec Referential-Integrity Linter enforcing `P15`).

---

### M.3 Cross-reference & naming patch table (all rows applied)

#### Patch table

| Slice | Location | Current | Correct |
|---|---|---|---|
| 00 | `§1.4` | ``14 root domains by v0.12 (`fs env bin config shell pkg comp ctx fn jobs dev container net` + `hist`)`` | Canonical registered root domains table matching `§7.5` (remove `hist`, which is facet `@hist`, not a domain) |
| 00 | `§1.9` (table) | 8-part Edition 1 map (`Part 0`–`Part VII`, chapters `1–31`) | 4-part Edition 2.1 map (`Part I` `§1–§5`, `Part II` `§6–§19`, `Part III` `§20–§23`, `Part IV` `§24–§29`, `Annexes A–L`) |
| 00 | `§1.9` (Reading paths) | `Walk A (0.8)` | `Walk A (§1.8)` |
| 00 | `§1.11` | `Annexes A–H and K` | `Annexes A–H, K and L` |
| 00 | `Annex A` (`Domain` row) | 10 domains (`env`..`jobs`) | Complete registered domain list reconciled with `§7.5`/`§7.14` |
| 00 | `Annex A` (`Toolchain` row) | `(§11.1–19.2)` | `(§11.1–§11.2)` |
| 00 | `Annex E` (In brief) | `decisions, D1–D117` | `decisions, D1–D133` |
| 00 | `Annex E` (opening prose) | `Status is pending for every row: none of these has been confirmed... v0.1 exists` | `Status reflects user review per round (pending / agreed / explained / reversed / superseded).` |
| 00 | `Annex E` (second `D108` row) | `D108 \| (revised v0.12) Nix offered once via the upstream installer...` | Renumber to `D133`; mark original `D108` status `superseded by D133` |
| 01 | `§6.1` | `round-trip property test (P1–P3)` | `round-trip property test (INV1–INV3, Annex J.1)` |
| 01 | `§7.2` (prose) | `Proposals, not grammar: a where clause, arithmetic, and variables are deliberately absent from v1 (D2)... embed Rhai (V25)` | Delete stale `D2`/Rhai bullet (superseded by `D23`, `§7.11`, `§8`) |
| 01 | `§7.14` (tree) | `filevault/lecture` | `filevault/luks` |
| 01 | `§7.14` (table) | `/sys/kernel/security/lsm, ufw/nft, mmcli? — mokutil` | `/sys/kernel/security/lsm, ufw/nft, mokutil` |
| 01 | `§7.14` (table) | `ip route` (Linux `sys.net.*` row) | `ip -j route` (with text fallback, matching `§7.14` prose and `D129`) |
| 01 | `§9.6` | `writes to env.* do not exist in v1` | `bare env.X = v without a plane target is refused (E_AMBIGUOUS); target a writable plane per §10.4` |
| 01 | `§10.1`, `§10.4`, `§10.6` | `~/.config/codex/config.yaml` | `~/.config/codex/config.toml` (matching `§6.3`, `§7.10`) |
| 01 | `§10.3` | `env.TMPDIR@user` | `env.TMPDIR@user-shell` (or `@scope["user-shell"]` per `C87-27`) |
| 02 | `§12.7` | `every container operation goes through the write gate (§25.2)` | `every container operation goes through the API mutation gate (§24B)` |
| 02 | `§12.10` | `§11.1–19.2` | `§11.1–§11.2` |
| 02 | `§13.1` | `the refresh is a job (§22.9)` | `the refresh is a job (§28.1)` |
| 02 | `§13.9` | `evictable like any other cache (§22.9)` | `evictable like any other cache (§6.3, §28.1)` |
| 02 | `§14.6` | `(§11.2's grounding rules apply)` | `(§11.4–§11.5's grounding rules apply)` |
| 02 | `§14.7` | ``ip route` (text — **`ip -j route` does not exist**; only `ip -j addr\|link\|neigh` are JSON)` | ``ip -j route` (JSON on current iproute2, text fallback on older releases; §7.14, D129)` |
| 02 | `§14.7` | `net.proc.<pid> \| ... \| nethogs \| 2 s \| none` | `net.proc.<pid> \| ... \| nethogs -t \| 2 s \| root / CAP_NET_RAW (Linux)` |
| 02 | `§16.5` | `this is the preview §14.6 shows` | `this is the preview §14.5 shows` |
| 02 | `§16.7` | `becomes a job row (§22.9)` | `becomes a job row (§28.3–§28.4)` |
| 02 | `§16.10` | `with evidence capped (§15.6)` | `with evidence capped (§15.8, NFR39)` |
| 02 | `§18.3` | `a dedicated _codex service user, a root-owned state directory` | `a dedicated _codex service user, a _codex-owned state directory` (matching `§6.3`) |
| 03 | `§21.6` | `iostat -d -w 1 (macOS/Linux)` | `iostat -d -w 1 (macOS); /proc/diskstats (Linux)` |
| 03 | `§21.8` | `codex-dark`, `codex-light`, `tokyonight-night` (9 variants) | Reconcile to `§21.18.3` 25-theme curated set (`tokyo-night-night`, etc.) |
| 03 | `§22.7` | `already the plan for fs search, §7.3` | `already the plan for fs search, §7.7` |
| 03 | `§22.10` | `audit log (§24.6)` | `audit log (§19.6)` |
| 03 | `§23.1` | `returns E_GRANT` | `returns E_GRANT_DENIED` (matching `§17.3`) |
| 04 | Part IV opener | `27.14, 28.5 and 26.10` | `§27.14, §28.1–§28.4 and §26.10` (`§28.5` does not exist) |
| 04 | `§24` (In brief) | `the ack means durable` | `status: "committed" means durable; status: "accepted" means validated in overlay` |
| 04 | `§24.2` (step 5) | `see 11.4` | `see §24.4` |
| 04 | `§24.6` | `itself through steps 4–9` | `itself through §24.4 validation and §24.5 steps 1–9` |
| 04 | `§25.2` | `(sidecar, see 12.5)` | `(sidecar, see §25.5)` |
| 04 | `§26.10` | `under the 50 ms target of §I` | `under the 90 ms p50 target of §I.2` |
| 04 | `§26.12`–`§26.13` | `### 26.13` precedes `### 26.12` | Reorder sequentially (`26.12` then `26.13`) |
| 04 | `§27.14`–`§27.15` | `### 27.15` precedes `### 27.14` | Reorder sequentially (`27.14` then `27.15`) |
| 04 | `§27.14` | `is sketched in §12` | `is sketched in §27.10` |
| 04 | `§27.15` (items 1, 2, 4, 6, 7, 9) | `R207`, `R208`, `R209`, `R210`, `R211`, `R212` | `R206`, `R212`, `R207`, `R208`, `R209`, `R210` (matching `Annex B`) |
| 04 | `§28.1` | `interactive`, `normal`, `maintenance` | Unified 4-level priority enum: `interactive`, `foreground`, `background`, `maintenance` (matching `§16.2`) |
| 04 | `§28.3` | `E_LOCKED`, `E_UNAVAILABLE` | `E_BUSY`, `E_UNAVAILABLE` (adding `E_UNAVAILABLE` to `§17.3` and removing phantom `E_LOCKED`) |
| 04 | `§29.1` | `coded` (binary), 5 binaries, 10 divergent crate names | `codex` single multicall binary (`codex daemon run`, per `§18.1`/`NFR9`) + `codex-elevated`; reconcile crate names with `§6.1` |
| 04 | `§29.2` | `journal/sessions/*.jsonl`, `index/` and `models/` inside macOS `Application Support` | `sessions/YYYY/MM/DD/<hhmm>-<ulid>.session` (`§22.3`); evictable `index/`/`models/`/`seeds/` under `cache` (`§6.3`) |
| 04 | `§29.4` | `a digest footer per record` | `a digest footer at session close` (matching `§22.3`) |
| 04 | Annexes opener | `A–K`, `D1–D125`, `Q1–Q93` | `A–L`, `D1–D133`, `Q1–Q94` |
| 04 | `Annex B` (In brief) | `R1–R185` | `R1–R212` |
| 04 | `Annex B` (`R57`, `R76`, `R95`, `R132`, `R140`, `R148`, `R162`, `R179`) | `§22.1–16.2`, `§21.16.1–15.16.2`, `§10.1–17.2`, `§18.1–20.2`, `§18.5–20.6`, `§12.1–20.2`, `§13.2–21.3`, `§14.2–23.3` | `§22.1–§22.2`, `§21.16.1–§21.16.2`, `§10.1–§10.2`, `§18.1–§18.2`, `§18.5–§18.6`, `§12.1–§12.2`, `§13.2–§13.3`, `§14.2–§14.3` |
| 04 | `Annex B` (`R69`, `R89`, `R171`) | Active requirements (`no icon fonts`; `6 families`; `Determinate receipt`) | Mark `superseded by R86/D55`, `superseded by R91/D59`, and `superseded by R178/D133` |
| 04 | `Annex B` (`R185`) | `Linux sources without JSON (ip route text, ss, nmcli)` | `Linux sources without JSON (ss, nmcli; ip -j route JSON with text fallback)` |
| 04 | `Annex B` (`R202`) | `(§8 of Annex G)` | `(Annex G.4)` |
| 04 | `Annex D` (`M1`) | `P1–P6, P10 pass` | `INV1–INV6, INV10 pass` |
| 04 | `Annex F` (In brief & `Q2`, `Q11`, `Q30`) | `Q1–Q92`; stale `D2` / `single` border defaults | `Q1–Q94`; mark `Q2`/`Q11` closed (`D23`, `§8`) and `Q30` closed (`D55`, `rounded`) |
| 04 | `Annex G.1` (13 rows + tail) | `§8.1–10.4`, `§22.1–16.2`, `§22.3–16.4`, `§21.16.1–15.16.2`, `§21.13.2–15.13.3`, `§10.1–17.3`, `§11.1–19.2`, `§18.1–20.2`, `§12.1–20.2`, `§13.2–21.4`, `§16.1–22.2`, `§14.2–23.4`, `§14.5–23.6`; stops at `R185`/`NFR16`/`D30` | Fix all 13 second-endpoint chapter numbers; add rows for `R186–R212`, `NFR17–NFR64`, and `D31–D133` |
| 04 | `Annex G.2` (`T3`) & `G.3` | `R4, R5, R6, R7`; `§7.8–9.12` | Remove nonexistent `R7` (or restore in `Annex B`); fix `§7.8–§7.12` |
| 04 | `Annex H` (footer) | `*End of v0.3. Review comments... iteration 4.*` | Remove stale v0.3 footer |
| 04 | `Annex I` (`§I.4`) | `macOS x86_64 \| nix \| supported` | `macOS x86_64 \| nix \| degraded (nixpkgs 26.11 dropped x86_64-darwin; Homebrew-primary per §13.8)` |
| 04 | `Annex J.1` | Invariant IDs `P1`–`P10` (collides with Principles `P1`–`P15`) | Rename to `INV1`–`INV10` (plus `INV11`–`INV18`) |
| 04 | `Annex K` | `Annexes A–K`; `§14.1–23.6` | `Annexes A–L`; `§14.1–§14.6` |
| 04 | `Annex L.4`, `L.7`, `L.8` | `§23.7` (4×); `MAC for USB`; `socketfilterfw --getglobalstate (admin?)` | `§14.7`; `bus:port / vid:pid:serial` for USB; `/usr/libexec/ApplicationFirewall/socketfilterfw --getglobalstate` (`user` read / `root` write) |
| 04 | `Annex L.8` (mapping) | `sys.identity.{hostname,model,serial,uuid,chassis} → sys.hostname, sys.serial, sys.chassis, sys.firmware, sys.board`; `sys.fonts`, `sys.time` "unchanged" | Map `sys.identity.{hostname,model,serial,uuid,chassis}` → `sys.{hostname,model,serial,uuid,chassis}`; `sys.software.fonts` → `sys.fonts`; `sys.locale.time` → `sys.locale.tz` |

---

### M.4 Master decision menu (`C87-1`–`C87-37`, Option A accepted for every row)

#### Decision menu

### Tier 1 — Soundness, Security & OS Correctness (Must Fix Before Coding)

| ID | Class Tag(s) | Source Lens(es) | Affected Slice & §/ID | Diagnosis / Opportunity | Option A (Recommended) | Option B (Conservative) |
|---|---|---|---|---|---|---|
| **C87-1** | `[SOUNDNESS]` `[BLINDSPOT]` | L1-4, L2-1, L2-5, L2-11, L3-1, L4-6 | 01 `§6.2`; 03 `§22.5`, `§22.10`; 04 `§24`, `§24.2`, `§24.5`–`§24.7`, `§29.4`, `P2`, `D4`, `D5`, `D20`, `D122`, `R8`, `R9`, `R194`, `NFR3`, `NFR10` | `flock(target_fd)` loses exclusion across `rename(2)`; `fchmod` after `system.posix_acl_access` corrupts Linux `ACL_MASK`; `fcopyfile` fails on macOS kernel xattrs/`UF_IMMUTABLE`; `F_FULLFSYNC` is inverted onto the best-effort journal instead of the write gate; `E_VERIFY` auto-restore clobbers concurrent third-party writes; and 3-way rollback lacks post-commit ancestor bytes and skips `W1–W7` validation. | Lock a never-unlinked sidecar lockfile keyed by canonical path; use `openat(O_CREAT\|O_EXCL\|O_NOFOLLOW)` temp file; copy metadata Linux (`fchown` → `fchmod` first → `flistxattr`/`fsetxattr` `user.*` + `posix_acl_access` last, ignore `EOPNOTSUPP`) and macOS (check `UF_IMMUTABLE`, skip `com.apple.provenance`/`macl`); `F_BARRIERFSYNC` temp + `F_FULLFSYNC` parent dir; treat post-rename `E_VERIFY` mismatch as `overwritten_by_other` (never auto-clobber); snapshot both `old_hash` and `new_hash` and run `merge3(new_bytes, old_bytes, disk_now)` through `§24.4` `W1–W7` + `§24.5` steps 1–9. | Keep `flock(target_fd)` with a mandatory `fstat` vs `lstat` inode-recheck retry loop; fix Linux `fchmod`-first ordering and macOS `F_FULLFSYNC`; disable auto-restore on `E_VERIFY`; limit `rollback --file` to exact-CAS byte restore (`E_CONFLICT` if changed) until dual-snapshot 3-way merge lands. |
| **C87-2** | `[SOUNDNESS]` | L1-4, L3-3, L4-6 | 01 `§9.1`–`§9.4`; 02 `§17.2`; 04 `§24.2`, `§24.5`, `§24.7`, `P3`, `D4`, `D5`, `D18`, `R8`, `NFR3` | `§9.3` records `own_writes` before `rename` while `§24.5` records it in step 9 after `rename` (causing false external-change events) with no eviction TTL; meanwhile shared-session dirty overlay reads leak uncommitted writes to other clients/stateless MCP agents before `E_CONFLICT` aborts commit. | Insert `(canonical_path, new_hash, expires_at=now+2s)` into `own_writes` strictly before `renameat` and consume on first matching event; isolate dirty overlay entries per `(client_id, patch_id)` (Read-Committed for peers, Read-Your-Writes for writer); default single-cell MCP/CLI `mutate` to synchronous `committed` reply (`≤ 50 ms` p50), restricting 25 ms async coalescing to explicit batch contracts. | Fix `own_writes` pre-rename insertion + 2 s TTL; keep shared overlay but tag uncommitted values `@dirty = true` and forbid agents/contracts from planning CAS patches against `@dirty` nodes; emit `write.failed` subscription events on post-ack abort. |
| **C87-3** | `[SOUNDNESS]` `[BLINDSPOT]` | L2-7, L3-1, L3-16, L4-13 | 02 `§14.4`, `§19.3`; 04 `§28.2`, `R180`, `NFR15`, `P7` | `§19.3` has an intermediate-directory symlink TOCTOU between `realpath()` and `open(parent)`, and its lexical pre-check rejects macOS `/tmp` → `/private/tmp`; string-prefix deny sets (`§14.4`) and leases (`§28.2`) are bypassed by APFS case-insensitivity (`/ETC`), NFD/NFC normalization, `/System/Volumes/Data` firmlinks, and Linux bind mounts. | Canonicalize grant roots once at load; replace `§19.3` steps 1–4 with root-`OwnedFd`-anchored `openat2(RESOLVE_BENEATH \| RESOLVE_NO_SYMLINKS)` (Linux ≥ 5.6) / component-wise `openat(O_NOFOLLOW \| O_DIRECTORY)` (macOS); canonicalize paths via `F_GETPATH`/`/proc/self/fd` and key deny sets and leases by `(st_dev, st_ino)` + NFC case-folded parent keys on CI mounts. | Canonicalize grant roots before lexical check, use `cap-std` ambient-free directory handles for writes, and normalize deny-set/lease strings with `realpath` + ASCII/Unicode case-folding on macOS. |
| **C87-4** | `[SOUNDNESS]` | L3-2, L3-9, L4-11, L4-13 | 01 `§7.5`; 02 `§14.4`, `§17.2`, `§19.2`, `§19.4`, `§19.5`, `§19.7`, `P14`, `D15`, `D16`, `D17` | Arbitrary `argv`/`stdin_path` on allowlisted `exec` binaries (`git -c core.fsmonitor=...`, `jq . ~/.ssh/id_rsa`) bypasses grants, `@secret`, and `codex-write`; raw `fs.*` reads bypass config-level `@secret` masking; `§19.4` fixed child env contradicts `§14.4` plane inheritance; and `codex-elevated` exposes `file-replace`, connects to user sockets as root, and inherits user `CODEX_*`/`XDG_*` env under `sudo`. | Bind `exec` grants to typed switch/capability profiles banning hook/config flags (`-c`, `--exec`) and enforce path containment on path-typed args + `stdin_path`; wrap agent subprocesses in OS sandboxes (Linux Landlock + `NO_NEW_PRIVS` + seccomp net-deny; macOS restricted `posix_spawn`/Seatbelt); apply secret-file denylist + adapter masking on agent `fs.*` reads; unify child env to toolcard-declared allowlists; remove `file-replace` from `codex-elevated`, scrub `CODEX_*`/`XDG_*`, restrict to a compiled-in system path allowlist, and emit audit lines to stdout/root log (never connect to user socket as root). | Require explicit per-subcommand regex/flag allowlists in `agents/<id>.toml`, block `stdin_path` outside granted roots, deny raw `fs.*` reads on config-adapter-owned files for agents unless granted `fs.raw`, reconcile `max_output` precedence (`min(grant, global)`), and scrub env + drop user-socket audit write in `codex-elevated`. |
| **C87-5** | `[SOUNDNESS]` `[INTRA-LINK]` | L3-8, L3-13, L4-11 | 01 `§10.7`; 02 `§16.2`, `§19.5`; 03 `§22.6`; 04 `§24.5`, `§25.2`, `§26.7`, `§27.5`, `§29.2`, `P14`, `D16`, `NFR7`, `NFR36` | Unparsed 40-line config chunks (`§25.2`) skip parse-time `@secret` classification and embed raw credentials; secret detection rules diverge across `§10.7`, `§19.5`, and `§22.6`; snapshots/`state.db`/`index` lack `0600`/`0700` modes (world-readable under umask `0022`); and `@secret:name` handle delivery to `tool` nodes at spawn is unspecified. | Introduce a single `codex-redact` `SecretScrubber` (file-path denylist + key/value/URI-cred/entropy scanner) mandatory before *every* tantivy/ONNX chunk (parsed or unparsed), journal record, and audit line; enforce `0700` on state/cache roots and `0600` on all files with startup permission check; define `SecretDelivery` per toolcard preferring inherited pipe/`memfd` fd (`--password-fd`), banning `argv` expansion unconditionally. | Exclude unparseable files from vector indexing entirely (lexical path-only), share `§19.5`'s regex/key rules across `§10.7` and `§22.6`, enforce `0700`/`0600` creation modes on state/cache dirs, and disallow `@secret` handles in `tool` nodes until fd-based delivery is implemented. |
| **C87-6** | `[SOUNDNESS]` `[PERFECTION]` | L2-4, L4-5 | 00 `§1.8`; 02 `§15.5`, `§16.5`, `§19.4`; 04 `§24.6`, `§27.5`, `§27.8`, `§27.13`, `P2`, `P6`, `D73`, `R112`, `R113` | `mv -n` is no-clobber, not dry-run (mutating disk during `mode: dry-run` and failing cross-FS/`EXDEV` + GNU coreutils ≥ 9.3 exit-1 divergence); literal `~/` in shell-less `argv` (`§27.13`) fails `ENOENT`; and naive "reverse the DAG" undo clobbers destination files when an `iterate` node fails midway. | Mark `mv`/`cp`/`rm`/`fdupes`/`jdupes` as `dry_run: null` and compute dry-run purely via engine `stat`/collision/`st_dev` diff; add mandatory `~` expansion + absolute path materialization in `§27.5`; log per-item committed compensations `{item_id, inverse_op, pre_state_witness}` in `state.db` so `txn~undo` reverses only completed items; unify `§24.6`/`§15.5` via a 3-value `CompensationClass`. | Ban `mv -n` from `dry_run`, expand `~` before spawn, detect `EXDEV` at plan time, and restrict `iterate` auto-undo to sequential execution with a completed-index cursor stored in `state.db`. |
| **C87-7** | `[SOUNDNESS]` `[BLINDSPOT]` | L2-3, L3-5, L4-7 | 02 `§18.2`, `§18.4`, `§18.5`; 03 `§21.11`; 04 `§28.4`, `D88`, `D89`, `D90`, `R135`, `R137`, `R140`, `NFR48`, `NFR52` | Under `launchd` `KeepAlive.SuccessfulExit=false`, exiting 0 during upgrade parks the daemon; `SCM_RIGHTS` self-spawn orphans supervision and leaks listening fds on macOS (no `MSG_CMSG_CLOEXEC`); exiting the old daemon before `/health` leaves rollback with no socket owner; and reparented live jobs return `ECHILD` to `waitpid` while raw PID matching suffers PID reuse. | On macOS `launchd`, quiesce → flip `current` → `launchctl kickstart -k` (keeping `launchd` supervision and `Sockets`); for unsupervised/OpenRC `SCM_RIGHTS`, keep the old daemon alive holding the listening fd until `HEALTHY` arrives and receive fds single-threaded before spawner init + immediate `FD_CLOEXEC`; gate `Type=notify-reload` on systemd ≥ 253; spawn adoptable jobs via a tiny persistent `codex job-shim` writing `{pid, start_time, exit_code, signal}` to `.status` + control socket. | Drop live job adoption across daemon upgrades in v1 (enforce drain-or-defer strictly per `D89`, refusing upgrade while non-checkpointable jobs run); use `launchctl kickstart -k` on macOS and systemd `.socket` + `FDSTORE=1` on Linux, dropping `SCM_RIGHTS` entirely. |
| **C87-8** | `[BLINDSPOT]` `[SOUNDNESS]` | L1-11, L4-8 | 01 `§6.2`; 02 `§17.1`, `§18.5`; 04 `§29.2`, `D21`, `D89`, `D118`, `R137`, `NFR52` | Running forward `state.db` migrations during `codex daemon check` (`§18.5` step 1) bricks rollback to generation `N` if generation `N+1` fails `/health`; and `D118` lockstep refusal breaks active `codex worker` sessions when `codexd` upgrades in `machine` mode. | Enforce Expand-and-Contract SQLite schema compatibility across `N`/`N+1` AND snapshot `state.db` (`VACUUM INTO state.db.pre-<ver>`) before running `daemon check` on the copy, restoring on rollback; coordinate `UPGRADE_DRAIN` (or eliminate multi-process `machine` mode per `C87-18`). | Snapshot `state.db` before upgrade and run `daemon check` read-only on the live store (migrating only after `/health` passes on a staging DB copy); mark `machine` mode post-v1 (`Q18`). |
| **C87-9** | `[SOUNDNESS]` `[BLINDSPOT]` | L2-10, L3-4, L4-13 | 02 `§16.2`, `§16.6`, `§17.2`; 04 `§27.12`, `§28.2`, `§28.4`, `D112`, `R175`, `NFR5` | Per-node lease acquisition allows AB-BA deadlocks across nested/parallel contracts; TTL lease expiry while an external subprocess still mutates disk causes split-brain corruption; string paths miss cell-view aliases (`shell.fish.config` vs `config.*`); and `CLOCK_MONOTONIC` diverges across sleep on Linux (pauses) vs macOS (`CLOCK_MONOTONIC` includes sleep while `CLOCK_UPTIME_RAW` pauses). | Resolve write sets to canonical `ResourceKey`s (`DevIno` / `CanonicalPrefix` / `PkgManager` / `Container`), acquire all-or-nothing in strict `Ord` order at stage boundary, replace TTL expiry on active jobs with RAII lease guards + monotonic `fencing_token: u64` (never releasing until process group is reaped), and explicitly bind security/deadline expiries to sleep-inclusive clocks (`CLOCK_BOOTTIME`/`CLOCK_MONOTONIC` macOS) and lease heartbeats/idle timers to awake clocks (`CLOCK_MONOTONIC` Linux/`CLOCK_UPTIME_RAW` macOS) + OS sleep hooks. | Serialize all write-bearing contracts globally in FIFO priority order in v1 (eliminating multi-key AB-BA deadlocks), hold leases until child exit, and use wall-clock UTC for token/deadline expiry with a 5 s clock-jump guard. |
| **C87-10** | `[SOUNDNESS]` | L3-6, L4-11 | 02 `§11.4`, `§11.5`; 04 `§27.5`, `P8`, `D81`, `D85`, `D123`, `R188` | Background index-time `--help` execution (`§11.4`) runs arbitrary untrusted binaries in T2 user-writable `$PATH` directories; sourcing shell completion scripts runs arbitrary code; and adversarial `--help`/man text passes span-slicing (`§11.5`) to poison `tool.<bin>.dry_run` with destructive flags. | Restrict automatic index-time `--help` probing strictly to T0/T1 root- or package-verified binaries inside an empty-env, no-net, read-only sandbox (500 ms cap, non-idempotent binary denylist); parse completion scripts statically via AST only (never `source`); require `documented` (seed) or `verified` (disposable-temp-dir tested) provenance before invoking a tool's `dry_run` flag during `mode: dry-run`. | Disable automatic background `--help` execution completely; build initial cards passively from curated seeds, carapace specs, and man pages (`mandoc`), running `--help` only on explicit per-binary user invocation or consent. |
| **C87-11** | `[SOUNDNESS]` `[BLINDSPOT]` | L2-2, L3-7, L3-16, L4-11 | 01 `§7.7`; 02 `§19.1`; 03 `§21.1`, `§21.5.1`–`§21.5.3`, `§21.9`, `§21.15`, `D32`, `R45`, `R46`, `R55`, `NFR18`, `NFR22` | `Ctrl+Shift+O` live re-attachment of a running PTY child to `/dev/tty` is impossible in POSIX; `tcsetpgrp` raises `SIGTTOU`; RAII teardown inside `SIGTERM`/`SIGHUP` handlers is async-signal-unsafe UB; single-task PTY read/reply deadlocks and splits escape sequences on cancel; `mode = "auto"` silently escalates to full TTY handover; and raw OSC 8 / `display`-tool ANSI / Bidi overrides allow escape/confirmation-diff spoofing. | Split `Ctrl+Shift+O` into live fullscreen-relay zoom vs spawn-time TTY handover; ignore `SIGTTOU` around `tcsetpgrp`; handle `SIGTERM`/`SIGHUP` via `signalfd`/`kqueue`/self-pipe with a lock-free async-signal-safe raw `termios`+`write(2)` emergency fallback; split PTY relay into reader + non-cancellable atomic-frame writer with rate-limited reply queue (≤ 50/s, cap 64); require explicit confirmation before handover escalation; re-emit validated OSC 8 structs and run an SGR-only + C0/C1/Bidi sanitizer on all `display`-role and non-hosted TUI text. | Make spawn-time handover the only handover mode (remove live re-attach and `mode = "auto"` silent escalation); strip OSC 8 entirely in relay; sanitize all non-hosted TUI strings to printable Unicode + SGR color attributes only. |
| **C87-12** | `[SOUNDNESS]` | L3-10 | 04 `§25.4`–`§25.6`, `§26.6`, `D13`, `D14`, `NFR12` | Mutating or compacting mmapped vector sidecar files (`vec/<model>.bin`) during concurrent `recall` scans causes Rust undefined behavior and `SIGBUS` crashes. | Partition the vector store into strictly immutable, read-only (`0400`) mmapped base segments swapped via `ArcSwap<VecSnapshot>` plus an in-memory/WAL delta buffer merged into fresh immutable segments on compaction (atomic `rename`). | Read vector sidecars via `pread(2)` or into an owned heap `Vec<u8>` (28.8 MB for 1-bit at 300k nodes fits trivially in RAM) instead of `mmap`, eliminating `SIGBUS`/aliasing UB completely. |
| **C87-13** | `[SOUNDNESS]` `[BLINDSPOT]` | L1-11, L2-12, L4-13 | 01 `§9.3`; 04 `NFR1`, `NFR11` | Recursive `notify` watching over `$HOME` (`fs`) exhausts Linux `fs.inotify.max_user_watches` (`ENOSPC`), violates `NFR1`/`NFR11`, misses `IN_Q_OVERFLOW` recovery, and silently detaches file watches (`IN_IGNORED`) on atomic `rename(2)`. | Replace recursive `$HOME` watches with demand-driven **parent-directory** watches strictly for materialized config/env/pkg directories and open panes, enforcing a Linux watch budget (`min(2048, max_user_watches / 8)` with LRU eviction to stat-on-read), default ignore globs (`.git`, `target`, `node_modules`), and unified `IN_Q_OVERFLOW`/FSEvents stale-epoch rescan. | Watch only explicitly registered config/env/pkg directories (never `fs` recursively) and verify `fs.*` cells by `stat` on read with a 1 s cache TTL. |
| **C87-14** | `[SOUNDNESS]` `[CROSS-LINK]` | L1-6, L1-11, L3-14 | 01 `§9.2`; 02 `§17.4`; 04 `§27.10`, `§27.15` (item 4), `R207`, `D132` | `PlanKey` omits `(uid, grant_digest, cwd, aliases_digest, toolchain_id, temporal_bucket)`, enabling cross-agent cache poisoning and stale `"recent"`/`"yesterday"` date plans after midnight; meanwhile keying on global `epoch` thrashes both the plan cache and `§17.4` `children` pagination cursors (`E_STALE_CURSOR`) on unrelated file churn. | Define `PlanKey = (norm_intent, norm_slots, uid, grant_digest, cwd, aliases_digest, toolchain_id, card_versions, Option<(NaiveDate, Tz)>)` validated against a scoped `GraphAnchor { read_cells, enumerated_dirs }`; key `children` cursors on per-directory `(dev, ino, mtime, listing_hash)` or subtree epoch instead of global epoch. | Disable cross-session/cross-agent plan caching in v1 (scope cache strictly to `(session_id, local_date)` with `GraphAnchor` re-validation) and snapshot sorted directory keys (capped at 5,000 per `NFR11`) for `children` pagination. |
| **C87-15** | `[SOUNDNESS]` `[INTRA-LINK]` | L1-9, L4-9 | 04 `§25.5`, `§26.4`, `§26.10`, `§26.13`, `NFR6`, `D130`, `R205`, `Annex I.2`–`I.3` | Under `§26.4` RRF (`k=60`, weights `1.0/0.4/0.8`), maximum possible score is `2.2/61 = 0.0361`, making `§26.13` bands (`≥ 0.8`, `0.5–0.8`) mathematically unreachable; reranking 20–30 pairs at `9.1–76 ms/pair` takes `182–2,280 ms` (6×–50× over `§26.10`'s `30 ms` budget); and 1-bit + int8 + tantivy + `paths.dict` sums to `334–394 MB` vs `NFR6`'s `250 MB` cap. | Add an explicit isotonic/Platt calibration pass mapping `(rrf_norm, margin, rerank_logit?) → p_relevant ∈ [0, 1]` before applying `0.8/0.5` bands; cap interactive rerank shortlist at `K = 8` (`jina-turbo` streamed asynchronously after `≤ 35 ms` RRF cards, reserving `bge-v2-m3` for `--deep`); reconcile `NFR6` to `≤ 400 MB` (or 1-bit-only default `≤ 165 MB`, int8 opt-in) and align `§26.10` to `Annex I.2` (`≤ 90 ms` p50). | Drop numeric `0.8/0.5` band thresholds until calibrated on the M2/M3 eval set (report rank + signal agreement); keep reranker off by default (`D11`/`Q8`); drop the int8 archive tier by default so total index stays `≤ 165 MB` under `NFR6`. |
| **C87-16** | `[SOUNDNESS]` `[CROSS-LINK]` | L3-14, L4-11 | 01 `§4.2`, `§6.2`, `§8.3`, `§8.8`, `§9.2`; 02 `§19.9`; 03 `§21.7.2`, `NFR11`, `NFR13`, `NFR15` | `§21.7.2` priority 6 prints `busy · 3 jobs · 2 users`, leaking other users' activity (`NFR15`); a single global `u64` epoch in `machine` mode leaks cross-uid mutation rates; `StreamHandle` (`§4.2`) has no count cap, idle TTL, or close protocol; and `codex-lang` lacks a heap cap (allowing a 30-step string-doubling OOM DoS). | Change `§21.7.2` priority 6 to `busy (shared queue)` with zero user/job counts; split epochs into `Epoch { t0: u64, user: u64 }`; cap `StreamHandle`s at `≤ 16`/client with 30 s idle TTL and disconnect cleanup; add `EvalBudget { max_steps, max_depth, max_heap_bytes: 32 MiB, deadline }` checked on every `codex-lang` allocation and loop back-edge. | Change `§21.7.2` text to `busy`; defer `machine` mode (`Q18`) so single-user epochs cannot leak cross-uid; cap `StreamHandle`s at 8/client and bound `Value` allocations at 16 MiB for MCP calls. |

---

### Tier 2 — Architectural Elevations & Sub-Element Refinements

| ID | Class Tag(s) | Source Lens(es) | Affected Slice & §/ID | Diagnosis / Opportunity | Option A (Recommended) | Option B (Conservative) |
|---|---|---|---|---|---|---|
| **C87-17** | `[ELEVATION]` `[CROSS-LINK]` | L4-1 | 00 `§1.4`; 01 `§6.1`; 03 `§21`; 04 `Annex B` (`R1–R212`), `Annex D` (`M0–M8.5`) | Coupling a full VT100 PTY multiplexer, 15-font/25-theme studio, and motion governor (`R44–R93`, `R142–R147`) into the same build train as the graph, write gate, and MCP agent core inflates delivery past 70 developer-weeks and delays the core `P1–P3` value proposition. | Partition architecture and milestones into three concentric rings with strict IPC seams: **Ring 1 (v1.0 Headless Kernel)**: graph, write gate, `codex-lang`, contracts/scheduler, journal, CLI/REPL, MCP; **Ring 2 (v1.1 Grounding & Intent)**: toolcards, `dev`/`container`/`net`, seeds/Nix, hybrid recall, NL→Contract; **Ring 3 (v1.2 Replaceable Workspace)**: full TUI, PTY relay, micro-panes, themes/fonts/motion. | Keep all milestones in one release spec, but reorder `Annex D` so `M0–M4` + `M1.5` + `M8.5` (headless kernel + contracts) ship as `v1.0-core` before `M5.5–M5.9` (workspace/TUI studio). |
| **C87-18** | `[ELEVATION]` `[SOUNDNESS]` | L2-14 | 01 `§6.2`–`§6.3`; 02 `§18.3`, `§19.9`, `D21`, `Q18` | `machine` mode adds a `_codex` LaunchDaemon, second UDS layer, cross-process embed broker hop, and macOS Homebrew/Keychain mismatches solely to share model weights and T0 indexes that read-only `mmap` already shares in the OS page cache. | Collapse `personal` and `machine` into one per-user daemon architecture everywhere: each user's daemon `mmap`s read-only shared model weights and T0 seed indexes from a machine cache dir (zero broker process, zero cross-user IPC), retiring `D21`'s broker split and closing `Q18`. | Keep `D21` as an optional post-v1 deployment mode (`Q18`), fix `§18.3` `_codex` state ownership, and correct `§19.9` to state connect-time `SO_PEERCRED`/`getpeereid` verification. |
| **C87-19** | `[ELEVATION]` `[SOUNDNESS]` `[INTRA-LINK]` | L1-5, L3-13, L4-4 | 02 `§15.5`, `§15.8`, `§16.2`–`§16.3`, `§16.6`, `§16.9`, `§16.12`, `§17.2`–`§17.3`; 03 `§22.7`, `§23.1`; 04 `§27.1`, `§28.1`, `§28.3`, `D109`, `Q84`, `R19`, `R111`, `R116`, `R172–R177` | `Plan` (`§15.5` `steps[]`), `Contract` (`§16.2` `nodes[]`, missing `anchor`/`schedule`/`budget`, untrusted `satisfiable` bool), and `Chain` (`§27.1` redundant `edges[]`) drift across three incompatible schemas; `§17.2` omits `intent.*`, `contract.*`, and `session.*` MCP tools; priorities (`4` vs `3`) and `E_*` codes (`12` missing, `E_GRANT`/`E_LOCKED` phantoms) disagree across chapters. | Define one phased ADT `Contract<Skeleton \| Resolved \| Anchored>` in `codex-proto` separating node `kind` from semantic `capability` (making `satisfiable` structural, deleting `§15.5`'s `steps[]` and `§27.1`'s `edges[]`); unify 4 priority classes (`Interactive > Foreground > Background > Maintenance`); consolidate all `E_*` codes in `§17.3` with total `ErrorCode → ContractErrorClass` mapping; expand `§17.2`'s MCP manifest to include `intent_plan`, `contract_resolve/apply/watch`, `session_find/get`. | Keep `§16.2` JSON envelope verbatim, add `anchor`/`schedule`/`budget` fields, add a normative lowering table `Plan → Contract`, fix `E_*` and priority mismatches, and list `intent.*`/`contract.*`/`session.*` in `§17.2`. |
| **C87-20** | `[ELEVATION]` `[CROSS-LINK]` | L2-15, L3-11, L4-4, L4-6 | 01 `§6.1`; 02 `§10.4`, `§12.7`–`§12.8`, `§14.7`, `§16.6`; 04 `§24.2`–`§24.5`, `§28.2`, `P2`, `R159` | Imperative OS mutations (`container`, `defaults`, `launchctl`, `net.reconfig`, `pkg`) are claimed to pass through `§24`'s file-patching write gate despite lacking CST anchors or byte patches; `dev.edit.agent` transforms (`sed`/`sd`/`ast-grep`) bypass `codex-write`; and `mutate` bypasses `§28.2`'s contract lease table. | Split `§24` into **§24A File Write Gate** (anchored patch, CAS, metadata rename, snapshot) and **§24B Resource/API Mutation Gate** (state precondition, logical resource lease, dry-run diff, consented argv, postcondition, compensating inverse); route `dev.edit.agent` transforms through temp-copy/stdin→`§24A`; unify `mutate` and contracts under one `(DevIno)` `ResourceCoordinator` in `§28`. | Document `§24B` as an explicit imperative mutation contract for `container`/`defaults`/`launchctl`/`net`/`pkg`, route `mutate` through the scheduler's lease table before `§24.5`, and add a `codex-write` post-transform hook for `dev.edit.agent`. |
| **C87-21** | `[SOUNDNESS]` `[PERFECTION]` | L1-1, L1-2, L1-3, L4-10 | 00 `Annex A`; 01 `§7.1`–`§7.2`, `§7.10`–`§7.12`, `§8.2`–`§8.4`; 02 `§10.3`, `§15.1`, `§15.5`, `§16.3`; 03 `§21.3`, `§21.11`, `D3`, `D23`, `R31`, `R32`, `R34`, `R39`, `NFR12` | `enum Value` omits `Size`, `Duration`, `Percent`, `Date`, `Regex`, `Range`, `Closure` and mixes pure data with session handles; `§7.2`/`§8.2` BNF hardcodes 8 domains, drops `@facet`, per-segment `?`, `~` actions/operators, `.("fish")`, `_` lambdas, `agent:<id>` facets, collides `?` 3 ways and `-` with subtraction; `§8.4` child-before-verb fallback lets untrusted config keys hijack verb calls; `§7.10` implicit prefix resolution poisons lexical scoping; and postconditions use unparseable pseudo-English (`before + n`). | Split `DataValue` vs `EvalValue` with explicit dimensional variants and partial `TryOrd` (replacing "total" claim); publish one unified EBNF in `§8.2` with open registry-resolved `root`, per-segment `?`, `~action`, whitespace-delimited `-`, and `? <text>` vs bare `?` disambiguation; require `v.verb()` or `v \|> verb` (forbidding silent child-before-verb fallback on `Map`/`Node`); restrict `§7.10` implicit cwd/prefix resolution to interactive prompt expansion only; formalize a pure `codex-lang` Predicate AST with explicit `pre: { ... }` capture bindings. | Extend `enum Value` in place, patch `§8.2` missing productions, limit bare `v.verb` fallback to non-associative types (`List`/`Table`/`Str`/scalars), keep `§7.10` aliases explicit in scripts, and document `pre.<name>` binding semantics for postconditions. |
| **C87-22** | `[SOUNDNESS]` `[INTRA-LINK]` | L1-8, L2-6, L2-13, L4-2 | 00 `§1.4`; 01 `§7.5`, `§7.12`–`§7.14`; 02 `§12.7`, `§14.7`; 04 `R14`, `R185`, `R191`, `R198`–`R201`, `R204`, `NFR1`, `D99`, `D117`, `D120`, `D126`, `D128`, `D129`, `Annex L` | `§7.14` (`sys` single root) contradicts 22 scattered peer namespaces (`§7.5`, `D99`, `D117`, `§21.6`, `§21.9`); `§7.13`, `§7.14`, and `Annex L.4`/`L.8` assign three different paths to the same leaves and collide 4 ways on `sys.net.ports` (hardware ports vs listening sockets); eager `sys` snapshots (> 4.5 s / 23.45 s) violate `NFR1` (80 ms); and `§14.7`/`R185` still deny `ip -j route`. | Adopt a Two-Space Root Registry (`sys.*` host state + `eng.*` engine meta-objects, with ergonomic root aliases `fs`/`env`/`net`/etc.), OR formally amend `D126`/`R201` to keep peer roots with `sys` for host inventory; delete `§7.13`'s duplicate table; publish one canonical `sys` ID table reconciling `§7.14` and `Annex L` (renaming hardware inventory to `sys.net.hardware_ports`, listening sockets to `net.listeners`, standardizing `@extra`); run `sys` static snapshot as a post-bind async background job (preserving `NFR1 ≤ 80 ms`); update `§14.7`/`R185` to `ip -j route`. | Keep peer domains as-is (amending `§7.14` Rule 4), remove duplicate `sys.net.*` leaves from `§7.14`, fix `Annex L.8` mapping + `§14.7` `ip -j route`, and make `sys` init background-async. |
| **C87-23** | `[SOUNDNESS]` `[CROSS-LINK]` | L1-10, L2-6, L3-13, L4-12 | 00 `§1.7`; 01 `§6.1`–`§6.3`, `§7.10`; 02 `§10.1`, `§10.4`, `§10.6`, `§18.1`, `§18.3`; 03 `§22.3`; 04 `§25.4`, `§29.1`–`§29.4`, `NFR8`, `NFR9`, `D41` | `§6.1` vs `§29.1` disagree on 18 of 21 crate names; `§29.1` splits into 5 binaries (including typo `coded`) vs single-binary `NFR9`/`§18.1`; `NFR8` demands static binaries impossible on macOS and incompatible with `dlopen`/`libudev` on musl; `§10` uses `config.yaml` vs `§6.3` `config.toml`; and `§29.2` dumps multi-GB `index/`/`models/` + `run/codexd.sock` inside macOS `Application Support` (bloating Time Machine and risking 104-byte `sun_path` overflow). | Standardize on **two** binaries (`codex` multicall + `codex-elevated`), one merged Cargo workspace manifest, and `config.toml` everywhere; rewrite `NFR8` as self-contained binary linking only OS base libs (replace `libudev` with pure-Rust netlink); keep evictable `index/`/`models/`/`seeds/`/`catalogs/` in `~/Library/Caches/codex` (`com_apple_backup_excludeItem`), durable state in `~/.local/state/codex` (or `Application Support`), and short sockets in `$TMPDIR/codex/d.sock` (macOS, ~49 B prefix) / `$XDG_RUNTIME_DIR/codex/d.sock` (Linux, `/tmp/codex-$UID/d.sock` `0700` fallback). | Reconcile `§29` directly to `§6.1`/`§6.3`/`§18.1` (`codex` + `codex-elevated`, `config.toml`, XDG/Apple cache vs state split, short runtime socket), fix `coded` → `codexd` and `NFR8` static wording. |
| **C87-24** | `[PERFECTION]` | L3-12 | 01 `§4.2`; 03 `§21.10`, `§22.5`; 04 `§24.5`, `§25.5`, `§28.1`, `§29`, `NFR2`, `NFR3`, `NFR5`, `NFR17`–`NFR18`, `NFR23`, `NFR62`, `NFR64` | `§29` mandates `"Rust on tokio"` without pool isolation, actor ownership, or backpressure limits; running blocking `flock`/`F_FULLFSYNC`/SQLite/ONNX/scans on tokio workers breaks `NFR2`/`NFR3`/`NFR17`/`NFR62`, and unbounded IPC push queues let a paused client OOM the daemon (`NFR5`). | Specify four isolated execution planes in `§29` (2–4 thread tokio IPC/timers; bounded `rayon` CPU pool; dedicated OS threads for commit, SQLite WAL, and journal batching; dedicated ONNX worker with capped `intra_op`), cancellation-safe actor handoff via `mpsc`+`oneshot`, `ArcSwap`/`DashMap` read hot paths, and 256-frame bounded subscriber queues transitioning slow consumers to `Lagged { epoch, seq }`. | Document mandatory `spawn_blocking` isolation for disk/SQLite/ONNX work and add a 256-frame per-subscriber drop-and-resync bound in `§29.3`. |
| **C87-25** | `[PERFECTION]` `[CROSS-LINK]` | L2-13, L2-16 | 01 `§7.13`; 02 `§10.5`; 03 `§21.6`–`§21.7`; 04 `D8`, `Annex L.4` | APFS volumes share container pools and purgeable space (`df` double-counts free space); `cfprefsd` buffers writes so plist `mtime` lags, and `defaults write -dict-add` cannot edit nested dicts; Linux `disk.fill` over `f_bfree` misreports 95% at `ENOSPC`; and `ps eww`/`/proc/pid/environ` observe initial `execve` env only. | Expose APFS `container_id` + `purgeable_bytes`/`available_important_bytes`; use `defaults export` + short TTL (1–5 s) for reads and `defaults import <domain> -` (after CAS) for nested dict/array writes; compute Linux `mount.used` from `f_bavail`; replace `df` subprocesses with direct `statvfs(2)`/`getfsstat(2)`; tag `§10.5` runtime env entries `@observed_at = "exec"`. | Document APFS pool caveat and `@observed_at = "exec"`, align `D8` with `§7.13` (`defaults export` read + short TTL), and fix Linux `f_bavail` formula in `§21.6`. |
| **C87-26** | `[SOUNDNESS]` `[PERFECTION]` `[ENABLER]` | L1-13, L4-14 | 00 `§1.6`, `§1.9`, `Annex E`; 04 `Annex B`, `Annex D`, `Annex F`, `Annex G`, `Annex H`, `Annex J`, `Annex K`, `Annex L`, `P15` | `P1–P10` collides between Constitution Principles (`§1.6`) and Write-Path Property Tests (`Annex J.1`); `D108` is duplicated with conflicting Nix installers; superseded requirements (`R69`, `R89`, `R171`) stay active; `§27.15` R-citations are off by one; 15+ remapped section ranges and `Annex G.1` are broken/incomplete; and `Annex J` lacks invariants for language, planes, leases, 3-way rollback, multi-witness verification, session recovery, and `sys` parity. | Apply every row of Section 2's patch table; rename `Annex J.1` invariants to `INV1–INV10` and add `INV11–INV18` covering all post-v0.1 subsystems; build a CI **Spec Referential-Integrity Linter** (extending `Annex K`) checking every `§N.M`, range, ID table, `E_*` code, and `Annex G.1` coverage on every commit. | Apply Section 2's patch table mechanically and rename `Annex J.1` `P1–P10` → `INV1–INV10` (deferring `INV11–INV18` and the CI linter to v2.2). |

---

### Tier 3 — Force-Multiplier Enablers & Cross-Chapter Unifications

| ID | Class Tag(s) | Source Lens(es) | Affected Slice & §/ID | Diagnosis / Opportunity | Option A (Recommended) | Option B (Conservative) |
|---|---|---|---|---|---|---|
| **C87-27** | `[ELEVATION]` `[INTRA-LINK]` `[CROSS-LINK]` | L1-7, L2-6, L4-3 | 00 `§1.8`; 01 `§7.4`, `§7.8`–`§7.9`, `§8.6`, `§9.6`, `§10.1`–`§10.5`; 02 `§11.4`, `D24`, `D60`–`D64`, `D82`, `R35`, `R94`–`R101` | `@layers` (`§7.8`) and `@planes` (`§10.1`) duplicate configuration precedence, misstate a branching poset (`user-login` ∥ `user-shell`, `agent` ∥ `shell`) as a linear chain, collide dynamic `@<plane>` facets (`env.TMPDIR@agent:claude`) with closed `@facet` names (`§7.4`), misstate `launchctl setenv` as reaching `gui/<uid>`, cannot express `PATH` prepend/append, and fragment provenance across five separate enums. | Unify `§7.8` and `§10.1` into one **Scope Stack Poset** addressed via structured facet `env.TMPDIR@scope["program"]` (or `@layers.<scope>`) with per-cell merge semilattice (`LastWins`, `ListPrepend`/`Append`, `SetUnion`, `Constrain`); remove `launchctl setenv` from `gui/<uid>` claims (LaunchAgent plist only); collapse all five provenance vocabularies into one `@prov { confidence, origin, source_ref, observed_at, tool_version? }`. | Keep `§7.8` (file layers) and `§10` (env planes) separate, but fix `§10.1` to declare a DAG poset, retire bare `@user` in `§10.3`, quote `agent:<id>` facets (`@"agent:claude"`), and correct `launchctl setenv` in `§10.4`/`R99`/`D64`. |
| **C87-28** | `[ELEVATION]` `[INTRA-LINK]` | L1-9, L4-9 | 02 `§11.5`; 04 `§25`, `§26`, `D11`, `D27`, `D85`, `D125`, `R41`, `R196`, `NFR14`, `NFR46`, `Q59`, `Annex I.5` | Unreviewed `§25` and new `§26` specify the same recall pipeline with conflicting chunk sizes (`512` vs `64–128`), kind-mixing rules, eval sets (`250` vs `200–500/kind`), and three competing model-tier definitions (`full`/`lite` in `§I.5`, `minimal`/`balanced`/`generous` in `§26.8`, and `1.7B` `llama.cpp` in `§11.5`). | Merge `§25` and `§26` into one authoritative Discovery & Retrieval chapter (keeping `§25`'s card schema, sidecar layout, and `pkg.describe` rules, and adopting `§26`'s per-kind ranking, build-time classifier, and unified 3-tier ONNX/parser stack `D125`), marking `D27`/`R41`/`§I.5` superseded. | Keep both chapters with an explicit boundary (`§25` = storage/cards/fetch, `§26` = signals/fusion/models), delete duplicated model/chunk/eval text from `§25` and `§I.5`, and point `§11.5`/`Q59` at `D125`'s 3 tiers. |
| **C87-29** | `[ENABLER]` `[CROSS-LINK]` | L1-12 | 01 `§8.6`; 02 `§11.4`, `§15.5`, `§16.2`; 04 `§27.5`, `§27.15` (items 4, 7, 10), `§28.2`, `R207`, `R209`, `D131`, `D132` | Typed switch schemas (`ExistingPath`, `CreatablePath`), toolcards, and typed contracts are already paid for, yet `GraphAnchor` read sets, `§28.2` prefix leases, `§15.5` risk classes, parallel commutativity, and `R209` "no undeclared effects" checks are modeled as four separate mechanisms. | Add `effect: EffectSignature` (`read_path`, `write_path`, `create_path`, `delete_path`, `pkg_mutate`, `net_io`, `pure`) to toolcard option schemas and implement one pure `derive_effects(&Contract<Resolved>) -> EffectSummary` feeding `GraphAnchor`, prefix leases, parallel commutativity, risk class, and `R209` post-execution delta audits. | Derive read/write path sets from existing `ExistingPath`/`CreatablePath` switch types in `§8.6` to populate `§28.2` leases and `§15.5` risk classes, leaving `R209` undeclared-effect auditing to manual node annotations. |
| **C87-30** | `[ENABLER]` `[CROSS-LINK]` | L3-9, L3-15 | 02 `§15.9`, `§16.10`, `§17.2`, `§18.5`, `§19.2`, `§19.6`; 03 `§22.3`, `§23.3`; 04 `§24.6`, `§27.15`, `D15`, `D132`, `R210` | The engine computes separate ad-hoc digests (`blake3` for files/snapshots, `sha256` for session footers, ununified `confirm_token` plan vs single-file hashes, `idem_key` fingerprints) and tracks peers/jobs by raw PID. | Standardize on `BLAKE3` everywhere (adding `prev_hash` chaining to `audit.jsonl` and `.session` for tamper-evident verification); define one canonical `PlanDigest(Blake3)` reused for `confirm_token` (generalized to `Mutation \| Contract` and consumed atomically in `state.db`), `idem_key` fingerprint, `PlanKey`, and PROV-O/OpenLineage export; pair `SO_PEERCRED`/`getpeereid` with `SO_PEERPIDFD` (Linux) / `LOCAL_PEERTOKEN` (macOS). | Generalize `confirm_token` in `state.db` to support both `Mutation` and `Contract` scopes and unify on `BLAKE3` for `PlanDigest` and `idem_key`, deferring log hash-chaining and `SO_PEERPIDFD`. |
| **C87-31** | `[ENABLER]` `[SOUNDNESS]` | L2-17, L2-18 | 00 `§1.8`; 02 `§15.5`–`§15.6`, `§16.7`; 03 `§21.6`, `§21.11`; 04 `§24.5`, `§28.3`, `NFR3`, `NFR27` | Process-group `SIGKILL` leaks `setsid()`-escaped descendants and 1 Hz polling misses short-lived children in `fg`; meanwhile snapshots and multi-GB move staging copy/compress bytes even on CoW filesystems (APFS/Btrfs/XFS). | Track job process trees natively via transient `systemd --user` cgroup v2 scopes (`cgroup.procs`, `cpu.stat`, leak-free `cgroup.kill`; `PR_SET_CHILD_SUBREAPER`+`pidfd` fallback) on Linux and `kqueue EVFILT_PROC NOTE_TRACK` + `proc_listchildpids` on macOS; add a CoW `clonefile(2)`/`FICLONE` fast path in `§24.5` snapshots and large-file undo staging (falling back to `.zst` on `EXDEV`/ext4). | Add `clonefile(2)`/`FICLONE` opt-in fast path for large-file snapshots (> 1 MB) and walk descendant PIDs via `proc_listchildpids`/`/proc` on cancel without requiring systemd transient scopes. |
| **C87-32** | `[ELEVATION]` `[ENABLER]` `[BLINDSPOT]` | L4-15 | 02 `§17.2`, `§18.6`; 03 `§21.14.1`; 04 `§29.5`, `Annex C` (`NFR1–NFR64`), `Annex I` | 64 quantitative NFR budgets have no runtime introspection surface beyond coarse `status` fields, leaving resolver stalls, watcher storms, lease contention, and frame drops invisible to users and agents. | Expose read-only engine telemetry cells under `eng.metrics.*` (`resolvers.<domain>`, `watchers`, `leases`, `recall`, `tui`) reusing `§21.14.1`'s `@hist` ring primitive so existing widgets and `codex-lang` profile the engine live. | Add structured latency/watcher/lease counters to `status --verbose` JSON output without adding new graph cells or `@hist` rings. |
| **C87-33** | `[ENABLER]` | L4 Enabler Catalogue | 01 `§7.8`–`§7.9`, `§7.12`, `§7.14`, `§8.6`, `§10.3`, `§10.5`; 02 `§11.2`, `§11.4`, `§12.5`, `§13.8`, `§16.12`; 03 `§21.6`, `§22.2`, `§22.6`; 04 `§27.8`, `§27.10`, `§27.15`, `R130`, `R210` | Eight high-value user/agent capabilities are already paid for by existing snapshots, CST validators, planes, toolchain locks, sessions, and PROV-O exporters yet remain unexposed. | Register as built-in pure routines/verbs (Ring 2): `sys.diff(t1, t2)` / `comp.<name>@drift`, `session.<id>~extract-chain`, `chain.check_portability(<toolchain-id>)`, `cell@dependents` blast radius, `comp.<name>@doctor`, `contract.compare(planA, planB)`, `txn.<id>~bundle` redacted incident export, and `host.help` passive micro-pane trigger. | Ship only `comp.<name>@doctor` and `txn.<id>~bundle` in v1.1 (highest operational debugging leverage) and record the remaining six as post-v1.1 extension recipes. |

---

### Tier 4 — Strategic Blind Spots & Horizon Hardening (v2.2 → v3.0)

| ID | Class Tag(s) | Source Lens(es) | Affected Slice & §/ID | Diagnosis / Opportunity | Option A (Recommended) | Option B (Conservative) |
|---|---|---|---|---|---|---|
| **C87-34** | `[BLINDSPOT]` `[SOUNDNESS]` `[CROSS-LINK]` | L2-8, L4-13 | 00 `§1.8`; 02 `§14.7`, `§15.3`, `§15.5`–`§15.6`, `§18.1`, `§18.3`; 04 `§27.13` | On macOS, a `LaunchAgent` daemon does not inherit Terminal's TCC grants (Full Disk Access, `~/Downloads`/`~/Pictures` Folder Privacy, `Photos.sqlite`, `osascript` Automation), causing Walk A to fail with `EPERM` under the daemon even when CLI fallback succeeds. | Add `E_TCC_DENIED` to `§17.3`/`§24.8` with exact System Settings remediation hints, add `sys.security.tcc` / `codex doctor --tcc` probe at `codex service install`, declare TCC prerequisites in dry-run preconditions, and package the macOS LaunchAgent inside a signed minimal `.app` bundle with `Info.plist` usage descriptions. | Add `E_TCC_DENIED` detection + `codex doctor --tcc` diagnostic command and document manual Full Disk Access / Automation grant steps in `§18.3`, deferring `.app` bundle packaging until signed releases. |
| **C87-35** | `[BLINDSPOT]` `[SOUNDNESS]` | L2-9 | 01 `§7.13`–`§7.14`; 02 `§10.7`, `§14.7`, `§18.1`; 03 `§21.6`; 04 `Q17`, `Annex I.5`, `Annex L.2`–`L.4` | `/proc/meminfo` and `lscpu` ignore Linux cgroup v2 limits (causing OOM kills when loading models inside containers); `systemd --user` linger requires root/polkit (killing detached jobs on SSH logout); `libsecret`/`gsettings`/macOS Keychain fail in headless SSH/containers; and `hidepid=2` restricts `/proc/<pid>` visibility without `partial` marking. | Read `/sys/fs/cgroup/memory.max` and `cpu.max` on Linux and expose `sys.memory.effective_limit_bytes` + `sys.virtualization.container` (driving model tier selection); warn on `wait: detach` when linger is disabled; surface `E_KEYRING_LOCKED` with an opt-in headless secret provider (env-fd/encrypted store); mark `hidepid=2` process/port cells `partial`. | Read cgroup v2 `memory.max` for model-tier gating (`Q17`) and document no-linger and headless-keyring degradation warnings in `§18.1` and `§10.7`. |
| **C87-36** | `[BLINDSPOT]` | L4 Blind-Spot Horizon | 02 `§13.2`, `§13.5`, `§13.8`; 04 `NFR5`, `NFR59`, `NFR60` | Parsing `422.8 MB` nixpkgs `packages.json`, `32.9 MB` Homebrew `formula.json`, or `24.5 MB` `lsregister -dump` in-process spikes daemon RSS orders of magnitude above `NFR5` (`≤ 60 MB`) with allocator fragmentation that glibc/macOS rarely returns to the OS. | Execute catalogue ingestion and `lsregister` parsing inside a short-lived streaming worker subprocess (`codex internal ingest`) that writes directly into SQLite/mmapped binary cache files and exits, keeping the long-lived daemon RSS strictly within `NFR5`. | Use `serde_json` streaming deserializer (`Deserializer::from_reader`) in-process with `jemalloc` `MALLCTL` decay tuning (`dirty_decay_ms`) and explicit post-ingest arena purge. |
| **C87-37** | `[BLINDSPOT]` `[SOUNDNESS]` | L1-11, L2-6, L2-10, L3-16, L4 Blind-Spot Horizon | 01 `§7.6`; 02 `§13.8`, `§18.3`, `§19.4`; 04 `§24.5`, `§27.5`, `NFR4`, `Annex I.4` | Five edge-case hazards remain unaddressed: (1) `flock` returns `ENOLCK`/`EOPNOTSUPP` on NFS/SMB/FUSE mounts; (2) atomic temp files fail in read-only parent directories (container bind-mounts) and leak orphan `.codex.*.tmp` files after `SIGKILL`/`ENOSPC`; (3) runtime socket directories in shared `/tmp`/`$TMPDIR` are vulnerable to local-user squatting; (4) POSIX filenames containing `\n` or leading `-` corrupt `CommandProxy` line-splitting and inject flags when tools lack `--`; and (5) `x86_64-darwin` nixpkgs drop (`71` attrs) and `NFR4` offline exceptions are misstated. | Fail closed (`E_UNSAFE_PATH`) on `flock` `ENOLCK`/`EOPNOTSUPP` with explicit `--allow-network-fs` CAS-only opt-in; return `E_DIR_NOT_WRITABLE` for read-only parent dirs (opt-in `--in-place` with snapshot) + startup sweep of dead-PID `.codex.*.tmp` files; enforce `mkdir(0700)` + `lstat` `uid == euid` + `!S_ISLNK` on runtime socket dir bind/connect; prefer `-z`/`-0`/JSON codecs and prefix relative `-`-leading filenames with `./` in `§27.5`; mark `x86_64-darwin` Homebrew-primary (`§I.4`) and list all opt-in network ops in `NFR4`. | Verify runtime socket dir `0700`/ownership, sweep dead-PID `.codex.*.tmp` files, prefix leading-`-` operands with `./` when `--` is unverified, and update `§I.4`/`NFR4`, leaving network-FS `flock` and read-only parent dirs as documented refusals. |

### M.5 Lens 1–4 finding index (all 62 findings)

Each row is a finding of the four lens reports; every one is absorbed in the chapter/section it
names and carried into the C87 items above (the class tags and the full diagnosis/evidence are in
`docs/1-specification/04-review/out/lens*.md`). `L1-*` map to C87-1…16, 19, 21–30; `L2-*` to C87-1, 3, 6, 7, 11,
13, 15, 18, 22–25, 31, 34–37; `L3-*` to C87-1–5, 9–14, 16, 19, 24, 27, 29–31; `L4-*` to C87-6–8,
17–20, 22–24, 28, 32, 33, 34, 36.

| ID | Class | Finding | Disposition |
|---|---|---|---|
| L1-1 | `[SOUNDNESS]` | [SOUNDNESS] `enum Value` omits first-class types and contradicts totality of equality/ordering | absorbed — see body amendments and C87 items |
| L1-2 | `[SOUNDNESS]`, `[PERFECTION]` | [SOUNDNESS] [PERFECTION] `CellPath` and `codex-lang` grammars (§7.2, §8.2) fail to parse the specification's own expressions and collide on `?` and `-` | absorbed — see body amendments and C87 items |
| L1-3 | `[SOUNDNESS]` | [SOUNDNESS] Postfix child-before-verb fallback (§8.4) causes silent data-dependent semantic hijacking | absorbed — see body amendments and C87 items |
| L1-4 | `[SOUNDNESS]`, `[BLINDSPOT]` | [SOUNDNESS] [BLINDSPOT] Write-gate durability contradiction, three-way rollback algebraic impossibility, and overlay phantom reads | absorbed — see body amendments and C87 items |
| L1-5 | `[SOUNDNESS]`, `[ELEVATION]` | [SOUNDNESS] [ELEVATION] Three drifting schemas for `Plan` (§15.5), `Contract` (§16.2), and `Chain` (§27.1), plus incompatible priority and error enums | absorbed — see body amendments and C87 items |
| L1-6 | `[SOUNDNESS]` | [SOUNDNESS] `PlanKey` omits execution context and temporal bucket, causing cross-grant cache poisoning and stale date plans | absorbed — see body amendments and C87 items |
| L1-7 | `[SOUNDNESS]`, `[ELEVATION]`, `[INTRA-LINK]` | [SOUNDNESS] [ELEVATION] [INTRA-LINK] Two unreconciled precedence models (`@layers` §7.8 vs `@planes` §10.1), non-linear poset misstated as a chain, and §9.6 contradiction | absorbed — see body amendments and C87 items |
| L1-8 | `[SOUNDNESS]`, `[INTRA-LINK]` | [SOUNDNESS] [INTRA-LINK] `sys` root-sovereignty conflict, three divergent `sys` path schemas, and `ip -j route` / NFR1 contradictions | absorbed — see body amendments and C87 items |
| L1-9 | `[SOUNDNESS]`, `[ELEVATION]` | [SOUNDNESS] [ELEVATION] Unreviewed §25 vs new §26: conflicting retrieval specs and mathematically impossible RRF score bands | absorbed — see body amendments and C87 items |
| L1-10 | `[SOUNDNESS]` | [SOUNDNESS] Crate workspace, binary count, config format, and state directory contradictions (§6.1/§6.3/§18.1 vs §29.1/§29.2) | absorbed — see body amendments and C87 items |
| L1-11 | `[BLINDSPOT]`, `[CROSS-LINK]` | [BLINDSPOT] [CROSS-LINK] Daemon upgrade-rollback trap on `state.db` schema migration, Linux `inotify` exhaustion, and `x86_64-darwin` support cliff | absorbed — see body amendments and C87 items |
| L1-12 | `[ENABLER]`, `[CROSS-LINK]` | [ENABLER] [CROSS-LINK] Static effect & read/write-set inference from typed `Contract` + Toolcards | absorbed — see body amendments and C87 items |
| L1-13 | `[SOUNDNESS]`, `[PERFECTION]`, `[ENABLER]` | [SOUNDNESS] [PERFECTION] [ENABLER] Ledger hygiene failures: `P1–P10` ID collision, duplicate `D108`, off-by-one R citations, unreviewed Annex J gaps, and Edition-1 cross-reference rot | absorbed — see body amendments and C87 items |
| L2-1 | `[SOUNDNESS]` | `[SOUNDNESS]` `flock` + `rename(2)` Inode-Replacement Race Clobbers Concurrent Writes | absorbed — see body amendments and C87 items |
| L2-2 | `[SOUNDNESS]` | `[SOUNDNESS]` Impossible POSIX Process Re-Attachment in PTY Handover + `SIGTTOU` / Async-Signal Safety Bugs | absorbed — see body amendments and C87 items |
| L2-3 | `[SOUNDNESS]` | `[SOUNDNESS]` Service Upgrade Handoff Deadlocks on `launchd` and Job Adoption Cannot `waitpid` Reparented Children | absorbed — see body amendments and C87 items |
| L2-4 | `[SOUNDNESS]` | `[SOUNDNESS]` `mv -n` Used as `dry_run` Mutates Disk, and Unexpanded `~` in Shell-Less `argv` Fails `ENOENT` | absorbed — see body amendments and C87 items |
| L2-5 | `[SOUNDNESS]` | `[SOUNDNESS]` `fchmod` After `system.posix_acl_access` Corrupts Linux ACLs; `fcopyfile` / `setxattr` Fail on Protected Kernel Xattrs | absorbed — see body amendments and C87 items |
| L2-6 | `[SOUNDNESS]` · `[INTRA-LINK]` | `[SOUNDNESS]` Seven Unreconciled Cross-Chapter Platform & Binary Contradictions | absorbed — see body amendments and C87 items |
| L2-7 | `[SOUNDNESS]` · `[BLINDSPOT]` | `[SOUNDNESS]` Path Containment TOCTOU, APFS Case/Unicode Aliasing, Firmlinks & Bind-Mount Lease Bypasses | absorbed — see body amendments and C87 items |
| L2-8 | `[BLINDSPOT]` · `[SOUNDNESS]` · `[CROSS-LINK]` | `[BLINDSPOT]` macOS TCC (Full Disk Access, Folder Privacy, Automation) Breaks the `LaunchAgent` Daemon Split-Brain | absorbed — see body amendments and C87 items |
| L2-9 | `[BLINDSPOT]` · `[SOUNDNESS]` | `[BLINDSPOT]` Linux Container/Cgroup Limits, Non-Systemd Environments, `nethogs` Privilege, and `sys` / Annex L Factual Errors | absorbed — see body amendments and C87 items |
| L2-10 | `[BLINDSPOT]` | `[BLINDSPOT]` System Sleep/Wake Clock Divergence and Read-Only Parent Directory / Orphaned Temp File Failure Regimes | absorbed — see body amendments and C87 items |
| L2-11 | `[SOUNDNESS]` · `[INTRA-LINK]` | `[SOUNDNESS]` Durability Inversion: `F_FULLFSYNC` on Best-Effort Journal vs. Plain `fsync` on Authoritative Write Gate | absorbed — see body amendments and C87 items |
| L2-12 | `[SOUNDNESS]` · `[ELEVATION]` | `[SOUNDNESS]` Linux `inotify` Watch-Limit Exhaustion, Non-Recursiveness & Atomic-Rename Watch Detachment | absorbed — see body amendments and C87 items |
| L2-13 | `[CROSS-LINK]` · `[INTRA-LINK]` | `[CROSS-LINK]` `cfprefsd` Stale-mtime Blind Spot, Exec-Time Stale Process Env, and `sys.net.ports` 4-Way Collision | absorbed — see body amendments and C87 items |
| L2-14 | `[ELEVATION]` · `[SOUNDNESS]` | `[ELEVATION]` Eliminate the `_codex` Multi-User Broker Daemon via Read-Only OS Page-Cache `mmap` Sharing | absorbed — see body amendments and C87 items |
| L2-15 | `[ELEVATION]` · `[CROSS-LINK]` | `[ELEVATION]` Separate the File Write Gate (§24) from an Imperative/API Mutation Gate for `container`, `defaults`, `launchctl`, `net`, and `pkg` | absorbed — see body amendments and C87 items |
| L2-16 | `[PERFECTION]` | `[PERFECTION]` Bare-Metal Hardening Details for `openat2`, `APFS` Space Accounting, and `defaults` Plist Typing | absorbed — see body amendments and C87 items |
| L2-17 | `[ENABLER]` · `[SOUNDNESS]` | `[ENABLER]` Kernel-Native Process-Tree Tracking (`kqueue EVFILT_PROC` + Linux Cgroups v2 / `pidfd_open`) Replaces Polling & Fixes Escaped-Child Cancellation | absorbed — see body amendments and C87 items |
| L2-18 | `[ENABLER]` | `[ENABLER]` Copy-on-Write Clones (`clonefile(2)` / `FICLONE`) for Instant, Zero-Byte Snapshots and Undo Staging | absorbed — see body amendments and C87 items |
| L3-1 | [SOUNDNESS] | [SOUNDNESS] `flock`-on-replaced-inode race, parent-path TOCTOU, and `E_VERIFY` clobber in the write gate | absorbed — see body amendments and C87 items |
| L3-2 | [SOUNDNESS] | [SOUNDNESS] Unconstrained `exec` `argv`/`stdin_path` and `fs.*` reads bypass grants, write gate, and `@secret` masking | absorbed — see body amendments and C87 items |
| L3-3 | [SOUNDNESS] | [SOUNDNESS] `own_writes` ordering contradiction, unbounded retention, and dirty-overlay read isolation hazards | absorbed — see body amendments and C87 items |
| L3-4 | [SOUNDNESS] | [SOUNDNESS] Path-prefix lease AB-BA deadlocks, TTL split-brain without fencing, and view/alias bypass | absorbed — see body amendments and C87 items |
| L3-5 | [SOUNDNESS] | [SOUNDNESS] Daemon upgrade `SCM_RIGHTS` fd leak on macOS, rollback socket loss, and unadoptable reparented child exit codes | absorbed — see body amendments and C87 items |
| L3-6 | [SOUNDNESS] | [SOUNDNESS] Index-time `--help` execution of untrusted `$PATH` binaries and span-slicing poisoning of `dry_run` | absorbed — see body amendments and C87 items |
| L3-7 | [SOUNDNESS] | [SOUNDNESS] PTY relay bidirectional deadlock, cancellation corruption, escape-sequence injection, and `auto`-handover escalation | absorbed — see body amendments and C87 items |
| L3-8 | [SOUNDNESS] | [SOUNDNESS] Secret leakage via unparsed chunks, unspecified `@secret` spawn injection, and unhardened state permissions | absorbed — see body amendments and C87 items |
| L3-9 | [SOUNDNESS] | [SOUNDNESS] `codex-elevated` root-helper attack surface and `confirm_token` multi-node contract gap | absorbed — see body amendments and C87 items |
| L3-10 | [SOUNDNESS] | [SOUNDNESS] Mutating or compacting mmapped vector sidecars causes Rust UB (`SIGBUS` / data race) | absorbed — see body amendments and C87 items |
| L3-11 | [ELEVATION] | [ELEVATION] Unify write serialization, leases, and containment into one `(DevIno)` Resource Coordinator + OS sandbox | absorbed — see body amendments and C87 items |
| L3-12 | [PERFECTION] | [PERFECTION] Explicit executor topology, cancellation-safe actors, and bounded backpressure channels for Annex I budgets | absorbed — see body amendments and C87 items |
| L3-13 | [INTRA-LINK] | [INTRA-LINK] Reconcile five internal contradictions across security, scheduling, journaling, and workspace layout | absorbed — see body amendments and C87 items |
| L3-14 | [CROSS-LINK] | [CROSS-LINK] `machine`-mode epoch split, `StreamHandle` leak vector, and `codex-lang` memory/fuel limits | absorbed — see body amendments and C87 items |
| L3-15 | [ENABLER] | [ENABLER] Unify `BLAKE3` into hash-chained logs, one universal `PlanDigest`, and `pidfd`/`audit_token_t` identity | absorbed — see body amendments and C87 items |
| L3-16 | [BLINDSPOT] | [BLINDSPOT] macOS APFS case/Unicode quirks, socket squatting, `flock` on NFS/FUSE, process-group escapes, and async-signal-unsafe handover restore | absorbed — see body amendments and C87 items |
| L4-1 | `[ELEVATION]` `[CROSS-LINK]` | [ELEVATION] Decouple the Specification into a Three-Ring Concentric Architecture (Kernel, Grounding, Workspace) | absorbed — see body amendments and C87 items |
| L4-2 | `[SOUNDNESS]` `[ELEVATION]` `[CROSS-LINK]` | [SOUNDNESS] Root Taxonomy Schism: `sys` Single-Root Mandate vs. 22 Scattered Peer Namespaces | absorbed — see body amendments and C87 items |
| L4-3 | `[ELEVATION]` `[INTRA-LINK]` `[CROSS-LINK]` | [ELEVATION] Unify Four Overlapping Layering, Plane, and Provenance Models | absorbed — see body amendments and C87 items |
| L4-4 | `[ELEVATION]` `[CROSS-LINK]` `[SOUNDNESS]` | [ELEVATION] Unify the Three Disconnected Execution Surfaces into One Contract IR and One MCP Surface | absorbed — see body amendments and C87 items |
| L4-5 | `[SOUNDNESS]` `[PERFECTION]` `[CROSS-LINK]` | [SOUNDNESS] Flagship Dry-Run Defect (`mv -n` Mutates Disk) and Missing Partial-Iteration Compensation Algebra | absorbed — see body amendments and C87 items |
| L4-6 | `[SOUNDNESS]` `[BLINDSPOT]` `[CROSS-LINK]` | [SOUNDNESS] Write-Gate Concurrency & Integrity Holes: `flock` Across `rename`, Overlay Poisoning, and Tool-Node Bypass | absorbed — see body amendments and C87 items |
| L4-7 | `[SOUNDNESS]` `[BLINDSPOT]` `[CROSS-LINK]` | [SOUNDNESS] POSIX `waitpid` Impossibility and PID Reuse Break Daemon Update Job Adoption | absorbed — see body amendments and C87 items |
| L4-8 | `[BLINDSPOT]` `[CROSS-LINK]` `[SOUNDNESS]` | [BLINDSPOT] Forward `state.db` Migrations Break Two-Generation Rollback, and `D118` Breaks `machine`-Mode Upgrades | absorbed — see body amendments and C87 items |
| L4-9 | `[SOUNDNESS]` `[INTRA-LINK]` `[PERFECTION]` | [SOUNDNESS] Retrieval & Model Stack Contradictions: Impossible RRF Score Bands, 12×–50× Rerank Budget Overflow, and Three Conflicting Tier Definitions | absorbed — see body amendments and C87 items |
| L4-10 | `[PERFECTION]` `[INTRA-LINK]` `[SOUNDNESS]` | [PERFECTION] `codex-lang` Lexical Scoping Poisoned by Implicit `ctx` Prefix Resolution, Grammar Gaps, and Unspecified Predicate Syntax | absorbed — see body amendments and C87 items |
| L4-11 | `[SOUNDNESS]` `[BLINDSPOT]` `[CROSS-LINK]` | [SOUNDNESS] Compound Security Gaps: Executing Untrusted Binaries at Index Time, Cross-User Leakage in Daemon Segment, and Env-Inheritance Contradiction | absorbed — see body amendments and C87 items |
| L4-12 | `[CROSS-LINK]` `[SOUNDNESS]` `[PERFECTION]` | [CROSS-LINK] Part II vs. Part IV Structural Drift: Divergent Crate Maps, Binary Topologies, and macOS State/Cache/Socket Paths | absorbed — see body amendments and C87 items |
| L4-13 | `[BLINDSPOT]` `[SOUNDNESS]` | [BLINDSPOT] Platform Traps Unaccounted For: macOS TCC/FDA Under `launchd`, APFS Case/NFD Collisions, and `inotify` Watch Exhaustion | absorbed — see body amendments and C87 items |
| L4-14 | `[PERFECTION]` `[INTRA-LINK]` | [PERFECTION] Resolve Edition 2.1 Accretion Artifacts: Contradictory Decisions, Reversed Facts, and Corrupted Cross-Reference Ranges | absorbed — see body amendments and C87 items |
| L4-15 | `[ELEVATION]` `[BLINDSPOT]` `[ENABLER]` | [ELEVATION] Add a First-Class Self-Observability Subtree (`eng.telemetry.*` / `sys.codex.*`) to Enforce the 64 NFR Budgets | absorbed — see body amendments and C87 items |


### M.6 Scheduled later, not omitted

- **Ring 3 (v1.2)** — the full TUI, PTY relay, micro-panes, themes/fonts/motion stay a replaceable
  client over Ring 1 IPC (C87-17); no Ring 1/2 requirement depends on them.
- **Enabler verbs** — `comp.<name>@doctor` and `txn.<id>~bundle` ship in v1.1; the other six
  enablers of C87-33 are recorded as Ring 2 recipes.
- **macOS `.app` bundle packaging** for the LaunchAgent is required by C87-34 and lands with signed
  releases; the `E_TCC_DENIED` code, `codex doctor --tcc` probe and dry-run preconditions are
  already normative.
- **Tier 4 horizon hardening** (C87-34…37) is applied as normative requirements above; items whose
  Option A names a later release (e.g. `--allow-network-fs` opt-in, read-only-parent `--in-place`)
  are written as opt-ins and stay opt-in.

Nothing in the five lens reports is left unaccounted for; the only deliberate reductions are the
Option B alternatives, which the user declined by accepting Option A across the board.


---

## Annex N — Round 15 directive record (model runtime, learning, soft memory tiers)

> **In brief** — *Concept:* the owner's round-15 directive and how it landed: the memory tiers become soft runtime targets; models and assets become an engine-owned runtime (§30); learning becomes a core subsystem (§31) · *Basis:* the round-15 directive, `02-research/learning-and-model-runtime.md` (V300–V312), round-12 model research (V278–V285) · *Stance:* all of it accepted; no finding rejected; what needs a decision later is listed in `../20-implementation` · *Implementation:* D134–D140, R235–R248, NFR65–NFR69, §30–§31, Annex I.6 · *Edges:* the tiers are targets; the eval set for learning does not exist yet

### N.1 What was directed

1. Relax the runtime memory tiers to **soft** targets: `slim` 400–700 MB, `standard` 2.0–2.5 GB,
   `max` 4–5 GB including a local LLM; `max` may become the default if the natural-language path
   warrants it; aim to stay below, do not enforce; the local LLM may serve NL parsing,
   structured output, other engine roles and companionship.
2. Treat models and assets as **engine-owned inputs** — fetched, verified, cached under our
   platform cache dirs, loaded and parameterised by us, not installed via package managers and
   not served by an external daemon (the fastembed philosophy for every role); manage, clean,
   update, upgrade and account for them.
3. Make **learning a core function**: learn from user and agent use — choices, preferences,
   card construction, chain synthesis, sessions, exceptions, selection criteria, parsing of
   execution outputs — across grounding, top-down/bottom-up mapping, indexing and execution,
   locally and inspectably.

### N.2 What landed, by section

| Directive | Where |
|---|---|
| soft tiers (slim 400–700 / standard 2.0–2.5 / max 4–5 GB, max may be default) | §26.8, §30.6, Annex I.6, D134, R235, NFR65 |
| engine-owned asset store, manifests, verification, no package manager/daemon | §30.1–§30.4, §30.8, D135, R236, R240, NFR66 |
| own loaders (`ort`, llama.cpp/ORT GenAI), constrained decoding, no Python | §30.5, §30.9, D136, D140, R237, R239 |
| parameterisation, embedding contract, blue-green | §30.7, R238 |
| lifecycle: ensure/status/verify/update/gc/remove/export/import | §30.8, R240 |
| local LLM roles + companionship | §30.9, D136 |
| learning stores, signals, cases, recipes, bandit, calibration | §31.1–§31.5, D137, R241–R243 |
| optional offline LoRA | §31.6, D139, R244 |
| consent, inspection, export, deletion, receipts | §31.8, D138, R245, NFR67–NFR68 |
| poisoning/drift/eval gates, budgets | §31.9–§31.10, R246, NFR69 |

### N.3 Deferred, with reasons

- **Measured tier RSS** on M-series and x86_64, and the default `max` question, need hardware
  measurement — research task 1 in `docs/2-research`.
- **Grammar coverage** for the full `Contract` JSON Schema and its CPU tax is unmeasured —
  research task 2.
- **Learning evaluation corpus** (held-out decisions, counterfactual replay) does not exist
  yet — it is a build task in 20-12/20-13, not a specification gap.
- **LoRA on-device** measurements come from external sources (round-12 and round-15); the
  engine ships the mechanism and gates it behind an eval, but no adapter ships by default.

### N.4 Research record

`02-research/learning-and-model-runtime.md` (V300–V312) records the round-15 sources:
constrained decoding (llama.cpp GBNF/LLGuidance, ONNX Runtime GenAI, mistral.rs), Rust inference
choices (`ort`, llama.cpp, Candle, mistral.rs), asset-store layouts (HF blobs/snapshots, Ollama
OCI manifests, fastembed cache), and learning/memory systems (Memp, ReMe, Skill-Pro, H-EPM,
CASCADE, MemToolAgent, Forgetful but Faithful, auditable personal memory, Cortex, Mi-Memory).

---

## Annex O — Implementation research: record and amendments (round 16)

**What this annex is.** The implementation-research step (roadmap `3-implementation/20-codex-engine-implementation-research.md`, agenda `R-IMPL-1`…`R-IMPL-14`) produced fourteen item reports (`2-research/2-R1`…`2-R14`), a consolidated report (`2-research/2-10-implementation-research-report.md`), a verification log (`2-research/verification-log.md`, `IR-V1`…`IR-V35`) and a close-out probe pass (`2-research/data/closeout/P1`…`P8`). This edition folds that evidence into the specification. Nothing from v2.6 is deleted: each body amendment below is an insertion or replacement that leaves the older sentence intact where it was not false, and this annex carries the record. Where the research **overturned** a v2.6 claim, the claim is corrected in place and the correction is listed in O.13.

### O.1 Decision and requirement ids minted by this edition

| Id | Decision |
|---|---|
| **D141** | The model-facing NL target is a **bounded IntentFrame**: `objects ≤ 2`, `candidates ≤ 2`, `maxLength` on every string, `minLength: 1` on required strings, no recursion, compact serialisation; the worst-case accepted document must fit inside `max_tokens` computed from the grammar. `Contract<Skeleton>` remains a code-side ADT and is never emitted by the LLM (§30.5). |
| **D142** | Engine pins: `ort =2.0.0-rc.15` and `llama-cpp-2 =0.1.161`, exact, static; `with_auto_device(PreferCPU)` explicit (the `ort` default registers the CoreML EP); declinable features restore LLGuidance. Metal is the default decode path with **one GPU tenant** (§30.5). |
| **D143** | Tier compositions are measured: `standard` uses the small int8 embedder; `max` is the 2B composition with a small embedder and the reranker, or the 4B with the reranker off and the bound raised; the reranker is lazy (§26.8, §30.6). |
| **D144** | D139 (offline LoRA) stays a research switch; its gate is narrowed to four items (retrieval/few-shot comparator on the same 200, counterfactual replay, 2B, a held-out template). The runtime round-trip is no longer a blocker (§31.6). |
| **D145** | Write-gate durability is refused **by mount type**, never by errno; `FICLONE` is used only where the platform supports it (APFS, XFS, Btrfs), ext4 falls back; `RWF_ATOMIC` is not relied on (§24.5, §19.3). |
| **D146** | Derived facts are admitted by an **origin-bound corroboration rule** (k = 2 of 3 independent principals, capped pool, `provisional` tier, taint) (§31.9). |
| **R247** | The manifest records `licence.id`, `derived_from`, `licence_text_sha256`; release manifests are Ed25519-signed (minisign), per file `sha256`, with Cosign/SLSA provenance as the optional external form (§30.3). |
| **R248** | `learn.ranker` is a research switch; the default is the calibrated fusion ranker; the bandit is off (R-IMPL-6). |
| **R249** | Deletion: the six-primitive forget procedure plus `VACUUM` (and close) is the only proven zero-hit path; a receipt is written for each (§31.8). |
| **R250** | NL path: repair ladder is deterministic repair → one **field-scoped** re-ask → deterministic fallback; `finish_reason = length` is a design error, never a parse error (§30.5). |
| **R251** | Retrieval calibration: Platt below ~2,000 judged pairs, isotonic above; evaluation uses the 500-query set (160 fuzzy / 90 lexical / 250 semantic) and 4 × 40 frozen zero-flip sets (§25.8). |
| **R252** | Watch: Linux needs one inotify directory watch (it delivers `IN_MODIFY` for same-size pwrite); macOS adds a file-level companion signal; `IN_Q_OVERFLOW` carries `wd = −1` (§9.3). |
| **NFR70** | Cold load at `-c 4096` is sub-second on Metal for 0.8B (0.64–0.81 s measured) and 1.37–1.45 s CPU-only; first run after install pays a one-off Metal pipeline compile of ~9–10 s which `doctor`/`ensure` warms. |
| **NFR71** | Grammar-constrained decode pays a per-token **sampler** cost of +2.3 to +5.3 ms/token at 600 rules with a 248k vocabulary (§30.5). |
| **NFR72** | `resident_mb` is `ri_resident_size` (Mach) / `smaps_rollup` (Linux), never `phys_footprint`, which overstated the 0.8B process 5.9× (1,532 vs 260 MiB). |
| **NFR73** | Adapter footprint: a 28.9 MB F32 LoRA (0.959 % of parameters) costs 2.36 GB RSS / 7.07 GB footprint while training, 385 s per 100 iterations at 0.8B; training holds the one GPU tenant. |

### O.2 Body amendments applied in this edition

| Where | Amendment |
|---|---|
| §26.8, §30.6 tier table | measured RSS paragraph added after the table (0.8B/2B/4B at 4K; ORT embedder and reranker; tokenizer; the feasible compositions) |
| §30.6 governor | degrade order refined for `max`; `resident_mb` defined as `ri_resident_size`; the "measured from the build" bullet now names the counter |
| §24.5 step 5 | measured barrier and commit latencies added (APFS 4.95/7.99 ms; `F_BARRIERFSYNC` 432 µs vs `F_FULLFSYNC` 3,805 µs; ext4/xfs/NFS) |
| §24.5 step 6 | `FICLONE` note: ext4 has none (EOPNOTSUPP); `RWF_ATOMIC` is EOPNOTSUPP on every tested Linux device |
| §30.5 ladder | truncation is a design error; the repair order is deterministic repair → field-scoped re-ask → fallback |
| §30.5 pins | `ort` CoreML default; `llama-cpp-2` 0.1.161; Metal default, one GPU tenant |
| §9.3 watch | Linux one-watch note and the `wd = −1` overflow caveat |
| §19.3 mount-type | refusal by mount type; NFS `flock` behaves like a local lock |

### O.3 Measured tier numbers (R-IMPL-1, P3, P7)

LLM tiers at 4K context, Q4_K_M, Metal (files in parentheses): **0.8B 793 MiB (508)**, **2B 1,485 MiB (1,222)**, **4B 3,000 MiB (2,614)**; CPU-only adds ~500 MiB at the same context (0.8B: 1,259 vs 764 MiB). Embedders/rerankers, onnxruntime 1.32 CPU EP: bge-small int8 442 MiB peak; EmbeddingGemma-2 Q8 1,484; Qwen3-Embedding-0.6B int8 1,913; bge-reranker-v2-m3 int8 **1,696** (Annex I.6 charged 0.60 GB — 2.8×); fp32 1,785. Tokenizers: 35 MiB at 30k vocabulary, **353 / 382 / 150 MiB** at 250k / 262k / 152k (charge 0.05 GB).

Consequences: `standard` (2.0–2.5 GB) holds **only at its ceiling and only with the small int8 embedder** (2.19 after load, 2.51 peak); with EmbeddingGemma-2 it is 3.60 GB and fails. `max` with 4B@8K + EmbeddingGemma-2 Q8 + the int8 reranker is **7.07 GB**; it holds at 4.20 GB (4B@8K, small embedder, reranker off), 4.28 GB (2B@8K, small embedder, reranker on) or 4.47 GB (4B@16K, small embedder, no reranker).

### O.4 Constrained decoding: the NL frame, the tax, the gate (R-IMPL-2, R-IMPL-4, P1, P2, P8)

- **JSON-Schema → GBNF is lossy on six keywords**: number ranges, `pattern` + length, `patternProperties`, `uniqueItems`, `if`/`then`, and closed-by-default `additionalProperties`. The schema must be pre-linted for these before compilation; the engine validates semantically afterwards regardless.
- **IntentFrame**: 52 rules, 3,721 B; Contract: 600 rules, 51,961 B; compile 2.3–8.1 ms.
- **Tax** (P1): sampler **+4.5 / +2.3 / +5.3 ms/token** for 0.8B / 2B / 4B on Metal (+5.9 / +2.1 / +4.9 CPU), positive in 18/18 and 15/15 paired runs. `eval time` does not show it. This is a **sampler** cost proportional to grammar size and vocabulary.
- **Gate economics** (P2, P8): at fixed caps 0.8B reaches 11.5 % (IntentFrame, cap 224) / 42.0 % (Contract, cap 320) valid ∧ non-empty, with 89 % / 58.5 % truncated and 0 invalid parses; the failure is `finish_reason = length` on `maxItems: 8` loops. With a **bounded** compact grammar (objects ≤2 × candidates ≤2 × `maxLength`, or the flat 8-slot frame) 0.8B reaches **200/200 valid ∧ non-empty, 0 truncated** at 1.3–1.7 s/prompt; compact whitespace alone gives 97.5 %; the unbounded Contract still truncates (7/15 at 1024). Exact match stays the semantic residual: 20 % (flat, 0.8B), 42 % (4B), 6.5 % (flat, 2B).
- **Ladder** (R-IMPL-4): deterministic repair 60 %, field-scoped re-ask 85.5 %, blind re-ask 23.6 % — the blind re-ask is dropped.
- **20-17 exit**: met at 0.8B **iff** the grammar bounds the worst-case document below `max_tokens`; the gate is restated as valid ∧ non-empty at a schema-derived cap with a bounded grammar, value accuracy reported separately.

### O.5 Engine, build and acceleration (R-IMPL-3, P1, P7)

`llama-cpp-2 =0.1.161` (default features off, `common` + `metal`) builds static in 69 s: **10.23 MiB** binary, +34,800 B over the Homebrew link set, no dylib; it vendors **llama.cpp 0.6.0-dev**, while the Homebrew CLI measured here is 1.2.0 — the crate build is ~18 % slower per token and must be re-benchmarked on a crate bump. Cold load 0.8B `-c 4096`: **Metal 0.64–0.81 s**, CPU 1.37–1.45 s, first-ever run **10.04 s** (Metal pipeline compile, 9.0–10.0 s in P7). `ort =2.0.0-rc.15` registers the CoreML EP by default; `PreferCPU` must be explicit. The LLGuidance engine is available behind the crate's `llguidance` feature (1.7.5).

Acceleration: Metal is 1.6–1.9× faster than CPU with a free GPU (16.5–19.3 vs 29–32 ms/token) and slower under contention (36–54 ms/token) — one GPU tenant; MLX is the fastest measured decoder (24–28 ms/token on a 4-bit MLX model, 844 MiB); PyTorch MPS gives no win; ORT has no MPS EP and its CoreML EP is 1.4–3× slower for embeddings, 28–56× for the reranker, and fails on two of four models. Training: MLX on the GPU.

### O.6 Retrieval, learning, deletion, corroboration (R-IMPL-5…R-IMPL-8)

- Evaluation: 500-query set (160 fuzzy / 90 lexical / 250 semantic), 4 × 40 frozen zero-flip sets, calibration on 6,000 judged pairs with binary labels; Platt below ~2,000 pairs, isotonic above.
- Learning: ship the signals and four stores; the bandit ranker stays a research switch (Thompson 635 offers cold / 60 warm, 2,071 if the prior is inverted; UCB1 never recovers in 3,000 offers).
- Deletion: the six-primitive procedure over the 17-node artifact graph; only `VACUUM` plus close gave zero hits — `DELETE`, FTS5 `secure-delete` and `optimize` do not.
- Corroboration: origin-bound rule, k = 2 of 3 independent principals, capped pool, `provisional` tier, taint (k = 2 over a 12-principal pool fails 34.1 % at 10 % compromise).

### O.7 Write gate and platform (R-IMPL-10, R-IMPL-11, P4, P5)

- APFS: write 4.95 ms p50 / 7.99 ms p99; `F_BARRIERFSYNC` 432 µs vs `F_FULLFSYNC` 3,805 µs.
- Linux: fsync 4 KiB 1.338/2.346 ms ext4 vs 0.160/0.705 ms xfs; the §24.5 commit 3.136/4.230 ext4, 0.830/1.795 xfs, 2.746/9.073 NFS (NFS directory fsync is a no-op). `FICLONE`: ext4 **EOPNOTSUPP**, xfs rc 0. `RWF_ATOMIC`: **EOPNOTSUPP** (atomic_write_max_bytes = 0 on loop/virtio). NFS `flock` returns `EAGAIN` on contention like a local lock; the errno trigger never fires. `dm-flakey`: `error_writes` → EIO, journal abort, read-only remount; `drop_writes` → all steps return 0 but the **old bytes survive** a hard stop. Process crash: 0 partial in 1,600 SIGKILLs; leaked temps = pre-rename kills only.
- Peers: `SO_PEERCRED` on a socketpair reports the **creator's** pid, and an unconnected socket returns rc 0 with pid 0 / uid −1; `SO_PEERPIDFD` needs Linux ≥ 6.5 (works on 6.8/6.18/7.0; **musl 1.2.6 headers lack the constant**; after peer exit, a fresh `getsockopt` errors on 6.8 and succeeds on 6.18/7.0). `LOCAL_PEERTOKEN` is not a connect-time attestation.
- Watch: kqueue on a directory gives no event for in-place content writes or `utimes`; inotify gives `IN_MODIFY` on append and same-size pwrite (3–5 µs); inotify overflow reports `wd = −1`; a file watch across an atomic replace dies after `IN_IGNORED`/`NOTE_DELETE`.
- `statvfs(3)` does not exist on macOS (use `statfs`); Ubuntu 26.04 ships uutils `stat` (rejects `-s`); cgroup v2 user delegation on Ubuntu 26.04, operator delegation on Alpine (no user manager).

### O.8 Corpus, cards, licence (R-IMPL-12, R-IMPL-13, R-IMPL-14)

The card-grounding and TUI-relay corpora are built and frozen (`2-R12`, `2-R13`; the relay corpus is the 80-sample set this edition's card seed rules draw on). Licence: **59.0 % of derivative links drop the parent licence**; Hugging Face licence tags are not a trust root; release manifests carry `licence.id`, `derived_from`, `licence_text_sha256`, an Ed25519 minisign signature, per-file `sha256`, and optional Cosign/SLSA attestations.

### O.9 LoRA on-device (R-IMPL-9, P6)

n = 200 at the frozen IntentFrame set: base 21/200 (10.5 %) → adapted **180/200 (90.0 %)** exact; McNemar 0/159 (p < 1e-47); bootstrap delta CI 74–85 pp; every field non-decreasing (the n = 30 "scope regression" was a small-sample artefact); 30.5 min and 28.89 MB adapter. GGUF round-trip **works** on unmerged-name published bases (176/200 = 88 % via `llama-server --lora`), fails on a merged-name base with `attn_gate.weight does not exist in base model` (#33843 open, PR #33869). D144 applies.

### O.10 Errata in v2.6 corrected here

1. "Grammar-constrained decoding costs no measurable per token" — withdrawn; see NFR71 and §30.5.
2. "The embedder costs 0.22 GB and the reranker 0.60 GB" (Annex I.6) — the measured peaks are 0.46 GB (small int8) / 1.49 GB (EmbeddingGemma-2) and **1.70 GB**; 250k-vocab tokenizers cost 0.35–0.38 GB.
3. "`max` 4–5 GB" holds only for the 2B composition with a small embedder or the 4B with the reranker off.
4. "ext4 supports reflink clones" — it does not; "`RWF_ATOMIC` is available on 4.12+" — not on any device tested.
5. "`flock` returns `ENOLCK`/`EOPNOTSUPP` on NFS" — it returns `EAGAIN` and behaves like a local lock; refuse by mount type.
6. "`LOCAL_PEERTOKEN` attests the peer at connect" — it does not; pin the peer record at `accept(2)`.
7. "a kqueue directory watch sees content writes" — it does not; and `statvfs(3)` does not exist on macOS.
8. "§9.13" (cross-reference in the watcher text) does not exist in the document — renumbered to §9.3 in this edition.

### O.11 What remains unmeasured

x86_64 hardware (Rosetta is present but its numbers are not representative), power-loss durability (process crash only), semantic adequacy of the bounded frame on real traffic, the retrieval/few-shot comparator for the adapter, counterfactual replay, the bounded Contract grammar census at n > 15, embedding inversion on our own codes, and the embedding-quality question (RSS only was measured).

---

## Annex P — Round 17 directive record (the program surface)

**What the directive asked.** Specify, across the document, the standing assumption that a host
exposes a **program surface** — every program, where it came from, what documentation it carries,
what it does, how it is used, what its arguments are and of what kind — and that the engine
accounts for all of it: discovery, acquisition, scanning, indexing, filing, cataloguing,
describing, annotating, populating values and uses, for system programs and user-installed ones,
on macOS and on Linux; with **all** the documentation that can be found (not only `--help`), the
configuration options and parameters (defaults included), the commands and subcommands, and the
per-OS datasets that follow, so that the local models can be measured on that task.

### P.1 What this edition adds

- **§32** — the chapter: the surface assumption and its three classes (§32.1), origin and
  provenance (§32.2), the documentation forms and the help-form space (§32.3), the `ProgramSpec`
  record (§32.4), the argument model (§32.5), subcommands (§32.6), the harvest pipeline (§32.7),
  the per-OS datasets and the model ladder (§32.8), safety and trust (§32.9), the Rust blueprint
  (§32.10).
- **In-place**: §7.5 `bin` domain gains `bin.<name>.spec.*`; §13 names the program surface as a
  third source beside the file-type universe and the package catalogues; §30.9 gains role 6
  (documentation → program spec).
- **Ids**: D147–D152, R253–R263, NFR74–NFR78 (below).

### P.2 Decisions

| Id | Decision |
|---|---|
| **D147** | The program surface is a first-class part of the graph: every program in the standard directories and package prefixes is a `bin.<name>` node with a `ProgramSpec`; the surface is enumerated per host, not fetched on demand. |
| **D148** | Documentation means **all** forms found: man pages (all sections), info, `/usr/share/doc`, `/usr/share/help`, completion definitions, package metadata, `whatis`/`apropos`, language-tool docs, and every help form (`--help`, `-h`, `-help`, `-?`, `--usage`, `-H`, `help`, `h`, `?`, `usage`, `help <subcommand>`, `--manual`). A form counts by its result (output shape, exit status), not by the flag. |
| **D149** | Deterministic parse first (mdoc macros, `mandoc -T tree`, completion specs, usage line); the local LLM extracts only prose fields and the residue; every name it returns is validated against the source text; values never come from the model. |
| **D150** | The harvest is a one-off, resumable, background job per host; per-OS/arch datasets (macOS arm64; Debian/Ubuntu; Fedora/RHEL; Arch or Alpine) are the baseline that **measures** which local model (0.8B/2B/4B) is adequate; the model choice is a recorded per-host decision. |
| **D151** | Origin is attributed with evidence and a confidence (`receipt | database | manifest | inferred`); an unknown origin is recorded as inferred, never invented. |
| **D152** | Harvest safety: static documentation first; help probing only under timeout, closed stdin, minimal environment, scratch cwd and a sandbox; a deny list of destructive programs is never invoked; documentation is untrusted input against prompt injection. |

### P.3 Requirements

| Id | Requirement |
|---|---|
| **R253** | Enumerate the surface: the OS standard directories plus package prefixes, deduplicated by `(dev, ino)`, classified by kind (Mach-O, ELF, script, shim, multi-call), with resolved path and symlink chain (§32.1). |
| **R254** | Attribute origin, version, date and source for every program from the owning database or receipt, with a confidence; record "inferred" where no database knows the file (§32.2). |
| **R255** | Collect documentation from every form available (§32.3), record each source with path, hash and retrieval time, and record `documentation: none` with the `system-internal` flag where no form exists. |
| **R256** | Hold a `ProgramSpec` per program with the field groups of §32.4, each field carrying `source` and `confidence`. |
| **R257** | Model arguments with arity (`nullary | 1 | n`), the kind taxonomy of §32.5, acceptance, default, repeatability and effect. |
| **R258** | Discover and record subcommand trees to a bounded depth, with each subcommand's own `ProgramSpec`; `unknown` rather than a guess when the list is not obtainable. |
| **R259** | Run the harvest as one resumable background job: enumerate → attribute → collect → parse → extract → consolidate, with progress and cost recorded (`harvest.*`). |
| **R260** | Produce per-OS/arch dataset snapshots (image digest, package versions, corpus, extracted specs) as the baseline for model measurement (§32.8). |
| **R261** | Measure candidate local models (0.8B/2B/4B and larger) on the dataset — wall-clock, schema validity, field completeness, factual accuracy against the source — and record the chosen model per host. |
| **R262** | Validate every LLM-extracted name against the source text; drop what does not appear; never take a value from the model. |
| **R263** | Refresh incrementally: re-harvest a program when its version or its documentation hash changes; keep the previous spec with its timestamp. |
| **NFR74** | The full-surface harvest fits a one-off background budget on the host (order of hours at 0.8B on an M1; the arithmetic is in §32.8 and `2-R23`), is pausable and resumable, and never blocks interactive use. |
| **NFR75** | Help-form detection is exit-status aware: a usage error on stderr is not help. |
| **NFR76** | The no-LLM path (deterministic parse of man pages, completions and usage lines) yields a usable partial spec; the LLM only raises coverage. |
| **NFR77** | The harvested record for one program stays within a small cell budget (a few KB); the whole surface is a fraction of the graph's index. |
| **NFR78** | No harvest step needs the network: the surface and its documentation are local; dataset harvesting in containers is a build-time activity. |

### P.4 The research record

`docs/3-implementation/21-codex-engine-program-surface-research.md` is the roadmap; the ten item
reports are `2-research/2-R15`…`2-R24` (agenda `R-PROG-1`…`R-PROG-10`); the consolidated report is
`2-research/2-11-program-surface-research-report.md`; the pilot census is
`2-research/data/program-surface/PROG-pilot-macos27.md`. The findings are folded into §32 as they
land; any verdict that contradicts a clause of §32 is recorded here in a later pass.

### P.5 What the reports changed in §32 (2026-12-23)

The ten reports (`2-R15`…`2-R24`) landed after the edition was cut; §32.11 records their measured
numbers and the clauses corrected in place (man coverage 80.5 %; `mandoc -T utf8` overstrike;
help classification by shape and stream; macOS receipts 0/1,269; arity `0..1` and the invocation
block; subcommand depth 3; dataset snapshots must install the doc packages; licensing
`redistribute: false`; `sandbox-exec` deprecated, container is the boundary; model floor 2B for
option typing). Consolidated report: `docs/2-research/2-11-program-surface-research-report.md`.

---

## Annex Q — Round 18: model floor, caps, and the no-exclusion rule (v3.2)

**D153.** The model ladder is **2B standard minimum, 0.8B light tier, 4B thorough tier**. 0.8B is
kept provisionally as `light` (summary-only, no option/subcommand typing); its future is decided
**the round has reported** (2-R26, 150 docs): at the `role+task` preamble 2B is 100 % valid, 0 % truncated, 84.9 % long-option recall, 99.4 % dash retention, 10.2 % invented; 0.8B 50.6 % / 83.6 % dash → unusable; 4B 83.0 % recall, 5.2 % invented at 3.15 GB. 2B stays the standard, 0.8B the light tier (D159). *(2-R25: 0.8B 41.4 % long-option recall, 38.3 % truncated; 2B 81.2 % / 1.7 %; 4B 96.6 % / 3.3 % but 26.4 % invented.)*

**D154.** **Caps are derived, not guessed.** `max_tokens` for an extraction is the grammar's
worst-case length for the bounded schema (items × per-item bound); the context window is sized to
the document window plus the preamble plus that worst case; when a capture truncates, the cap is
doubled and the document re-run, and the truncation is logged with the final cap. No fixed 700 or
600-token cap remains in the spec.

**D155.** **No exclusion from documentation capture.** Deny-listed programs are documented and
probed inside a sandbox; non-runnable programs keep their record and docs; the only exclusions are
scope exclusions (GUI bundles, user-installed prefixes, dev-oriented programs) and they are
recorded per snapshot.

**D156.** **NixOS frame** is a full `environment.systemPackages`-sized profile (the module
`environment.corePackages` + `environment.defaultPackages` + the network-interfaces core set +
the NixOS ISO tools: systemd suite, nixos-* tools, w3m, parted, vim, jq …), not the 174-package
image default. The super-slim default (481 programs) is kept as the `nixos-minimal` reference.

**D157.** **Preamble is a variable, not a constant.** The 2B prompt carries a preamble in one of
four levels — `none`, `role`, `role+task`, `role+task+system` — and the level is an ablation
dimension, reported (§32.8; Annex Q measurement: see `2-R26`).

**D158.** The evaluation set for the 150-program round is stratified by family and doc kind
(man / help / subcommand help), sampled with a fixed seed, and published as
`EVAL-set-150.jsonl`; no artificial token caps.

**NFR79.** A truncation rate above zero on the final evaluation is a defect to fix, not an
accepted cost: raise the cap, re-run, record.

---

## Annex R — Round 19: the 150-program measurement (v3.3)

Source: `docs/2-research/2-R26-program-surface-150-eval.md` (evaluation) and
`docs/2-research/2-R27-llm-2b-characterisation.md` (2B). Set: `EVAL-set-150.jsonl` (50 man / 50
help / 50 subcommand help, 9 families, seed 20261224, decoded-text snapshot pinned).

**D159 — the standard preamble is P2 (`role+task`).** Measured on 2B, 150 docs:

| Level | valid % | trunc % | recall long % | dash % | invented % | median s |
|---|---|---|---|---|---|---|
| P0 none | 98.7 | 1.3 | 48.5 | 97.3 | 22.9 | 8.91 |
| P1 role | 90.0 | 10.0 | 39.3 | 96.0 | 23.5 | 10.48 |
| **P2 role+task** | **100.0** | **0.0** | **84.9** | **99.4** | **10.2** | **8.14** |
| P3 role+task+system | 100.0 | 0.0 | 85.3 | 99.7 | 16.9 | 7.42 |

The task description is the whole effect (P2−P0 = +36.4 long recall, −12.7 invented). A role
sentence *alone* is worse than nothing (P1: −8.7 valid, −9.2 recall). The system-context sentence
adds +0.5 recall and +6.7 invented → **ship P2, drop P3**. Cross-model at P2 (matched 50 docs):
0.8B 50.6 % recall / 83.6 % dash; 2B 80.4 % / 99.9 % / 17.7 % invented / 9.95 s; 4B 83.0 % / 100 % /
5.2 % invented / 18.2 s (3.15 GB RSS).

**D160 — grammar/schema changes, by measured gain over cost** (20 hard docs, 2B, P2):
closed-world name gate → invented 0.0 % at −0.1 recall, 0 ms (adopt, always); enum-constrained
names → 0.1 % invented but −4.7 recall (do not adopt; the gate is cheaper); name-first two-pass →
−12.3 recall, 2.6× latency (reject); `kind` enum field → +53 % latency, −6.3 recall (reject);
tighter caps → −16.5 recall (reject); chunking long docs → 47.9 → 86.1 recall on the 9 long docs
at 4.3× latency (adopt for docs over the window). A whitespace loop (`\s*` unbounded) is the one
grammar-side runaway: bound whitespace to ≤ 8 in the GBNF (≤ 4 empties lists).

**D161 — 2B host requirements** (M1 16 GB, llama.cpp 1.2.0, Q4_K_M, ctx 8192, `-ngl 99`): RSS
1.67 GB; ~500 prompt tok/s and ~31 gen tok/s; TTFT 5.4 s at a 12k-char document (2,758 tokens);
4 threads best; 4-slot batching gives +18 % aggregate for 3.4× latency (only for batches);
greedy output byte-identical across runs; failures are loops (duplicate fill, whitespace
runaway), not malformed JSON.

**D162 — the NixOS frame is `nixos-system`** (89 attrs: frame 37 + system 47 + docs 5) →
**838 programs**, 726 with man, 799 with help; the 481-program image default is kept as
`nixos-minimal` for reference. Residual vs a booted ISO ≈ 10–25 names (wrappers, 4 module-generated
`nixos-*` scripts, NetworkManager/polkit). Note: `nix-env` needs an 8 GiB container (4 GiB OOM-killed).

**D163 — the deny list governs the unsandboxed sweep only.** A sandboxed pass (macOS `seatbelt`
with `deny file-write*` + `deny network*`, canary-gated) is the one place deny-listed programs may
be invoked: 107 denied → 1,070 probes, 89 ran, 72 help-like, 7 refused (setuid), 11 SIGKILLed,
19 timeouts, 0 sandbox-unavailable. The gate exemption is `/dev/null` only.

**D164 — macOS documentation coverage after the sandbox pass:** denied 96/107 with man, 100/107
documented; killed-at-exec 210/302 with man; no-documentation union (denied + killed) 99 of 1,570;
whole-snapshot no-doc 194 (99 non-runnable + 95 probed with no output). Nothing is dropped: the
record states `help: denied` or `no output` and keeps the docs.

**NFR80.** The extraction pipeline adopts: P2 preamble, the closed-world gate, bounded whitespace
in the GBNF, and chunking above the window — no other grammar change without a measured gain.

**D165 — 0.8B is dropped entirely** (owner, 2026-12-23, round 20). No `light` tier: the standard
extractor is 2B with P2, the `thorough` tier 4B with the gate; a host that cannot run 2B does not
run the extraction. (§32.8 ladder amended; the light-tier sentence in §32.8/D153 is superseded.)

**D166 — NixOS is `nixos-system` only.** The 481-program minimal profile is discarded; the frame
is the 838-program `systemPackages`-sized profile (89 attrs).

**D167 — the binary string probe is adopted** as a *completeness cross-check*: `strings` over the
binary for option-like tokens is reported as `undocumented_candidates` with its own confidence,
never as a fact and never as a card option unless a document confirms it; its yield and false-
positive rate are measured before it contributes to coverage.

**NFR81.** Work is sequential: one deep dive at a time, no parallel heavy jobs (one GPU tenant, own
the CPU).


**D171 — the ultra-light tier is reopened, conditionally** (owner, 2026-12-24, round 20). A
1.2–1.7B model may be adopted as the `light` tier **only if it is on par with the 2B standard**
on the 150-doc harness (recall, dash retention, invented after the gate, schema-valid) and no
slower than the 2B per doc; otherwise there is no light tier (D165 stands for 0.8B, which stays
dropped). Candidate screening is part of the model screen, not a separate track. **Closed in v3.6**
(D191, §T.5): no candidate reached the bar — LFM2.5-1.2B misses by −17.8 / −23.9 pp recall,
Qwen3-1.7B fails outright. No light tier.

**D187 — Alpine is not a baseline family; containers are an extension** (owner, 2026-12-24, round 21;
renumbered from D172 — the language round uses D172–D186). The baseline family
set is the eight host families (macOS, Ubuntu, Debian, Fedora, openSUSE, Arch, Gentoo, NixOS).
Alpine — a BusyBox-applet container distro with a 329-program surface and no per-applet man pages —
is reclassified as a **container-extension target**: a command chain resolved for a container runs
there when it adheres to the expected characteristics, limitations and exceptions included. Its
snapshot is kept under `data/container-extension/alpine-3.24-…`. Cross-platform breadth at the
unified layer is expected; **depth of reach varies by host and is defined by what can be captured
repeatably** — that is the capability the dataset unlocks.

---

## Annex S — The language reference: grammar delta, aliases, worked examples (round 20)

*The surface added in v3.4 (R-LANG-1…9), in one place: what the grammar gains, which words are
aliases, and the five examples of the blueprint written out with their lowering, contract nodes,
undo class and completion behaviour. §8.9–8.14 is the normative text; this annex is the reference.*

### S.1 Grammar delta (§8.2)

```
fn_def      := [ "export" ] "fn" mount_path "(" [ params ] ")" block
mount_path  := ident { "." ident }                      # fn files.markdowns(dir = ".") { … }

lambda      := ident "=>" expr | "(" [ params ] ")" "=>" expr
primary     := … | lambda                               # f => f.ext == "md"

args        := [ arg { "," arg } ]
arg         := ENV_IDENT "=" expr                       # env binding (callable has an env card)
             | ident "=" expr                           # named switch
             | expr
ENV_IDENT   := ^[A-Z_][A-Z0-9_]*$

postfix     := primary { "." segment [ "(" args ")" ] | "." "(" args ")" | "[" brackets "]" | facet | action }
brackets    := env_overlay | expr                       # overlay if ENV_IDENT[=expr] list, else index
env_overlay := env_bind { "," env_bind }
env_bind    := ENV_IDENT [ "=" expr ]
action      := "~" ident [ "(" args ")" ]               # ~verify ~on_fail ~dry_run ~undo

cmd_stmt    := verb_ident { arg_atom } { action }       # statement start only (D-2); copy a b
literal     := … | glob_lit                             # '*.md' — a Query, not a Str
glob_lit    := "'" { glob_char } "'"
```

`"…"` stays the only string; `'…'` is a glob/selector literal (D-3). `~` actions must be known
names (`verify`, `on_fail`, `dry_run`, `undo`); anything else is a parse error, never a comment.

### S.2 Alias constructors (D-1)

| Bare name | Stands for | Kind of thing |
|---|---|---|
| `files(…)`, `files."md"`, `files.contain("x")` | a `Query` over `fs.cwd` (cwd, or `dir` argument) | prelude verb → `Query<Path>` |
| `list(dir = ".")` | `files(dir).all` — an enumerate | prelude verb → `Query<Path>` run |
| `data(path)` | parse a file into a `Builder` | prelude verb → `Builder` |
| `process.env.[K1, K2]` | read `env.K@chain` for the current process | cell alias of `env` read |
| `pkg[…].install(name)` | `pkg` domain + `install` capability | domain + verb |
| `job[…].dispatch { … }` | create a job (§28) with an env overlay, dispatch it | constructor + verb |
| `env.TMPDIR@chain` | plane chain read (§10.2) | cell, unchanged |

Aliases are data (`lang.aliases`), so a user can add one and recall lists it. They do not rename
anything: `fs.*`, `env.*`, `pkg.*`, `jobs.*` keep their paths.

### S.3 The five worked examples

**A · `copy` across kinds (R-LANG-1/2/3).**

```
copy(files("*.csv", mtime > 24h), ~/backup/csv)          # functional
files("*.csv", mtime > 24h) |> copy(~/backup/csv)        # pipeline — same AST
copy '~/backup/*.csv' ~/backup/csv                       # statement-start juxtaposition — same AST
copy(config.ssh.hosts."prod-eu".identity_file,
     config.ssh.hosts."staging-eu".identity_file)        # ConfigCell → ConfigCell
copy(env.RUSTFLAGS@session, env.RUSTFLAGS@program)       # EnvCell → EnvCell
sys.net.ports.where(proto == "tcp") |> copy(~/reports/open_ports.json)
```

| Call | Method picked | Contract nodes | Undo |
|---|---|---|---|
| 1–3 | `copy#1` batch (`iterate` of `fs.copy`) | `enumerate → iterate(copy) → verify → report` | ExactInverse per item, one txn |
| 4 | `copy#3` (`ConfigCell, ConfigCell`) | `read cell → gate patch → verify (adapter parse)` | snapshot diff restore |
| 5 | `copy#4` (`EnvCell@session, EnvCell@program`) | plane writer contract | plane undo |
| 6 | `copy#5` (`Table, CreatablePath`) | serializer → file write through the gate | snapshot restore |

Completion: after `copy(` the expected types are the union of all methods' first parameters —
`ExistingPath`, `Collection<ExistingPath>`, `ConfigCell`, `EnvCell`, `Table`; typing `config.`
narrows the active method to #3, so argument two offers **only writable `ConfigCell`s** (read-only
cells, deny-listed paths and plain paths are filtered out). After `copy(config.x, ` the popup
shows the narrowed set with the method signature as evidence.

**B · Convergent selectors (R-LANG-4/7).**

```
'*.md'   "*.md" (only in files("*.md"))   files."md"   files("md")   files.contain("md")
name.matches(/\.md$/)   files(mime == "text/markdown")
archive(files("*.log", size > 10MB, mtime < 30d), dst = ~/logs/old.tar.zst, dry_run = true)
```

Every row of the first line lowers to a `Query` with the same `root`; only the predicate differs
by intent (`Glob` vs `TypeOrExt` vs `NameContains` vs `Regex` vs `MimeIs`), and `files("md")`
matches by extension **or** by type `text/markdown` (a `.md` without extension is still found).
The last line shows the composition: one `Query` with two predicates, an argument `dst` and a
`dry_run` switch — its dry-run prints "n log files (x GB)" from the same enumeration that would
run. **Semantic convergence is tested:** `files("md")` and `'*.md'` must produce byte-identical
`Query` values on the same epoch (§8.11), and the pairs are in the test corpus (Annex J).

**C · Scoped environment (R-LANG-6).**

```
cargo(RUST_LOG = "debug", CARGO_NET_OFFLINE = "true", "build", release = true)
pkg[TMPDIR = "/mnt/fast_nvme/tmp", CACHEDIR = "/mnt/fast_nvme/cache"].install("duckdb")
job[AWS_PROFILE, AWS_REGION].dispatch { "s3://bucket/data.parquet" |> duckdb("SELECT count(*) FROM read_parquet($1)") }
process.env.[PATH, TMPDIR, RUSTFLAGS]
env.TMPDIR@chain
```

`cargo(…)` validates both names against the `bin.cargo` env card and attaches them to the node's
overlay; the child `build` process sees them, the TUI does not. `pkg[TMPDIR = …]` requires the
value to be a directory (existing, or creatable with consent); the install contract carries the
overlay and the audit records `TMPDIR` by name (value not recorded). `job[…].dispatch` projects
**only** the two listed variables into the job's overlay — the rest of the session environment is
not inherited from a projection, which is the leak-prevention rule. A name without `=` (`pkg[TMPDIR]`)
asks the resolver for the effective value from `env.TMPDIR@chain` and offers it; nothing is
invented. All six forms lower to an `EnvOverlay` on a contract node (the `node` plane).

**D · Mounted functions and builders (R-LANG-8).**

```
export fn files.markdowns(dir: ExistingPath{dir} = ".") {
  dir.list |> filter(f => f.ext == "md" || f.type == "text/markdown")
}
files.markdowns("~/docs").sort(by = "mtime").top(5)

fn net.listening_by_proc(proc_name: Str) {
  net.port.listen |> filter(p => p.proc.contains(proc_name))
}

fn data.relabel_and_export(src: ExistingPath{file}, idx: Int, label: Str, out_name: CreatablePath) {
  data(src).set("label[{idx}]", label).out(out_name)
}
```

`export` writes `~/.config/codex/fn/files/markdowns.codex`, creates `fn.files.markdowns` (desc,
typed switches, source span, embedding) and overlays the callable on the `files` path; the
completion of `files.m` lists it with its signature, and a call is dispatched as a mounted method
(§8.9). The second and third are session-local. The chained form
`data("sales.csv").set("label[1]", "Legend Label").file.out("legend_sales.csv")` is the same
builder walked member by member; `out` is a `write_to` under the hood, so it is a gated write with
a snapshot undo — a mounted function has no privileges of its own.

**E · Units, vectors, inline contract modifiers (R-LANG-9).**

```
let total_mem = sys.memory.total
let proc_rss  = ps.where(cpu > 5%).mem.sum()
let ratio     = (proc_rss / total_mem) * 100%

files("backup-*.tar.zst").map(f => { name: f.name, age: now() - f.mtime, size: f.size })
  .where(age > 14d && size > 500MB)

move(files("*.tmp", age > 7d), ~/trash_staging)
  ~verify(dst.count == before + n && src.count == 0)
  ~on_fail(report("cleanup incomplete, rolled back"))
```

`proc_rss / total_mem` is a `Size / Size → Float`; `* 100%` yields a `Percent`; `now() - f.mtime`
is a `Duration` compared with `14d`; the move's dotted chain carries two `~` actions that lower to
the node's `postcondition` and `on_fail` fields (§16.3) — not to a string.

**D188 — the engine build is broad by default; every knob is measured, not assumed** (owner,
2026-12-24, round 21). The pinned `llama-cpp-2` build enables the useful surface rather than the
minimal set: `metal`, `common`, `llguidance`, `sampler`, `openmp`,
`dynamic-backends` (one binary across hosts), with `vulkan`/`mkl`/`opencl` only where a host
needs them; and the runtime knobs are swept and recorded: flash attention, KV quantisation
(`type_k`/`type_v`), KV/prefix reuse across turns, `n_batch`/`n_ubatch`, threads, mmap/mlock.
A knob that degrades quality or latency on our 150-doc set is disabled with the number recorded.
The **runtime adapter** (intent→slot, permission-boundary negatives, hard negatives — `H-neg`) is
trialled before v0.1: it was never tested (the closed `E-adapter` covered extraction only).

**Superseded in part in v3.6** (D189, D190, D195): the broad build measured as a no-op and one
hard failure — `sampler` is an empty feature, `openmp` is inert on macOS, `dynamic-backends` does
not build — so the build is the pinned set (`common`, `metal`, `llguidance`; `+openmp` on Linux),
the knob sweep is the measured profile of §30.7, and the runtime adapter closed no-go (§T.9).

---

## Annex T — Rounds 18–22: engine, knobs, ladder, extraction, graph, runtime (v3.6)

*Source: the extraction pipeline `3-implementation/23-program-card-expression-protocol.md`
and the graph protocol `3-implementation/24-program-graph-protocol.md`; the reports
`2-research/2-R25`…`2-R38`; evidence under `2-research/data/program-surface/` (`CENSUS-*`,
`CONSENSUS-*`, `DESC-*`, `CONF-*`, `ADAPT-*`, `ENGINE-*`, `KNOB-*`, `SCREEN-*`, `RUNTIME-*`,
`RTADAPT-*`) and the probes `probes/engine-matrix/`, `probes/graph/`, `probes/runtime/`,
`probes/runtime-adapter/`. This annex records what the fold changed and the measured numbers
behind it; the clauses are in §30.5, §30.7, §32.7–§32.9 and §32.11.*

### T.1 Ids minted here

| Kind | Ids | Subject |
|---|---|---|
| Decisions | **D189–D196** | engine pin, runtime profile, ladder closure, extraction pipeline, graph, runtime contract, adapters closed, deferred register |
| Requirements | **R296–R312** | the same eight areas, as testable requirements (Annex B) |
| Non-functional | **NFR82–NFR85** | state reuse on the runtime path, no quality-degrading knob, graph build/query budget, adapter adoption gate |
| Open questions | **Q100–Q102** | refusal path, confidence floor in the resolver, cross-program behaviour vocabulary |

The non-functional requirements (recorded here as NFR79–NFR81 are recorded in Annexes Q and R):

| ID | Requirement |
|---|---|
| NFR82 | The runtime path reuses the card-prefix state: a turn restores `state_seq` instead of re-prefilling (measured 1.51 s vs 5.68 s, −73 %, prefill 0.09 s, bit-identical output) |
| NFR83 | No knob that degrades quality is enabled: KV stays f16; a knob change is kept only after a 20-doc quality run with the text-equality count and the after-gate invented rate recorded (`q4_0` rejected: invented 31.0 % vs 13.5 %, 2/20 docs identical) |
| NFR84 | Graph budget: a 476-card build materialises in ≤ 1 s (measured 0.48 s; 9,984 nodes / 20,410 edges), an exact query answers in < 3 ms and a semantic query in < 5 ms; a full-corpus semantic index is a batch job (~37 min single-process at 17.9 ms/unit), never an interactive cost |
| NFR85 | An adapter is adopted only at +5 pp on the held-out task with latency ≤ 1.25×, parity on false-ok and after-gate invented names, and survival of the family and doc-kind holdouts; below that the prompt + grammar incumbent stands |

### T.2 Amendments in this edition

| Where | Amendment |
|---|---|
| Header | Edition 3.6 line, Version 3.6, Date, Derived from; Contents and the annexes opener gain Annexes Q–T (Q–S were absent from both) |
| §30.5 | v3.6 block: the pinned engine pair, LLGuidance as the grammar engine, measured gates, the rejections |
| §30.7 | v3.6 block: the measured runtime profile, the mandatory prefix/KV state reuse, the rejected knobs |
| §32.7 | v3.6 block: protocol `23` — fields, stages 0–6, gates G1–G8 |
| §32.8 | dataset bullets → eight host families + Alpine as a container extension (D187); the ladder closed (D191) |
| §32.9 | evidence order, consensus annotation-only, the strings probe and its restriction, gate logging |
| §32.11 | measured-by rounds-18–22 summary with the Annex T pointers |
| Annex B | R296–R312 appended after R295 |
| Annex E | D189–D196 appended after D186 |
| Annex F | Q100–Q102 appended after Q99 |
| Annex Q/R | D188 marked superseded in part (D189, D190); D171 marked closed (D191) |

### T.3 The engine decision (`2-R33`)

**Pin `llama-cpp-2 =0.1.161` (`common`, `metal`, `llguidance`) + `llguidance 1.11.0` /
`toktrie 1.11.0`.** The crate's own sampler (`LlamaSampler::llguidance_tok_env`,
`From<llguidance::Matcher>`) queries the LLGuidance token mask per step in-process; the grammar
asset is the JSON Schema, compiled per turn. Measured on 2B Q4_K_M, Metal:

| Criterion | Measured | Result |
|---|---|---|
| `maxLength: 7000` | accepts 7,000 chars, rejects 7,001 and 7,500; streaming masks at exactly 7,000 | pass |
| `pattern` (`^--[a-z][a-z0-9-]+$`) | 15/15 accept/reject cases | pass |
| enums / numeric bounds / `maxItems` | 4/4 / 7/7 / 4/4 | pass |
| compile per turn | **0.27 ms** median (642 B fixed card); **0.68 ms** (7,180 B 50-card host schema, 50 programs / 522 options) vs GBNF 5.4–8.1 ms (600 rules); first mask 9–28 µs | pass |
| sampler tax | **+0.7–1.3 ms/token** over plain greedy; GBNF in the same crate build **+20.1 / +20.3 ms/token** | pass |
| tokenizer wiring | 0 byte mismatches over **248,320** tokens; 5/5 EOG ids; 58/58 tricky Unicode strings | pass |
| quality parity (40 docs) | **40/40 byte-identical** to GBNF; 39/40 to the incumbent server run; 100 % valid, 0 % truncated, 83.5 / 95.1 % recall, 99.9 % dash, median 7.19 s (GBNF 10.90 s, server 7.59 s) | pass |
| binary / build | **+3.23 MiB** (13.30 vs 10.07 MiB, same crate); +8.6 s build; cold load 0.43–0.46 s | recorded |
| one-time factory | `tok_env` 115–126 ms + `ParserFactory` 431 ms per model, built once or lazily | recorded |
| contradictory schema | `minLength 10` / `maxLength 2` **compiles** — schema sanity is a manifest-time rule | noted |

Rejections, with reasons: **`mistral.rs` 0.8.1** — its GGUF architecture enum has no `qwen35`
(and `quantized_qwen3` bails on any other arch), the pinned crate's Metal build fails on this host
(missing Metal Toolchain) and the CPU build fails to resolve (`toktrie_hf_tokenizers` 1.11.0
against `tokenizers` 0.21.4); crates.io lags the repo; **`candle`** (a tensor framework — we would
own tokenizer, KV cache, sampler and serving); **`mlx-rs`/MLX** (Apple-only, Python runtime, not
embeddable); **`ort`** (embeddings and rerank only, no decoder path); **`outlines-core` 0.2.14**
(recorded fallback, unused — the tokenizer gate passed). `llama-cpp-4` stays the escape hatch.

### T.4 Engine knobs (`2-R37`)

Broad build: **`sampler` is an empty feature** in the crate (`sampler = []`, no `cfg` — 208 B of
difference are the probe's own build string); **`openmp` is inert on macOS** (cmake sets
`GGML_OPENMP=ON`, `FindOpenMP` fails under AppleClang, `GGML_OPENMP_ENABLED=OFF`, no `libomp`,
binary byte-identical in size, CPU run 147 vs 158 tok/s); **`dynamic-backends` does not build**
(the sys crate hard-links shared libs into a `deps/` directory that does not exist, and with it
pre-created the install step dies in `install_name_tool: no LC_RPATH load command`).

Profile (D190): features `common, metal, llguidance` (+`openmp` on Linux only); `n_ctx` 8192
extraction / 4096 runtime (−47 MiB, flat latency); 4 threads (CPU-only 157.7 tok/s; 2 −38 %, 8
−4.5 %; Metal is GPU-bound and indifferent); `n_batch` 4096, default `n_ubatch` (batch 128–1024
flat, `ubatch 4096` +5.6 % / +162 MiB); flash attention `auto` (== `on`; `off` 20/20 docs
identical, +2.4 % slower); KV `f16` (`q8_0` 17/20 docs, invented 13.7 vs 13.5 %, −43 MiB; `q4_0`
**2/20 docs identical, invented 31.0 % vs 13.5 %** → rejected); mmap on (off: load 696 vs 345 ms,
RSS +815 MiB); mlock off (+23 % load, no RSS gain); `-ngl 99`; one `LlamaContext` per process,
reused (context creation 56–73 ms).

| Path | Per-turn prefill | Turn total | Output = cold |
|---|---:|---:|---|
| cold (prefix + suffix decoded every turn) | 4.28 s (synced; 75 % prefill / 25 % generation) | **5.68 s** | 6/6 |
| `kv_cache_seq_rm(0, n_prefix)` | fails: `Couldn't remove partial sequence` on the hybrid — also with `n_rs_seq = 4` | — | — |
| `state_seq_get` → `state_seq_set` (one long-lived context) | **0.09 s** (4.7 ms restore + 88.7 ms suffix) | **1.51 s (−73 %)** | **6/6** |
| `state_seq_save_file` / `load_file` (43.8 MB; save 0.88 s, load 5.6 ms) | 0.09 s | 1.31 s | 6/6 |

The state is 43.8 MB for a 1,915-token prefix (KV f16 + the hybrid recurrent state), ≈ 23 KB per
prompt token. **Reuse is mandatory on the runtime path** (NFR82); the restore is exact, not
approximate. Erratum: 2-R35's "prefill 60 % of the turn" is the unsynchronised Metal split — the
synced split is 75 % prefill / 25 % generation.

### T.5 The model ladder is closed (`2-R36`)

14 candidates verified against Hugging Face, `config.json` and licences; 12 loaded in both engines
and were measured on the same 150-doc harness (matched 50 for all, 100 for 2B and LFM2.5-1.2B, 12
for Qwen3-1.7B, 6 for Nemotron — the last two loop to the cap). **Two dropped on facts**: the
Nanbeige4.3-3B is 4.17 B parameters (over the 4B ceiling; it loads) and the K2-Horizon-3.7B
`k2-horizon` architecture does not load in the pinned crate (and is 5.06 B). Licence is a column,
not a filter: qwen-research, lfm1.0 and the NVIDIA open model licence are measured with the
obligation recorded.

| Model (matched 50) | recall all / long % | invented % | median s | RSS MB |
|---|---:|---:|---:|---:|
| **Qwen3.5-2B** (standard) | **80.4 / 87.0** | 17.8 | 9.94 | 1,642 |
| **Qwen3.5-4B** (thorough) | **83.0 / 88.7** | 5.2 | 21.70 | 3,212 |
| Qwen2.5-Coder-3B | 75.7 / 75.9 | 22.6 | 11.16 | 2,492 |
| Qwen3-4B-Instruct-2507 | 75.5 / 77.3 | 3.1 | 12.32 | 3,730 |
| Ministral-3-3B | 74.5 / 77.3 | 8.3 | 11.93 | 3,078 |
| SmolLM3-3B | 71.1 / 73.7 | 1.0 | 8.59 | 2,603 |
| granite-4.0-h-micro | 70.5 / 74.3 | 8.8 | 18.23 | 2,163 |
| Phi-4-mini | 68.7 / 77.5 | 2.8 | 12.61 | 3,622 |
| LFM2.5-1.2B | 58.6 / 54.7 | 12.1 | 4.75 | 943 |
| granite-4.2-3b | 30.1 / 39.5 | 6.7 | 9.73 | 2,947 |

**Nothing reaches the 2B**; the 4B is the only model above it (+2.6 / +1.7 pp at the matched 50)
for **2.2× the latency and 3.2 GB RSS**. **D171 closed** on 100 docs: LFM2.5-1.2B is valid 100 %,
dash 99.3 %, invented-after-gate 0 and 2.0× faster (4.65 vs 9.28 s, 943 MB) but recall
**58.5 / 57.0 against 76.3 / 80.9 — −17.8 / −23.9 pp**; Qwen3-1.7B is valid 33.3 %, truncates
66.7 % at the cap, returns placeholders only (0 % recall) and takes 111 s/doc. The closed-world
gate still does the work: post-gate invented names are **0.0 % for every model** at ≤ 0.3 points
of recall. A future 1.2–1.7B candidate must reach valid 100 %, dash ≥ 99.3 %, invented-after-gate
0, recall ≥ 76 / 81 and ≤ 9.3 s median.

### T.6 The extraction pipeline (protocol `23`; `2-R25`–`2-R31`)

**The card is a derivation DAG, not a document.** Thirteen fields — `program`, `synopsis`,
`description`, `description_synth`, `usage`, `inputs`, `outputs`, `options[]`, `positionals[]`,
`outcome`, `references[]`, `coverage`, `disagreements[]`, plus `undocumented_candidates[]` — each
an envelope `{value, provenance}`; list items carry their own provenance; `record_id` = sha256 of
`{field, depends_on, parser/mapping/model versions, value}`; `provenance.jsonl` is the append-only
audit trail and resume point; the schema is additive within `1.x`. A mapping version change
re-derives only the records that depend on it.

Stages **0–6**: 0 discovery/meta (missing meta → quarantined and logged) → 1 doc bundle (every
source hashed, spans aligned to the frozen file) → 2 deterministic parsers (mdoc tree, help
grammar, completions, SYNOPSIS, whatis/package) → 3 model pass on residue only → 4 merge and
adjudicate (both values kept in `disagreements[]`) → 5 gates **G1** name in the decoded full
document, **G2** dash retained, **G3** label kebab-case and unique, **G4** kind in the enum, **G5**
no invented subcommand, **G6** required fields present, **G7** provenance complete, **G8** the
description contract → 6 graph materialisation, idempotent by `record_id`.

Model configuration (from Annex R, unchanged): P2 `role+task`, bounded whitespace ≤ 8, the
closed-world gate over the decoded roff-unescaped **full** document (10.2 % → 0.0 % invented at
−0.1 recall, 0 ms), chunking at 12,000 chars into 6,000-char chunks (47.9 → 86.1 recall on the 9
long docs, 4.3× latency), fill flag, truncation double-cap once. Option names are never
model-only; values never come from the model.

| Area | Measured |
|---|---|
| Confidence (`2-R31`) | `{score, bucket, basis[], calibration, profile}`; Brier **0.159** evidence-profile lookup vs 0.172 corrected ordinal / **0.201** naive source-count ordinal; macOS weights fail on Linux (0.270 vs 0.250) → per platform and field class; bucket read from the score |
| Description (`2-R30`) | literal floor median **27 words**, 0/50 in band; **expanded extractive** 89.2 % option coverage, 100 % span-exact, 11/50 in band, 39/50 hold < 400 words of eligible text; 2B synth 50/50 valid, median 276 words, 35 % option coverage, **8.3 %** of sentences at ≥ 0.8 support → the support gate keeps 10/50 docs; extract+compress dropped (10/32 loops) |
| Consensus (`2-R29`) | 1,014 shared names (≥ 3 families); 20.6 % are different implementations; consensus adoption is right **2.2 %** (52/2,333) vs 75.6 % self-documented → annotation only |
| Completions (`2-R28`) | 1,583 files / 1,422 programs / **23,613 names** (17,830 long) / **8,550 descriptions** / 5,125 arities; 5,942 names beyond the docs (+17.3 %); macOS completions are GNU-variant (8.0 % binary match) |
| mandoc (`2-R28`) | **44,791 pages**, 0 parse failures; 117,794 option-like tokens, only **34 %** inside OPTIONS (13.7 % of macOS pages have one) — read the tree, not the heading |
| Strings probe (`2-R28`) | 4,817 (program, token) pairs, **64.1 % documented**; 90 % true on a 30-item review; Linux multicall 11 % / 45 % / 5 % own-doc → family-unknown tokens only, never a card option |
| Label vocabulary (`2-R35`) | 1,630 of 4,900 options (33 %) are `short-<letter>`; 2,964 of 7,032 (operation, host) pairs unresolved (42 %); **665 proposals** (653 unanimous, 12 conflicts) → +674 real pairs (+22 %), eval answerability **76.1 % → 91.5 %** |

### T.7 The program graph (protocol `24`; `2-R34`)

Two layers and one query surface: the per-host binding layer (per-snapshot cards, authoritative),
the canonical operation overlay (behaviour, host-independent), and exact + semantic queries.
Nodes: `host`, `program`, `option`, `value`, `positional`, `doc`, `reference`, `operation`,
`class`, `kind`, `capability`. Edges: `in_host`, `in_class`, `has_option`, `takes_value`,
`has_positional`, `equivalent_to`, `resolves_to`, `sees_also`, `documented_by`, `provides`,
`consumes`, `requires`; every edge carries `method`, `confidence` and `record_id`. Operations
exist for labels held by ≥ 2 hosts; the label is the only cross-host join key and comes from a
versioned `label-map`; `resolves_to` carries the host's class; the resolver renders the host's
argv fragment from forms/arity/setting or returns `program_not_installed` /
`behaviour_unavailable_on_host` — no substitution, no cross-class fallback. The semantic index
(bge-small-en-v1.5 int8 ONNX, TF-IDF fallback) returns node ids and scores, never answers.

F1 prototype on **476 cards** (119 names × 4 hosts, 4 classes): stages 0,1,2,4,5 in 4.7 s; 4,900
options; **9,984 nodes / 20,410 edges** in 0.48 s; 27.7 MB SQLite; every exact query < 3 ms
(battery 0.09–2.9 ms), semantic 2.0–3.6 ms; 6,231 units embedded at 17.9 ms/unit (111.6 s);
1,758 operations (1,253 on 2 hosts, 458 on 3, 47 on 4; 1,275 span classes); gates G1 458/476,
G8 107/476 (median description 119 words), 81 zero-option cards, 43 disagreements, confidence
high 1,485 / medium 2,760 / low 655; 173 positionals, 9 enum value nodes. Limits: merged view
only (no field records), incremental rebuild designed not implemented, macOS `tar --zstd`
contradicts the 2-R29 strings read (the graph reports the host's card).

### T.8 The runtime contract (`2-R35`)

71 authored intents over 3 hosts (63 single-turn + 8 multi-turn), ground truth derived from the
graph: 54 answerable, 13 unavailable (11 `short-<letter>` gaps, 2 real implementation
differences), 4 refuse. Prompt: P2-style preamble + host/session permission summary + candidate
cards + optional last-3-turn history, median 1,959 tokens.

| Metric | per-turn grammar | unconstrained JSON | Δ |
|---|---:|---:|---:|
| slot accuracy | **72.2 %** | 55.6 % | +16.6 pp |
| end-to-end, all 71 | **53.5 %** (38) | 40.8 % (29) | +12.7 pp |
| end-to-end, 54 answerable | **70.4 %** (38) | 53.7 % (29) | +16.7 pp |
| value cases | 11/13 | 3/13 | — |
| program / operation accuracy | 83.3 / 77.8 % | 83.3 / 75.9 % | — |
| false-ok on unavailable/refuse (17) | **94.1 %** | 94.1 % | 0 |
| grammar-illegal operations | **0** | 1 | — |

By-construction checks: 13/13 unavailable labels rejected, 17/17 error-branch acceptances, 53/53
gold accepted when the candidate set holds the program, 0/9 when retrieval missed it (the grammar
is exactly as complete as the candidate set). Cost: retrieval 3.8 ms, compile 12.2 ms (64 branches,
26.7 KB), prefill 3,222 ms, generation 1,827 ms, turn 5,322 ms (with state reuse the prefill drops
to ~0.09 s, T.4). Property order is a grammar decision (declare `args` in fill order).

Failures: **retrieval** 87 % program hit at k=5 (the misses never name the program: `cat`, `grep`,
`tar`); **the 2B never refuses** (0/4 ambiguous, 16/17 unavailable/refuse answered with a call);
**gratuitous options** on simple intents (0/7); history N=0 → N=3 moves 4/8 → 5/8 in both modes
with **1 stale-copy** (gold prior turns only). The F1 label map blocks 11/71 (76.1 % → 91.5 %
with the short-label map).

### T.9 Adapters: both hooks closed (`2-R32`, `2-R38`)

| Adapter | Result | Verdict |
|---|---|---|
| **Extraction** (`E-adapter`, options field) | 78.7 / 82.5 % recall vs incumbent 80.7 / 89.6 % → **−2.0 / −7.1 pp**; invented 0.0 % both after the gate (15.1 vs 19.7 pre-gate); latency 0.40×; 11.23 MB f16 (5.61 M params, r 8); doc-kind holdout fails (man-only adapter returns `{"options":[]}` on 150/150) | **no-go** |
| **Runtime** (`H-runtime-adapter` / `H-neg`) | e2e answerable **46.3 % vs 70.4 % (−24.1 pp)**, all 36.6 vs 53.5 (−16.9 pp); operation 57.4 vs 77.8, slots 48.1 vs 72.2, program 79.6 vs 83.3; false-ok 94.1 both (error branch never emitted); latency 1.01× (0.44× with state reuse: 13 tokens vs 38) | **no-go** |

Both are template overfits: the extraction adapter learns the options-only instruction and a
degenerate empty list; the runtime adapter fixes the two failure modes its templates carried
(simple 0/7 → 5/7, one refusal) and breaks 19 of the 31 the baseline got right — validating at
34.8 → 67.4 % on its own data and falling 70.4 → 46.3 % on authored requests. `H-neg`: the
permission-boundary negatives were never learned (0.0 % error branch for both models). Cost: 2B
training on a 16 GB M1 is memory-bound to ~1,024-token sequences (runtime adapter: 2 Metal OOMs,
23.3 s/step, 2 h 3 min for 280 steps; extraction: ~24 s/step, 2.6 h for 400 steps). **Nothing is
shipped**; the prompt + per-turn grammar incumbent stands. Revisit conditions, all measured:
(i) train on paraphrased intents with non-literal slot values — label-naming templates are the
failure mode; (ii) train at the deployment prompt width (the window mismatch cannot be removed on
this host); (iii) choose checkpoints by task eval, not validation loss; and a larger host for the
trainer window.

### T.10 Deferred register status (protocol 23 §6)

| Hook | Status | Measured / why |
|---|---|---|
| `H-grammar` | **measured, integrated** | per-turn schema compile 12.2 ms, 0 illegal operations in 71 turns, 13/13 + 17/17 + 53/53 checks; adopted as the runtime contract (D194) |
| `H-history` | **partly** | N=0 → N=3: 4/8 → 5/8 e2e, 1 stale-copy; only gold prior turns measured, live (model-generated) history open |
| `H-spec` | **degraded** | no prompt-lookup/draft API in `llama-cpp-2 0.1.161` (same-model MTP only, no draft head on the 2B GGUF); offline headroom 494/2,655 generated tokens (18.6 %) are ≥ 3-gram prompt copies → ≤ ~1.23× fewer decode steps |
| `H-tok` | **measured** | emitted JSON 37 tokens median vs the 2-token argv fragment (~18×; 2,598 vs 143 tokens over 71 turns; ~1.1 s of the 1.83 s generation for the flag's 60 ms) |
| `H-neg` | **closed no-go** | 2-R38: error branch 0.0 % for both models; negative examples never learned |
| `H-conf` | **measured** | score + bucket implemented on the graph (T.6); Linux weights labelled provisional |
| `H-runtime-adapter` | **closed no-go** | 2-R38: −24.1 pp on the answerable subset |
| `H-reg` | **this table** | deferred items stay recorded |

**Remaining open**: KV/state reuse in the runtime integration (measured, mandatory, not yet
wired); the short-label map (665 proposals under owner review); a reranker / hard negatives for
retrieval (87 % program hit at k=5 is the bottleneck); the engine knobs on a Linux host (a
working `openmp`); the deferred datasets (dev-oriented programs, packaging, OS services).

### T.11 Errata in v3.5 corrected here

1. §30.5 said "optional LLGuidance or GBNF grammar" and "`mistral.rs` is evaluated as a fallback
   engine": the pair is pinned (D189), GBNF is a fallback only, and `mistral.rs` is rejected.
2. NFR71's "+2.3 ms/token" grammar tax was measured on Homebrew `llama-server` 1.2.0 and does not
   carry to the pinned crate build: GBNF there is +20 ms/token; LLGuidance is +0.7–1.3 ms/token.
3. §32.11's "JSON-schema `pattern` is not enforced by llama.cpp 1.2.0" is true of GBNF; LLGuidance
   enforces `pattern` 15/15 and `maxLength 7000`.
4. D188's broad build (`sampler`, `openmp`, `dynamic-backends`) is superseded: `sampler` is an
   empty feature, `openmp` is inert on macOS, `dynamic-backends` does not build (D189, D190).
5. §32.8's dataset list ("Arch or Alpine") is superseded: eight host families, Alpine a container
   extension (D187); nine snapshots, 9,506 program records.
6. 2-R35's "prefill 60 % of the turn" is the unsynchronised Metal split; synced it is 75 %, and
   with state reuse the prefill is 0.09 s of a 1.51 s turn.
7. The Contents list and annexes opener listed annexes to P only; Q, R and S are added, with T.
8. §32.4's field groups are the summary; the field-level record is the protocol-23 card (D192).
9. D187 and D188 were in v3.5 but absent from `requirements-register.md`; both rows are added
   with D189–D196. Both live in Annex R's body, not in the Annex E table, which is why Annex E
   runs D186 → D189.
