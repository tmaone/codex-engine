# ORD-156 — T160: M9.0-A — The codex network: foundation (identity, roster CRDT, pairing, op protocol, DRISL, `node` domain, caps, grants)

status: queued → dispatch after M5 verified · milestone: M9.0 (part A of three) · refs: Annex D
M9.0 row (v0.13); SR-14, SR-15 (§37); spec §37.0–§37.4 (§37.1 nodes/identity/roster/pairing,
§37.2 transport/op protocol/DRISL/federation, §37.3 `node` domain + auto-mount, §37.4
capabilities/grants/users), §17.3 (error envelope), §19.2 (grants), §19.6 (audit);
deliverable `tests/M9.0-A-EXIT.md`

## Goal (part A — the foundation)
Give a pair of codex daemons a **network**: Ed25519 node identity + roster-as-CRDT (signed event
log, replicated, anti-entropy), pairing by short code, the transport-agnostic **op protocol**
framed in **DRISL** (deterministic CBOR) with codex CIDs, the **iroh** primary transport, the
**`node` domain with auto-mount**, the signed **capability catalog**, and **grants** (default
deny, per-node peer files, audit both sides with the roster epoch).

**M9.0 is split into three orders** (network is too large for one):
- **A (this order, T160)**: identity, roster CRDT, pairing, op protocol + DRISL/CID, iroh
  transport, `node` domain + auto-mount, capability catalog, grants, audit.
- **B (T161, to be written)**: dispatch + namespace overlays + model serving (`MODEL_*`,
  `models.serve`), `codex-share` (manifests, blobs, Merkle block delta, modes, mirror role).
- **C (T162, to be written)**: remote filesystem mounts (FUSE/FSKit), workspace sets / home
  attach (§37.9), federation over libp2p (§37.2), the full acceptance battery.

## Scope (allowed paths)
New crates under `crates/codex-netnode/` (identity, roster CRDT, pairing, op protocol, DRISL
encoding + CID, transports) and whatever DNS/alias state is needed; `crates/codex-cli/src/{net_cmd.rs,
cli.rs, main.rs}`; `crates/codex-cli/tests/*`; `crates/codex-graph` only where the `node` domain
needs a graph seam; `crates/codex-proto` if a new wire type belongs there; `README.md`, this
order, `plans/NEXT-STEPS.md`, `tests/M9.0-A-EXIT.md`. No `unsafe`; no `unwrap`/`expect` in
library code; no literal secret-shaped strings (keys assembled at runtime in tests); no public
network; tests bind only loopback; two-daemon tests spawn local processes with temp state.

## What to build

### 1. Identity, roster CRDT, pairing (§37.1)
- Each node has an **Ed25519 keypair** (macOS Keychain / Linux kernel keyring, 0600 file
  fallback); node id = the public key fingerprint (base32, short form for display); network id =
  the founding node's key fingerprint + the network name.
- **Roster = the network**: a signed event log — `add(node, key, roles)`, `remove(node, epoch)`,
  `role(node, …)`, `peer(network B, policy)` — replicated as a **CRDT** (gossip + anti-entropy);
  every member holds the whole roster; no canonical copy on one node.
- **Roles**: `coordinator` (signs roster commits, may host a relay), `relay`, `member`; any
  combination; multiple coordinators allowed.
