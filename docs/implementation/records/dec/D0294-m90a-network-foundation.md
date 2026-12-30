---
id: "D294"
type: "dec"
title: "M9.0-A decisions: Ed25519 node identity (0600 key file) + roster as a signed CID-addressed event-log CRDT (remove beats add; re-add needs a fresh invite/key; roster epoch in audit); pairing by short code (`xxxx-xxxx-xxxx`); DRISL deterministic CBOR + codex CID; DRISL-framed op protocol (HELLO/CAPS/ATTACH/GET/SET/TREE/STAT/ROSTER_GET/ROSTER_PUT/JOIN served in part A); loopback TCP transport with an iroh seam; `node` domain with alias table and auto-mount (caps + config in part A); signed capability catalog (21 descriptors); grants per `net/peers/<node>.toml` with default deny and `E_NEEDS_CONFIRM`; hash-chained audit with roster epoch"
status: "agreed"
defined_in: "Annex D"
reason: "M9.0-A sign-off (ORD-156, T160)"
refs: ["37.1", "37.2", "37.3", "37.4", "19.2", "19.6"]
---

M9.0-A closed 2026-12-30: 991 tests; `tests/M9.0-A-EXIT.md`. Three local daemons form a network
by short code over the loopback transport, replicate the roster CRDT (working without the
founding node), resolve `node.<alias>.caps`/`config.<path>` through the remote gate with audit
both sides, and refuse without a grant (`E_GRANT_DENIED`). Carried: real iroh transport (seam
only), OS key storage, the remaining protocol ops, `net remove`/`reauth`, parts B and C.
