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

## RESULT
