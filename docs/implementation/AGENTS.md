# How to read these docs (agent instructions)

- Start at `index/INDEX.md` (one screen: chapters, annexes, record counts) or `index/index.jsonl`.
- Search first: `python3 tools/docs/search.py "<terms>"`. Load only the hits you need with
  `get.py §<addr>` or `get.py <record id>` — the spec is ~1.1 MB; a section is 1–6 MB of tokens.
- The truth for a rule is its record (status) + the section text (normative wording). When they
  disagree, run `check.py` and fix the record.
- Status vocabulary: open · agreed · folded · built · superseded · closed.
- Ids: R (requirements), D (decisions), Q (questions), NFR, SR (owner requests); `§` addresses.
- Sources of record: `defined_in` (the section that defines it), `refs` (other sections that use it).
- The archive (`docs/archive/`) is history: read it for provenance only, never as current.
