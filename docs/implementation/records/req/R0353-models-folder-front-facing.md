---
id: "R353"
type: "req"
title: "The `models/` folder at the repo root is the human front: `models.md` (one page: the SR in practice, hardware assumptions, expected performance, usage advice, commands), `findings.md` (what was searched/considered/rejected incl. failures), `benchmarks.md` (measured numbers and matrices), `README.md` pointer; generated where possible, dated, sourced, amended as findings land"
status: "folded"
defined_in: "§30.18"
priority: "P0"
status_cell: "SR-16 addendum"
refs: ["30.18"]
---

The `models/` folder at the repository root carries `models.md` (the single page: SR-16 in practice — classes, roster, hardware assumptions, expected performance, suggested usage per task, the pipeline, the commands), `findings.md` (what we searched, considered, measured and rejected — failures kept as counter-examples, each pointing at its dossier), `benchmarks.md` (measured numbers and matrices, not-yet-measured list) and a `README.md` pointer; generated where possible from records and `codex models list --json`, dated and sourced ("dossier", "bench run", "vendor claim"), amended as findings land.
