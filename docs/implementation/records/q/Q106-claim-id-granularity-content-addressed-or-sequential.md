---
id: "Q106"
type: "q"
title: "Claim-id granularity: content-addressed or sequential with a source-local key?"
status: "open"
defined_in: "§F"
status_cell: "content-addressed (sha256 of subject, predicate, value_hash, source_hash) — measured idempotent"
default: "content-addressed (sha256 of subject, predicate, value_hash, source_hash) — measured idempotent"
decides: "a sequential id would need a ledger-wide counter and break idempotence"
refs: ["33.0", "33.14"]
---

Claim-id granularity: content-addressed or sequential with a source-local key?
