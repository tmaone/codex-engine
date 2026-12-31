# ORD-183 — T187: M9.1 part A — the network across hosts (iroh relayed path, libp2p federation, roster gossip, the node's domains)

status: queued · milestone: M9.1 (the codex network, remainder of M9.0 A–D) · refs: `M9-DoR.md` N2/N3/N4/N9; `M9.0-A/C/D-RESULTS.md` carried; §37 (the codex network), §19.2 (grants), §7.5 (`node` root)

CLI paths: from ORD-171 the CLI is domains + surfaces — use the new paths in all new code,
help text and tests (`codex graph …`, `codex act …`, `codex machine …`, `codex config …`,
`codex net …`, `codex daemon …`, `codex trust …`; surfaces `i/e/s/j/m`). Old spellings survive
only as hidden compatibility aliases and must not appear in new text.

## Goal

Make the network work between hosts, not only on loopback:

1. **The iroh relayed/discovered path** (carried from M9.0-C follow-up: "direct loopback only in
   the test, relay off"): the iroh transport uses the relay and discovery (mDNS + pkarr/DNS
   address hints) when a direct path is not available; `codex net join <ticket|addr>` succeeds
   between two daemons on the LAN (two processes on one host is the test stand-in), a session
   flows over the relayed path, and the direct path is preferred when it works. A failed dial is
   `E_UNAVAILABLE`/`E_TIMEOUT`, never a hang.
