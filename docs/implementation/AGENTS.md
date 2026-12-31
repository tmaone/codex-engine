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

## Standing conventions (owner delegation, 2026-12-31)

- **Decide by default.** The owner delegates the open questions (Q records) to the researcher's
  judgement: answer them as they become evident from the implementation, the spec's intent, or the
  owner's earlier positions; record the answer as a D record (`status: agreed`), close the Q
  pointing at it (`decides: "closed — D…"`), and fold the section / the Annex F table.
  Preference-based amendments can follow later. The sheet is `plans/Q-TRIAGE.md` (D317–D325).
- **No first pass is the final pass.** A substantive artifact — help usage text, a docs page,
  naming, UI copy, an asset, a schema — is a draft until it has been through a criteria round:
  name the criteria (what it must do, what it must not resemble, who reads it), put alternatives
  beside each other, critique against the criteria, refine, then commit the pick with the reasons
  recorded. Precedents: the help pages (ORD-171) and the brand rounds (`brand/mockups/`,
  `docs/assets/`).
- **Complement, don't just satisfy.** When an item is implemented, look for what the surrounding
  design implies but did not spell out (labels, help text, empty states, edge cases) and bring it
  in — or record why not.
