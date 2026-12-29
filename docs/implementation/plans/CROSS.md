# CROSS — cross-sprint requests

Two kinds of rows, both living here (see `PLAN-two-sprints.md` §4.3):

- `CR-nnn` — implementation → research: a definition or decision the research sprint must supply.
- `R2B-nnn` — research → implementation: a definition or proposal ready to build against.

A row is closed when the answering round lands and the protocol/spec text it changed is named.
Nothing is built on an open CR; a protocol default may be used meanwhile and is named in the row.

| Id | From | To | Ask | Answer (round / text) | Status |
|---|---|---|---|---|---|
| CR-001 | A | B | L3 configured-state semantics per capability (what "configured" means per domain; how it is measured from protocol 25 state) | **answered 2-R85**: **R-L3** — L3 = a protocol 25 **deviation** from the default record observed on this host for a knob in the capability's applicable surface; the vendor default instance present is **L2**. Default record order: T4 package manifest / T2 vendor declaration (systemd PRESET, launchd plist + override db, NixOS module default) / T1 documented default. Per-domain + per-family exceptions (macOS `defaults` T2-only, sysctl three knob families, OpenRC no baseline → `not_measurable`, NixOS declarative, kconfig build-host, frames default-by-construction); `level_of` gains `rule`, `l3` (`observed\|none\|not_measured\|not_measurable`), `basis`, `deviations`; the 127 legacy L3 cells of CAPOP are labelled `v0.1-presence` (→ L2, `l3: not_measured`). **34 §15**, **25 §8**; evidence `CAPDEF-2R85.json` (`l3.measured`: systemd state≠preset 30/21/11/11/53/0; macOS 19 admin plists + 9 overrides) | closed (definition) — the host L3 pass + T4 capture are A work |
| CR-002 | A | B | Routine binding for all five domains (protocol 29) — the invocation template contract for `capability.py how` | **answered 2-R85** (on top of 34 §14): the **`capbinding/1`** record per (capability, family) — `argv` vector with typed placeholders (`package-name`, `unit-name`, `knob-name`, `knob-value`, `path`, `pattern` …), `params`, `privilege {needs, via}`, `non_interactive` (or `null` + `blocks_unattended`), `dry_run`, `prompt`, `preconditions` = opoutcome/1 preflight+precondition probes, `effects`, `verify` = postcheck probe + verdict map, `undo` + when, `evidence`; resolver order capability → family (exact > group > `*`) → level (`level_of ≥ binding.level`) → availability → rank, `no_binding` explicit; template (v0.1, one argv from the op matrix) vs routine (composition / captured undo / outcome contract); 4 worked examples (install-package@ubuntu, service-restart@systemd, knob-set@sysctl, search-text@ubuntu). **29 §10**; evidence `CAPDEF-2R85.json` (`routines`) | closed (definition) — persisting the record + A9 probes are A work |
| CR-003 | A | B | Proposed-subject lifecycle (Q103) — 59,435 proposed claims await a promotion rule | **answered 2-R83**: owner decision recorded and the procedure drafted — **28 §15** (placeholder subjects, never automatic, rule = applicability, the five steps P1–P5, batch approval, LLM adjudication confined to the ambiguous class); inventory of the deterministic join `docs/2-research/data/Q103-promotion-inventory.json` (all 59,435 claims classified: 44,933 in-place pending produce, 301 confident, 45 ambiguous, 5 rejected, 14,134 orphan). **Promotion itself awaits the owner's approval of the batch (A13)** | **closed (executed, 2-R86)**: owner approved 28 §15 and all batches; `claims/migrate_promotions.py`, source `q103-promotions/2026-12-27` — 344 pairs / **361 claims promoted** (P103-1 confident 301 + P103-2 adjudicated 60 of the 45 ambiguous subjects), 361 placeholder claims tombstoned, closures recorded for the rest (7 not_applicable, 14,134 no_real_subject, 44,933 pending produce); report `2-R86-q103-promotion-run.md` |
| CR-004 | A | B | Atomic-claim support check (2-R72 P2, candidate G-L8) — local checker choice and threshold | **answered 2-R90**: G-L8 designed — MiniCheck (FT5-Large 770M; DeBERTa-v3-L 435M for throughput), sentence-level with a 1–3 sentence window, dual threshold (supported/unsupported/uncertain) chosen at a recorded risk level; the calibration measurement is a CPU task (2-R90 §5) | closed (definition) — measurement queued (CPU) |
| CR-005 | A | B | Doc-page context plan (Q108) — evidence pack for page-anchored kinds | **answered 2-R83**: owner **agreed** — the doc pages get an evidence pack (context plan `ctxplan-v1/doc.page`, prompt `P-doc-v1`, gate `ling-gate-v1.1`, §13 subject + floors) — **26 §18**; ablation on 100 records + full run = **A14, queued behind the GPU lease** | closed (definition) — measurement queued |
| CR-006 | A | B | Equivalence deltas per family (full/partial) from SYSTEM-correspondence, used by `equivalent_to` | **answered 2-R85**: **R-EQ** (full iff class full + every named capability confirmed both sides + no EQD-2..5; else partial; unknown never promoted) + delta categories **EQD-1** flag-name, **EQD-2** command-structure, **EQD-3** semantics, **EQD-4** object-model, **EQD-5** missing-capability, **EQD-6** evidence-gap; stored as `equivalent_to {equivalence, categories, delta, class, basis}`; 51 pairs marked: class 7/34/10 → **derived 3 full / 38 partial / 10 unknown** (`init.services`, `storage.mounts`, `identity.authn`, `scheduling.jobs` demote); examples systemctl/launchctl/rc-service, sysctl vs defaults, ip vs ifconfig, nft vs pf. **34 §16**, **31 §10**; evidence `CAPDEF-2R85.json` (`equivalence`) | closed (definition) |
| CR-007 | A | B | Seed universe format/compat study (B8, protocol 35; Q111–Q118): archive/chunking/compression + size budget, signing/key custody, scope partition, revision window, remote-host transport with no engine; studies S1–S4 | — | open |
| R2B-001 | B | A | **Seed universe** — protocol `35` v0.1: definitions (§1), contents (§2), pack manifest `seed-manifest/0.1` (§3), optimisation targets (§4), hookability (§5), remote-host modes M1–M3 (§6), reproducible build (§7), compat/revision rules (§8), licence posture (§9), what is not in the seed (§10) | 2-R82, `docs/3-implementation/35-seed-universe-protocol.md`; amended 2-R83 (Q105 build-time texts, §9.1) | ready — build against the default `seed-pack/0.1`; format questions are CR-007 |
| R2B-002 | B | A | **Q103 promotion procedure** — 28 §15 (P1 candidate join, P2 no-token applicability scoring, P3 classification, P4 batch acceptance, P5 review policy, records `promotes_to`/`promoted_from`/tombstone) + the deterministic inventory `docs/2-research/data/Q103-promotion-inventory.json` (script `R83-q103-inventory.py`, ~3.5 min, CPU only) | 2-R83, `28-knowledge-root-protocol.md` §15; **executed 2-R86** (`claims/migrate_promotions.py`, `Q103-promotion-decisions.json`, `Q103-promotion-outcomes.json`, report `2-R86-q103-promotion-run.md`) | **done (2-R86)** — 361 claims / 344 pairs promoted, 59,435 outcomes recorded |

