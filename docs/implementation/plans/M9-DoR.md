# M9.0 — The codex network: Definition of Ready (outline; ordered when its dependencies land)

**Milestone:** M9.0 (v0.13, Annex D, Ring 4) · **Weeks:** 7.5 (estimate) · **Closes:** SR-14, SR-15
(§37.0–37.9); the network rows of §37 · **Depends on:** M1 write gate, M1.5 language (`Host` seam),
M2 recall, M4 grants/audit/tokens, M5 `pkg`, M7.0 service attachment, M7.5 `dev`/`container`, M8.5
contract/envelope. **Records:** `SR-14`, `SR-15`; dossiers `2-R96`, `2-R97`.

## 1. Outcome

Two or more hosts (macOS + Linux) run codex daemons that form a **codex network**: paired by
short code or QR, with **no coordinator required** (the roster is a signed CRDT event log; the
coordinator is a role that can be absent), and each node's namespace is addressable as
`node.<alias>.<domain>…` the moment it joins. Operations cross the wire through the same verbs as
local ones — a read, a write through the remote gate, a dispatch, a share sync — under per-peer
**grants**, per-user execution on the remote, audit on both sides, and tokens. Transport is
**iroh** (primary) and **libp2p** (federation across NATs), behind one typed op protocol whose
structured payloads are **DRISL** (deterministic CBOR, codex CIDs with a BLAKE3 multihash) and
whose data forms are **values, blobs and bundles** (a dataset, a folder tree, a codex subtree, a
function, an index, an artifact list). Federation is explicit (signed peering records; no
discovery service, no swarm, no indexer). Shares are content-addressed blobs with a manifest and a
policy record in the graph (no second daemon), BLAKE3 verified streaming plus 128 KiB **block
lists** for delta, and a **mirror role** (a member holding a read-only replica). A **workspace
set** (the network-resident home) makes chosen home paths live on the network: replicated to
mirrors, mounted through FSKit/FUSE-T on every member device, recovered on a fresh host with
`codex net join` + `codex home attach`. No kext. No dual hash, no external CID export, no HTTP
mirror, no payment hooks (declined in SR-15).

## 2. Decisions fixed by SR-14 and SR-15 (§37)

D1 roster-as-CRDT + roles + invite policy + remove-wins rule; D2 transports iroh + libp2p, one op
protocol with fid-like handles; D3 federation via signed peering records only (explicit,
enumerable, accountable); D4 `node` root domain + auto-mount (`node.<alias>.<domain>…`, canonical
`node.<fingerprint>.<domain>…`); D5 capability catalog derived from the domain table; D6 per-peer
grants (§19.2 style), per-user execution, session tokens, async `E_NEEDS_CONFIRM`, both-sides
audit, quotas; D7 dispatch on the remote host; D8 shares = namespace + manifest + policy in the
graph; D9 remote FS: address layer primary, fuse3/FSKit/FUSE-T, no kext. **SR-15:** D10 **DRISL**
as the canonical encoding of every structured message/record/manifest/signature and the **codex
CID** (CIDv1, `raw`/`drisl`, BLAKE3-256 multihash; JSON is text-only, never signed; no SHA-256
duplicate); D11 **payloads = values | blobs | bundles** with `BUNDLE_PUT/GET`, dispatch/eval
accept bundles, big bytes by CID only; D12 **Merkle block delta**: BLAKE3 root per file, verified
range streaming by construction, manifest block list `{size: 131072, hashes[]}` (CDC = extension
field); D13 **mirror role** (`share.<name>.mirrors`, `share.mirror` grant, read-only, in-network);
D14 **workspace sets** (§37.9: `kind = "workspace"`, `paths`, `require_replicas ≥ 1`, attach,
recovery, never public); D15 **discovery is explicit** — no swarm, DHT, indexer, HTTP mirror,
settlement (declined). Crates: `codex-net`, `codex-share` (§29.1).

## 3. Task outline (ids assigned at ordering; kanban `codex-engine`)

