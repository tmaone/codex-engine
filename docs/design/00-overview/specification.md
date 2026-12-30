# Overview

*Reading edition — generated from `docs/implementation/spec/` by `tools/docs/build_design.py`. The normative source is the implementation spec; this is the same text grouped for a reader.*


# Codex Engine — Specification

*The pristine current specification (consolidated 2026-12-30 from v3.13, SR-11, SR-12, SR-13, SR-14, SR-15 and SR-16). Provenance for every
decision lives in the records (`docs/implementation/records/`) and the archival editions live in
`docs/archive/1-specification/`.*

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
- 8. Language
- 9. Subsystem: coherence
- 10. Configuration planes
- 11. Toolchains and the grounding layer
- 12. Domains, subdomains, and development
- 13. Knowing what exists: the file-type universe and the package catalogues
- 14. Top-down grounding: from a sentence to a chain
- 15. Natural language: intent, plan, capabilities
- 16. The execution contract: frontend → daemon → result chain
- 17. Interfaces
- 18. Service attachment, installation and updates
- 19. Security and privacy

**Part III — The system end to end**

- 20. The execution chain, end to end
- 21. The terminal workspace
- 22. Sessions: the journal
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
- 32. The program surface: the host's programs and what we can know about them
- 33. The knowledge root: subjects, claims and sources
- 34. Capability accounting and the system landscape
- 35. Prompt synthesis
- 36. The user layer: profiles, lineage, export and import
- 37. The codex network: paired nodes, the `node` domain, shares, the network-resident home (new in v3.14, from SR-14 and SR-15)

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
- Annex M — Round 14 review record (five-lens audit, v2.5)
- Annex N — Round 15 directive record (model runtime, learning, soft memory tiers)
- Annex O — Implementation research: record and amendments (round 16)
- Annex P — Round 17 directive record (the program surface)
- Annex Q — Round 18: model floor, caps, and the no-exclusion rule
- Annex R — Round 19: the 150-program measurement
- Annex S — The language reference: grammar delta, aliases, worked examples (round 20)
- Annex T — Rounds 18–22: engine, knobs, ladder, extraction, graph, runtime
- Annex U — Rounds 23–24: knowledge root, capability accounting, the system landscape
- Annex V — Capability census and runtime query

## Chapter briefs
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
(budgets, testing). Chapters 5, 20, 23 and 26–29 are new in Edition 2 and unreviewed by nature; §33 and §34 are new in v3.7 and unreviewed by nature; §34.14–§34.17 are new in v3.7.1 and unreviewed by nature.

**The main open questions and their candidates**, with the default we would take if forced (all
others are §F):

| Q | Question | Candidates | What would settle it | Default if forced |
|---|---|---|---|---|
| Q119 | How does a routine capture an arbitrary binary — recipe or generic proxy? | recipe per binary; generic `CommandProxy` with parsed `--help`; both, proxy first | a spike on 20 common binaries measuring parse success | both, proxy first |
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

### What changed in v3.7.1 (patch edition, 2-R78–2-R80)

A patch edition on §34. The three rounds finished after v3.7 was cut completed the capability
layer's two planned landscapes and made the layer queryable at the runtime: the development and
engine censuses are built, the five domains now have a census each with one summary table, and a
deterministic (no model) query interface answers *which capability / how / at which level / what
exists* with a measured evaluation. Nothing was removed and no chapter was renumbered; the v3.7
change table (rounds 23–24) stays in `codex-engine-spec-v3.7.md`.

| # | Ask | Change |
|---|---|---|
| 2-R78 | the development and engine landscapes are plans, not builders | **§34.14**: development census — 39 toolchain classes (2 reuse-programs, 4 reuse-89, 33 new), 151 pairs, 806 member tool×family cells over 124 inventory tools / 227 program names, 9 families; 2,067 candidates; lexical 543/1,080 (50.3 %); residue 537 occurrences / 89 pairs + 510 no-verb phrases; levels L1 599 / L2 207 / L0 48 / L3 0 |
| 2-R78 | the engine's own verbs | **§34.15**: 10 verbs (9 planned + `append-claim`), **5 implemented / 4 partial / 1 planned**; 79 fields; profile cells slim 9 L1 + 1 L0, standard 10 L1, max 10 L1 (`spec-tier-design`) |
| 2-R78 | one census for all five domains | **§34.16**: summary table packages / programs / system / development / engine — 166 capabilities or verbs, 6,169 cells, 13,249 capability claims on 219 subjects |
| 2-R79 | the capability layer must be queryable at the runtime | **§34.17**: `probes/runtime/capability.py` — `resolve`, `intent`, `how`, `levels`, `list`, `eval`; 194 records, 7,473 members, 26 aliases; 76-case eval hit@1 87.5 %, hit@3 90.3 %, abstain 6.9 %, held-out paraphrases 64.0 %, `how` 86/91; abstention at threshold 1.7 |
| 2-R80 | fix the gaps the query exposed; derive the lexicon from evidence | **§34.17**: overlays (dedupe, verb×object for 63 records, the `cat` family for `print-file`, an alpine curated column for 59, macOS `shasum`, candidate enumerator forms), the paraphrase lexicon (152,056 T7 `intent_example` claims → 2,121 phrasings over 153 capabilities), re-measured: hit@1 91.7 %, hit@3 95.8 %, abstain 4.2 %, paraphrase 76.0 %, `how` 90/91, e2e 98.1 % |
| 2-R78–2-R80 | corrections to v3.7 | §34.7's `planned` rows for development and engine are now built; the chapter brief's "16 development and 9 engine verbs are plans" becomes 39 classes / 10 verbs; the ledger is **2,614,915** claims and the query index **194** records / 7,473 members (2-R79's 195 / 7,361 was before the `extended-attrs → file-xattr` dedupe and the two member overlays); the 17 T7 adapters and 797,940 T7 claims stand |

Structural note: §34.14–§34.17 are appended inside §34; no chapter number changed. No new `D`,
`R`, `NFR` or `Q` rows — the rounds measured and corrected, they decided nothing new. The record is
**Annex V** (errata list at §V.3).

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
