---
id: "Q120"
type: "q"
title: "§7.2 `?`: segment-optional and expression-optional cannot be distinguished in canonical text (`foo.bar?`) — rule needed"
status: "closed"
decides: "closed — D325 (researcher triage, owner delegation 2026-12-31)"
defined_in: "§7.2"
refs: ["8.2"]
---

`expr := cellpath { facet } [ "?" ]` and `cellpath := root { "." segment [ "?" ] }` share the `?` token: `env.PATH?` parses as the last segment's `?` (T2 test), so an expression-level `?` on a bare path is inexpressible in the canonical writer (it round-trips only after a facet/action or on a root). Raised by T5 (ORD-005 RESULT note 1) and repeated in M0-RESULTS §6.1; `codex-proto`'s proptest excludes that one shape until a rule or clarification exists.

**Answer.** Closed by D325 — amend §7.2 — `?` on a bare path binds to the last segment; an expression-level `?` needs a facet/action or parentheses; the canonical writer keeps that rule..
