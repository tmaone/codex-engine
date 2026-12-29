# Reorg report — docs split, records layer, what did not make it (2026-12-28)

Executed: M1 tools → M2 records → M3 chunking → M4 generated views → M5 chat harvest → M6 design
edition → M7 archive. Pre-reorg state tagged `pre-reorg`; commit of the reorg: `201d0c1`.

## What exists now

| path | content | size |
|---|---|---|
| `docs/implementation/spec/sections/` | 491 chunks, one per §, max 302 lines | 1.1 MB total |
| `docs/implementation/spec/edition.md` | generated single file (edition) | 1.1 MB |
| `docs/implementation/records/` | **769 records**: req 342, dec 212, q 111, nfr 93, sr 11 | 2.6 MB |
| `docs/implementation/protocols/` | 20–38 | copied |
| `docs/implementation/plans/` | PLAN, CROSS, OPEN-ITEMS, NEXT-STEPS, AUDIT, DEPENDENCIES, DOCS-architecture, CN-01, SR-REGISTER (generated), CHAT-HARVEST, this report | copied/generated |
| `docs/implementation/index/` | INDEX.md, index.jsonl, coverage.md | generated |
| `docs/implementation/README.md`, `AGENTS.md`, `schemas/doc-record.schema.json` | hand-written / schema | — |
| `tools/docs/` | common.py, build.py, build_design.py, check.py, search.py, get.py, README.md | — |
| `docs/design/` | 00-overview + 5 areas + annexes (generated reading text + hand tours) + research/ (94 2-R reports copied + INDEX) | 3.8 MB |
| `docs/archive/` | the pre-reorg tree verbatim (v0.1–v3.13, analyses, all research incl. data/) | 121 MB |

`check.py` now: unknown ids = **D170, Q01**; duplicates = none.

## What was not included / what needs a decision — the under-the-chair list

| # | finding | state | recommendation |
|---|---|---|---|
| 1 | **R7 missing from Annex B** (register: lazy loading of config corpora, T3, P0) | **fixed**: restored as a row in §B.3 → record R7 | — |
| 2 | **Q1 used twice** — §1.11 summary table (`How does a routine capture an arbitrary binary…`) vs Annex F Q1 (`Captured binary or native implementation?`) | **fixed**: the §1.11 row renumbered **Q119**, a row added to Annex F, record Q119 (open) created | owner: confirm Q119 wording |
| 3 | **R247/R248 collision** — `O.1` (round 16) defines R247 (manifest licence/minisign) and R248 (`learn.ranker`), but Annex B already owns R247 (memory governor) and R248 (`max` default tier) | **resolved (owner 2026-12-28)**: the round-16 pair renumbered **R264/R265** in §O.1; Annex B keeps R247/R248; records updated | — |
| 4 | **D170 undefined in the spec** — it was defined only in protocol 23/24 (the option resolver); the spec never carried it | **resolved**: D168, D169, D170 folded as paragraphs in §R (from protocol 24 §5), records minted; coverage clean | — |
| 5 | **Annex F stale statuses** — Q103, Q104, Q105, Q106, Q108, Q109, Q110 still said `open` although decided (2-R82/83/85/86) | **resolved (owner 2026-12-28)**: the seven rows rewritten to `closed — …` with the decision and the protocol pointer; records now `closed` (q closed 10, open 101) | — |
| 6 | **Protocol headers** 20–24, 27–28, 30–33 lack a `Status:` line | unchanged (in protocols/) | add at the next pass |
| 7 | 4 `check_spec` bad-sub flags (§22.12, §23.7, §28.5, §9.13) | false positives — historical audit quotes | leave as history |
| 8 | `Q01` in §34.17 (the held-out set "Q01–Q25") read as a question id | false positive — different namespace | ignore (or rename the set labels QH-01…) |
| 9 | D153–D167, NFR79–N81 and the O.1/P/Q/R/S/T/U/V round blocks are defined **as prose/bold paragraphs**, not annex table rows | **captured as records** (212 D, 93 NFR) so nothing is missing | optional: table them in Annex E/C at a later fold |
| 10 | The **edition paragraphs** (v3.1–3.13) and the old header table were removed from the pristine text | preserved in `docs/archive/` and in the records' provenance; the header is now a clean one | — |
| 11 | **Chapter 1.11's "What we still owe research"** list (analytics join cost, merged type seed, tiny-model drop, second config view) | kept in §1.11; also a candidate for OPEN-ITEMS | review whether still open |
| 12 | **R249–R263** ids (round 16–17) | captured as records from the round blocks (they were never in Annex B) | optionally add them to Annex B |

## Chat harvest (M5)

`docs/implementation/plans/CHAT-HARVEST.md`: **158 distinct owner messages** from the two sessions
("specifications" 53 raw user rows, "codex-engine" 324; de-duplicated, auto notices removed), each
indexed with time, excerpt and an SR-candidate tag (11 tagged: the SR-01…SR-11 and the SR-10
steering). Empty-tag rows are the ordinary work turns processed into rounds; the index is the audit
trail. The full text is in the Hermes session store.

## Next

- decisions from the list above (R247/R248 renumber, D170, Annex F statuses) → then a v3.14 fold.
- the pipeline continues: R4 research queue (seed CR-007 done as 2-R89; CR-004 next), library spikes
  (DEPENDENCIES.md), M0.

## Resolution of the open items (owner, 2026-12-28)

Items 3, 4, 5 resolved as above; re-run after the edits: records **772** (req 342, dec 215, q 111, nfr 93, sr 11); coverage: unknown id only `Q01` (the §34.17 held-out set label — a false positive; not a record id). The pristine spec text changed in three chunks: §F (seven question rows), §O.1 (R264/R265), §R (D168–D170); the design reading edition rebuilt.
