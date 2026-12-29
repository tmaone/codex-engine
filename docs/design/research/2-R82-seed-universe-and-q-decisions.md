# 2-R82 — Seed universe protocol + owner decisions on Q104 / Q105 / Q109 (+ Q110 leaning)

| Field | Value |
|---|---|
| **Item** | Task 2-R82 (document/design, light) — new protocol `35` (the seed-universe distribution); owner decisions on Q104 (conflict view), Q105 (T7 text storage, reframed), Q109 (exit status + intermediate states), Q110 leaning; plan + CROSS updates |
| **Status** | **complete** — protocol 35 v0.1 drafted (12 sections, nothing built); protocol 28 amended (§12 Q104, §13 Q105, §14 conclusion; header, §4, §5, §11); protocol 34 amended (§14 Q109 outcome contract, §9); protocol 27 §9 (EXIT STATUS in the doc record), 31 §9 (`outcome_contract`), 26 §17 (text storage in the lingual layer); PLAN adds the seed workstream (A11–A12, §2.1, B8) and updates B1; CROSS adds CR-007 and R2B-001, closes no CR (reasons recorded); D216–D219 and Q111–Q118 proposed in this report only |
| **Basis** | spec v3.7.1 Annex F (Q103–Q110); protocol 28 (root, tiers, authority, admission, §6.3 licence rule); 26 (lingual kinds, 17 kinds, gate); 31/34 (capability layer, 195 records, 7,361 members); 32/33 (VM pipeline, 51 classes / 452 enumerators); 27 (docs corpus); 2-R63/2-R65 (ledger, conflict rule, validate); 2-R66a–d (T7 adapters, 17 sources, 797,940 claims, licence ledger); 2-R72 (distillation, P7, T7 vs ultra texts); 2-R73 (CAPOP 200 cells, `exit_semantics`); `PLAN-two-sprints.md`, `CROSS.md` (d0099a2) |
| **Artifacts** | **new:** `docs/3-implementation/35-seed-universe-protocol.md`; `docs/2-research/data/DECISIONS-2R82.json`; this report. **modified:** `28`, `34`, `27`, `31`, `26` protocols; `PLAN-two-sprints.md`; `CROSS.md` |
| **Ledger** | unchanged — no code, no claims, no store touched. Everything here is definition text; the first build is A11 |
| **Date** | 2026-12-27 |

---

## 1. Verdict

**1. The seed universe has a protocol.** Protocol `35` v0.1 defines the distribution the owner
asked for: one accounted universe, four pack scopes (**family**, **host**, **superpack `[all]`**,
delta), a compressed archive + manifest + signature fetched from the git repo release at install
into a read-only cache, packed for the eleven targets named (recall, query, index, retrieval,
execution, chains, macros, language/linguistic, checks, params, envs), hookable by the daemon,
users, agents and TUIs on the spot, with a remote-host path that needs no codex-engine on the
host (M2), a reproducible build (native macOS/Linux; llama.cpp, HF tokens, host fetch mechanics),
a schema/revision contract, and the Q105 licence rule carried into distribution. Nothing is built.

**2. Three questions are closed, one is a leaning.**
Q104 → the accepted claim is the *current resolution*; conflicts kept as fallback, ghosted,
hinted, shown on request, complements read per system. Q105 → pointer + cache, verbatim only
where the licence permits and attribution travels, unstated = pointer only. Q109 → exit semantics
curated **and** parsed, plus intermediate states and provenance (the outcome contract). Q110 →
leaning accepted-first, failed rows kept as fallback; **decision open**.

**3. What stays open is named.** Q103, Q106, Q107, Q108 (protocol 28 §14, plan B1); Q110
(leaning recorded); eight new format/compat questions Q111–Q118 for Sprint B (B8).

---

## 2. Decisions recorded (owner, 2026-12-27)

