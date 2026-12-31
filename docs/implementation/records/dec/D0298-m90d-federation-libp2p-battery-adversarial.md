---
id: "D298"
type: "dec"
title: "M9.0-D (ORD-160, T164): federation via signed peering records in the roster (Op::Peering {network, node, expose, ask} / Op::PeeringRevoke folded into RosterState.peerings with the record CID and epoch; `codex net peer add|list|revoke`, coordinator-only), per-direction capability exposure enforced on the asking side (backend ask check) and the serving side (server federated dispatch when the HELLO network differs and the node is not a member), every foreign request audited with the peering record id and roster epoch (AuditRecord.peering in the hash chain); libp2p 0.57.1 transport (TCP+Noise+yamux, libp2p-stream /codex/1, ticket libp2p:<multiaddr>, direct loopback only — relay/DCUtR/AutoNAT/rendezvous carried); the M9.0 acceptance battery (tests/M9.0-EXIT.md) and a bounded seeded adversarial/fuzz sweep (DRISL decoder incl. new MAX_DEPTH=128 guard, frame decoder, share manifest/blob tamper, roster signature/equivocation/epoch, grant parser)"
status: "agreed"
defined_in: "Annex D"
reason: "M9.0 part D closing the milestone (ORD-160, T164)"
refs: ["37.2", "37.6", "37.9", "19.6"]
---

ORD-160 delivered 2026-12-30; 1021 tests; `tests/M9.0-EXIT.md`.

- Federation records are roster events (DRISL, CID-addressed); the folded `RosterState.peerings`
  carries network, node, expose, ask, record CID and epoch. `codex net peer add|list|revoke`
  (coordinator only); the old alias bind is `codex net peer bind`.
- Exposure is per direction: `ask` gates the dialing side before the op is sent; `expose` gates
  the serving side after HELLO. Only config read/write/tree/stat, caps and hello are served across
  a peering; every other op is denied and audited.
- libp2p 0.57.1 + libp2p-stream 0.5.0-alpha behind `Transport`/`Listener`; the swarm behaviour is
  the stream behaviour itself (no derive in-tree, clippy clean under -D warnings). Direct
  loopback multiaddr dialing only; AutoNAT/relay v2/DCUtR/rendezvous carried.
- Adversarial sweep: DRISL decoder gained a depth limit (MAX_DEPTH = 128) so deep nesting is a
  typed error; `Log::insert` refuses equivocation (same author+seq, different body);
  `manifest_entries` drops entries without a path; the grant file parser and evaluate() paths are
  fuzzed. No over-quota mechanism exists yet (M3.5 model serving) — recorded as carried.
