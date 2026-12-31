---
id: "D325"
type: "dec"
title: "Open-question triage batch 9 (spec-text repairs) \u2014 Q120, Q121, Q122, Q123, Q124 closed on the researcher's recommendations under the owner's delegation of 2026-12-31"
status: "agreed"
defined_in: "Annex F — Open questions"
reason: "Owner delegation 2026-12-31 (open questions decided by the researcher); Q-TRIAGE.md batch 9"
refs: ["F"]
---

Owner delegation (2026-12-31): the owner trusts the researcher's judgement for the open
questions and leaves them to be decided as they become evident; preference-based amendments
can follow later. Each answer follows the spec's stated default and the shipped
implementation; the full sheet is `docs/implementation/plans/Q-TRIAGE.md`.

- **Q120** — §7.2 `?`: segment-optional and expression-optional share the token. → **amend §7.2 — `?` on a bare path binds to the last segment; an expression-level `?` needs a facet/action or parentheses; the canonical writer keeps that rule.**
- **Q121** — `bin.rg.env~refresh` example vs the closed R285 action set. → **reword the example to a real action (`~verify`) — the closed set stands.**
- **Q122** — `E_CONFLICT_POST_COMMIT` named in §24.5 but absent from §17.3. → **reword §24.5 to `E_CONFLICT` + `overwritten_by_other:` (as M1 emits, D230).**
- **Q123** — `shell.fish.config.paths` vs the adapter's `PATH`. → **canonical cell `PATH`; `paths` stays a CLI alias; amend the §24.1 examples.**
- **Q124** — `E_SHAPE` absent from the §17.3 table. → **add `E_SHAPE` to the table (the implementation keeps it).**

Closes Q120, Q121, Q122, Q123, Q124 (Annex F 'Decides' column updated to point here).
