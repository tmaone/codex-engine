---
id: "R313"
type: "req"
title: "The claim ledger is the root: one append-only JSONL per source and release (`data/claims/<"
status: "folded"
defined_in: "§B.6"
priority: "P0"
status_cell: "28 §4"
refs: ["U.1", "U.2"]
---

The claim ledger is the root: one append-only JSONL per source and release (`data/claims/<source_id>/<release>.jsonl`) plus a rebuildable SQLite index (`claims.db`) holding each claim's metadata and byte offset; `claim_id` = sha256(subject, predicate, value_hash, source_hash); `add`/`query`/`stats`/`validate` read through the index (§33.4)
