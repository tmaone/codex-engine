# Plan — two parallel sprints (from 2026-12-27)

Status: living document. Owner comments on it; items move between sections by editing this file at a
fold, not mid-round.

## 0. State of play (verified 2026-12-27 13:33)

| Surface | State |
|---|---|
| Spec | `codex-engine-spec-v3.7.1.md` (12,364 lines) — chapters 1–34, Annexes A–V |
| Protocols | 22–34 in `docs/3-implementation/` (34 capability accounting v0.1) |
| Claim ledger | 2,614,915 claims, validate 0 errors; T7 adapters 17 sources / 797,940 claims |
| Cards | 26,463 valid (12,877 baseline + 13,586 dev), schema v1.2 with `subcommands[]` (8,381 nodes, 65,371 subcommand options) |
| Capability layer | 195 records / 7,361 members; 5 domains (programs 53 classes, development 39, system matrices, packages 200-cell matrix, engine 10 verbs); query interface `probes/runtime/capability.py` (hit@1 91.7 %, hit@3 95.8 %, abstain 4.2 %) |
| Lingual | gate ling-gate-v1.2; ctxplan-v1 (§4b/§4c/§4d); LINGUAL-cases-v2 599 cases (dev 420 / holdout 179); produce running: ultra card descriptions 432/3,539 at 13:32, ~112 h ETA |
| Embedding / runtime | 2-R47 study (bge-small LIGHT, Qwen3-Embedding-0.6B STANDARD, unit texts C0/O2/D2/E0/K0); runtime eval set 71 cases; 2-R79/80 capability query |

## 1. The two sprints

- **Sprint A — Implementation (build & measure).** Code, data stores, claims migrators, lingual
  produce runs, embeddings, runtime, capability query, spec folds. Success = measured numbers on
  committed artifacts.
- **Sprint B — Research (evidence & definitions).** Research rounds, deep research, open
  questions Q103–Q110, protocol drafts, literature. Success = decisions and definitions that A can
  build against, with sourced evidence.

They may run simultaneously; they may not write the same file or the same store at the same time
(§4).

## 2. Pending items — Sprint A (implementation)

| # | Item | State | Needs | Est. |
|---|---|---|---|---|
| A1 | **Ultra card-description produce** (3,539 eligible cards, gate v1.1, flat feed, extractive fallback) | **running** — 432/3,539 at 13:32, ~112 h ETA | GPU lease (held) | ~4.5 days |
| A1b | After A1: release manifest + stats, accepted/fallback/rejected table, report | queued | A1 | 1 h |
| A2 | **Knob produce at 4B** (46,429 knobs: nix 27,566 + kconfig 17,579 + sysctl 1,284; P-knob-v2, T=0.4 regen) | ready (2-R69: 4B 51.7 % / 65 % with regen) | GPU lease free | ~97 h |
| A3 | **Config_path produce at 4B** (FILES-block records, P-cfg-v2; 2-R69: 55 %) | ready | GPU lease free | ~5–8 h |
| A4 | **Embedding rework** (2-R72): P3 contextual unit text X1, P4 closed-world synthetic queries + Qwen3 instruct prefix, P6 lexical-first intent index; re-run 2-R47 benches | queued | GPU lease free | 4–8 h |
| A5 | **Runtime** (2-R72): P5 sufficiency/abstention gate + 20 unanswerable cases; P9 invariant-prefix KV layout; wire the capability query (2-R79/80) into the retrieval path; runtime eval (71 cases) with vendored vs extractive text; end-to-end phase 2 | queued | GPU lease free | 1–2 days |
| A6 | **P7 ultra→4B distillation corpus** (accepted rows first; failed rows kept; see Q110) | after A1 | A1 | 1 day |
| A7 | **P8 listwise KD of the docs reranker** | after A4 | A4 | 1 day |
| A8 | **Data-quality backlog**: 4,418 cards synopsis pending; subcommand shorts 3,606 / options 3,268; dev frames lack Rust/Go/Node/linters (VM capture refresh); Alpine docs partial; 8 unconfirmed manager cells; system classes with 0 enumerators (devices.udev, kernel.interfaces, registry.declarative, packages.sources, policy.posture); 6,745 program-capability residue; 19 L0 negatives; L3 levels unevaluated | open | VM runs where noted | various |
| A9 | **Observed-behaviour pass** (protocol 30/33): run real actions in a VM to validate the op matrix (service restart, knob set, package install dry-run) against the recorded templates | queued | VM + GPU lease free | 1 day |
| A10 | **Spec fold v3.8** at the next edition cut (includes this plan's results and the research sprint's pending-fold blocks) | at cut | folds land | — |

Not queued (rejected by evidence): option.description produce; env_var produce (anchor coverage
13/20, 0/7 without block); semantic chunking, hybrid retrieval, online rerankers, GraphRAG
summaries (2-R72).

## 3. Pending items — Sprint B (research)

