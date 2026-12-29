# Plan — two parallel sprints (from 2026-12-27)

Status: living document. Owner comments on it; items move between sections by editing this file at a
fold, not mid-round.

## 0. State of play (verified 2026-12-27 13:33)

| Surface | State |
|---|---|
| Spec | `codex-engine-spec-v3.7.1.md` (12,364 lines) — chapters 1–34, Annexes A–V |
| Protocols | 22–35 in `docs/3-implementation/` (34 capability accounting v0.1; 35 seed universe v0.1, 2-R82) |
| Claim ledger | 2,615,620 claims, validate 0 errors; T7 adapters 17 sources / 797,949 claims; Q103 promotion run 2-R86: 361 claims promoted (source `q103-promotions/2026-12-27`), proposed 59,074 |
| Cards | 26,463 valid (12,877 baseline + 13,586 dev), schema v1.2 with `subcommands[]` (8,381 nodes, 65,371 subcommand options) |
| Capability layer | 195 records / 7,361 members; 5 domains (programs 53 classes, development 39, system matrices, packages 200-cell matrix, engine 10 verbs); query interface `probes/runtime/capability.py` (hit@1 91.7 %, hit@3 95.8 %, abstain 4.2 %); definitions 2-R85: L3 = deviation from default (34 §15), `capbinding/1` (29 §10), EQD delta categories (34 §16) |
| Lingual | gate ling-gate-v1.2; ctxplan-v1 (§4b/§4c/§4d); LINGUAL-cases-v2 599 cases (dev 420 / holdout 179); produce running: ultra card descriptions 432/3,539 at 13:32, ~112 h ETA |
| Embedding / runtime | 2-R47 study (bge-small LIGHT, Qwen3-Embedding-0.6B STANDARD, unit texts C0/O2/D2/E0/K0); runtime eval set 71 cases; 2-R79/80 capability query |
| Seed universe | **protocol 35 v0.1 drafted (2-R82), amended 2-R83 (Q105: texts are build-time assets), nothing built**; decisions recorded: Q104 conflict view (28 §12), Q105 text storage (28 §13, 35 §9.1), Q106 claim ids + display id (28 §15.9), Q103 promotion procedure (28 §15, **executed 2-R86**: 361 claims promoted, 59,435 outcomes recorded), Q108 doc-page pack (26 §18), Q109 outcome contract (34 §14), Q110 distillation rows (26 §19); Q107 open |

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
| A6 | **P7 ultra→4B distillation corpus** (Q110 decided 2-R83: accepted rows first; **style-failed G-L1/G-L2 rows kept as a separate hard set**; invention-failed G-L3/G-L5 excluded — 26 §19) | after A1 | A1 | 1 day |
| A7 | **P8 listwise KD of the docs reranker** | after A4 | A4 | 1 day |
| A8 | **Data-quality backlog**: 4,418 cards synopsis pending; subcommand shorts 3,606 / options 3,268; dev frames lack Rust/Go/Node/linters (VM capture refresh); Alpine docs partial; 8 unconfirmed manager cells; system classes with 0 enumerators (devices.udev, kernel.interfaces, registry.declarative, packages.sources, policy.posture); 6,745 program-capability residue; 19 L0 negatives; L3 levels unevaluated | open | VM runs where noted | various |
| A9 | **Observed-behaviour pass** (protocol 30/33): run real actions in a VM to validate the op matrix (service restart, knob set, package install dry-run) against the recorded templates | queued | VM + GPU lease free | 1 day |
| A10 | **Spec fold v3.12** at the next edition cut (v3.8 CN-01; v3.9 SR-01…SR-07; v3.10 §35 prompt synthesis; v3.11 SR-09 navigation; v3.12 SR-10 user layer) (includes this plan's results and the research sprint's pending-fold blocks) | at cut | folds land | — |
| A11 | **Seed universe — seed builder** (workstream SEED, protocol 35): `seed/build.py` synthesises family / host / `all` packs from the stores (cards, docs, claims, capability layer, lingual accepted, lexicons, graphs, routines, mechanics); manifest, chunking, licence ledger, `BUILD-RECEIPT.json`; reproducible (fixed mtime/uid/order, pinned inputs) | **queued** — protocol 35 v0.1 drafted (2-R82); format questions Q111–Q118 in B8 | B8 answers + the stores settled (A1/A2) | 2–3 days |
| A12 | **Seed universe — pack format, publishing, install fetch**: `seed/pack.py`, `seed/verify.py`, `seed/publish.py` (release asset + `seed/index.json`), `seed fetch/mount/verify`, daemon revision check + atomic swap | queued | A11 | 1–2 days |
| A13 | **Q103 promotion build** (after owner approval of 28 §15): claims migrator `source: promotion` — one `promotes_to` claim per (proposed → target) pair, re-anchored T7/T1 claims under the real subject with `promoted_from`, placeholder tombstone with lineage; batch = the 2-R83 confident class first (301 claims: 9 name-join + 292 node), then the owner-decided ambiguous 45; `claims/validate.py` before commit | **done (2-R86)**: `claims/migrate_promotions.py`, source `q103-promotions/2026-12-27` — 344 pairs / 361 claims promoted (P103-1 301 + P103-2 adjudicated 60), 361 placeholder claims superseded (344 subjects), closures recorded for 44,933 in-place + 14,134 orphan + 5 rejected + 2 keep-proposed; validate 0 errors, re-run adds 0 — report `2-R86-q103-promotion-run.md` | — | 0.5–1 day |
| A14 | **Doc-page kind + evidence pack (Q108)**: `ctxplan-v1/doc.page` in `lingual/context.py`, `P-doc-v1`, gate pass `ling-gate-v1.1`, ledger docs → lingual assets; **ablation on 100 records** (evidence pack vs man-page block alone) then the full run (46,548 pages, 40,248 unattached) | **queued behind the GPU lease** — 26 §18 | GPU lease free | ablation 2 h, run ~1 day |
| A15 | **Claim display id (Q106)**: base32 prefix of the content address (8 chars / 40 bits), collision-checked on the ledger index; shown by `claims/cli.py` / query views, never keyed on | queued — 28 §15.9 | — | 2–4 h |
| A16 | **L3 configured-state pass + binding artifact (2-R85)**: host L3 pass (34 §15.4 — this macOS host + one configured VM per family), T4 ownership/verify capture for the packages store (`dpkg --verify`, `rpm -V`, `pacman -Qkk`, `apk info -W`, brew receipts) + OpenRC enablement baseline, re-evaluate the 127 legacy CAPOP L3 cells (`rule: "L3-deviation"`, `l3`), persist `capbinding/1` as a derived artifact and fill `verify` probes via the A9 run | **queued** — definitions 2-R85 (34 §15/§16, 29 §10); CR-001/002/006 closed | CPU + VM state snapshots (no GPU) | 0.5–1 day |

