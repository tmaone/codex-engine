---
id: "D297"
type: "dec"
title: "M9.0-C partial (ORD-159, T163): node keys move to the OS credential store via `codex_secrets::keychain` (service `dev.codex.engine.net.<node>`, pointer item per state dir; 0600 file only as fallback); roster verbs `net remove`/`reauth`/`leave` and a gate that denies non-members and refreshes the roster log from disk per request; workspace sets (`share.kind = workspace`, `paths`, `require_replicas >= 1`, never `common`) and `codex home attach` with per-file BLAKE3 verification + recorded result; mount plan per platform (macOS FSKit -> FUSE-T, Linux fuse3) with no-driver error and the address layer as the always-available path; the **iroh transport is NOT delivered** (the `Transport` seam still returns the loopback TCP stream and a real QUIC transport needs an async connection abstraction)"
status: "agreed"
defined_in: "Annex D"
reason: "M9.0-C partial delivery (ORD-159, T163); iroh carried"
refs: ["37", "37.9", "19.2", "19.6"]
---

ORD-159 delivered 2026-12-30 with one acceptance row unmet: 1011 tests; `tests/M9.0-C-EXIT.md`.

- Key store: `crates/codex-netnode/src/keystore.rs` over `codex_secrets::keychain` (one keychain
  abstraction, no second one). `CODEX_NET_KEYSTORE=file` pins the file; `CODEX_KEYCHAIN_FILE` is
  the hermetic seam used by tests.
- Roster: `remove`/`reauth`/`leave` append signed events locally (propagation stays `net sync`);
  `--fresh-key` on `net join` installs a fresh key for readmission; the server gate denies a
  principal that is not a roster member and merges the on-disk log before each request.
- Workspace sets: `validate_workspace` (refuse `common`, need a path and a replica), manifest
  carries `paths`/`require_replicas`; `home attach` verifies every file's root and records
  `home/attach-<set>.json`.
- Mounts: `mount_cmd.rs` — plan is pure and unit-tested per platform; absent driver → clear error,
  address layer unaffected; no kext.
- **Carried**: the iroh transport (`IrohTransport` is still the not-compiled seam; no iroh pair
  test), live mounts on a host with a driver (none installed here), attaching from a mirror node,
  and roster propagation without an explicit `net sync`.

**Follow-up (ORD-159b, T163b — 2026-12-30): the iroh transport now exists.** `IrohTransport` is
built on `iroh` 1.7.0: the endpoint key is the node's Ed25519 seed, so the endpoint id IS the node
id (checked at bind); tickets are `iroh:` + JSON `{node, endpoint}`; `presets::Minimal` is the
local-only mode (no relay/discovery, loopback), `N0` the production preset. `tests/m90c_iroh.rs`
runs two daemons over iroh and exchanges `CAPS` + `GET`. The M9.0-C acceptance row 1 is met; live
mounts with a driver, attach-from-mirror, the relayed path and libp2p remain carried.