2. **libp2p federation end-to-end** (carried from M9.0-D: "AutoNAT, circuit relay v2, DCUtR,
   rendezvous carried — dials direct loopback multiaddrs only; non-local bind refuses"): enable
   AutoNAT, circuit relay v2, DCUtR and rendezvous; non-local multiaddrs accepted; a
   two-network test (2 + 2 nodes) peers the networks through the `net peer` record and a
   cross-network request is served (N9). Where a capability cannot be exercised offline, the test
   uses two local nodes with the traversal code paths enabled and says so.
3. **Roster propagation without `net sync`** (carried from M9.0-C): roster changes (add/remove/
   role) reach peers over gossip/anti-entropy without an explicit `net sync`; a peer that was
   offline converges on reconnect.
4. **`net remove` / `net reauth`** (carried from M9.0-A: "verbs not exposed yet (rules in place)"):
   both verbs exposed with the existing rules (a `remove` wins against a concurrent `add`;
   re-adding needs a fresh invite and a fresh key), audit-recorded.
5. **Node key in the platform store** (carried from M9.0-A: "0600 file only"): the node key is
   stored in the Keychain (macOS `security`) / the keyring seam on Linux when available, with the
   `<state>/net/node.key` 0600 file as the fallback; `E_KEYRING_LOCKED` is a typed error, not a
   crash; migration from an existing file key is one recorded step.
6. **`node.<alias>` serves the node's domains** (carried from M9.0-A: "caps and config only"):
   the domains the node exposes per its grant resolve remotely — `node.<alias>.graph.get/tree`,
   `set`/`rollback`/`run` through the `Host` seam (N4) with remote error mapping, default deny.
   A domain not in the grant is `E_GRANT_DENIED`.

## Scope (allowed paths)

`crates/codex-netnode/**`, `crates/codex-secrets/**` (keyring seam), `crates/codex-graph/**` (the
`node` resolver), `crates/codex-cli/src/{net_cmd.rs, …}`, `crates/codex-cli/tests/**`,
`docs/implementation/plans/M9.1-A-RESULTS.md`, record `D0330`, `tests/M9.1-A-EXIT.md`,
`docs/implementation/plans/NEXT-STEPS.md`.

## Acceptance

1. Two daemons (two processes, temp homes) join over iroh with relay enabled; a request flows
   over the session; the relayed path is exercised and the direct path preferred; a bad ticket is
   `E_UNAVAILABLE`/`E_TIMEOUT`.
2. The libp2p federation path accepts a non-local multiaddr, the traversal components are
   enabled, and the two-network peering test passes (cross-network request served).
3. A roster change on one node is visible on a peer without `net sync`; an offline peer
   converges on reconnect.
4. `codex net remove <node>` and `codex net reauth <node>` work with the rules (remove wins;
   re-add needs a fresh invite and key) and are audit-recorded.
5. With the platform store available the node key is stored there (test via the keyring seam);
   the 0600 file remains the fallback; `E_KEYRING_LOCKED` typed.
6. `node.<alias>.graph.get` / `tree` resolve for a granted domain; an ungranted domain is
   `E_GRANT_DENIED`; remote errors map to the local envelope.
7. `cargo fmt --check`, `clippy --workspace --all-targets -- -D warnings`, `cargo test
   --workspace --no-fail-fast` green; exit doc; record D0330; `## ACK` / `## RESULT`; commit +
   push `main`.

Executor: **development** session (sequential, `main`); persona per `AGENTS.md`.

## ACK

ACK — ORD-183 (T187) taken: `crates/codex-netnode/**`, `crates/codex-secrets/**`,
`crates/codex-cli/tests/**`; `plans/M9.1-A-RESULTS.md`; record D330; `tests/M9.1-A-EXIT.md`.

## RESULT

Partial, recorded honestly (D330; `tests/M9.1-A-EXIT.md`; `docs/implementation/plans/M9.1-A-RESULTS.md`).

- **Landed:** libp2p swarm composed with identify, AutoNAT v2 client, circuit relay v2 client,
  DCUtR and rendezvous; non-local multiaddrs accepted; LAN bind with loopback-preferred ticket
  (`tests/traversal.rs`). Node key in the credential store: one-step recorded migration from the
  0600 file (`net/node.key.migrated.json`), typed `E_KEYRING_LOCKED`, file fallback
  (`tests/m91a.rs`, 2 tests). `net remove`/`reauth` verified (m90c).
- **Carried:** (1) iroh relayed path exercised offline; (2) two-network N9 peering; (3) roster
  anti-entropy without `net sync`; (6) remote `node.<alias>.graph.get/tree` with
  `E_GRANT_DENIED`.
- `cargo fmt --all -- --check` clean; clippy workspace `-D warnings` clean; tests **1253 passed,
  0 failed** (1250 + 3).

### Continuation (same day) — RESULT

All six acceptance items now PASS (`tests/M9.1-A-EXIT.md`; `M9.1-A-RESULTS.md`; D330 updated).

- **1** iroh relayed path offline: local relay (`iroh::test_utils::run_relay_server`), custom
  `RelayMode::Custom`, `clear_ip_transports`; session flows relayed (selected path relay),
  direct preferred with a direct address (selected path direct); dead ticket
  `E_UNAVAILABLE`/`E_TIMEOUT`; `tests/relay.rs` (2 tests).
- **2** libp2p traversal (prior pass) + N9 2 + 2 two-network peering verified
  (`tests/m90d_federation.rs`, two local networks).
- **3** roster events in the HELLO reply, merged on `connect()` (`absorb_roster`) at every
  connect site — no `net sync`; `m91a.rs::a_roster_change_reaches_a_peer_on_its_next_request_without_net_sync`.
- **6** `node.<alias>.graph.get`/`tree` over `GET`/`TREE` with `domain: "graph"` under
  `graph.read` (rule gate, peering expose, client federation_ask), default deny, remote errors
  mapped; `m91a.rs::a_remote_node_serves_its_host_graph_under_a_grant_and_denies_an_ungranted_domain`.
- **4, 5** unchanged from the first pass (verified).
- fmt clean; clippy workspace `-D warnings` clean; `cargo test --workspace --no-fail-fast`
  **1257 passed, 0 failed**; commit on `main`, not pushed. Carried onward: the wider host
  resolvers (machine/models/dev) are not mounted server-side for `node.<alias>.graph.*`.

