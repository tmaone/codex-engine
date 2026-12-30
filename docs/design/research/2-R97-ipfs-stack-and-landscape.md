# 2-R97 — The IPFS stack and the modern p2p landscape vs the codex network: touch points, adoption, what to avoid

| Field | Value |
|---|---|
| Round | `2-R97` · 2026-12-30 · desk research, multi-provider fan-out (Brave, Exa, Tavily, Firecrawl routing; ~60 sources) |
| Trigger | Owner, 2026-12-30: how does the IPFS stack and the wider modern landscape compare with our network intentions; adoption/inspiration/implementation points and why |
| Basis | SR-14 → §37 (the codex network); dossier `2-R96` |
| Status | Analysis only — no fold yet; candidate touch points listed in §7 |

## 1. Verdict in one paragraph

The IPFS stack in 2026 is **a set of content-addressing primitives that won and a public network that
did not**. The primitives (CIDs, IPLD, DASL/DRISL, CAR, content-addressed blobs) are widely
adopted — AT Protocol's 20 billion records and 43 M accounts are built on DRISL; the public
network (Amino DHT, ~25 k servers, gateways shut down in Sept 2026, 3 of 4 nodes in a few clouds,
routing concentrated in ~100 IP prefixes) shows the hard parts: discovery, persistence and
governance. Meanwhile the pieces that made our SR-14 choices are exactly the 2026 mainstream:
iroh 1.0 (June 2026, stable through 1.7 by December), libp2p (30+ chains, $100 B, monthly
maintainer coordination), Syncthing 2.x, Willow/Meadowcap (final), p2panda on iroh, Blossom on
Nostr, and a wave of agent-facing pay-per-request storage (x402 / MPP on pinning). **The lesson for
us: adopt their formats (interop), borrow their mechanisms (verification, blocks, wants, conflict
rules), but do not adopt their public network, their DHT, or their optionality.**

## 2. The IPFS stack, layer by layer (state at 2026-12)

