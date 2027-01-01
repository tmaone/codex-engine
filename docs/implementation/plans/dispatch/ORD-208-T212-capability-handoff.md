# ORD-208 — T212: U5 — capability handoff (a scoped srv handle to a third peer)

status: queued · milestone: M10.6 · refs: 2-R102 §3.3 (Cap'n Proto 3PH / OCapN ideas), ORD-204 (`srv`), grants/leases

**Goal**
1. **Delegation**: a peer A holding a grant on B's `srv/<name>` can hand a **scoped, revocable,
   lease-bound** handle to a third peer C (a grant chain A → C with the scope reduced); C calls
   B through the delegate, the audit shows the chain.
2. **CLI**: `codex srv share <name> --to <peer> --scope <…> --ttl <s>`, `codex srv revoke <id>`,
   `codex srv grants` (list the chains).
3. **Safety**: revocation takes effect at once; a delegate cannot widen the scope; every hop is
   audited; a lease expiry revokes the chain.
4. Docs: `docs/implementation/plans/HANDOFF-RESULTS.md`, record `D0357`, `tests/HANDOFF-EXIT.md`.

**Scope**: `crates/codex-netnode/src/{grants.rs,server.rs,client.rs,protocol.rs}`,
`crates/codex-cli/src/**`, `crates/codex-client/**`, `crates/codex-cli/tests/**`, docs above.

**Acceptance**: the delegate works while the lease holds; revocation ends it; scope widening is
refused; the audit records the chain; fmt/clippy/tests green; exit doc; record D0357; ACK/RESULT;
commit + push `main`.

## ACK

Executor: development session (sequential, `main`), 2027-01-01. Goal: capability handoff — a peer A
holding a grant on B's `srv/<name>` hands a scoped, revocable, lease-bound handle to a third peer C
(a grant chain A → C with the scope reduced); C calls B through the delegate and the audit shows
the chain; CLI `codex srv share <name> --to <peer> --scope <…> --ttl <s>`, `codex srv revoke <id>`,
`codex srv grants`; revocation at once, no widening, every hop audited, lease expiry revokes.
Docs `HANDOFF-RESULTS.md`, D0357, `tests/HANDOFF-EXIT.md`. Out of scope: `data/`, secrets, the GPU
job, other orders' files.

## RESULT

Delivered; D357; results `docs/implementation/plans/HANDOFF-RESULTS.md`; exit `tests/HANDOFF-EXIT.md`.

1. **Delegation** (`crates/codex-netnode/src/grants.rs`): a delegation (`d-<8 hex>`) materialises
   a `Grant` for the delegate with `via`, `chain` and `expires = now + ttl`, and records the
   delegation in `net/delegations.json` (srv, capability, roots, from, to, chain, parent, lease,
   revoked). Evaluation is the ordinary `grants::evaluate`; the lease expiry is the grant's
   `expires`.
2. **Scope**: the delegated capability must be covered by one of A's grants and every named root
   must lie under that grant's roots (no root named = A's roots, never "any"); widening and
   not-held capabilities are `E_GRANT_DENIED`.
3. **Revocation**: `REVOKE` marks the delegation revoked and removes the delegate's grant in one
   call; descendants (`parent`) cascade; only the delegator or the delegate may revoke; a second
   revoke is a 0-revoked no-op.
4. **Audit**: `AuditRecord.chain` carries the chain of the deciding grant (from
   `evaluate_with_chain` via `Inner::gate` and the session cwd check), committed to the record
   hash only when non-empty so pre-T212 logs still verify; `DELEGATE`/`REVOKE` audit under
   `srv.share`.
5. **Ops and CLI**: `DELEGATE`, `REVOKE`, `DELEGATIONS` (protocol `OPS`/`IMPLEMENTED`, capability
   `srv.share`/`srv.read`); `codex srv share <name> --to <peer> --node <node> [--scope] [--root]
   [--ttl]`, `codex srv revoke <id> --node <node>`, `codex srv grants --node <node>`.
6. **Carried**: the chain is audit metadata, not a runtime hop (C calls B directly with the
   materialized grant); `srv.share` is not root-confined; the entry's own grant is not checked
   against the handed capability; no depth/count cap; a delegate's revocation does not cascade
   upward.
7. **Gates**: fmt clean (exit 0); clippy clean (exit 0); `cargo test --workspace --no-fail-fast` 250 rows, 1497 passed, 0 failed, 3 ignored;
   `python3 tools/docs/build.py` 933 records, 1 unknown id (pre-existing Q01). The T212 commit is on `main`; push pending if the
   session's remote-write guard blocks it.
