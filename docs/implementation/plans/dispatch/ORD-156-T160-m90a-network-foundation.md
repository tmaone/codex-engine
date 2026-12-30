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

#

### ACK

T160 (M9.0-A, ORD-156) acknowledged — development session, sequential on `main`; persona: Principal
Rust Architect + Principal AI Architect.

- **Goal**: the network foundation — Ed25519 identity, the roster as a signed CRDT event log,
  pairing by short code, the DRISL op protocol over the loopback transport (the `Transport` seam
  is ready for iroh), the `node` domain with auto-mount, the signed capability catalog, per-node
  grants (default deny) and the hash-chained audit on both sides.
- **In scope**: the new crate `crates/codex-netnode/**`, the `node` domain seam in `codex-graph`,
  `crates/codex-cli/src/{net_cmd.rs, cli.rs, main.rs}`, `crates/codex-cli/tests/*`,
  `tests/M9.0-A-EXIT.md`, `README.md`, this order, `plans/NEXT-STEPS.md`.
- **Out of scope**: the iroh transport crate (loopback TCP is the part-A transport; `IrohTransport`
  reports not-compiled), dispatch/model/share ops (part B), mounts/federation (part C), any public
  network, the TUI.

## RESULT

T160 landed. New crate `codex-netnode` (14 modules; `codex-graph` `node` domain seam; CLI `codex
net …` with 16 verbs); 11 new tests (2 DRISL unit, 8 foundation, 1 three-daemon acceptance);
workspace **991 passed, 0 failed** (980 at M5). fmt + clippy `-D warnings` clean.

### What landed

- `crates/codex-netnode/` (new workspace member; `ed25519-dalek`, `blake3`, `toml`, `getrandom`):
  - `drisl.rs` — the deterministic CBOR profile (shortest ints, definite lengths, canonical map
    order by encoded length then bytes, no floats/tags/indefinite; decode rejects non-canonical
    input), `base32_encode`, `cid` = `codex:` + base32(blake3-256(DRISL bytes)).
  - `identity.rs` — `NodeKey` (Ed25519), node id = base32(public), short id (8 chars),
    `network_id(name, founder)`, `verify_signature`, `load_or_create`/`save` (0600 file).
  - `roster.rs` — `Op::{Add, Remove, SetRoles, SetPolicy, Peer}`, `Event{network, epoch, author,
    seq}`, `SignedEvent` (signature over DRISL bytes, CID-addressed, `verify`), `Log` (grow-only
    CRDT: `insert`, `merge`, `missing_from`, `state`), fold by (epoch, author, cid): remove beats a
    concurrent/earlier add; re-add needs a fresh invite and a fresh key; roles last-writer.
  - `invite.rs` — signed single-use invites, short code (12 base32 chars from blake3(id)),
    `is_live`, `by_code`, JSON round trip.
  - `catalog.rs` — 21 descriptors (host/codex/network kinds), `Catalog::build/verify`, digest = CID
    of the descriptor table, signature by the node key.
  - `protocol.rs` — `Message{op, fields}` in DRISL, 34-op vocabulary, `IMPLEMENTED` (10 ops),
    length-prefixed framing (≤ 8 MiB), `ERROR` with §17.3 codes.
  - `transport.rs` — `Transport` trait, `LoopbackTransport` (TCP, `check_loopback`), `IrohTransport`
    seam (dial reports not-compiled).
  - `grants.rs` — `Grant{capability, roots, user, confirm, expires}`, `PeerGrants`, `evaluate`
    (default deny; `config.*` wildcard; roots; `outside_roots` → `NeedsConfirm`; expiry), `AuditLog`
    (hash-chained JSONL, roster epoch per record, `verify`).
  - `state.rs` — `net/{node.key,node.json,roster.json (DRISL),aliases.json,invites.json,config.json,
    peers/<node>.toml,audit.jsonl}` helpers and the alias table (auto-mount, rename, unmount).
  - `server.rs` — the daemon: HELLO handshake, CAPS, ATTACH, GET/SET/TREE/STAT over the config store
    gated by grants (`config.read`/`config.write`), ROSTER_GET/ROSTER_PUT (anti-entropy), JOIN
    (verifies the invite, the inviter's policy, the join signature; emits a signed `add`; consumes
    the invite), audits every decision with the roster epoch.
  - `client.rs` — `NodeClient` (HELLO, caps, get/set/tree/stat/attach, roster_get/put, join) and
    `Reply::{Value, Error}`.
  - `backend.rs` — `RemoteBackend` (the `node` domain backend): alias table → dial → remote gate;
    `node.<alias>.caps` (catalog, verified) and `node.<alias>.config[.<path>]`; outbound audit
    records; `write_value` for `codex net set`.
