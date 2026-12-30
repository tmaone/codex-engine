# ORD-159 — T163: M9.0-C — iroh transport, keychain keys, workspace sets (`home attach`), mounts

status: queued · milestone: M9.0 part C of three · refs: Annex D M9.0 row; SR-14, SR-15 (§37);
`M9-DoR.md` N2 (iroh), N1 (Keychain/keyring), N8 (workspace sets, `codex home attach`), N10
(mounts: fuse3 Linux, FSKit primary + FUSE-T fallback, no kext), §37.9 workspace sets; follows
ORD-156 (A) and ORD-157 (B); deliverable `tests/M9.0-C-EXIT.md`

## Goal (part C)
Close the parts of M9.0 that A and B carried: the **real iroh transport** (A shipped only the
`Transport` seam + loopback TCP), **OS-keychain node-key storage** (A: 0600 file), **workspace
sets / `codex home attach`** (§37.9 network-resident home), **remote filesystem mounts**
(FSKit primary + FUSE-T fallback on macOS, fuse3 on Linux, no kext), and the missing roster
verbs (`codex net remove|reauth`).

## Scope (allowed paths)
`crates/codex-netnode/**` (transport, key storage, workspace sets), `crates/codex-share/**` (from
B; workspace kind), `crates/codex-cli/src/{net_cmd.rs, mount_cmd.rs?, home_cmd.rs?, cli.rs,
main.rs}`, `crates/codex-cli/tests/*`, `Cargo.toml` (deps: `iroh`, `fuser`/`fuse3` or
`fuse-t`-compatible bindings, macOS FSKit bindings via `objc2` or a `mount_fskit` helper — pick
the actively developed crate, record the choice), `README.md`, this order,
`plans/NEXT-STEPS.md`, `tests/M9.0-C-EXIT.md`. No `unsafe` except in thin FFI shims that are
argued in the RESULT; no `unwrap`/`expect` in library code; no literal secret-shaped strings;
tests loopback / temp state; **no kext**.

## What to build

### 1. iroh transport (N2)
- `IrohTransport: Transport` — QUIC/TLS, **dial-by-key** (node id = Ed25519 public key), relay
  and discovery (pkarr/mDNS as available), `codex net serve` advertises the endpoint ticket;
  `codex net join <code> --peer <ticket>` pairs over iroh.
- Same `Transport` trait as loopback; selection: iroh when a ticket is present, loopback
  otherwise. In-process/loopback tests stay; add an iroh pair test on loopback addresses where
  the network allows (no public relay dependency for the test; if the relay is unreachable the
  test records a reason and passes on the local path).
- Reuse the part A protocol framing unchanged (DRISL frames; all 34 ops still unknown →
  `E_NOT_IMPLEMENTED` except those B serves).

### 2. Key storage via the OS credential store (N1 carried)
- Node key in macOS Keychain (item `dev.codex.engine.net.<node>`), Linux Secret Service/kernel
  keyring; 0600 file only as fallback with a warning. If ORD-150 (vault) landed, reuse its
  keychain helper; do not add a second keychain abstraction.

### 3. Workspace sets — the network-resident home (§37.9, N8)
- `share.<name>.kind = "workspace"` with `paths`, `require_replicas ≥ 1`; a **workspace set**
  replicates chosen home paths to mirrors; every member device mounts it (or reads it through
  the address layer).
- `codex home attach <set> [--path …]` on a fresh host: join the network, attach the set,
  restore the same paths **verified** (content hash per file against the manifest) and record
  the result; recovery after losing a device is the acceptance.
- Workspace sets are never public (`visibility` must not be `common`).

### 4. Mounts (N10)
- `codex mount <alias>[:<prefix>] [<mountpoint>]` / `codex mount --list` / `codex unmount …`:
  serve the remote `node.<alias>.*` namespace as a filesystem — macOS **FSKit** primary with
  **FUSE-T** fallback (no kext), Linux **fuse3**. Read + write through the remote gate (writes
  obey grants and audit).
- When no mount driver is installed: a clear error and the address layer still works
  (`node.<alias>.fs.…` reads). The mount is an optimisation, never the only path.
- Mount-plan unit tests (argv/options per platform) + a live test on macOS only if a driver is
  present (record absent → skipped reason).

### 5. Roster verbs (A carried)
- `codex net remove <node>` (signed remove event), `codex net reauth <node>` (fresh invite +
  fresh key), `codex net leave <network>`.

## Acceptance (part C)
1. iroh: two daemons pair and exchange a `CAPS`/`GET` over `IrohTransport` (ticket-based; relay
   optional; the test records which path it took);
2. node key stored in the OS credential store (Keychain on macOS) and a file fallback recorded;
3. `codex home attach` restores a workspace set on a fresh state dir with per-file hash
   verification;
4. mount plan per platform; live mount when the driver exists (else recorded absent);
5. `codex net remove` / `reauth` / `leave` work (roster events verify, re-add needs the fresh
   invite);
6. `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
   `cargo test --workspace --no-fail-fast` green (prior suite unchanged); `tests/M9.0-C-EXIT.md`;
   `## ACK` / `## RESULT`; commit + push `main`.

Executor: **development** session (sequential, `main`); persona per `AGENTS.md`.

## ACK
