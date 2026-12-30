---
id: "SR-15"
type: "sr"
title: "Network payloads and the network-resident home: DRISL + codex CIDs, values/blobs/bundles, Merkle block delta, the mirror role, workspace sets (home sets) — and the 2-R97 verdicts (declined: DASL CID export, HTTP mirrors, indexers/swarm, settlement)"
status: "agreed"
---

**Trigger.** Owner review of dossier `2-R97` (IPFS stack and the modern p2p landscape), 2026-12-30:
verdicts on the eight touch points plus a design philosophy ("portable, network-enabled and
network-lived home folder … parts of it co-reside and live in the codex network, so that if the
MacBook dies the works and workspaces and configurations are not lost — implicitly backed up"),
and the observation that JSON is not the only thing a network exchanges ("a host may load a file
or a dataset and send it … to a remote or a set of remote nodes for parallel or batch … a folder
tree, a file, anything, a codex structure — a chain, a subtree, a function, indexes, learnings,
compositions, artifact lists").

**Verdicts on 2-R97 (recorded).**

| # | touch point | verdict | reason |
|---|---|---|---|
| 1 | DASL-compatible CID export (sha2-256) | **declined** | a second hash is redundancy our design refuses; no IPFS backend will talk to codex networks for the foreseeable future; DASL's file-sharing standard adoption is unproven |
| 2 | DRISL canonical encoding | **adopted, widened** | real gap; canonical bytes for signing/hashing; and the network carries **values, blobs and bundles** — datasets, trees, codex subtrees, functions, indexes, learnings, compositions, artifact lists — not just JSON |
| 3 | Merkle block structure (verified streaming + block delta) | **adopted** | BLAKE3 verified streaming by construction; 128 KiB block lists |
| 4 | Blossom-style signed HTTP mirror | **declined** (philosophy superseded it) | mirrors are **network nodes** (the mirror role, #7), not external HTTP servers |
| 5 | attenuable capability chains (Meadowcap-inspired) | **research first** | needs a deep dive before adoption |
| 6 | IPNI-shaped delegated routing export | **declined** | federations are explicit, precise, enumerable and accountable; open/public discovery serves no purpose here |
| 7 | mirror / replica role | **adopted, widened** | it is the owner's home-replication idea |
| 8 | x402-style settlement hook | **declined** | not wanted |

**The swarm question, settled the same way.** Item 6's reasoning (explicit federations, nothing
open/public) answers the public-swarm question too: **no public swarm, no DHT, no indexer, no
delegated discovery** — a node's world is its roster plus its recorded peering records. Recorded
in §37.8; revisiting needs a new SR.

**Ruling folded into the spec.**

1. **DRISL + codex CID (§37.2)**: every structured message, record, manifest and signature covers
   DRISL bytes (deterministic CBOR: definite lengths, shortest ints, canonical map-key order,
   restricted floats, links as tag 42); the link form is a **codex CID** — CIDv1, codec `raw` or
   `drisl`, **BLAKE3-256 multihash**; JSON is a text surface only, never signed, never hashed.
   No SHA-256 duplicate, no DASL/IPFS export claim.
2. **Payloads: values, blobs, bundles (§37.2)**: a value (a `DataValue`/codex structure), a blob
   (arbitrary bytes by CID), a bundle (DRISL manifest of CID parts + a root value — folder trees,
   multi-file datasets); `BUNDLE_PUT/GET`; `DISPATCH`/`EVAL` accept bundles; big bytes travel as
   blobs referenced by the manifest, never inline.
3. **Blocks (§37.6)**: file root = BLAKE3 of bytes; range verification/resume from the BLAKE3 tree;
   manifest block list `{ size: 131072, hashes: [...] }`; content-defined chunking is a recorded
   extension.
4. **Mirror role (§37.6)** + `share.mirror` grant (§37.4): a member holds manifest + all blobs,
   serves them, holds no write capability, is a node in the network.
5. **The network-resident home (§37.9, new)**: a **workspace set** (`share.<name>.kind =
   "workspace"`) declares home paths that live on the network: present on every member device as
   the mount view (§37.7), replicated to listed `mirrors` (`require_replicas` default 1), recovered
   on a new host by `codex net join` + `codex home attach` — implicit backup, no restore archive;
   visibility `shared-with` the owner's nodes, never public.
6. **Discovery is explicit (§37.2, §37.8)**: roster + signed peering records only; enumerable,
   accountable.
7. **Open points (§37.8)**: attenuable capability chains (deep research), MLS, namespace overlays,
   CDC chunking, selective patterns, self-hosted relay default, workspace-set policies.

**Fold**: §37.2 (DRISL, payloads, explicit discovery, CID), §37.4 (mirror/replica grants,
attenuation = research), §37.6 (block list, mirror role, `kind`/`mirrors` fields), §37.7 (workspace
sets mount), §37.9 (new), §37.8 (out of scope + open points), Annex D M9.0 (work, criterion,
7 weeks), `M9-DoR.md` (tasks N1–N11, D10–D15), `SR-REGISTER`, front line, `2-R97` verdict note,
`OPEN-ITEMS`.

**Clarification (owner, 2026-12-30, after the fold).** "Swarm" meant only what a user owns and
manages: there is **no public announcable register of networks**; the pool is the user's domains
and networks. **Two or more networks can join and form a federation** — e.g. two codex networks
the same user owns — and that shall be possible and is assumed facilitatable: the facilities and
assumptions of a single network (mDNS auto-discovery, NAT traversal, relays, pairing, addressing)
extend across the federation as a consequence; how exactly the federation is facilitated is open
design work (M9.0). Folded into §37.2 ("Discovery is explicit; no public register") and §37.8
(out of scope: a public registry/global index/any delegated discovery for the open internet;
open point: federation facilitation).
