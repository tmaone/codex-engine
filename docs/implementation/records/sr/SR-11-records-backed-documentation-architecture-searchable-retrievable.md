---
id: "SR-11"
type: "sr"
title: "Records-backed documentation architecture: searchable, retrievable, nothing lost (draft \u00b7 open) (2026-12-28)"
status: "agreed"
---

**Owner's words (summary).** Everything said in the chats and in the specifications chat defines the
project and was processed per bump, but from bump to bump things were accidentally missed,
overpassed, or faded; the spec size and document lengths make cross-context, cross-document
verification hard. Wanted: everything laid up, **searchable and retrievable according to what it
denotes**, so the implementation can look up on demand, load if necessary, and never miss what is
relevant/applicable; a reorganisation of the documentation folders, files, filenames and contents
follows implicitly.

**Proposal (parent, 2026-12-28).** `docs/3-implementation/DOCS-architecture-proposal.md`: a
**record layer** (one typed record per truth: `req/dec/q/nfr/sr/pr/finding/open`, YAML front-matter
+ body, id-named files) + **chunked prose** (one file per spec section, stable § addresses) +
**generated views** (Annex B/E/F, the single-file edition, `INDEX.md`, `index.jsonl`,
`coverage.md`) + **`tools/docs/`** (`build.py`, `check.py`, `search.py`, `get.py`; `docs search`,
`get §35.3`, `get D141`, `refs R22`, `check`); a transcript harvest to close the chat gap; migration
M1–M6; old editions to `archive/`. Recommendation: option A (chunked prose + record layer for ids).

**Owner's answers (2026-12-28).** A. Governing concern: nothing said in the past weeks may be lost;
latest clarifications/decisions/acceptances supersede — the pristine spec is the latest only (no going
back). Records and ids, chunk sizes: parent's judgement. Python for `tools/docs`. The docs will later
feed the `codex-docs` crate (introspection); the cleaned structure may be reused. Layout: `docs/design/`
= human-oriented reading (4–5 spec areas + the researches that justify them, everything for a casual
reader to understand the project); `docs/implementation/` = the record layer + index + lookup +
tracking (redundant with design by design: the agent reads only this); `docs/archive/` = the current
`docs/` kept in its entirety for trackability.

**Status.** open — design accepted; the reorg proceeds (M1–M6 + design edition).

---
