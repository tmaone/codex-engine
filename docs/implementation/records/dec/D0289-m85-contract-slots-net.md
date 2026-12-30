---
id: "D289"
type: "dec"
title: "M8.5 decisions: contract envelope with Skeleton/Resolved/Anchored states; all §16.3 node kinds and the §16.8 result chain with `uncertain`; lease arbitration (TTL + fencing token, `blocked_by`/`holder`/`lease_remaining`/`queue_position`); slot resolver with deny sets and the 2/5 counter; `net` root domain via macOS/Linux parsers with partial/root markings; `LeaseKey`/`SlotValue` adjacently tagged"
status: "agreed"
defined_in: "Annex D"
reason: "M8.5-RESULTS.md (ORD-151, T155)"
refs: ["14.2", "14.3", "14.4", "14.6", "14.7", "16.2", "16.3", "16.6", "16.8", "28.2"]
---

M8.5 closed 2026-12-30: 932 tests; `tests/M8.5-EXIT.md`. Contract states are a typed ADT
(`Skeleton` cannot run, `Resolved` may dry-run, `Anchored` is the only form `apply` accepts);
postcondition not evaluable → node state `uncertain` (never retried blindly); write-set leases
are atomic in strict key order with a fencing token; slot resolution is silent only when the
candidate set is a single non-inferred read-only fill, else shown with a `k/n` counter (≤5),
deny sets as data (`slot.deny.read`/`slot.deny.write`). TUI ghost/popup deferred (D281);
R178 carried.
