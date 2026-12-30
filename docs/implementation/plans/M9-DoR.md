# M9.0 — The codex network: Definition of Ready (outline; ordered when its dependencies land)

**Milestone:** M9.0 (v0.13, Annex D, Ring 4) · **Weeks:** 6 (estimate) · **Closes:** SR-14 (§37);
the network rows of §37.0–37.8 · **Depends on:** M1 write gate, M1.5 language (`Host` seam), M2
recall, M4 grants/audit/tokens, M5 `pkg`, M7.0 service attachment, M7.5 `dev`/`container`, M8.5
contract/envelope. **Record:** `SR-14`; dossier `docs/design/research/2-R96-codex-network.md`.

## 1. Outcome

Two or more hosts (macOS + Linux) run codex daemons that form a **codex network**: paired by
short code or QR, with **no coordinator required** (the roster is a signed CRDT event log; the
coordinator is a role that can be absent), and each node's namespace is addressable as
`node.<alias>.<domain>…` the moment it joins. Operations cross the wire through the same verbs as
local ones — a read, a write through the remote gate, a dispatch, a share sync — under per-peer
**grants**, per-user execution on the remote, audit on both sides, and tokens. Transport is
**iroh** (primary) and **libp2p** (federation across NATs), behind one typed op protocol.
Federation now: two networks peer via signed peering records. Shares are content-addressed blobs
with a manifest and a policy record in the graph (no second daemon). Optional mounts: fuse3 on
Linux, FSKit primary + FUSE-T fallback on macOS — no kext.

## 2. Decisions already fixed by SR-14 (§37)

D1 roster-as-CRDT + roles + invite policy + remove-wins rule; D2 transports iroh + libp2p, one op
protocol with fid-like handles; D3 federation via signed peering records; D4 `node` root domain +
auto-mount (`node.<alias>.<domain>…`, canonical `node.<fingerprint>.<domain>…`); D5 capability
catalog derived from the domain table; D6 per-peer grants (§19.2 style), per-user execution,
session tokens, async `E_NEEDS_CONFIRM`, both-sides audit, quotas; D7 dispatch on the remote host,
namespace overlays later, model capability = routing + streaming; D8 shares = namespace + manifest
+ policy in the graph, blake3 blobs with block lists, Syncthing semantics adopted, extension fields
on the record; D9 remote FS: address layer primary, fuse3/FSKit/FUSE-T, no kext. Crates: `codex-net`
(roster, pairing, transports, dispatch) and `codex-share` (manifests, blobs, modes) — §29.1.

## 3. Task outline (ids assigned at ordering; kanban `codex-engine`)

| # | scope |
|---|---|
| N1 | `codex-net` core: node identity (Ed25519, Keychain/keyring, 0600 fallback), roster event log (add/remove/role/peer) as a CRDT, gossip + anti-entropy, invite policy, conflict rule; the op protocol types (HELLO, ATTACH, GET/TREE/PLAN/COMMIT/ROLLBACK/EVAL/DISPATCH/SUBSCRIBE/BLOB/JOB, ERROR); signed peering record |
| N2 | transport backends: iroh (QUIC, dial-by-key, relay, mDNS + pkarr) and libp2p (Noise/TLS, yamux/QUIC, AutoNAT, circuit relay v2, DCUtR, rendezvous); session tokens; handles; `E_UNAVAILABLE`/`E_TIMEOUT` handling |
| N3 | pairing + CLI: `codex net init|join|invite|list|revoke|leave|reauth|status`; QR, short-code PAKE (SPAKE2), invite link, auth key, introducer, LAN auto-discovery + approval, federation peering |
| N4 | the `node` domain: `node.<alias>.…` + canonical fingerprint, auto-mount in `codex-graph`, local alias table, `codex net unmount|alias`; `get/tree/set/rollback/run` routed to the remote through the `Host` seam; remote gate error mapping (`E_NOT_FOUND`, `E_UNAVAILABLE`, `E_GRANT_DENIED`, `E_NEEDS_CONFIRM`) |
| N5 | capability catalog + grants: descriptors derived from the domain table, `codex net caps [--json]`, `~/.config/codex/net/peers/<node>.toml` grants, per-user execution, session tokens (+ attenuation later), async approval, audit both sides with roster epoch, quotas |
| N6 | dispatch: `codex dispatch <peer> <script|expr>` (remote eval with remote namespace), `node.<alias>.*` references inside local scripts, jobs (`node.<alias>.jobs.<id>`), model capability stub (routing + streaming) |
| N7 | `codex-share`: share record in the graph (`share.<name>.*`), blake3 streaming blobs + block lists, modes `sync`/`upstream`/`downstream`/`read`, visibility `private`/`shared-with`/`common`, conflict copies, versioning, ignore patterns, encrypted untrusted shares; **spike first** (iroh-docs-as-is vs our manifest on iroh-blobs) and record the decision |
| N8 | federation: peering CLI (`codex net peer`), capability exposure per direction, libp2p path end-to-end, two-network test (2 + 2 nodes) |
| N9 | optional mounts: `fuser`/fuse3 on Linux; FSKit primary + FUSE-T fallback on macOS (no kext); read-only 9P export optional |
| N10 | exit doc + benches: `tests/M9-EXIT.md` (the Annex D criterion rows), `benches/M9.md` (pair+join time, remote read/write RTT, dispatch latency, share sync throughput, conflict copy) |

## 4. Exit criteria (Annex D M9.0, binary)

1. A macOS + Linux pair forms a network by short code **with no coordinator required**, and the
   network keeps working when the coordinator is offline (roster replicated; joins by any member
   under `member` policy; revocation propagates).
2. `node.<alias>.config` read and **write through the remote gate** — comments intact, epoch in
   the remote state dir, audit on both sides, refusal `E_GRANT_DENIED`, unknown node `E_UNAVAILABLE`.
3. A dispatch edits the remote fish PATH (`codex dispatch titan …` / a local script addressing
   `node.titan.…`).
4. A share syncs two nodes: delta transfer, a conflict copy (`name.conflict-<node>-<epoch>`), and
   a planted secret masked (`••••••`) and absent from the remote index.
5. Two federated networks exchange one capability over the **libp2p** backend (peering record
   signed on both sides; cross-network grant).
6. P8 across the wire: no secret value in any card/text/blob preview crossing the network.
7. `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
   `cargo test --workspace` green; `tests/M9-EXIT.md`; no kext; no `unsafe` without justification.

## 5. Out of scope (M9.0)

VPN/L3 routing, HA/cluster scheduling, POSIX coherence, public DHT/swarm, weight distribution,
namespace overlays (later refinement), MLS/attenuable tokens (open points of §37.8).

## 6. Risks

- Two transports = two NAT stories; iroh first, libp2p behind a feature flag, measured.
- iroh-docs is pre-1.0 — the N7 spike decides; our manifest layer keeps the dependency swappable.
- Keychain/keyring access differs per OS (macOS Keychain vs Linux Secret Service/keyring/TPM) —
  fallback file path 0600 recorded.
- macOS Local Network privacy prompt on mDNS; FSKit lower throughput than kext (address layer is
  the fast path).
