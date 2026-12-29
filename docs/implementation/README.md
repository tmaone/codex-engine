# docs/implementation — the agent working set (source of truth)

This is the tree the assistant works from. `docs/design/` is the human reading edition generated
from here; `docs/archive/` is the pre-reorg tree, frozen.

## Layout

- `spec/sections/NN.M-slug.md` — the specification, one chunk per section (address = the § number).
  `spec/manifest.json` lists every chunk (addr, title, lines, bytes, sha256). `spec/edition.md` is
  the full single-file build.
- `records/{req,dec,q,nfr,sr}/ID-slug.md` — one record per truth: R (requirements), D (decisions),
  Q (questions), NFR (non-functional), SR (owner specification requests). Front matter: `id, type,
  title, status, defined_in, refs, …`; body = the statement.
- `protocols/20..38-*.md` — the implementation protocols (as they were in `docs/3-implementation/`).
- `plans/` — PLAN-two-sprints, CROSS, OPEN-ITEMS, NEXT-STEPS, AUDIT-v3.13, DEPENDENCIES,
  DOCS-architecture-proposal, CN-01, SR-REGISTER (generated from `records/sr/`).
- `index/INDEX.md`, `index/index.jsonl`, `index/coverage.md` — generated.
- `schemas/doc-record.schema.json` — the record format for the future `codex-docs` crate.

## Query (tools/docs/)

```
python3 tools/docs/search.py "profile commit policy" [--type dec|req|q|nfr|sr|section] [--limit N]
python3 tools/docs/get.py §36.8        # a section; §36 for the chapter; E for an annex
python3 tools/docs/get.py D141         # a record
python3 tools/docs/check.py            # coverage: ids referenced without a record, duplicates, statuses
python3 tools/docs/build.py            # rebuild edition + index + coverage (after edits)
python3 tools/docs/build_design.py     # rebuild docs/design from this tree
```

## Rules

1. Records are the definition; sections are the narrative. A new decision/requirement/question is a
   record first, then referenced by §.
2. Every edit to a section or a record ends with `build.py` and `check.py`.
3. Generated files (edition.md, index/*, design/*/specification.md, plans/SR-REGISTER.md) are never
   edited by hand.
4. Superseded statements keep a record with `status: superseded` and `superseded_by`.
5. Old versions and the pre-reorg tree live in `docs/archive/`.
