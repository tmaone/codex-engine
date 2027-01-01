---
id: "D357"
type: "dec"
title: "T212 (ORD-208) U5 — capability handoff: a delegation is a materialized sub-grant (scoped by capability and roots, lease-bound by expires, revocable at once with a cascade) plus a delegation record carrying the chain [delegators]; DELEGATE|REVOKE|DELEGATIONS under srv.share/srv.read; the audit record gains a chain field committed to the record hash; codex srv share|revoke|grants"
status: "agreed"
defined_in: "2-R102 §3.3 (Cap'n Proto 3PH / OCapN ideas); ORD-204 (srv); grants and leases"
reason: "ORD-208 (T212) delivered; tests/HANDOFF-EXIT.md; results docs/implementation/plans/HANDOFF-RESULTS.md"
refs: ["2-R102", "D0352"]
---

The implementation of ORD-208 / T212 (U5).

1. **A delegation is a materialized sub-grant** (`crates/codex-netnode/src/grants.rs`): A's grant
   on node B is copied to C as a `Grant` with `via: <delegation id>`, `chain: [A]` and
   `expires: now + ttl`; the delegation record (`net/delegations.json`) keeps `{id, srv,
   capability, roots, from, to, chain, parent, created, expires, revoked, revoked_by}`.
   Evaluation is the ordinary `grants::evaluate`; the expiry is the grant's `expires`.
2. **No widening**: the delegated capability must be covered by one of A's grants and each named
   root must lie under that grant's roots; a request that names no root inherits A's roots (never
   "any"). Refusals are `HandoffError::Denied` (`E_GRANT_DENIED`), `Invalid` (`E_INVALID`) or
   `NotFound` (`E_NOT_FOUND`).
3. **Revocation at once, with a cascade**: `revoke` marks the delegation revoked and removes the
   materialized grant in the same call; descendants (`parent`) are revoked with it; only `from` or
   `to` may revoke.
4. **The chain in the audit**: `AuditRecord.chain` (comma-joined) is filled from
   `grants::evaluate_with_chain` by `Inner::gate` and the `SESSION_OPEN` cwd check, and committed
   to `record_hash` only when non-empty, so logs written before T212 still verify.
   `DELEGATE`/`REVOKE` audit with capability `srv.share`.
5. **Ops**: `DELEGATE` (srv, to, capability, roots, ttl), `REVOKE` (id), `DELEGATIONS`;
   `protocol::SRV_SHARE = "srv.share"`; CLI `codex srv share <name> --to <peer> --node <node>
   [--scope] [--root] [--ttl]`, `srv revoke <id> --node <node>`, `srv grants --node <node>`.
6. **Touched beyond the order's list (necessary)**: `crates/codex-daemon/src/verbs/{srv.rs,net.rs}`,
   `crates/codex-cli/src/help.rs` (three rows + the srv domain verbs).
7. **Carried**: the chain is audit metadata, not a runtime hop — C calls B directly with the
   materialized grant (no forwarded call through A); `srv.share` is not root-confined; a handoff
   is not checked against the named entry's own grant; no depth/count cap; a delegate's
   revocation does not cascade upward.
