# CROSS — cross-sprint requests

Two kinds of rows, both living here (see `PLAN-two-sprints.md` §4.3):

- `CR-nnn` — implementation → research: a definition or decision the research sprint must supply.
- `R2B-nnn` — research → implementation: a definition or proposal ready to build against.

A row is closed when the answering round lands and the protocol/spec text it changed is named.
Nothing is built on an open CR; a protocol default may be used meanwhile and is named in the row.

| Id | From | To | Ask | Answer (round / text) | Status |
|---|---|---|---|---|---|
| CR-001 | A | B | L3 configured-state semantics per capability (what "configured" means per domain; how it is measured from protocol 25 state) | — | open |
| CR-002 | A | B | Routine binding for all five domains (protocol 29) — the invocation template contract for `capability.py how` | partial: the per-step **outcome contract** is defined (34 §14, 2-R82 — phases, probes, exit semantics, verdicts); the routine binding table itself is not | open |
| CR-003 | A | B | Proposed-subject lifecycle (Q103) — 59,435 proposed claims await a promotion rule | — (owner explanation pending; not closed by 2-R82) | open |
| CR-004 | A | B | Atomic-claim support check (2-R72 P2, candidate G-L8) — local checker choice and threshold | — (Q110 leaning only: accepted-first, failed rows kept as fallback, 2-R82; the checker choice/threshold is not answered) | open |
| CR-005 | A | B | Doc-page context plan (Q108) — evidence pack for page-anchored kinds | — (owner explanation pending; not closed by 2-R82) | open |
| CR-006 | A | B | Equivalence deltas per family (full/partial) from SYSTEM-correspondence, used by `equivalent_to` | — | open |
| CR-007 | A | B | Seed universe format/compat study (B8, protocol 35; Q111–Q118): archive/chunking/compression + size budget, signing/key custody, scope partition, revision window, remote-host transport with no engine; studies S1–S4 | — | open |
| R2B-001 | B | A | **Seed universe** — protocol `35` v0.1: definitions (§1), contents (§2), pack manifest `seed-manifest/0.1` (§3), optimisation targets (§4), hookability (§5), remote-host modes M1–M3 (§6), reproducible build (§7), compat/revision rules (§8), licence posture (§9), what is not in the seed (§10) | 2-R82, `docs/3-implementation/35-seed-universe-protocol.md` | ready — build against the default `seed-pack/0.1`; format questions are CR-007 |

## Review note (2-R82, round 32)

Owner decisions of 2026-12-27 were taken on Q104 (conflict view — 28 §12), Q105 (text storage —
28 §13, reframed by the seed universe) and Q109 (outcome contract — 34 §14, 27 §9, 31 §9); Q110 is
a leaning only. No `CR-nnn` is closed by them: CR-001, CR-002, CR-006 answer questions these
decisions did not touch, and CR-003 (Q103), CR-004 (Q110), CR-005 (Q108) stay open. New rows:
**CR-007** (seed format/compat study, B8) and **R2B-001** (protocol 35, buildable default).
