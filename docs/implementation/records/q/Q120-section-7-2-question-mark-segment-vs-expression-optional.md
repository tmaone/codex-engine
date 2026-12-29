---
id: "Q120"
type: "q"
title: "§7.2 `?`: segment-optional and expression-optional cannot be distinguished in canonical text (`foo.bar?`) — rule needed"
status: "open"
defined_in: "§7.2"
refs: ["8.2"]
---

`expr := cellpath { facet } [ "?" ]` and `cellpath := root { "." segment [ "?" ] }` share the `?` token: `env.PATH?` parses as the last segment's `?` (T2 test), so an expression-level `?` on a bare path is inexpressible in the canonical writer (it round-trips only after a facet/action or on a root). Raised by T5 (ORD-005 RESULT note 1) and repeated in M0-RESULTS §6.1; `codex-proto`'s proptest excludes that one shape until a rule or clarification exists.