| Layer | What it is | 2026 state | What we take / refuse |
|---|---|---|---|
| **Content addressing** | CIDv1, multihash, multibase; **DASL** (2025) as "simple primitives" subset: `CID` + `DRISL` (deterministic CBOR, tag 42 links) + `RASL` (retrieval over plain HTTP); `MASL` metadata | DASL dynamics: FOSDEM 2026 talk, Data Utilities grants ($200 k, 9 grants), steward governance (Oct 2026), used by AT Proto; **IPIP-499** named CID profiles `unixfs-v1-2025` / `unixfs-v0-2015` (Mar 2026) ended "same file → three CIDs" | **Adopt as the blob/address interop format** (a codex profile: CIDs as the export form; see §7) |
| **Value model** | IPLD data model, DAG-CBOR/DAG-JSON, schemas | Rust `libipld` deprecated → modular `ipld-core` et al. (2025); IPLD in maintenance mode (IPFS Foundation, Dec 2025) | borrow the DAG-CBOR deterministic encoding idea (DRISL) for our wire canonical form; not IPLD's schema zoo |
| **Transport / libp2p** | go/rust/js/py/nim/cpp/swift/jvm-libp2p, Noise/TLS, yamux/QUIC, AutoNAT v2, relay v2, DCUtR, GossipSub, Kademlia | 2025 report: 10+ impls, 300+ monthly contributors, >30 chains, >$100 B value; 2026: monthly maintainer meetings, "ecosystem coordination" programme (libp2p.tech), ProbeLab's "libp2p in production" study (Dec 2026) — "DHT defaults tuned for IPFS; elsewhere a DHT can look healthy and silently broken" | **libp2p = our federation backend** (SR-14); borrow AutoNAT/DCUtR knowledge; refuse its DHT defaults |
| **Routing** | Amino Kademlia DHT (providers), **IPNI** (delegated indexers, HTTP, fast), gateways (HTTP) | DHT servers ~25 k stable (4 k online), clients 400 k–800 k; **Optimistic Provide** + Provide Sweep: 97 % fewer lookups, 10× faster publishes; IPNI lookup comparison published Dec 2026; **gateways retired**: w3s.link (2026-08-22), ipfs.io/dweb.link (2026-09-21), trustless gateways retired; **100 % of in-browser gateway traffic now direct P2P** via Service Worker Gateway (Oct 2026) | **no global DHT in v1** (roster + relays + mDNS + pkarr); **borrow IPNI's idea** (delegated routing as an HTTP query service) for a future `node` index; borrow verification-in-the-client (our auto-mount verifies) |
| **Implementations** | Kubo, Boxo, Helia, Rainbow, Someguy, SW-Gateway, IPFS Desktop/Companion, IPFS Check | **Shipyard funding ended Sep 30, 2026** (PL did not renew; Kubo 0.43 last feature release; 0.43.2 bugfix Nov 24). New stewards: **ProbeLab** (Dennis Trautwein, Ian Davis) for Kubo/Boxo; `go-libp2p-kad-dht` under G. Michel; **Helia** → D. Thompson; "lighter-weight stewardship" via IPFS Foundation grants; ~250 M gateway requests/day documented up to shutdown | **governance lesson**: no single-funder dependency; our crates are ours, external deps narrow and pinned |
| **Persistence / storage** | pinning services, Filecoin, DePIN | Filecoin committed power deflating 4.2 → 3.0 EiB, utilization ~3 % → 36 %; **Filecoin Onchain Cloud** (PDP proofs, USDFC, Warm Storage $2.50/TiB-mo per copy); **Storacha Forge** $5.99/TB-mo; **Walrus** (Sui, epochs, programmable blobs); **Shelby** (Aptos, pay-per-read); Arweave AO mainnet 2025; Storj S3-compatible ~$7/TB-mo; Sia renter–host | **no storage market in v1**; our shares are direct between granted nodes; paid replicas are a later capability, not the core |
| **Agent-facing layer** | x402 (HTTP 402 paid requests, v2 with `PAYMENT-REQUIRED`/`PAYMENT-SIGNATURE` headers, CAIP-2 ids), MPP (Tempo), A2A agent cards | x402 on pinning (Pinata x402 gateway, Tack, MPP server); Cloudflare pay-per-crawl on x402 v2; agents negotiate over **libp2p streams** (AgentPay, Betar marketplace, OpenMolt, AgentAnycast), **iroh** fabrics (weft, Tenzro, Buzz/MeshLLM) | **borrow the idea**: capability accounting can settle (quota, approval, or payment) per request; our `E_NEEDS_CONFIRM`/quota model is the same shape with human or policy approval; no token in v1 |

### Critiques, measured

- **Routing centralisation**: arXiv:2509.06626 (SSS 2026): a single malicious AS can block > 75 % of
  content from > 57 % of requesters; hijacking ~100 IP prefixes reaches > 84 %; 3 in 4 nodes in a
  few cloud providers (Shi et al., WWW 2025). The public DHT is a centralised system with
  decentralised branding.
- **Persistence**: IPFS promises nothing; pins and deals do.
- **Curse of optionality** (DASL's own framing): CIDs and IPLD allow so many options that
  interoperating with arbitrary content is expensive — DASL exists because "the test matrix is
  huge". For us this is the strongest design warning: **publish strict profiles** (one canonical
  encoding per version), not optionality.
- **DHT defaults**: "tuned for IPFS" (ProbeLab, Jun 2026) — a warning against reusing Kademlia defaults.

## 3. The rest of the landscape (2026), short

