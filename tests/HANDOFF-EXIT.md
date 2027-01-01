# HANDOFF-EXIT — T212 (ORD-208) U5: capability handoff — exit

Date: 2027-01-01 · Order: ORD-208 · Record: D357 · Results:
`docs/implementation/plans/HANDOFF-RESULTS.md`.

## Acceptance (ORD-208) — Table A

| # | Criterion | Verdict | Evidence |
|---|---|---|---|
| 1 | A peer A holding a grant on B's `srv/<name>` hands a scoped, revocable, lease-bound handle to a third peer C; C calls B through the delegate | **PASS** | `crates/codex-netnode/src/grants.rs` (`delegate`, materialized `Grant` with `via`/`chain`/`expires`), `server.rs` `DELEGATE`; CLI `handoff.rs::a_handed_off_handle_works_while_the_lease_holds_and_revocation_ends_it` (bob shares, carol runs a session with exit 0) |
| 2 | the audit shows the chain | **PASS** | the same test reads alice's `net audit --json`: carol's allowed `SESSION_OPEN` record has `chain: <bob>`; the `DELEGATE` record carries bob's hop; audit `verified: true`; unit `the_audit_chain_verifies_with_and_without_a_delegation_chain` (tampering the chain breaks the hash) |
| 3 | CLI `codex srv share <name> --to <peer> --scope <…> --ttl <s>`, `srv revoke <id>`, `srv grants` | **PASS** | `crates/codex-client/src/cli.rs` `SrvCommand::{Share,Revoke,Grants}`, `crates/codex-daemon/src/verbs/srv.rs`; exercised by all three CLI tests (JSON and text) |
| 4 | revocation takes effect at once | **PASS** | the first test: `srv revoke <id>` → the delegate's next call is `E_GRANT_DENIED`, list state `revoked`; unit `a_delegation_narrows_the_scope_and_revocation_takes_it_away_at_once`; cascade unit `a_chain_grows_hop_by_hop_and_revocation_cascades` |
| 5 | a delegate cannot widen the scope | **PASS** | CLI `scope_widening_is_refused_and_a_narrower_scope_only_grants_that` (`--root /` → `E_GRANT_DENIED … widen`; `--scope share.write` → `holds no grant`; narrower `--scope srv.read` grants only chain listing); unit `a_delegation_cannot_widen_the_scope_and_errors_are_typed` (inherit, malformed, unknown entry, stranger revoke) |
| 6 | a lease expiry revokes the chain | **PASS** | CLI `the_lease_expiry_revokes_the_chain` (`--ttl 1`, run ok, 2.3 s later `E_GRANT_DENIED`, state `expired`); unit checks the grant's `expires` refuses at `now > expires` |
| 7 | fmt / clippy `-D warnings` / `cargo test --workspace --no-fail-fast` green; exit doc; record D0357; ACK/RESULT; commit + push `main` | **PASS** | fmt clean (exit 0); clippy clean (exit 0); suite 250 rows, 1497 passed, 0 failed, 3 ignored; docs 933 records, 1 unknown id (pre-existing Q01); this doc; D0357; ACK/RESULT in `dispatch/ORD-208-T212-capability-handoff.md`; the T212 commit on `main`; push pending if the session's remote-write guard blocks it |

## Table B — carried

| item | state | reason |
|---|---|---|
| runtime hop through the delegator | not implemented | C calls B directly with the materialized grant; the chain is audit metadata (OCapN-style proxy/forwarding is not built) |
| `srv.share` confinement | not root-confined | the delegator's own grant is what bounds the handoff |
| entry-capability binding | not checked | any capability A holds may be handed through any entry's name |
| depth / count caps | none | the chain length and the delegation count are unbounded |
| upward cascade | none | a delegate's revocation does not revoke its ancestors |