- `crates/codex-graph/src/node.rs` — `NodeAnswer`, `NodeBackend` trait, `NodeResolver`
  (domain `node`, mounted in `host_graph()`).
- `crates/codex-cli/src/net_cmd.rs` + `cli.rs`/`main.rs` — `codex net init|invite|join|serve|alias|
  unmount|remotes|caps|config|grant|audit|set|get|sync|status`.
- Tests — `drisl.rs` unit (2), `crates/codex-netnode/tests/foundation.rs` (8), `crates/codex-cli/
  tests/m90a.rs` (1: Alice + Bob + Carol daemons on loopback).
- `tests/M9.0-A-EXIT.md` (Table A acceptance 1–6, Table B §37/§17/§19 coverage, smoke, limits).

### Verification

- Acceptance 1–6 pass (Table A). `cargo fmt --all -- --check` clean; `cargo clippy --workspace
  --all-targets -- -D warnings` clean; `cargo test --workspace --no-fail-fast` → exit 0, **991
  passed, 0 failed** (980 at M5 + 11 new).

### Errors fixed on the way

- `Absent`/`CellKind` guesses, wrong `DataValue` variant names (renamed `DataValue::String` →
  avoided), `mod node` private in `codex-graph` → `pub mod node;`; `body_value(key.node_id())`
  borrow; `starts_with(prefix)` pattern; double mutable borrow in `rename_alias`; clippy
  `too_many_arguments` (allowed on the audit `append`), `cloned_ref_to_slice_refs`
  (`std::slice::from_ref`), `to_string_in_format_args`, useless `format!`.
- DRISL unit test compared a decoded map (canonical order) to an insertion-ordered value → compare
  re-encoded bytes instead.

### Limits / carried items

- **iroh transport**: `IrohTransport` is the seam only (dial reports not compiled); part A ships
  loopback TCP with `check_loopback`. Wiring iroh (QUIC/TLS, dial-by-key, relay, discovery) is the
  carried item.
- **Key storage**: 0600 file under `<state>/net/node.key`; macOS Keychain / Linux kernel keyring
  backends are not wired.
- **Protocol subset**: HELLO CAPS ATTACH GET SET TREE STAT ROSTER_GET ROSTER_PUT JOIN are served;
  PLAN COMMIT ROLLBACK EVAL DISPATCH RUN_EXTERNAL SUBSCRIBE BLOB_* BUNDLE_* JOB_* CANCEL MODEL_*
  answer `E_NOT_IMPLEMENTED` (parts B/C).
- **`node.<alias>`** serves `caps` and `config` only; dispatch, mounts, model serving are B/C.
- **Credits**: invite file / QR-less text = the `net invite --json` payload; joining is `net join
  <code> --peer <addr>` (no separate `net pair`); grants bind to local user `agent`; audit `out`
  records are written by the client side on GET/TREE/SET/CAPS; `net remove`/`net reauth` verbs are
  not exposed yet (the roster rules and the live JOIN check are in place).
- **libp2p federation**, `codex-share`, model serving, remote filesystem mounts and workspace sets
  are parts B (T161) and C (T162).
