# Proposal — a records-backed documentation architecture (2026-12-28)

Status: proposal for the owner (`SR-11` in the register, draft). Goal: everything said and decided
in the chats, specifications, research and implementation documents is laid up, **searchable and
retrievable by subject**, so that work on the implementation loads only what it needs and never
misses what is relevant — across 36 chapters, 19 protocols, 90 research reports and 10 SRs.

## 1. Diagnosis (what went wrong, with the evidence)

1. **The same truth is copied in several places**, each copy edited by hand: the register, the spec
   chapter, the annex table, the protocol, the research report, PLAN/CROSS/OPEN-ITEMS. Every bump
   copies again, so copies drift. Seen this week: D170 undefined, R7 missing from Annex B, Q1 used
   twice, Annex F still says `open` for Q103–Q110, the register's R-numbering diverges from the
   spec's (register R247 ≠ spec R247). None of these is a content error — they are **copy errors**.
2. **Monolithic files defeat context windows**: the spec is 12,977 lines / 1.13 MB; a chapter can
   be 1,000 lines; research is 90 files. Reading "everything relevant" is impossible, and grepping
   returns fragments without their section.
3. **No machine-readable index**: titles only in a table of contents; no way to ask "what applies
   to §35", "where is Q107", "which records did SR-09 touch".

## 2. Target architecture — one record per truth, views generated

```
docs/
  0-index/
    INDEX.md              curated entry point (what is where, how to query)
    index.jsonl           one line per record/section: id, type, title, status, tags, file, sha, tokens, summary
    coverage.md           last build: ids defined/referenced, orphans, stale statuses, duplicates
  1-specification/
    spec/
      chapters/07-the-data-model/07.10-context.md     ← prose, one file per section (H2/H3, ≤ ~300 lines)
      chapters/35-prompt-synthesis/35.3-modes.md
      annexes/B-requirements.md        ← GENERATED from records
      annexes/E-decisions.md           ← GENERATED from records
      annexes/F-open-questions.md      ← GENERATED from records
    codex-engine-spec-v3.14.md         ← GENERATED single-file edition (concatenation, for review)
    archive/                           ← v0.1–v3.13, untouched history
  2-research/2-R88-…md                 ← unchanged; findings are mirrored as records
  3-implementation/37-…md              ← protocols live as files; their rules can be records
  records/
    req/R0042-….md      dec/D0141-….md      q/Q0107-….md      nfr/NFR007-….md
    sr/SR-09-….md       pr/PR-37-….md       f/F-2R88-01-….md  open/O-001-….md
  tools/docs/                          ← the reusable scripts (repo-root tools, per user preference)
    build.py  check.py  search.py  get.py
```

### The record (the unit of truth)

One item per file, YAML front-matter + markdown body. Example:

```markdown
---
id: D141
type: decision
title: The NL target is a bounded IntentFrame
status: agreed
since: v3.0
owner: null
tags: [language, intent, parsing, nl]
spec_refs: ["§8.10", "§35.3"]
source: {kind: directive, round: 16, ref: "requirements-register.md:678"}
supersedes: null
links: [Q95, R22]
---
The model-facing NL target is a **bounded IntentFrame**: `objects ≤ 2`, `candidates ≤ 2`,
`maxLength` on every string, `minLength: 1` on required strings, no recursion, compact serialisation.
```

- `type` ∈ `req` (R), `dec` (D), `q` (Q), `nfr`, `sr` (owner requests), `pr` (protocol rules),
  `f` (research findings), `open` (open items).
- `status` ∈ `open · agreed · folded · built · superseded · closed`.
- `spec_refs` = where the prose lives; `links` = other ids. The record is the *definition*; the
  chapter prose is the *narrative*.

### Generated views (never edited by hand)

- **Annex tables** B/E/F: built from `records/req|dec|q` — so a new D/R/Q is written once (the
  record) and the annex, the index and the coverage report follow. This class of drift disappears.
- **The single-file edition** vX.Y: concatenation of the chunk files (+ generated annexes), so a
  review reads the same text as before.
- **`index.jsonl` / `INDEX.md` / `coverage.md`**: one line per record and per section;
  `coverage.md` lists undefined ids, duplicates, stale statuses, orphan refs.

### Chunked prose

- The prose source is chunk files, split at headings (H2/H3), each with a stable address
  (`07.10`, `35.3`, `B`) = the spec's own § numbers. ≤ ~300 lines per chunk; chapter files carry the
  id in the name (`07.10-context.md`).
- The spec's internal references (`§7.10`) resolve to `(chunk 07.10, anchor)` from the manifest.
- A record that has prose (`spec_refs`) lets retrieval go either way: id → text, text → id.

## 3. Retrieval — what an agent does

Read `docs/0-index/INDEX.md` (compact, ~2–4k tokens) or `index.jsonl`; then ask for exactly what is
needed and load the chunk/records; never the whole spec.

```
docs search "prompt synthesis budget"     → hits: sections + records, ranked, with file:line
docs get D141                             → the record + where it is folded (§) + links
docs get §35.3                            → the chunk text + the records it defines/refs
docs refs R22                             → all places that mention R22 (chapter, protocol, research)
docs check                                → undefined ids, duplicates, stale statuses, orphans
docs coverage                             → ids defined / referenced, missing, duplicates
docs toc                                  → chapters with token sizes
```