Not queued (rejected by evidence): option.description produce; env_var produce (anchor coverage
13/20, 0/7 without block); semantic chunking, hybrid retrieval, online rerankers, GraphRAG
summaries (2-R72).

### 2.1 Seed universe workstream (new, 2-R82; protocol 35)

A compressed, fetch-on-install **seed universe** distributed as packs: **family pack** (one
family), **host pack** (family + host overlay), **superpack** (`all` — the whole accounted
universe, for a macOS user managing Linux hosts with or without codex-engine there). Synthesised
at build time, reproducible on native macOS / Linux (llama.cpp, HF tokens, the host's fetch
mechanics). Decomposed so the pieces can proceed in parallel:

- **A (build)** — `seed/build.py` (A11) → pack format, verification, publishing, install fetch (A12).
  The builder reads the stores; it never writes them. Nothing is built on the format questions
  until B8 answers them, but the builder can start against protocol 35's default (`seed-pack/0.1`,
  R2B-001).
- **B (research)** — B8: seed spec/format/compat studies and experiments (Q111–Q118).
- Not in the seed (protocol 35 §10): model weights, raw captures, credentials, unvalidated claims.

## 3. Pending items — Sprint B (research)

| # | Item | State | Needs |
|---|---|---|---|
| B1 | **Open questions Q103–Q110** | **all decided by 2-R83 (owner, 2026-12-27) except Q107**: **Q103** promotion — placeholders are existent placeholders, never automatic, rule = applicability, converging the 59,435; procedure **28 §15 (draft for approval)**, inventory `Q103-promotion-inventory.json` · **Q104** conflict view (28 §12; D216) · **Q105** text storage + seed reframe (28 §13, 35 §9.1; D217/D218) · **Q106** content-addressed ids kept + short display id + hashed-intermediaries option documented (28 §15.9) · **Q108** doc-page evidence pack agreed, ablation + run queued on the lease (26 §18; A14) · **Q109** outcome contract (34 §14; D219) · **Q110** accepted first, style-failed (G-L1/G-L2) kept as a separate hard set, invention-failed (G-L3/G-L5) excluded (26 §19) · **Open: Q107** (ledger scale, partitioning study) | — |
| B2 | **2-R72 adopt follow-ups that need experiments before code**: atomic-claim support check (MiniCheck-355M/110M local measurement); contextual unit text ablate; synthetic-query hallucination guard; abstention +2–10 % replication; the report's 8 open questions | open | small GPU runs / API |
| B3 | **Capability definitions for A**: L3 configured-state semantics; routine binding for all 5 domains (protocol 29); per-family equivalence deltas (full/partial) from `SYSTEM-correspondence.json`; capability classes covering the 6,745 program residue and 537 dev residue; the configurability (L2) inventory | **3 of 5 landed (2-R85)**: L3 semantics (**34 §15**, 25 §8 — L3 = a deviation from the default record; presence is L2), routine binding contract (**29 §10** `capbinding/1`), equivalence deltas (**34 §16**, 31 §10 — EQD-1..6; 51 pairs 3 full / 38 partial / 10 unknown); CR-001/002/006 closed. **Remaining**: capability classes for the 6,745 + 537 residue; the L2 configurability inventory as a standalone list | rounds — residue classes + L2 list |
| B4 | **Ingestion leftovers**: nix-index (binary index, no text release), UnixMan licence unstated, ~108k archive commands unmapped → proposed-subject lifecycle (Q103), AppStream coverage, intent corpora expansion | open | rounds |
| B5 | **Deep-research follow-ups** (2-R72 lines A/B/C): more sources, evaluations of descriptions (human/LLM panels), cross-family knob semantics; the 2-R72 report's open questions | open | rounds |
| B6 | **What the landscapes still lack** (gap census from 2-R65/33): 5 absent-mode classes, 48 residue in the system probe, 19 negatives; development toolchain absence (Rust/Go/Node) | open | VM probes or evidence |
| B7 | **Spec/protocol drafting** for new areas (proposals via pending-fold blocks; see §4) | continuous | — |
| B8 | **Seed universe — spec, format and compatibility research + studies** (protocol 35; Q111–Q118): archive/chunking compression and the size budget of a family pack and the superpack; signing and key custody; scope partition (one pack or per-family behind an index); the compat matrix (`seed_schema` × daemon feature set, revision window); licence/attribution validation rules; remote-host transport with no engine (M2: sh-only path, harvesters over ssh); native Linux builder and reproducibility on a second host. Studies: **S1** size + extract time over today's stores; **S2** round-trip fidelity (76-case capability eval + lingual holdout answered from a seed = answers from the stores); **S3** cross-host dedupe ratio (chunk sharing between family packs); **S4** native Linux rebuild of a macOS-built family pack (same digest / first differing path) | **open** — protocol 35 v0.1 drafted 2-R82 | measurements on the stores (CPU/IO light; no GPU) |
| B9 | **Claim id studies (Q106, 2-R83)**: **hashed intermediaries** — deterministic intermediate keys derived from the content address (prefix/suffix bits → bucket) for local key batching, sharded ingest and the seed's partitioning; measure bucket balance, ingest throughput, batch locality, and a Q107 input; the display-id collision study (base32 prefix length vs 2.6M ids) | open — documented option in 28 §15.9, nothing to build yet | measurements on `claims.db` / the JSONL (CPU/IO only) |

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

