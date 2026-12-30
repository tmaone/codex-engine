# ORD-160 — T164: M9.0-D — libp2p federation, the M9.0 acceptance battery, adversarial sweep

status: queued · milestone: M9.0 part D (completing M9.0) · refs: Annex D M9.0 row (acceptance
battery); SR-14, SR-15 (§37.2 federation; §37.6 shares; §37.9 workspace sets); `M9-DoR.md`
N9 (federation), N10; follows ORD-156 (A), ORD-157 (B), ORD-159 (C); deliverable
`tests/M9.0-EXIT.md`

## Goal (part D — closes M9.0)
**libp2p federation**: signed peering records (`codex net peer …`), capability exposure per
direction, the libp2p path end-to-end (Noise/TLS, yamux/QUIC, AutoNAT, circuit relay v2,
DCUtR, rendezvous) so **two federated networks exchange one capability**; then the **full Annex
D M9.0 acceptance battery** in one place and an adversarial/fuzz sweep of the wire and the
grants.

## Scope (allowed paths)
`crates/codex-netnode/**` (federation, libp2p transport), `crates/codex-cli/src/{net_cmd.rs,
cli.rs, main.rs}` (`codex net peer add|list|revoke`), `crates/codex-cli/tests/*`, `tests/M9.0-EXIT.md`
(new), `README.md`, this order, `plans/NEXT-STEPS.md`. No `unsafe` except argued FFI; no
`unwrap`/`expect` in library code; no literal secret-shaped strings; tests loopback or the
local VM when available; no public swarm/DHT/indexer (explicit peering only).

## What to build

### 1. Federation (N9)
- `codex net peer add <network-id> <node-id> [--grant …]` — a **signed peering record**
  (DRISL, CID-addressed) in the roster; `codex net peer list|revoke`.
- Per-direction capability exposure: a peering record names which capabilities of network A a
  node of network B may ask for (and vice versa); nothing else is reachable; every foreign
  request is audited on both sides with the roster epoch and the peering record id.
- libp2p transport (`libp2p` crate: Noise or TLS, yamux or QUIC, AutoNAT, circuit relay v2,
  DCUtR, rendezvous) behind the same `Transport` trait; iroh stays primary for own-network
  traffic, libp2p is the federation path (and a fallback).
- Test: **2 + 2 nodes** (two tiny networks on loopback), one peering record, exchange one
  capability over the libp2p path; refuse an unpeered capability (`E_GRANT_DENIED`).

### 2. The M9.0 acceptance battery (one file)
A single acceptance test/doc that walks every Annex D M9.0 criterion with its evidence:
1. macOS + Linux pair forms a network by short code, no coordinator required, keeps working
   with the coordinator offline (A — loopback/iroh; Linux via the VM when reachable, else
   recorded);
2. `node.<alias>.config` read/write through the remote gate, audit both sides, refusal
   `E_GRANT_DENIED` (A);
3. a dispatch edits the remote fish PATH (B);
4. a bundle (dataset/tree) reaches a remote and runs there (B);
5. a share syncs two nodes with a conflict copy and a masked secret (B);
6. a laptop's workspace set lives on a server mirror and a fresh host joins and `codex home
   attach` restores the same paths verified (C);
7. a bound remote model (`models.coding.default = node.<alias>.models.coding`) answers a
   request over the network with audit on both sides (B);
8. two federated networks exchange one capability over the libp2p backend (D).

### 3. Adversarial / fuzz sweep
- Fuzz targets (cargo-fuzz or a bounded seeded fuzzer run in tests): DRISL decoder (non-canonical
  maps, indefinite lengths, floats/tags, deep nesting), op-protocol frame decoder, share
  manifest parser, roster event verification (bad signatures, duplicate CIDs, epoch rollback),
  grant file parser.
- Adversarial tests: replay of an old roster epoch, a forged op from a non-member, a grant-less
  read, an over-quota request, a blob whose block hash does not match the root.
- Every abuse path returns a typed error (never a panic); audit records the refusal.

## Acceptance (part D — closes M9.0)
1. the 8-row battery above passes (VM-dependent rows record path/taken-or-skipped with reason);
2. two federated networks exchange one capability over libp2p; unpeered refused;
3. fuzz/adversarial suite runs in `cargo test --workspace` within a bounded time and all
   malformed inputs are typed errors;
4. `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
   `cargo test --workspace --no-fail-fast` green (prior suite unchanged); `tests/M9.0-EXIT.md`;
   `## ACK` / `## RESULT`; commit + push `main`; INDEX row M9.0 → done.

Executor: **development** session (sequential, `main`); persona per `AGENTS.md`.

## ACK