| # | scope |
|---|---|
| N1 | `codex-net` core: node identity (Ed25519, Keychain/keyring, 0600 fallback), **DRISL encoder/decoder + codex CID** (golden vectors, canonical order, tag-42 links, NaN refused), roster event log as a CRDT (DRISL records), gossip + anti-entropy, invite policy, conflict rule, signed peering record, op types (`HELLO`, `ATTACH`, `GET/TREE/PLAN/COMMIT/ROLLBACK/EVAL/DISPATCH/SUBSCRIBE`, `BLOB_GET/PUT(cid)`, `BUNDLE_PUT/GET`, `JOB_*`, `ERROR`) |
| N2 | transport backends: iroh (QUIC, dial-by-key, relay, mDNS + pkarr) and libp2p (Noise/TLS, yamux/QUIC, AutoNAT, circuit relay v2, DCUtR, rendezvous); session tokens; handles; `E_UNAVAILABLE`/`E_TIMEOUT` |
| N3 | pairing + CLI: `codex net init|join|invite|list|revoke|leave|reauth|status|peers`; QR, short-code PAKE (SPAKE2), invite link, auth key, introducer, LAN auto-discovery + approval, federation peering |
| N4 | the `node` domain: alias + canonical fingerprint, auto-mount in `codex-graph`, alias table, `codex net unmount|alias`; `get/tree/set/rollback/run` routed through the `Host` seam; remote error mapping |
| N5 | capability catalog + grants: descriptors derived from the domain table, `codex net caps [--json]`, peers TOML grants (incl. `share.mirror`, `home.replica`), per-user execution, session tokens, async approval, audit both sides with roster epoch, quotas |
| N6 | dispatch + bundles: `codex dispatch <peer> <script|expr>` (remote eval), `node.<alias>.*` references in local scripts, **bundle inputs** (`BUNDLE_PUT` then `DISPATCH`; a dataset/tree/subtree/function as a value/blob/bundle), jobs (`node.<alias>.jobs.<id>`), model capability stub |
| N7 | `codex-share` core: share record in the graph (`share.<name>.*`: kind, mode, visibility, members, mirrors, path, files, epoch, history, conflicts, ignore, versioning), blobs (BLAKE3 verified streaming), **block lists (128 KiB)**, modes `sync`/`upstream`/`downstream`/`read`, visibility `private`/`shared-with`/`common`, conflict copies, versioning, ignore patterns, encrypted untrusted shares |
| N8 | mirror role + **workspace sets**: `share.mirror` replica (hold + serve, no write), `codex net mirror attach/list`; `share.<name>.kind = "workspace"` (`paths`, `require_replicas`, `codex home attach|status|detach`), mount view over the set, recovery test (fresh host joins + attaches) |
| N9 | federation: `codex net peer` (peering record CLI), capability exposure per direction, libp2p path end-to-end, two-network test (2 + 2 nodes) |
| N10 | optional mounts: `fuser`/fuse3 on Linux; FSKit primary + FUSE-T fallback on macOS (no kext); read-only 9P export optional |
| N12 | model serving (SR-16, §30.17): `models.serve` grant, `MODEL_CAPS/INFER/EMBED/RERANK` ops over the op protocol (streaming, schema/grammar), `codex models serve`, remote binding `node.<alias>.models.<class>` resolving through `models.effective`, both-sides audit, `allow_remote_context`, local fallback |
| N11 | exit doc + benches: `tests/M9-EXIT.md` (the Annex D criterion rows), `benches/M9.md` (pair+join time, remote read/write RTT, DRISL encode/decode, dispatch + bundle latency, share sync throughput + block-delta ratio, replica hold/serve, home attach restore time, conflict copy) |

## 4. Exit criteria (Annex D M9.0, binary)

1. A macOS + Linux pair forms a network by short code **with no coordinator required**, and the
   network keeps working when the coordinator is offline (roster replicated; joins by any member
   under `member` policy; revocation propagates).
2. `node.<alias>.config` read and **write through the remote gate** — comments intact, epoch in
   the remote state dir, audit on both sides, refusal `E_GRANT_DENIED`, unknown node `E_UNAVAILABLE`.
3. A dispatch edits the remote fish PATH (`codex dispatch titan …` / a local script addressing
   `node.titan.…`), and **a bundle (dataset/tree) reaches a remote and runs there** (values,
   blobs, bundles over DRISL; big bytes as blobs).
4. A share syncs two nodes: **block-level delta** (only missing blocks fetched), a conflict copy
   (`name.conflict-<node>-<epoch>`), and a planted secret masked (`••••••`) and absent from the
   remote index.
5. **The network-resident home**: a laptop's workspace set (fish/TOML configs + a workspace) lives
   on a server mirror (`require_replicas` satisfied); a fresh host joins and `codex home attach`
   restores the same paths, verified (BLAKE3); the mirror holds no write capability.
6. A bound remote model (`models.coding.default = node.titan.models.coding`) answers `MODEL_INFER` over the network with audit on both sides; the laptop's local default takes over when the node is offline (`coverage = degraded`).
7. Two federated networks exchange one capability over the **libp2p** backend (peering record
   signed on both sides; cross-network grant); the peer sets are enumerable (`codex net peers`).
8. P8 across the wire: no secret value in any card/text/blob preview crossing the network.
9. `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
   `cargo test --workspace` green; `tests/M9-EXIT.md`; no kext; no `unsafe` without justification;
   **no SHA-256 content hash, no DASL/IPFS CID export, no swarm/DHT/indexer** in the tree.

## 5. Out of scope (M9.0; declined in SR-15 unless noted)

VPN/L3 routing, HA/cluster scheduling, POSIX coherence, **public swarm, DHT, delegated
indexers**, **external HTTP blob mirrors (Blossom-style)**, **DASL/IPFS CID export**,
**payment/settlement hooks (x402-style)**, weight distribution, namespace overlays (later
refinement), **attenuable capability chains** (deep research first, SR-15 open point), MLS,
content-defined chunking (extension field), workspace-set quotas/retention policies beyond
`require_replicas`.

## 6. Risks

- DRISL canonicality: the encoder is normative (signature = hash = CID); golden vectors and
  mutation tests; no reliance on a non-canonical CBOR writer.
- Two transports = two NAT stories; iroh first, libp2p behind a feature flag, measured.
- BLAKE3 range verification and block lists: fixed 128 KiB blocks help append/early edits, not
  insertions — measure and record the delta ratio; CDC stays a field.
- Home mounts: FSKit throughput lower than kext; the address layer stays the fast path; conflict
  copies must be visible (`share.<name>.conflicts`) so a mounted home never silently diverges.
- `require_replicas`: a set with zero live replicas is surfaced as a policy violation, never
  silent.
- Keychain/keyring access differs per OS — 0600 fallback file path recorded.
- macOS Local Network privacy prompt on mDNS.