- **Invite policy** (roster setting): `closed` (only coordinators invite), `member` (any member
  invites — the coordinator's absence is harmless), `quorum(k)`.
- **Conflict rule**: a `remove` wins against a concurrent `add`; re-adding a removed node needs
  a fresh invite and a fresh key (`codex net reauth`); role changes are last-writer by roster
  epoch, ties by signing key. The roster epoch appears in every audit record.
- **Pairing modes** (§37.1, all prompted through the CLI): short code (the acceptance path),
  invite file, QR-less text; `codex net join <code>`, `codex net invite`, `codex net pair`.

### 2. Op protocol + DRISL (§37.2, SR-15)
- **DRISL** — the deterministic CBOR profile (canonical map ordering, no floats where ints
  suffice, fixed byte strings) + the **codex CID** (content-addressed id over DRISL bytes);
  every structured message, record, manifest and signature covers DRISL bytes.
- **Op protocol** (transport-agnostic; session bound to a capability token; `HELLO(version,
  node id, catalog digest)`): `CAPS`, `ATTACH(prefix, capability) → handle`, `GET`, `TREE`,
  `STAT`, `PLAN`, `COMMIT`, `ROLLBACK`, `EVAL`, `DISPATCH`, `RUN_EXTERNAL`, `SUBSCRIBE(prefix)`,
  `BLOB_GET/PUT(cid)`, `BUNDLE_PUT/GET`, `JOB_START/STATUS/CANCEL`, `CANCEL`, `MODEL_CAPS`,
  `MODEL_INFER`, `MODEL_EMBED`, `MODEL_RERANK`, `ERROR` (§17.3 envelope). One connection is
  multiplexed; the version is in `HELLO`. (Part A implements the transport and the read/attach/
  get/tree/stat/caps/shareless subset; dispatch/model/share ops land in B.)
- **iroh** primary transport (QUIC/TLS, Ed25519 dial-by-key, relay, discovery); a **loopback
  transport** for tests without any external network. libp2p federation is part C.

### 3. `node` domain + auto-mount (§37.3)
- New root domain `node`: `node.<alias>.<domain>.<path>…` (alias = local binding, renameable,
  unique per host) and `node.<fingerprint>.<domain>.<path>…` canonical form.
- **Auto-mount**: a node that joins is immediately addressable; `codex net unmount <alias>`
  hides locally; `codex net alias <id> <name>` renames.
- Resolution order: alias table locally → transport → the remote node's own graph (the remote
  gate, refusals, epochs and audit are the remote's). Errors: unknown alias `E_NOT_FOUND`,
  offline `E_UNAVAILABLE`, no grant `E_GRANT_DENIED`, confirmation `E_NEEDS_CONFIRM`.
- `net.*` stays the host's own network state; `node.*` is the network's nodes.

### 4. Capability catalog and grants (§37.4)
- Signed catalog: descriptors `{id, kind, scope, constraints, state}` from the node's own
  domain table. Kinds: **host** (docker/podman, launchd/systemd services, brew/apt/nix,
  argv-allowlisted exec, fs roots, GPU), **codex** (graph read/write/query, recall, seed/cards,
  fn registry, jobs, model inference, artifact/storage replica, builder), **network** (relay,
  storage replica, coordinator). `codex net caps [peer] [--json]` / `node.<alias>.caps`.
- **Grants**: `~/.config/codex/net/peers/<node>.toml` —
  `grants = [{capability = "config.write", roots = [...], user = "agent", confirm = "outside_roots", expires = …}]`;
  evaluated as `(principal node, capability, scope, local user)`; **default deny**; remote
  refusals and undo classes still apply.
- Audit on **both sides**, records carrying the roster epoch (§19.6 hash-chained log).

## Acceptance (part A — Annex D M9.0 rows that part A owns)
1. two daemons form a network by short code with no coordinator dependency, and keep working
   when the founding/coordinator node is offline (roster CRDT replicated);
2. `node.<alias>.config.<path>` reads and writes through the remote gate with audit on both
   sides; a refusal is `E_GRANT_DENIED`;
3. `codex net caps` lists the catalog; `node.<alias>.caps` resolves;
4. DRISL bytes round-trip and the CID is deterministic (same value → same CID across runs);
5. roster conflict rules: `remove` beats concurrent `add`; re-add needs a fresh invite;
6. `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
   `cargo test --workspace --no-fail-fast` green (prior suite unchanged, 980 at M5);
   `tests/M9.0-A-EXIT.md`; `## ACK` / `## RESULT`; commit + push `main`.

Executor: **development** session (sequential, `main`); persona per `AGENTS.md`.

## ACK
