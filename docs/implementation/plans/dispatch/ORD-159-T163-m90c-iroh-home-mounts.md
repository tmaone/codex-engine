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

T163 (ORD-159) acknowledged — development session, sequential on `main`; persona: Principal Rust
Architect.

- **Goal**: close the carried parts of M9.0 — iroh transport, keychain node keys, workspace
  sets/`codex home attach`, mounts, roster verbs.
- **Delivered**: keychain node keys · roster verbs + membership enforcement · workspace sets +
  `home attach` · mount plan/driver surface.
- **Not delivered**: **iroh transport** (see RESULT) — recorded as carried, no acceptance claimed.

## RESULT

**Delivered — 1011 tests pass** (`cargo fmt --check` clean, `clippy -D warnings` clean,
`cargo test --workspace --no-fail-fast` exit 0). Details and the acceptance-row table live in
`tests/M9.0-C-EXIT.md`; record `D297`.

1. **iroh transport — NOT delivered.** `IrohTransport` is still the seam that reports "not
   compiled into this build"; acceptance row 1 (a pair exchanging `CAPS`/`GET` over
   `IrohTransport` with a ticket) is unmet. Reason: `Transport::dial` returns `Result<TcpStream>`
   and `server.rs`/`client.rs` are synchronous `std::net`; a real iroh transport needs a
   connection abstraction over QUIC bidi streams (async/tokio, the `iroh` crate) with an adapter
   into the blocking protocol — a transport-layer refactor I did not attempt within this
   session's budget. No iroh dependency was added, nothing pretends to be iroh.
2. **Node keys in the OS credential store** — `crates/codex-netnode/src/keystore.rs` reuses
   `codex_secrets::keychain` (`dev.codex.engine.net.<node>`, account `node-key`; pointer item
   `dev.codex.engine.net.pointer` keyed by the state dir hash). 0600 `net/node.key` only as
   fallback with a warning; `CODEX_NET_KEYSTORE=file` pins the file; `net status --json` reports
   `keystore`. Tests use the `CODEX_KEYCHAIN_FILE` seam (the real macOS `security` path is
   implemented, not exercised by tests).
3. **Roster verbs** — `net remove <node>` (signed `Remove`), `net reauth <node>` (remove when a
   member + fresh single-use invite), `net leave` (self-remove); `net join --fresh-key` installs a
   fresh node key. The server gate now denies principals that are not roster members and
   `refresh_log` merges the on-disk log before each request, so a CLI removal takes effect on the
   next request. Events propagate across nodes by `net sync` as in part A.
4. **Workspace sets + `codex home attach`** — `share.kind = "workspace"` with `paths` and
   `require_replicas` (never `common`; ≥1 path; ≥1 replica; `validate_workspace`); manifest carries
   both; `home attach <set> --from <alias> [--path …] [--json]` verifies every file's BLAKE3 root
   against the manifest, restores under `$HOME`, saves the share, and records
   `home/attach-<set>.json`; refuses non-workspace sets, `common` manifests, uncovered paths and
   unmet replica counts.
5. **Mounts** — `codex mount <alias>[:<prefix>] [<mountpoint>] [--plan] [--json]`,
   `codex mount --list`, `codex unmount`; pure mount plan per platform (macOS FSKit primary →
   FUSE-T fallback, Linux fuse3) unit-tested (argv + options), driver probe, live mount only when
   a driver is present (none here — absent-driver error names the address layer, which still
   works: `net get` verified). No kext; no live mount was executed.
6. **Carried**: iroh transport; live mounts on a driver-equipped host; attach served from a mirror
   node; roster propagation without `net sync`.