## Review note (2-R85, round 34)

Capability definitions for implementation (B3, light; no GPU, no VM, no ledger write). **Closed:**
CR-001 (34 §15 + 25 §8 — L3 = a protocol 25 deviation from the default record; presence is L2;
`level_of` gains rule/l3/basis/deviations; 127 legacy CAPOP L3 cells labelled `v0.1-presence`),
CR-002 (29 §10 — the `capbinding/1` record, resolver order by family × level × availability, four
worked bindings, template vs routine scope), CR-006 (34 §16 + 31 §10 — R-EQ, EQD-1..6 delta
categories, 51 pairs marked class 7/34/10 → derived 3/38/10). **New A work** (plan A16): L3 host
pass + T4 ownership capture (dpkg --verify, rpm -V, pacman -Qkk, brew receipt) + re-evaluate the
legacy cells; persist `capbinding/1`. **Still open:** CR-004 (G-L8 atomic-claim checker), CR-007
(seed format). No claim ledger write; protocols 25/29/31/34 amended in place; evidence
`docs/2-research/data/program-surface/CAPDEF-2R85.json`.

## Review note (2-R83, round 33)

Owner decisions of 2026-12-27 recorded on **Q103** (promotion = applicability, never automatic;
28 §15 draft + inventory), **Q105** (texts are build-time assets; 35 §9.1, §2, §10), **Q106**
(content-addressed ids kept, short display id, hashed intermediaries documented; 28 §15.9),
**Q108** (doc-page evidence pack agreed; 26 §18, A14 queued on the lease), **Q110** (accepted rows
first, style-failed G-L1/G-L2 as a separate hard set, invention-failed G-L3/G-L5 excluded; 26 §19).
**Closed:** CR-003 (28 §15 — definition; build on owner approval) and CR-005 (26 §18 — definition;
the ablation is A14). **Still open:** CR-001 (L3), CR-002 (routine binding), CR-004 (G-L8 atomic
claim checker — Q110's corpus decision does not choose it), CR-006 (equivalence deltas), CR-007
(seed format). **New:** R2B-002 (promotion procedure draft). **Q107** (ledger scale) remains the
only open question of Q103–Q110; B9 feeds it. No ledger write; no promotion executed.

## Review note (2-R82, round 32)

Owner decisions of 2026-12-27 were taken on Q104 (conflict view — 28 §12), Q105 (text storage —
28 §13, reframed by the seed universe) and Q109 (outcome contract — 34 §14, 27 §9, 31 §9); Q110 is
a leaning only. No `CR-nnn` is closed by them: CR-001, CR-002, CR-006 answer questions these
decisions did not touch, and CR-003 (Q103), CR-004 (Q110), CR-005 (Q108) stay open. New rows:
**CR-007** (seed format/compat study, B8) and **R2B-001** (protocol 35, buildable default).
