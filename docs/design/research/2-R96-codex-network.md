# 2-R96 — The codex network: paired nodes, transports, shares and federation — the research behind SR-14

| Field | Value |
|---|---|
| Round | `2-R96` · 2026-12-30 · desk research, multi-provider web fan-out |
| Trigger | Owner, 2026-12-30: codex network horizon (hosts join a network; operations interchanged; capability pool; Plan 9 lineage) |
| Folded as | `SR-14` → spec §37.0–37.8, §7.5 `node` domain, §19.2, §29.1 (`codex-net`, `codex-share`) |
| Status | Research complete; owner agreed and extended (federation now, libp2p backend, no second daemon, no kext) |

## 1. Plan 9 — the concept inventory and what generalises

Sources: *Plan 9 from Bell Labs* (`plan9.io/sys/doc/9.html`), *The Use of Name Spaces in Plan 9*
(`9p.io/sys/doc/names.html`), *The Organization of Networks in Plan 9* (`net.html`), the 9P
service list (`9p.io/wiki/9p-services.html`).

| Concept | What it is | What we take |
|---|---|---|
| Per-process namespace (mount/bind/union) | each process group composes its own view; "the view is entirely local" | the *request* chooses its view; namespace overlays (later) |
| 9P fid | `walk` returns a fid — a connection handle is a capability | typed ops with fid-like capability handles; **not** 9P on the wire |
| file servers as processes (`exportfs`, `import`, `srv`) | export a subtree of one's namespace; register services; a grid behaves "like single large machine" | every daemon is a namespace provider; the capability catalog is the network's `srv` |
| `cpu(1)` | the client exports *its* namespace and runs on the remote CPU | dispatch runs on the remote host; namespace overlay inverts it (later) |
| synthetic files (`/net/tcp/clone`, `ctl`, `data`) | network as files; control plane ≠ data plane | control verbs (`plan`, `commit`, `subscribe`) distinct from data |
| `factotum` | per-user auth agent; apps never hold passwords | node key + per-user agent; attenuated session tokens |
| `plumber` | regex-routed message delivery | `SUBSCRIBE` hooks; event routing |
| fossil/venti | content-addressed immutable blocks + epochs/snapshots | already our snapshots/epochs; reuse blake3 content addressing for transfer |
| Limits not to copy | plaintext transport, trusted-LAN assumption, no NAT/discovery, chatty 9P (WSL replaced it with virtiofs; LWN 2026-05 on 9p caching), byte-only, no multi-writer | encrypted transport, explicit capabilities, NAT traversal, typed values, CAS/epochs |

## 2. Modern ecosystem (2026) by layer

### 2.1 Transport and connectivity

- **iroh** (n0, Rust; 1.0 released 2026-06): dial by Ed25519 public key (`NodeId`), QUIC/TLS 1.3,
  stateless relay, mDNS + pkarr/DNS discovery; direct connection in "roughly 9 out of 10"
  configurations (iroh NAT-traversal docs). Layered: `iroh-blobs` 0.103 (BLAKE3 verified streaming,
  resumable), `iroh-gossip` 0.101 (HyParView/PlumTree), `iroh-docs` 0.101 (multi-writer KV,
  `(namespace, author, key) → {blake3, size, ts}`, namespace key = write capability, range-based
  set reconciliation, arXiv:2212.13567 `ranger.rs`). Comparisons (2026): iroh for a small set of
  known devices; libp2p for an open network/DHT; Syncthing for folder sync only.
- **libp2p** (0.54/0.57): Noise/TLS 1.3, yamux/QUIC, AutoNAT, circuit relay v2, **DCUtR**
  (measured IMC 2026: 70 % ± 7.1 % conditional, ~50 % end-to-end on IPFS; ProbeLab 2026-08),
  rendezvous/DHT, gossipsub. Heavier surface (~197 crates in a minimal node, 2026 survey).
- **WireGuard mesh VPNs**: Tailscale (coordination server only exchanges keys/ACLs; DERP relays
  over TLS/443 carry ciphertext), Headscale (self-hosted), Nebula (certificates, lighthouses),
  ZeroTier. A VPN layer — not an application protocol; we keep no dependency on them.
- **Syncthing** (v2.x): device id = hash of cert, TLS inside, community relays see only
  ciphertext, local (mDNS) + global discovery, per-folder device sets, **introducer**, conflict
  copies, versioning, untrusted-device encryption (beta). BEP: 128 KiB–16 MiB blocks, version
  vectors, folder types send-receive/send-only/receive-only/receive-encrypted.
- Local discovery: mDNS/DNS-SD (Bonjour); macOS 15+ prompts for Local Network permission.

### 2.2 Pairing and identity

Keys are the identity; pairing bootstraps trust in a public key. **PAKE (SPAKE2)** turns a short
human code into a strong key (Magic Wormhole) but needs a rate-limiting rendezvous; **QR** carries
a high-entropy one-time token (5-min window, owner confirms) and bypasses PAKE; numeric
comparison / safety numbers are the same compare-then-trust idea (`draft-ietf-dnssd-pairing-info`
reviews short-authentication-string design). Single-use tokens with TTL + approval are mainstream
(Tailscale auth keys, Syncthing device IDs).

### 2.3 Remote execution