At each edition cut (v3.9, …): fold owner collects pending-fold blocks from both sprints → spec
diff → register ids minted → CHANGELOG/README/PROGRESS → `check_spec` clean → cross-check that
every protocol change from the research sprint is either folded or marked rejected. A decision
that never reached the bus does not exist; a claim not in the ledger is not a fact.

**Standing rule — research before definitions (owner, 2026-12-28).** When a spec item is
under-defined or semi-determined: a standard deep research first; if the evidence is thin, a
second-wave deep fan-out (multi-provider, count 20); then an educated decision, folded. Before
adopting a library/component, search for the best actively developed option and record the survey
(`docs/3-implementation/DEPENDENCIES.md`). See `docs/3-implementation/NEXT-STEPS.md` (R1–R6, then
M0).

### 4.7 Background tasks — a global rule (added 2026-12-28)

Every long-running background job of the project is **registered, detached and resumable**, so an
interruption (Hermes restart/update, reboot, crash, logout) never loses work:

1. **Registered**: an entry in `scripts/bg/tasks.json` — round, description, command, log, state
   path, records path, total, `resumable`, needs (GPU / port / store), ETA.
2. **Detached**: started with `python3 scripts/bg/bg.py start <name>` (new session, own process
   group; survives the parent's death). The command is a retry loop: re-run until the record
   count reaches the total, then exit; on non-zero exit retry after 60 s.
3. **Resumable (> 30 min)**: the job checkpoints and, on restart, skips what is already done
   (record file + state file). Jobs longer than half a day MUST be resumable from their
   checkpoint in one command; multi-hour jobs at minimum repeatable (same inputs → same outputs,
   idempotent appends).
4. **Status**: `bg.py status [name]` — alive, pid, done/total, last log line, ETA.
   `bg.py ensure <name>` — start if dead and incomplete (used after any restart).
5. **After every Hermes restart / reboot**: run `bg.py list` and `bg.py ensure <name>` for every
   registered task; the GPU lease holder (`cards-full`) is the only GPU-heavy job.
6. **Retire**: a finished task is marked complete in `tasks.json` (or removed) at the next fold.

## 5. Immediate next actions

1. A1 continues (ultra run). No GPU tasks until it ends.
2. Sprint B: **B8 seed studies S1–S4** and **B9 claim-id studies** (light, no GPU); **B3**
   (capability definitions for A: L3 semantics, routine binding, equivalence deltas). **B1 is
   answered for Q103–Q106, Q108–Q110 (2-R83)**; only **Q107** (ledger scale / partitioning) stays
   open — B9 feeds it. Owner: **approve the Q103 promotion procedure (28 §15) and its first batch**
   (confident 301 claims + the 45 ambiguous items).
3. Sprint A picks **A8 data-quality items that need no GPU** and **A13 (Q103 migrator, after
   approval)** / **A15 (display id)** while the lease is held; **A14 (doc-page kind, ablation +
   run)** queues behind the lease; **A11** (seed builder) can start against protocol 35 v0.1 /
   R2B-001 as soon as the stores are quiet.
4. **Decision rows D216–D219 (and the new Q111–Q118) proposed in 2-R82** are minted at the next
   fold only — the register is not edited mid-sprint (plan §4.1).
5. Re-check at each fold: this table.