| # | Item | State | Needs |
|---|---|---|---|
| B1 | **Open questions Q103–Q110** (proposed-subject lifecycle; conflict view; T7 verbatim vs pointer; claim-id granularity; ledger scale; doc-page context plan; exit-status semantics; distillation corpus rows) | open — Q103, Q104, Q105, Q107, Q108, Q109, Q110 | evidence rounds |
| B2 | **2-R72 adopt follow-ups that need experiments before code**: atomic-claim support check (MiniCheck-355M/110M local measurement); contextual unit text ablate; synthetic-query hallucination guard; abstention +2–10 % replication; the report's 8 open questions | open | small GPU runs / API |
| B3 | **Capability definitions for A**: L3 configured-state semantics; routine binding for all 5 domains (protocol 29); per-family equivalence deltas (full/partial) from `SYSTEM-correspondence.json`; capability classes covering the 6,745 program residue and 537 dev residue; the configurability (L2) inventory | open | round(s) |
| B4 | **Ingestion leftovers**: nix-index (binary index, no text release), UnixMan licence unstated, ~108k archive commands unmapped → proposed-subject lifecycle (Q103), AppStream coverage, intent corpora expansion | open | rounds |
| B5 | **Deep-research follow-ups** (2-R72 lines A/B/C): more sources, evaluations of descriptions (human/LLM panels), cross-family knob semantics; the 2-R72 report's open questions | open | rounds |
| B6 | **What the landscapes still lack** (gap census from 2-R65/33): 5 absent-mode classes, 48 residue in the system probe, 19 negatives; development toolchain absence (Rust/Go/Node) | open | VM probes or evidence |
| B7 | **Spec/protocol drafting** for new areas (proposals via pending-fold blocks; see §4) | continuous | — |

## 4. Propagation and non-collision rules

### 4.1 The bus — seven canonical surfaces, one copy each

1. **Spec edition** `docs/1-specification/codex-engine-spec-vX.Y.md` — definitions. Never edited
   mid-sprint; a new edition is cut by the fold owner from *pending-fold blocks*.
2. **Protocols** `docs/3-implementation/2x-*.md` — the working definition text. A round that owns
   a topic may edit its protocol section; cross-topic changes go out as a pending-fold block in
   its report.
3. **requirements-register.md** + spec Annexes B/C/E/F — append-only; **ids are minted only at a
   fold** (research proposes, fold mints, so two sprints never pick the same id).
4. **Claim ledger** `data/claims/` — additive claims via a migrator; each round writes only its
   own `source` namespace; runs `claims/validate.py`; idempotent.
5. **Reports + JSON evidence** — one report per round `docs/2-research/2-R<n>-*.md` + its JSON.
   Committed reports are not rewritten; corrections are dated addendum sections.
6. **CHANGELOG, READMEs, PROGRESS index** — fold-owned; proposals in the round report.
7. **This plan + `docs/3-implementation/CROSS.md`** — status and cross-sprint requests.

### 4.2 Round header (both sprints)

Every round starts its report with: `Sprint: A|B` · `Round: 2-R###` · `Reads:` (files/reports) ·
`Amends:` (protocol § / spec §) · `Writes:` (paths it will touch) · `Consumes:` (CR ids) ·
`Produces:` (report, JSON, claims source, code).

### 4.3 Cross-requests (CROSS.md)

- `CR-nnn` — implementation → research: "I need a definition/decision for X by round Y".
- `R2B-nnn` — research → implementation: "definition/proposal ready, build against it".
- A CR is answered by a research round that amends the protocol/spec text and links the CR id.
- Nothing is built on an unresolved CR; research may give a default in the protocol that A builds
  against (the §1.11 forced-default convention).

### 4.4 Who writes what (collision matrix)

| Surface | Sprint A | Sprint B |
|---|---|---|
| code, schemas, data stores (`probes/ cards/ claims/ lingual/ adapters/ harvest/ schemas/ labels/ data/`) | **writes** | never (reads only; evidence JSON under its own `data/` subdir) |
| `docs/2-research/2-R*` reports + JSON | writes its rounds | writes its rounds |
| protocols `docs/3-implementation/2x` | edits built sections | edits definitions/topics |
| spec editions, register, CHANGELOG, README/PROGRESS | never | never — fold only |
| `PLAN-two-sprints.md`, `CROSS.md` | writes its status | writes its status |
| claim ledger | migrators (own source) | never |

### 4.5 Locks and the GPU lease

- **One GPU-heavy job at a time** (M1, 16 GB): today the ultra produce holds the lease
  (llama-server ~8.8 GB RSS). Research is web/API → parallel-safe. Any A task needing a model
  queues behind the lease and declares it in its round header (`Needs: GPU`).
- **One writer per store**: data/cards, data/cards-development, data/lingual/releases/<rel>,
  data/claims, data/system/* are single-writer; the plan table marks the writer.
- CPU-light tasks (SQLite/file) are allowed alongside; heavy rewrites (cards rebuilds, full doc
  re-parses) are serialized.

### 4.6 Fold ritual (the propagation moment)

At each edition cut (v3.8, …): fold owner collects pending-fold blocks from both sprints → spec
diff → register ids minted → CHANGELOG/README/PROGRESS → `check_spec` clean → cross-check that
every protocol change from the research sprint is either folded or marked rejected. A decision
that never reached the bus does not exist; a claim not in the ledger is not a fact.

## 5. Immediate next actions

1. A1 continues (ultra run). No GPU tasks until it ends.
2. Sprint B starts with **B1 (Q103–Q110)** and **B3 (capability definitions for A: L3 semantics,
   routine binding, equivalence deltas)** — both light, no GPU.
3. Sprint A picks **A8 data-quality items that need no GPU** (subcommand shorts/options, cards
   synopsis backlog) while the lease is held.
4. Re-check at each fold: this table.