| Family | State | Relation to us |
|---|---|---|
| **iroh** (n0) | 1.0 on 2026-06-15, API-stability promise; 1.7.0 (Dec 10) with post-quantum KEX default; > 88 % direct connections; 200 M endpoints/30 days; relays commercial (Pro $19/mo, dedicated $199/region); blobs 0.103 (1.0 candidate), gossip 0.101, docs 0.101; `iroh-ffi`/`iroh-js`/`iroh-py`; browsers beta | our primary transport (SR-14). Verdict confirmed. **Not** a content-discovery network (n0's own words: "what is missing to fully replace IPFS is global content discovery") — so our roster/catalog is right and needed |
| **Hypercore / Holepunch (Pear, Tether-backed)** | Hypercore 11.37, HyperDHT 6.34+, Hyperswarm 4.17, Autobase 7.28 (18.8 k weekly npm), Hyperdrive, Pear 3.6 on Bare (JS runtime) | borrow: append-only logs as the share manifest; **Autobase linearisation** as a model for the roster merging (causal DAG, deterministic `apply`); refuse: JS/Bare-only stack, one-writer core |
| **Willow / Meadowcap (worm-blossom)** | Data model + **Meadowcap final (Nov 2025)**; Drop Format candidate; Confidential Sync paused; **Willow Transfer Protocol** proposal Oct 2026; `willow25` 0.7.12 Rust (no networked sync yet), willow-go | **Meadowcap = the capability algebra to watch** for attenuation (read/write capabilities, delegation chains); Willow data model (namespace, subspace, path, timestamp) is close to our share record; borrow "destructive editing" honesty (real deletes) and timestamp+hash tie-break |
| **Veilid** (cDc) | 0.5.8; VeilidChat public beta (Sep 2026); private routing, privacy-first | no touch point beyond privacy design; not our transport |
| **GNUnet** | 0.29.0 (Aug 2026); "still only suitable for early adopters; nascent network is tiny"; 1.0.0 scheduled 2028 | reference for GNS/cadet ideas; not adoptable |
| **p2panda** | 0.5.0 (Jan 2026) new `p2panda-net` on **iroh**, `p2panda-auth` (conditions), `p2panda-spaces` (group encryption, HPKE); 0.8.3 (Dec 2026, iroh 1.6); NLnet-funded | **the closest sibling design**: append-only ops, groups, iroh transport. Borrow: group encryption model, ops/log semantics; not adopt: its own node stack |
| **Nostr / Blossom** | Blossom BUDs: sha-256 blobs on HTTP media servers, nostr-key signed auth events (kind 24242), BUD-03 server lists, BUD-04 mirroring; NIP-96 unrecommended in favour of Blossom | borrow: **the simple fallback** — a signed, hash-addressed HTTP blob exchange (our "send/receive" when no p2p path); a `send` to a peer without a live connection can be a Blossom-style upload + signed pointer |
| **AT Protocol** | 43 M accounts, 20 B public records; Sync 1.1 + `tap` (Dec 2025); Hubble public mirror (Mar 2026); DRISL-based; self-hosted PDS culture | borrow: **public mirror** idea (a read-only full replica of public data in a community — our shares' `read` members can host mirrors); proof that DASL encodings scale |
| **Syncthing** | v2.2.0 (Dec 2026), 2.1.x; single static Go binary | the semantics source for shares (already adopted); security note: v2.2.0 fixed a cross-folder block leak from a trusted peer — **the lesson: per-share keys matter even among trusted peers** |
| **Nix / Snix** | Nix 2.33/2.37, content-addressed derivations; `.narinfo`; **Snix** `castore` + snix-flavoured cache (node hints → partial substitution: only changed castore nodes downloaded); cache.nixos.org 1 B objects on S3 | **borrow chunk hints for share blocks**: a share's block list should be a Merkle tree so a receiver downloads only missing leaves (same idea as snix-castore); our blake3 is the right hash |
| **Agent p2p wave** | libp2p marketplaces (Betar, OpenMolt, AgentAnycast), iroh fabrics (weft, Tenzro, Buzz/MeshLLM with Block), DIAP (libp2p GossipSub discovery + iroh data plane, arXiv:2511.11619) | validates the design split **control (gossip/roster) vs data (QUIC blobs)**; the "Agent Card" = our capability catalog; x402 = our quota/approval later |

## 4. What this means for our §37 choices (unchanged, reinforced)

1. **Mesh, roster-as-CRDT, coordinator role** — the landscape's failure mode is a central service;
   Autobase/iroh-gossip confirm the pattern. Keep.
2. **iroh + libp2p** — iroh 1.7 (PQ default) as primary; libp2p for federation. Keep; watch iroh-blobs 1.0.
3. **No DHT, no global discovery** — pairing + roster + relay are enough for a trust group (iroh's own
   thesis). A public swarm stays later; if built, use an **IPNI-style delegated indexer** over a
   libp2p DHT, not raw Kademlia defaults.
4. **Strict profiles over optionality** — DASL's lesson: one canonical encoding per version, a test
   suite, a compliance matrix.
5. **Verification in the client** — the gateway shutdown shows centralised retrieval fails
   politically and economically; direct, verified retrieval is both the IPFS direction (SW gateway)
   and ours (auto-mount).
6. **Content addressing is the adoption bridge** — CIDs are the one thing every family understands.

## 5. Candidate touch points for codex (each optional, none folded yet)

| # | Touch point | Where | What it buys | Cost |
|---|---|---|---|---|
| A | **DASL-compatible CID export** for artifacts/blobs/shares: a "codex-v1" CID profile (DRISL-encoded manifest/metadata where structured; sha2-256 where DASL interop is needed; blake3 kept internally as the multihash of record where only we read it) | §37.6, §29.1 | external tools (DASL libs, IPFS gateways, AT-style tooling) can read our manifests and blobs; our blobs can be pinned by any IPFS provider; portable archives | a hashing boundary (blake3 ↔ sha-256) in the share record; document both |
| B | **DRISL** as the canonical wire encoding for op-protocol payloads and share manifests (instead of JSON) | §37.2, §37.6 | deterministic bytes, verifiable signatures, smaller; same encoder as DASL | one dependency/implementation; migration before M9.0 is free |
| C | **Merkle tree block lists** (snix-castore / iroh-blobs-inspired) in share manifests | §37.6 | partial substitution: receive only missing leaves; resumable verified delta | manifest schema grows; implementation in `codex-share` |
| D | **Blossom-style HTTP mirror** for `send`/`receive` and share fallback: hash-addressed blobs on any HTTP server with a signed pointer (Nostr-key-like, our node key) | §37.2, §37.6 | works when no p2p path exists (air-gapped, hostile NAT, printer-in-the-middle) | a second (simple) distribution path to secure |
| E | **Meadowcap-inspired capability algebra** for share/op capabilities: capabilities as signed chains with delegation (attenuation), not just peer-TOML grants | §37.4 (later refinement; §37.8 open point) | delegation to sub-agents without re-issuing grants; offline attenuation | spec work; wait for Meadowcap implementations to mature (no networked sync yet) |
| F | **Delegated routing export** (an IPNI-shaped HTTP endpoint) of a node's or network's capability catalog, for cross-network discovery without a DHT | §37.2, future | federation discovery of peer capabilities at scale | an extra service surface; only if federations grow |
| G | **Replica / mirror role** (AT Hubble-inspired): a `read` member may hold a full replica of a share's blobs and manifest, no write capability | §37.6 | resilience and sovereignty (your own mirror), auditability | a replica role in the share record |
| H | **x402-style per-request settlement hook** for paid capabilities (storage replicas, model inference) | §37.4 (later) | agent-to-agent economics without accounts | payment protocol is crypto-native; keep it a plugin, not a core |

## 6. What not to adopt (and why)

- The **Amino DHT** as our discovery layer (defaults tuned for IPFS, routing centralisation, churn).
- **IPNS** (DHT-bound naming; our roster + signed alias records are simpler and offline).
- **UnixFS** (chunking optionality; DASL's reason to exist) and the IPLD **schema** layer.
- **Kubo/Helia** as dependencies (maintenance transition; our crates are Rust; we need a daemon of our own).
- **A second daemon** (Syncthing) — semantics only, already decided.
- **A public gateway** — the 2026 retirements show the subsidised-gateway model is over.
- **Optionality by default** — one canonical encoding per wire version, explicit profiles.

## 7. Adoption considerations (general)

Adopt when: (1) the artefact is a **format** (CID, DRISL, CAR, `.narinfo`, Blossom) and not a stack;
(2) it has a **compliance/test suite** we can run (DASL compliance matrix, willow test vectors);
(3) it is **narrow and pinned** (one crate, recorded version, licence recorded); (4) it does not
force a network, identity or funding model on us; (5) the maintenance owners are plural or the
spec is independent of a single company. Refuse when the dependency **is** the network (DHT,
gateway, daemon), or when the value is optionality.

## 8. Sources (selected)

IPFS blog: `2026-08-beyond-sponsored-gateways`, `2026-10-new-stewards-public-network-services`,
`2026-11-inside-the-ipfs-stack`, `2026-05-optimistic-provide`; ipshipyard.com
`2026-the-end-of-ipfs-at-shipyard`; kubo issues #11298/#11358, releases v0.43.0/.1/.2; ipfsfoundation.org:
`dasl-a-simple-way-to-reference-digital-content`, `ipfs-data-utilities-grants-year-1-primitives-in-motion`,
`ipip-0499-updating-ipfs-standards-for-consistent-reproducible-cids`, `ipld-2025-in-review`,
`content-addressing-2025-in-review`, DASL steward governance (Oct 2026); dasl.ing (CID, DRISL, RASL);
ProbeLab: `/ipfs/`, `/ipfs/amino/`, `/ipfs/gateways/`, `/ipfs/dht/`, KPI pages, week-07/10/36 2026
forum reports, `libp2p-dht-configuration-guide` (Jun 2026); arXiv:2509.06626 (SSS 2026); arXiv:2511.11619
(DIAP); libp2p.io 2025 annual report, `libp2p-in-production` (Dec 2026), libp2p.tech coordination;
iroh.computer: `blog/v1`, `the-road-to-iroh-1-0`, `blog/mesh-llm`, `blog/buzz-agent-workspaces`,
roadmap, changelog (1.7.0); n0-computer/iroh, iroh-blobs, iroh-gossip, iroh-docs changelogs;
pears.com/docs (Hypercore 11.37, Hyperswarm 4.17, Autobase 7.28, Pear 3.6); willowprotocol.org
(Meadowcap final 2025-11-21, specs, changes), willow25 0.7.12; veilid.com 0.5.8; gnunet.org news
(0.27–0.29, roadmap 1.0.0 2028); p2panda releases 0.5.0/0.8.3; hzrd149/blossom (BUDs); atproto.com
(`2026-spring-roadmap`, Hubble), bsky.social Series B; syncthing v2.2.0; nix.dev 2.33/2.37,
snix.dev snix-flavoured cache + castore, nixos.org `cache.nixos.org` story; Filecoin Onchain Cloud /
USDFC pricing pages, cache256 Filecoin analysis; storacha Forge pricing; Walrus/Shelby/Storj/Sia
comparison pages 2026; pinata x402 docs, tack (Taikoxyz), x402 whitepaper; iroh-rs / sparkles
survey; HN thread 48542480.


## 9. Verdicts (owner review, 2026-12-30) → SR-15

| # | touch point | verdict |
|---|---|---|
| 1 | DASL-compatible CID export | declined — second hash breaks no-redundancy; no IPFS backend will talk to codex networks; DASL file-sharing standardisation unproven |
| 2 | DRISL canonical encoding | **adopted** (+ payloads: values, blobs, bundles — datasets, trees, codex subtrees, functions, indexes, learnings, compositions, artifact lists) |
| 3 | Merkle block structure | **adopted** |
| 4 | Blossom-style HTTP mirror | declined — mirrors are network nodes (the mirror role) |
| 5 | attenuable capability chains | deep research first |
| 6 | IPNI-shaped delegated routing export | declined — federations explicit, precise, enumerable, accountable; no open discovery |
| 7 | mirror / replica role | **adopted** (+ the network-resident home philosophy: §37.9) |
| 8 | x402-style settlement hook | declined |
| 9 | public swarm | declined with 6 — no swarm, DHT, indexer or delegated discovery; roster + signed peering records only |

Folded as **SR-15** → §37.2, §37.4, §37.6, §37.7, §37.8, §37.9 (new), Annex D M9.0, M9-DoR.