| Q | Decision (owner's stance) | Written at | Proposed row |
|---|---|---|---|
| **Q104** | The accepted claim **is** the current resolution = what the system delivers now (valid, applicable). Conflicts are not lost — kept for completeness as fallback. TUIs: ghosted. REPL/agent answers: not returned unless explicitly asked ("show all", "bring everything"), with a hint that conflicts/unsupported exist; the current applicable resolution is assumed. Conflicts that complement functionality in another system/family are considered for the system they represent | `28` §12 (vocabulary §12.1, complement rule §12.2, views §12.3, consequences §12.4) | **D216** |
| **Q105** | Pointer + cache is the rule; verbatim only where the licence permits and attribution travels; one source unstated (unixman) = pointer only. Reframed by the seed universe: the rule applies to distribution, the licence ledger and attributions travel in the pack, and a pointer-only source is not excluded — claims travel, text is fetched | `28` §13; `35` §9; `26` §17 | **D217** + **D218** (seed) |
| **Q109** | Exit-status semantics are **both** curated and parsed from docs (part of the package-operation outcome contract). Exit status alone is insufficient — intermediate states and provenance are captured (package installed or not, repo state, partial fail) so the end of the operation is adequately captured and defined | `34` §14 (§14.1 exit semantics, §14.2 `opoutcome/1`, §14.3 contract + predicates, §14.4 sources); `27` §9; `31` §9 | **D219** |
| **Q110** | Leaning only: accepted-first (precision), failed rows kept as fallback for a recall pass; decide after P7's first evaluation | this report §5.2; plan A6/B1 | not minted |

---

## 3. Protocol 35 — the seed universe in one page

| § | What it fixes |
|---|---|
| 1 | **Definitions**: accounted universe, seed, seed pack, family pack, host pack, superpack (`all`), component/delta pack, seed revision, seed cache, mechanics; the scope lattice `family ⊂ host`, `family ⊂ all`, `all = union(families) + cross-family`; layers never silently override (conflict rule 28 §12) |
| 2 | **Contents** — the whole accounted universe as a table: cards (26,463), docs corpus, claims ledger (2,614,915; 17 T7 sources / 797,940), capability layer (195 / 7,361), lingual (17 kinds), text (verbatim/pointer), embeddings + indexes, lexicons/enums, graphs, routines/chains/macros, system surface (51 classes / 452 enumerators), packages (200 cells), params (46,429 knobs), mechanics. "None excluded" = the census closure is the coverage check |
| 3 | **Pack**: `seed-<scope>-<revision>.tar.zst` + `manifest.json` (`seed-manifest/0.1`, files, chunks, counts, licences, requires) + `manifest.sig` (ed25519) + `LICENCES.json` + `BUILD-RECEIPT.json`; zstd, content-defined chunking, per-store partitions, delta packs; fetch → verify → extract atomically → `seed mount/verify`; release assets + `seed/index.json`; integrity all-or-nothing |
| 4 | **Optimisation targets** — the owner's eleven, each with its artifacts and its measure (recall = census closure; query = 76-case eval; retrieval = runtime eval; execution = `how` templates; chains = routines; macros; linguistics; checks; params; envs; index) |
| 5 | **Hookable on the spot**: one read path for daemon, CLI, agents, TUIs; `capability.*`, `claims.query`, `docs.page`, `routine.resolve|render|run`, `seed.info`; no model for the deterministic layer; conflict defaults follow §28.12 |
| 6 | **Remote hosts, three modes**: M1 engine on the host; **M2 no engine on the host** (daemon local, family pack from the superpack, execution chain over ssh, enumerators as harvesters, `ctx:host:<name>` record); M3 offline (`routine render --shell`). Linux superpack for a macOS user; the overlay never requires shipping the pack to the remote |
| 7 | **Build-time synthesis + reproducibility**: `seed/build.py` → `verify.py` → `publish.py`; prerequisites llama.cpp, HF tokens, the host's fetch mechanics; native macOS / Linux; pinned inputs, fixed mtime/uid/order, content-addressed chunks, `BUILD-RECEIPT.json`; "reproduce all hosts here" = one command per family + `all` |
| 8 | **Compatibility and revisioning**: `seed_schema` semver + `requires` features + daemon feature set; major equal and `requires ⊆ daemon` to mount; additive minor, unknown fields ignored / `unknown` enum member; **a daemon seeing an old seed fetches the up-to-date one from the repo release** (index → verify → atomic swap, N-1 kept); seeds immutable; main amendment stream = kernel availabilities + knob/config deltas; forward-compatible extension preferred |
| 9 | **Licence posture** (Q105): rule, verbatim classes, pointer-only (unixman, GPL-3.0 DB rows), ledger in the pack, attribution travels, cache is the user's own fetch, pack licence per-part, verification fails on unlicensed verbatim text |
| 10 | **Not in the seed**: model weights/tokenizers, raw captures and VM images, logs, rejected lingual text, credentials/shadow hashes/private state, unvalidated or anchorless/licence-less claims, session state |
| 11–12 | Open questions Q111–Q118 (format, signing, partition, transport, revision window, channel, who runs the produce, pack composition); proposed builder files and first scopes |

---

## 4. Amendments at a glance

| Protocol | Section | Change |
|---|---|---|
| 28 | header, §4, §5, §11, **§12**, **§13**, **§14** | `resolution` field on group members; conflict row rewritten; Q104 vocabulary (`current|fallback|complement|unsupported|proposed|superseded|unresolved`), classification rule, views, CLI flags; Q105 text rule; conclusion |
| 34 | header, §9, **§14** | §9 limit replaced (curated **and** parsed); §14: two-source `exit_semantics`, `opoutcome/1` record (phases, probes, verdicts), predicates `outcome_contract` / `exit_semantics` / `op_outcome`, routine step contract, capture sources, limits |
| 27 | header, §4, **§9** | doc record gains `exit_status[]` + span + basis; EXIT STATUS section parse rule |
| 31 | header, **§9** | capability record gains `outcome_contract`; satisfaction rule unchanged |
| 26 | **§17** | text storage and distribution for T6/T1/T7 text; `text_mode` on the asset; no source excluded for being pointer-only |

No change to protocol 23: cards are untouched by these decisions (a T7 example on a card follows
the same text rule through 28 §13 / 26 §17).

---

## 5. What stays open

### 5.1 Questions the owner has not answered (not closed here)

| Q | State | Next |
|---|---|---|
| Q103 proposed-subject lifecycle | open (CR-003) — 59,435 proposed claims await a rule | owner's explanation; then §12-style amendment to 28 §6/§11 |
| Q106 claim-id granularity | open — the content-addressed default is measured idempotent but not decided | owner's explanation |
| Q107 ledger scale | open — 2.6M claims, 4.92 GB JSONL / 1.72 GB index; partition by source and tier | partitioning study (B-side) |
| Q108 doc-page context plan | open (CR-005) | owner's explanation; ablation on 100 records |

### 5.2 Q110 — leaning, with the pros and cons the decision will rest on

Decision kept open; owner's leaning: **accepted-first, failed rows kept as fallback**.

| Corpus choice | Pro | Con |
|---|---|---|
| accepted rows only | precision; matches the gate; no risk of teaching the 4B a text the gate rejects | recall ceiling — the 4B never sees what it currently fails; the capacity-gap argument (2-R72 P7: distil where the 4B fails and ultra passes) is lost |
| accepted + failed rows | recall; the failures are exactly the distillation signal | precision risk; failed rows include gate-fail artefacts (invented terms, clipping) that a student should not learn; needs a stage label |
| accepted-first, failed kept beside (the leaning) | ships the safe corpus first; the failed set is already persisted (A6) and can be staged in a later pass | two corpus versions to evaluate; the recall gain waits on a second experiment |

What would change the leaning: P7's first holdout evaluation showing accepted rows under-teach
(4B greedy knobs still < the 65 % target), or the failed rows proving clean enough to stage
without a precision drop.

### 5.3 New questions from protocol 35 (for B8; proposed Q111–Q118)

Format/compression + size budget (Q111), signing and key custody (Q112), superpack partition
(Q113), remote-host transport M2 (Q114), revision window (Q115), distribution channel (Q116),
native build produce and token (Q117), host pack composition (Q118). Each is a study, not a
blocker: protocol 35 gives the default (`seed-pack/0.1`, R2B-001).

---

## 6. Proposed register rows (fold only — not minted here)

| Row | Text | Refs |
|---|---|---|
| **D216** | A conflict group has one `current` resolution — the accepted claim the system delivers; the rest are kept as `fallback` (or `complement` for another system/family); default views exclude them, TUIs ghost them, REPL/agent answers hint and show on explicit ask | 28 §12, 2-R82 |
| **D217** | T7 text is stored pointer + cache; verbatim only where the licence permits and attribution travels; a source with no licence stated is pointer only | 28 §13, 35 §9, 2-R82 |
| **D218** | The seed universe is distributed as compressed packs (family, host, superpack `[all]`), fetched from the repo release at install into a cache, build-time synthesised, reproducible on native macOS/Linux, schema/revision-versioned, licence-ledgered | 35 §1–§11, 2-R82 |
| **D219** | Exit-status semantics are curated and parsed from docs; the outcome contract adds intermediate states + provenance (phases, probes, verdict `applied|no-op|partial|failed|unknown`); the effect is claimed only when the postcheck observes it | 34 §14, 27 §9, 2-R82 |
| **Q111–Q118** | as §5.3 | 35 §11 |

Q110 stays an open question in the register with the leaning recorded in its note (no D row).

---

## 7. Notes

- **Q105 reframed.** The storage rule did not change; what changed is that distribution is now a
  pack: the licence ledger travels, attribution travels, pointer text is fetched by the user, and
  a pointer-only source still ships its claims. `unixman` (unstated) is the reference case:
  claims + pointer, no text.
- **T7 text vs ultra text (2-R72).** The seed carries both and keeps them apart by tier and
  `text_mode`: T6 ultra-authored text is ours (accepted releases only; rejected text stays out,
  §10), T7 corpus text ships verbatim only under a permitting licence. The distillation corpus
  (A6/P7, Q110) draws on **ultra-accepted rows**, not on T7 — a builder must read T6, and the
  seed's `requires`/enums keep the two distinguishable.
- **CR review.** No CR is closed by these decisions: CR-001 (L3), CR-002 (routine binding),
  CR-006 (equivalence deltas) answer questions not touched here; CR-003 (Q103), CR-004 (Q110),
  CR-005 (Q108) stay open. CR-002 gains the per-step outcome contract (34 §14). New: CR-007 (seed
  format study, B8) and R2B-001 (protocol 35, buildable default).
- **No code, no claims.** `claims/cli.py` does not yet have `--conflicts` / `--all`; the docs
  parser does not yet emit `exit_status[]`; no seed builder exists. These are Sprint A items now
  named in the plan (A11–A12; the flags and the parser are protocol 28/27 follow-ons).

---

## 8. Next

1. **B8** seed studies S1–S4 (size/extract; round-trip fidelity; cross-host dedupe; native Linux
   rebuild) — light, CPU/IO only. Answers Q111–Q118.
2. **A11** seed builder first slice against `seed-manifest/0.1` — reads the stores, writes nothing
   back.
3. **A12** pack/verify/publish/fetch.
4. Owner: Q103, Q106, Q108 explanations; Q110 after A6/P7.
5. Fold: mint D216–D219, Q111–Q118; fold protocols 35 (new), 28 §12–14, 34 §14, 27 §9, 31 §9,
   26 §17 into spec v3.8.

---

## 9. Files

- **new**: `docs/3-implementation/35-seed-universe-protocol.md`; `docs/2-research/data/DECISIONS-2R82.json`; `docs/2-research/2-R82-seed-universe-and-q-decisions.md`.
- **modified**: `docs/3-implementation/28-knowledge-root-protocol.md` (§4, §5, §11, §12–§14); `34-capability-accounting-protocol.md` (§9, §14); `27-documentation-corpus-protocol.md` (§4, §9); `31-capability-normalization-protocol.md` (§9); `26-lingual-vendor-protocol.md` (§17); `PLAN-two-sprints.md` (§0, A11–A12, §2.1, B1, B8, §5); `CROSS.md` (CR-002 note, CR-004 note, CR-007, R2B-001, review note).
