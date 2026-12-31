---
id: "D330"
type: "dec"
title: "T187 (ORD-183) M9.1 part A — partial: libp2p traversal composed (identify, AutoNAT v2, circuit relay v2, DCUtR, rendezvous), non-local multiaddrs accepted, node key in the credential store with a one-step recorded migration and typed E_KEYRING_LOCKED; the iroh relayed path, roster gossip without net sync and remote node.<alias>.graph.* are carried"
status: "agreed"
defined_in: "37 the codex network; 19.2 grants; 7.5 the node root"
reason: "ORD-183 (T187); M9-DoR N2/N3/N4/N9"
refs: ["7.5", "19.2", "37"]
---

M9.1 part A delivered in part; `tests/M9.1-A-EXIT.md`; `docs/implementation/plans/M9.1-A-RESULTS.md`.

- **Traversal.** The libp2p swarm is a composed `NetworkBehaviour`: codex stream + identify +
  AutoNAT v2 client + circuit relay v2 client + DCUtR + rendezvous client. `bind(key, false)`
  listens on `127.0.0.1` and `0.0.0.0`; the ticket prefers loopback. Non-local multiaddrs are
  accepted by `parse_ticket` and dialling. Two-network (N9) peering is not yet tested.
- **Node key.** The platform credential store is primary; the 0600 `net/node.key` is the
  fallback. An existing file key is migrated in one recorded step (`net/node.key.migrated.json`),
  the file removed. A locked store yields `E_KEYRING_LOCKED`; the file-seam `.locked` marker
  simulates it in tests.
- **Carried:** (1) iroh relayed/discovered path exercised offline (local `iroh-relay` server +
  `RelayMode::Custom`); (3) roster anti-entropy over HELLO/connect without `net sync`;
  (6) remote `node.<alias>.graph.get/tree` with `E_GRANT_DENIED` and remote error mapping.
- The composed-behaviour derive needs `#![allow(unreachable_code)]` in one module (generated
  arm read as unreachable by rustc).

## Continuation (same day): the carried three landed — all six items PASS

- **iroh relayed path.** `bind_relay_only` / `bind_with_relay` with `RelayMode::Custom` and
  `clear_ip_transports`; the local relay in tests is `iroh::test_utils::run_relay_server`
  (feature `relay-test-tls` enables `iroh/test-utils` for this crate's tests only; no
  internet); selected path asserted relay
  (`Some(true)`) when only the relay exists and direct (`Some(false)`) when a direct address is
  present; `Shared::dial` timeout maps to `E_UNAVAILABLE`/`E_TIMEOUT` (`protocol::E_TIMEOUT`
  added). Custom-relay modes skip relay certificate verification (the local test relay is
  self-signed).
- **roster anti-entropy.** The roster events travel in the `HELLO` reply; `NodeClient::connect`
  captures them and `absorb_roster(state_dir)` merges them at every connect site — no `net sync`
  needed; an offline peer converges on reconnect. Only events of the node's own network are
  merged (a federated peer's roster never pollutes the log). `m90a` now sees `net sync` report
  `added: 0` on catch-up because the connect absorbed the event first.
- **remote graph.** `GET`/`TREE` with `domain: "graph"` serve the node's own host graph
  (`Graph::host()` roots `env`/`fs`/`bin`) under `graph.read` (gate + peering `expose` +
  client `federation_ask`), default deny; the backend resolves
  `node.<alias>.graph.get`/`tree` and maps remote errors; caps/config unchanged. The wider host
  resolvers (machine/models/dev) are not mounted server-side yet — carried.
- **N9**: the 2 + 2 two-network peering test is `m90d_federation.rs` (two local networks).

