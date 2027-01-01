# HANDOFF-RESULTS — U5: capability handoff, a scoped `srv` handle to a third peer (T212 / ORD-208)

Date: 2027-01-01 · Record: D357 · Exit: `tests/HANDOFF-EXIT.md` · Refs: 2-R102 §3.3 (Cap'n Proto
3PH / OCapN ideas), ORD-204 (the `srv` registry), grants and leases.

## 1. What a delegation is

A peer A holding a grant on a node B's `srv/<name>` hands a **scoped, revocable, lease-bound**
copy of that grant to a third peer C: a *delegation* (a `d-<8 hex>` handle). The handed copy is
materialized as an ordinary `Grant` in C's grant file on B, so the evaluation path is the normal
one (default deny, capability/user/expiry/roots); the delegation record keeps the lease, the
chain and the revocation state.

```
Delegation { id: d-<8 hex>, srv, capability, roots, from: A, to: C,
             chain: [ …delegators, A ], parent: <the delegation A itself used, if any>,
             created, expires, revoked, revoked_by }
```

The `chain` is the audit's view of the handoff: a direct grant has an empty chain; a grant from
A to C carries `[A]`; a grant from C to D carries `[A, C]`.

## 2. The rules

| rule | how |
|---|---|
| **no widening** | the delegated capability must be covered by one of A's grants (`grants::capability_matches`), and every requested root must lie under that grant's roots (a request naming no root inherits A's roots — never "any"). A capability A does not hold is `E_GRANT_DENIED` "holds no grant"; a root outside is `E_GRANT_DENIED` "would widen". |
| **the lease** | the materialized grant carries `expires = now + ttl` (`--ttl`, 1 s … 7 days, capped); `evaluate` skips an expired grant, so the expiry revokes the chain with no sweep. |
| **revocation at once** | `REVOKE` marks the delegation revoked AND removes the materialized grant from the delegate's grant file in the same call; the next request is refused. Revocation of an ancestor cascades (`parent`), so a chain collapses as one. Only the delegator (`from`) or the delegate (`to`) may revoke. |
| **every hop audited** | a `DELEGATE` records a `DELEGATE` audit record (capability `srv.share`, path `srv/<name>-><to>`, chain of the delegator); a `REVOKE` records one; a delegated call's audit record carries `chain` (comma-joined) of the grant that decided, committed in the record hash. |
| **the delegator holds the capability** | the delegator's own grant is evaluated for the delegated capability and roots before anything is written. |

## 3. The audit chain field

`AuditRecord.chain: String` (serde default empty, `skip_serializing_if` empty). `record_hash`
includes `("chain", …)` **only when the chain is non-empty**, so a log written before T212 (no
chain key) still verifies byte for byte; a log with chain records verifies and tampering with a
chain breaks it (unit `the_audit_chain_verifies_with_and_without_a_delegation_chain`).
`grants::evaluate_with_chain` returns the chain of the deciding grant; `Inner::gate` and the
`SESSION_OPEN` cwd evaluation audit through `audit_decision_chain`.

## 4. The ops and the surface

| op | fields | capability | does |
|---|---|---|---|
| `DELEGATE` | `srv`, `to` (node id), `capability`, `roots` (list), `ttl` (s) | `srv.share` | `grants::delegate` → the delegation JSON (state `active`) or `E_GRANT_DENIED` / `E_INVALID` / `E_NOT_FOUND` (unknown srv entry, `d-…` unknown) |
| `REVOKE` | `id` | `srv.share` | `grants::revoke` → `{revoked: n, delegations: […]}` (the cascade included) |
| `DELEGATIONS` | — | `srv.read` | `{count, delegations: [{…, state: active\|revoked\|expired}]}` |

All three are in `protocol::OPS` and `protocol::IMPLEMENTED`; `protocol::SRV_SHARE = "srv.share"`;
`capability_for` routes them (`DELEGATE`/`REVOKE` → `srv.share`, `DELEGATIONS` → `srv.read`).

CLI (engine verb `crates/codex-daemon/src/verbs/srv.rs`):

```
codex srv share <name> --to <peer> --node <node> [--scope <capability>] [--root <dir>…] [--ttl <s>] [--json]
codex srv revoke <id> --node <node> [--json]
codex srv grants --node <node> [--json]
```

`--to` is resolved to the delegate's node id through the caller's alias table (the peer must be
bound); `--scope` defaults to the entry's first grant (`srv::find(name).grants[0]`, e.g. `cpu`
→ `cpu.run`); the node that holds the entry is `--node <alias>`.

## 5. Acceptance (ORD-208)

| # | criterion | evidence |
|---|---|---|
| 1 | the delegate works while the lease holds | `handoff.rs::a_handed_off_handle_works_while_the_lease_holds_…` (carol runs `codex cpu a -- /bin/echo` after bob's share; transcript contains the text, exit 0) |
| 2 | revocation ends it | the same test: `codex srv revoke <id>` → carol's next call is `E_GRANT_DENIED`; the chain list shows `revoked` |
| 3 | scope widening is refused | `scope_widening_is_refused_and_a_narrower_scope_only_grants_that` (`--root /` → `E_GRANT_DENIED … widen`; `--scope share.write` → `holds no grant`; a narrower `--scope srv.read` lets carol list chains but not run a session) |
| 4 | the audit records the chain | the first test reads alice's `net audit --json`: carol's `SESSION_OPEN` record has `decision: allow`, `chain: <bob>`; the `DELEGATE` record carries the delegator's own hop |
| 5 | the lease expiry revokes the chain | `the_lease_expiry_revokes_the_chain` (`--ttl 1`: run ok, sleep 2.3 s, refused `E_GRANT_DENIED`, state `expired`) |
| 6 | unit: narrowing, chain growth, cascade, typed errors, audit hash | `codex-netnode/src/grants.rs` `handoff_tests` (4 tests) |
| 7 | fmt/clippy/tests green, exit doc, D0357, ACK/RESULT, commit + push | `tests/HANDOFF-EXIT.md` |

## 6. Scope notes and carried

- Touched beyond the order's list (necessary): `crates/codex-daemon/src/verbs/{srv.rs,net.rs}`
  (the `srv share|revoke|grants` verbs, and the `Grant` literal gains `via: None, chain: []`),
  `crates/codex-cli/src/help.rs` (the three help rows + the `srv` domain verbs), the exit docs.
- **Carried**: a delegation is evaluated on the node that holds the grant (there is no forwarded
  call through the delegator: C calls B directly with the handed grant, and the chain is audit
  metadata, not a runtime hop); `srv.share` itself is not confined by roots (a delegator may hand
  any capability it holds); `DELEGATE` for an srv entry does not check that the capability is
  that entry's own grant (any capability A holds can be handed through any entry's name); the
  delegation store has no cap on depth or count; a revocation by the delegate does not cascade
  upward (only downward).
