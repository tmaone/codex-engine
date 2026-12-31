---
id: "Q107"
type: "q"
title: "How does the ledger scale at ≈ 94k options × ~4 predicates × tiers?"
status: "closed"
decides: "closed — D324 (researcher triage, owner delegation 2026-12-31)"
defined_in: "§F"
status_cell: "open — 2.6M claims today at 5 GB JSONL / 1.72 GB index; partition by source and tier"
default: "open — 2.6M claims today at 5 GB JSONL / 1.72 GB index; partition by source and tier"
decides: "the estimate is 3–5× the current size"
refs: ["33.0", "33.14", "U.9"]
---

How does the ledger scale at ≈ 94k options × ~4 predicates × tiers?

**Answer.** Closed by D324 — derived and lazy; measure before scaling (a spike, not a design change)..
