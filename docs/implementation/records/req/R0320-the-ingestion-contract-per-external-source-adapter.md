---
id: "R320"
type: "req"
title: "The ingestion contract per external source: adapter (fetch, normalise, snapshot hash, lice"
status: "folded"
defined_in: "§B.6"
priority: "P0"
status_cell: "28 §7"
refs: []
---

The ingestion contract per external source: adapter (fetch, normalise, snapshot hash, licence) → mapper (candidate claims, entity resolution) → validator (schema, anchor resolvable, licence, no invented subject) → ledger (append-only) → views; re-ingest by release, idempotent on `claim_id`; unmapped records kept in `_unmapped.jsonl` (§33.7)
