---
id: "NFR88"
type: "nfr"
title: "Ledger scale"
status: "agreed"
defined_in: "§C"
target: "2,612,947 claims in ≈ 5 GB JSONL plus a 1.72 GB rebuildable SQLite index; a query by subject/predicate/tier/source reads through the index, never a file scan"
measured_at: "ledger stats; timed queries"
refs: ["U.1", "V.3"]
---

Ledger scale — 2,612,947 claims in ≈ 5 GB JSONL plus a 1.72 GB rebuildable SQLite index; a query by subject/predicate/tier/source reads through the index, never a file scan
