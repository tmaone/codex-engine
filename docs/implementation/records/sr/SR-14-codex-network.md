---
id: "SR-14"
type: "sr"
title: "The codex network: a mesh of paired codex nodes — roster-as-CRDT, iroh + libp2p transports, federation now, the node domain and auto-mount, capability catalog, dispatch, shares on content-addressed blobs, FSKit/FUSE-T mounts (2026-12-30)"
status: "agreed"
---

**Owner's words (summary).** A **codex network**: hosts join (or are joined by) another codex
node, topology flexible but the **mesh** is meant; a master host creates the network, peers join
through a codex pairing process, the token consumed → permanent establishment until a host leaves;
"set up once and live forever". Daemons live on the hosts; codex operations are interchanged —
a Darwin user dispatches a docker compose / service restart / config change / read / file exchange
/ artifact send / config sync to a Linux server's daemon, which binds the operation to its local
addressable configuration and executes. Capabilities are advertised, interrogated, requested,
executed: OS-native capabilities, codex capabilities (e.g. an ultra model available only on a
capable host; storage), the network domain graph accessible/hookable/queryable/extensible from
another host. Multiple users/accounts on a remote host (an `agent` account vs an ordinary user).
Inspired by Plan 9 (everything addressable, network CPU, network filesystem — generalised, not
literal). **Agreed on all** of the research response, plus: **federation already now, not later**;
**use the libp2p transport backend**; sharing: "no second daemon, we are the facilitators, adopt
the semantics", the model is expected but incomplete in structures/features — extend it; **no
kext**; FSKit primary with FUSE-T as fallback; adopt the recommendations.

**Research (2026-12-30, multi-provider).** Plan 9: per-process namespaces, 9P fids as
capabilities, `cpu(1)` exporting the caller's namespace, `srv`, `factotum`, `plumber`,
fossil/venti; limits: plaintext, trusted-LAN, no NAT/discovery, no multi-writer. Modern: **iroh**
1.0 (QUIC, Ed25519 dial-by-key, stateless relay, mDNS + pkarr/DNS; ~9/10 direct connections);
**libp2p** (Noise/TLS, yamux/QUIC, AutoNAT, circuit relay v2, DCUtR ≈ 70 % ± 7.1 % conditional,
rendezvous/DHT); **Syncthing** semantics (BEP blocks 128 KiB–16 MiB, folder types
send-only/receive-only/receive-encrypted, per-folder device sets, introducer, conflict copies,
untrusted-device encryption beta) — but a second daemon/identity stack, rejected; **iroh-blobs**
(BLAKE3 verified streaming, resumable, multi-provider) + **iroh-docs** ((namespace, author, key) →
{blake3, size, ts}, namespace key = write capability, range-based set reconciliation
arXiv:2212.13567); **Automerge** for structured CRDT state; **MLS** (RFC 9420) for future
group-encrypted shares; macOS **FSKit** (macOS 26) + **FUSE-T** (kext-less NFSv4/SMB/FSKit
backends) vs macFUSE (kext or slower FSKit backend).

**Ruling.** Folded as **§37** (The codex network, 37.0–37.8) and the `node` root domain (§7.5),
with a §19.2 cross-reference and §29.1 crate entries (`codex-net`, `codex-share`):

1. **Membership without a coordinator**: the roster is a signed event log replicated as a CRDT
   over gossip; `coordinator` (roster authority, token issuer), `relay`, `member` are roles; invite
   policy `closed`/`member`/`quorum(k)`; a removal wins against a concurrent add, re-add needs a
   fresh invite; the coordinator's absence is a role being absent, not an outage.
2. **Transport**: iroh (primary) and a **libp2p backend**, both in v1, behind one op protocol
   (§37.2); libp2p carries **federation** (network-to-network peering across NATs) and any host
   where it fits; no Tailscale dependency (an optional substrate only).
3. **Federation now**: a signed **peering record** between two rosters (network ids, relay hints,
   exposed capabilities per direction); federated nodes are addressable under `node.<alias>.<domain>`
   with grants; no shared write authority unless granted.
4. **`node` domain and auto-mount**: `node.<alias>.<domain>…` and `node.<fingerprint>.<domain>…`
   both addressable; on join the node is immediately addressable (no mount step); `net.*` stays the
   host's network state (§14.7).
5. **Capability catalog**: signed descriptors derived from the domain table (host, codex, network
   kinds), advertised on join and gossiped on change, `node.<alias>.caps`, `codex net caps`.
6. **Authority**: per-peer grants (§19.2 style) + signed session tokens; attenuation later
   (UCAN/biscuit-like); execution under a chosen local user (agent vs user); default deny;
   `E_NEEDS_CONFIRM` becomes an async approval; audit on both sides with the roster epoch.
7. **Dispatch**: `codex dispatch <peer> <script|expr>` runs on the remote host (its namespace);
   `node.<alias>.*` references inside local scripts; namespace overlays (the `cpu` inversion) later.
8. **Model capability**: whole-request routing + streaming + quotas; prompts visible to the remote
   (stated in the grant); weights never travel.
9. **Shares, no second daemon**: a share is a namespace keypair + a manifest document + a policy
   record, all in the graph (`share.<name>.*`); content is blake3 blobs (verified streaming,
   chunk-level delta); Syncthing semantics adopted (modes `sync`/`upstream`/`downstream`/`read`;
   visibility `private`/`shared-with`/`common`; conflict copies `name.conflict-<node>-<epoch>`;
   versioning; introducer; encrypted untrusted shares); the record carries extension fields
   (selective patterns, quotas, history policy, snapshot links) rather than new mechanisms.
10. **Remote filesystem**: no kext. Address-level access is primary; optional mount — Linux fuse3;
    macOS **FSKit** primary (macOS 26+), **FUSE-T** fallback (kext-less); 9P/v9fs as optional
    read-only interop.
11. **Joining modes**: QR, short code (PAKE/SPAKE2), invite link, auth key, introducer, LAN
    auto-discovery + approval, federation peering.
12. **Not in scope**: VPN, HA cluster, POSIX coherence, public DHT/swarm (prioritised later),
    weight distribution.

**Fold**: §37.0–37.8 (new chapter), §7.5 `node` row + "Network hosts (SR-14)" note + root registry
sentence, §19.2 cross-reference, §29.1 crate list (`codex-net`, `codex-share`), `SR-REGISTER`,
front line, this record. Research dossier: `docs/design/research/` (follow-up).