SSH (+certs, ProxyJump), Mosh; **Nix remote builders** (`ssh-ng://`, restricted account with
forced command `nix-store --serve --write`, `trusted-users`, builder-line features) — the
capability-scoped service-account precedent; Docker contexts over SSH / Podman remote;
`systemd-ssh-generator`/`systemd-run -m`. **Distributed inference**: llama.cpp `ggml-rpc-server`
(README: proof-of-concept, fragile, insecure), MLX distributed (ring/JACCL over Thunderbolt 5
RDMA on macOS 26.2), exo, Petals (DHT) — model *splitting* is a different feature from
whole-request *routing*; the "ultra model on a capable host" is the latter.

### 2.4 Sync and versioned data

Automerge 3 / automerge-repo 3 (CRDT docs, subduction protocol arXiv:2012.00472, Keyhive keys);
iroh-docs (above); Dolt (git-like remotes for SQL: clone/fetch/push/pull, conflicts table);
Datomic (immutable facts, transactor + peers); Syncthing conflict copies. Two families: epoch/log
replication for authoritative cells; set-reconciliation/LWW for shared fragments. We use both.

### 2.5 Capability security

Object-capability model (Dennis & Van Horn 1966; Miller 2003): authority is a reference, not a
name; OCapN/CapTP (Spritely; the Heart of Spritely 2025-05-21), Cap'n Proto RPC (promise
pipelining), UCAN (DID-based attenuable chains), Biscuit (offline attenuable Datalog tokens),
Macaroons (chained HMAC caveats). The key mechanism: **attenuation** — a narrower capability
handed on without revealing the parent's key.

### 2.6 Shares — the comparison behind "no second daemon"

| Option | Verdict |
|---|---|
| **iroh-blobs + our manifest on range reconciliation (iroh-docs-style)** | **chosen**: same identity/transport/NAT as the network, blake3 content addressing shared with snapshots/artifacts, namespace key = write capability; a community project (`irohthing`) already does folder sync this way (per-file entries + 128 KiB block lists) |
| Syncthing | mature semantics, second stack (own device identity, TLS, discovery, relays, Go daemon, no embeddable library) — **adopt semantics, not the daemon** |
| Automerge 3 | structured CRDT state, not file trees |
| git-annex / git | batch, manual |
| rclone bisync / Unison / Mutagen | pairwise, periodic, no mesh/capabilities (Unison's "never silently lose data" rule adopted) |
| Seafile / Nextcloud | server-backed |
| Resilio Sync | proprietary |

### 2.7 Remote filesystem mounts on macOS/Linux (2026)

macFUSE kext requires Reduced Security; macOS 26 Tahoe (2025-09-15) shipped **FSKit** (userspace
filesystems, no kext); **FUSE-T** is kext-less (userspace server → local NFSv4/SMB or FSKit);
macFUSE 5.x's FSKit backend is slower than the kext path (wiki; 2026-09 benchmark: ≈26× on a
`find` traversal); Apple's File Provider API is not POSIX. Linux: fuse3/`fuser`. Chosen: address
layer primary; optional mount fuse3 (Linux), FSKit primary + FUSE-T fallback (macOS), no kext;
9P/v9fs read-only interop optional.

## 3. Rulings folded into SR-14 (see §37)

1. Roster as a signed CRDT event log over gossip; coordinator/relay/member are roles; invite
   policy closed/member/quorum(k); removal wins over concurrent add; coordinator absence is a role
   being absent.
2. Transports: **iroh (primary) + libp2p (federation now)** behind one typed op protocol
   (HELLO/ATTACH/GET/TREE/PLAN/COMMIT/ROLLBACK/EVAL/DISPATCH/SUBSCRIBE/BLOB_GET|PUT/JOB_*).
3. Federation via signed **peering records**; federated nodes addressable under `node.<alias>.*`
   with grants; no shared write authority unless granted.
4. `node` root domain (§7.5): `node.<alias>.<domain>…` + canonical `node.<fingerprint>.<domain>…`,
   auto-mount on join; `net.*` remains the host's network state.
5. Capability catalog (host/codex/network kinds), per-peer grants (§19.2 style), per-user
   execution, session tokens + attenuation later, async `E_NEEDS_CONFIRM`, both-sides audit,
   quotas.
6. Dispatch on the remote host; namespace overlays later; model capability = routing + streaming.
7. Shares: namespace + manifest + policy in the graph (`share.<name>.*`); blake3 blobs; Syncthing
   semantics (modes, visibility, conflict copies, versioning, introducer, encrypted untrusted);
   extension fields on the record.
8. Remote FS: address primary; fuse3 / FSKit + FUSE-T; no kext; 9P optional.
9. Joining modes: QR, short code, invite link, auth key, introducer, LAN auto-discovery,
   federation peering.
10. Not in scope: VPN, HA cluster, POSIX coherence, public DHT/swarm (later), weight distribution.

## 4. Open points (carried to §37.8 / OPEN-ITEMS)

MLS for group-encrypted shares and untrusted storage; attenuable tokens (UCAN/biscuit); namespace
overlays in dispatch; public swarm priorities; per-file selective patterns beyond `.ignore[]`;
self-hosted relay default; the iroh-docs-as-is vs own-manifest spike decision.