`search` first implementation: plain text + JSON index (fast, dependency-free Python; tantivy is
an option later, not needed). The tools live in `tools/docs/` (repo-root reusable scripts per the
user's standing preference); the Rust crate (`codex-docs`) can wrap the same index later.

## 4. Taxonomy — "by what it denotes"

- `section` = spec §; `type` = one of the record types; `tags` = a small controlled vocabulary taken
  from the chapter subjects: `language · data-model · planes · write · env · fs · bin · config · shell
  · pkg · comp · ctx · fn · jobs · dev · container · net · journal · gate · sessions · recall ·
  prompt · tui · language-knobs · graphs · seed · capability · layering · learning · profiles` plus
  `topic` sub-tags as needed (`modes`, `budget`, `glyphs`, `ctxloc`, `export`, `signing`).
- Query examples: "what applies to prompt modes?" = `tags: prompt,modes`; "all open decisions about
  the profile" = `type: open` + `tags: profiles`.

## 5. The chat transcripts — closing the last gap

Owner statements live in two chats ("specifications" and this one), processed into SRs and rounds,
but **not all** of them have a record. A one-off harvest:

1. search the session stores for owner messages (FTS + the SR register);
2. map each to an existing SR / record, or mint a new `sr` record;
3. emit a coverage report: owner messages without a record (to be read by the owner), records without
   a source.
After that, the SR register is generated from `records/sr/` and can never silently lose a section
(as SR-03 once did).

## 6. What the end state looks like

```
docs/
  0-index/{INDEX.md,index.jsonl,coverage.md}
  1-specification/
    spec/chapters/…  spec/annexes/{B,E,F}.md (generated)  codex-engine-spec-v3.14.md (generated)
    archive/…
  2-research/…        3-implementation/…       records/{req,dec,q,nfr,sr,pr,f,open}/…
tools/docs/{build.py,check.py,search.py,get.py}
```

A typical working turn in the implementation: `docs search "profile commit policy"` → `§36.8` chunk
(90 lines) + record `D-…` + 2 findings → read those 3 files (≈ 4k tokens) instead of 1.1 MB.

## 7. Migration (incremental, no big rewrite)

| step | what | effort |
|---|---|---|
| M1 | `tools/docs/check.py` + `search.py` over the *current* layout (index.jsonl from headings/tables) | 0.5 d |
| M2 | parse the spec's existing tables and prose into records for R/D/Q/NFR (a converter; statuses from the text) | 1 d |
| M3 | split the prose into chunk files at H2/H3; build the generated single file (byte-identical check) | 1 d |
| M4 | annex B/E/F generated; SR register generated; coverage gate in the fold ritual | 0.5 d |
| M5 | transcript harvest → SR records + coverage report | 0.5 d |
| M6 | retire the old spec versions to `archive/` | 0.5 d |

## 7b. The decided layout (owner, 2026-12-28)

```
docs/
  README.md                  one screen: the three areas, how to read, how to query
  design/                    HUMAN-ORIENTED reading set (casual reader understands the project)
    00-overview.md           what codex-engine is, the philosophy, the map
    01-foundations/          README.md tour + specification.md (reading edition) + research/
    02-graph-and-data/       …
    03-language-and-workspace/ …
    04-knowledge-models-learning/ …   (incl. §31, §35, §36)
    05-operations-and-engineering/ …  (security, NFRs, budgets, testing, milestones, runtime)
    annexes/                 glossary, decision digest, traceability (reading editions)
  implementation/            AGENT WORKING SET — the source of truth for id-level work
    README.md                how to read/query; the rules
    records/{req,dec,q,nfr,sr,pr,finding,open}/…
    spec/chapters/… spec/annexes/… (generated)  spec/edition.md (generated)  spec/manifest.json
    protocols/20..38.md      plans/ (PLAN, CROSS, OPEN-ITEMS, NEXT-STEPS, AUDIT, DEPENDENCIES)
    index/{INDEX.md,index.jsonl,coverage.md}   schemas/doc-record.schema.json
  archive/                   the pre-reorg docs/ verbatim (v0.1–v3.13, all rounds/protocols/research)
tools/docs/{build.py,check.py,search.py,get.py}
```

Rules: the **normative truth** lives in `implementation/` (records + spec chunks); the `design/`
reading text is **generated** from it (area mapping) plus hand-written tour essays that explain and
point, never restate a rule; the pristine spec drops edition headers and `(vX, SR)` noise — provenance
lives in the records (`since`, `source`, `supersedes`); superseded statements leave the current text
and stay as superseded records. Drift between design and implementation is prevented by generation.

## 8. Options and a recommendation

- **A (recommended)** — chunked prose + a record layer for ids (R/D/Q/NFR/SR/findings) + generated
  annexes/indices + `tools/docs`. The prose stays narrative; ids become data.
- **B** — records-first: the spec is 100 % generated from records (purest, but requires rewriting
  the whole narrative into records — not worth it now).
- **C** — index-only (no reorganisation): `tools/docs/search.py` over the current files. Cheapest,
  but the copy-drift stays.

Recommendation: **A now (M1–M4)**, C's tool first if you want to try the search before committing.
Decisions: do we adopt the record layer for ids (yes/no); the chunk size; where the prose source
lives (`1-specification/spec/chapters/`); and whether `tools/docs/` is Python now (proposal) with a
Rust crate later.
