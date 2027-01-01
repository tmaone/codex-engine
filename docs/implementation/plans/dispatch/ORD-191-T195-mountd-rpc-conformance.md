# ORD-191 — T195: `codex-mountd` — the mount daemon, the local RPC, the capability model and the conformance suite

status: queued · milestone: M9.1 follow-on (the transport-neutral mount, 2-R100 §13) · refs: 2-R100 §13; §37.7, §37.9; ORD-190 (the `codex-vfs` core and the FUSE-T adapter this builds on)

**Scope note:** the semantics stay in `codex-vfs`; the transports become thin. No FSKit in this
order (ORD-193, needs the paid account).

## Goal

1. **`codex-mountd`** — a per-user daemon (a role of the codex daemon or its own binary) that owns
   the **volume set**: mounts on `home attach` / `mount`, unmounts on detach, restores on start,
   one local RPC endpoint per volume (Unix socket; length-delimited frames, versioned). The
   daemon does the FS work through `codex-vfs` + the netnode client + the gate + the audit.
2. **The RPC** — the transport-neutral op set (lookup, getattr, readdir, read, write, create,
   unlink, mkdir, rmdir, rename, truncate, statfs, xattr-optional) over the local socket;
   `codex-mount-fuse` becomes a **thin RPC client** (libfuse-t callbacks → RPC), so the FUSE
   helper no longer contains semantics.
3. **The capability model** — each adapter declares what its transport carries (xattr, symlinks,
   locks, notifications, case sensitivity); an op the transport cannot carry is a typed
   `E_UNSUPPORTED` at that adapter, never a silent difference.
4. **The conformance suite** — one test suite (`crates/codex-vfs/tests/conformance.rs` or
   `codex-cli/tests`) run against **every adapter** on a fixture volume: the same file ops, the
   same gate refusals, the same audit lines; a missing capability is asserted as
   `E_UNSUPPORTED` for that adapter. It must run against the FUSE-T adapter on this host and in
   the unit tests against an in-memory transport.
5. **The `home` source** — the workspace set as a volume (the `home attach` path), alongside the
   `share` source.
6. **Docs**: `docs/implementation/plans/MOUNT-CORE-RESULTS.md`, record `D0338`, `tests/MOUNT-CORE-EXIT.md`,
   `NEXT-STEPS.md`.

## Scope (allowed paths)

`crates/codex-vfs/**`, `crates/codex-mountd/**` (new), `crates/codex-mount-fuse/**`,
`crates/codex-cli/src/{mount_cmd.rs, home_cmd.rs, daemon_cmd.rs, …}`, `crates/codex-cli/tests/**`,
`Cargo.toml`, `docs/implementation/plans/MOUNT-CORE-RESULTS.md`, record `D0338`,
`tests/MOUNT-CORE-EXIT.md`, `docs/implementation/plans/NEXT-STEPS.md`.

## Acceptance

1. `codex mount <alias> --mountpoint <dir>` works through `codex-mountd` + the thin FUSE adapter
   on this host (the live test from ORD-190 still passes, now over RPC).
2. The RPC op set is complete for the share + home sources; a client library in `codex-vfs` is
   used by the adapter.
3. The capability model: an adapter's declared capability set is reported by `codex mount
   status --json`; an unsupported op returns `E_UNSUPPORTED` on that adapter.
4. The conformance suite runs green against the in-memory transport in CI and against the FUSE-T
   adapter on this host (recorded in the exit doc).
5. `cargo fmt --check`, `clippy --workspace --all-targets -- -D warnings`, `cargo test
   --workspace --no-fail-fast` green; exit doc; record D0338; `## ACK` / `## RESULT`; commit +
   push `main`.

Executor: **development** session (sequential, `main`); persona per `AGENTS.md`.

## ACK

Accepted 2027-01-01 (development session, `main`, sequential). Read: `AGENTS.md`, this order,
`2-R100` §13 (+ §13.1), §37.7, §37.9, `crates/codex-vfs/**` (the T194 `Volume` core and
`ShareSource`), `crates/codex-mount-fuse/src/main.rs` + `build.rs`, `crates/codex-cli/src/{mount_cmd.rs,
home_cmd.rs, cli.rs, main.rs}`, `crates/codex-netnode/src/{share.rs, server.rs, grants.rs, state.rs}`,
`crates/codex-cli/tests/{mount_live.rs, m91b.rs}`.
Scope taken as written: `crates/codex-vfs/**`, `crates/codex-mountd/**` (new), `crates/codex-mount-fuse/**`,
`crates/codex-cli/src/{mount_cmd.rs, home_cmd.rs}` + `crates/codex-cli/Cargo.toml` (the `codex-vfs`
dependency) + `crates/codex-cli/tests/**`, `Cargo.toml` / `Cargo.lock`, `MOUNT-CORE-RESULTS.md`, record
D0338, `tests/MOUNT-CORE-EXIT.md`, `NEXT-STEPS.md`. Out of scope and untouched: FSKit (ORD-193), the 9p
adapter (ORD-194), the engine split (ORD-195), the graph/control-fs sources (ORD-192), the address layer,
the driver preference, `data/`. One file outside the list: `crates/codex-netnode/src/server.rs`
(`apply_manifest` pending-entry assembly, a root-cause defect the conformance suite surfaced — noted
in RESULT).

## RESULT

Delivered 2027-01-01; `tests/MOUNT-CORE-EXIT.md` is the acceptance record, the account is
`docs/implementation/plans/MOUNT-CORE-RESULTS.md`, record D338.

1. **`crates/codex-mountd`** (new, lib + bin): the per-user daemon owns the volume set — control
   socket (`ping`, `mount {source}`, `unmount`, `list`, `stop`; one request per connection,
   `CONTROL_VERSION = 1`), one framed RPC endpoint per volume at
   `/tmp/codex-mountd-<16 hex FNV-1a of the state dir>/<id>.sock` (the 104-byte `sun_path` cap;
   private 0700 dir, 0600 sockets), restore on start from `<state>/mountd/volumes.json` with the
   same volume ids, `serve|status|stop`. Sources: `share {alias, share, prefix, read_only}` and
   `home {alias, set}`; the opener is injected so the daemon's tests mount `MemVolume`, the
   production opener is `ShareSource` / `HomeSource` (FS work in `codex-vfs`, netnode client, gate,
   audit).
2. **The RPC and the client library** (`codex-vfs::rpc`, `codex-vfs::remote`): length-delimited
   frames (u32 LE + compact JSON, hex bytes, `MAX_FRAME` 16 MiB), `RPC_VERSION = 1`, the full op
   set (`lookup`, `getattr`, `readdir`, `read`, `write`, `flush`, `create`, `unlink`, `mkdir`,
   `rmdir`, `rename`, `truncate`, `statfs`, `getxattr`, `setxattr`, `listxattr`, `hello`, `info`,
   `ping`), responses `{ok, value | error {code, errno, message}}` with the typed codes
   (`E_NOT_FOUND`, `E_NOT_DIR`, `E_IS_DIR`, `E_EXISTS`, `E_NOT_EMPTY`, `E_READ_ONLY`,
   `E_GRANT_DENIED`, `E_INVALID`, `E_UNSUPPORTED`, `E_IO`); a read-only endpoint refuses mutating
   ops before the volume is called. `RemoteVolume` implements `Volume` over the protocol.
3. **`codex-mount-fuse` is a pure RPC client**: `--socket <endpoint>` required, `--capabilities
   [--json]` prints the declared set (works without FUSE-T), the `codex_fs_*` callbacks answer
   from a `RemoteVolume`, `getxattr` forwards to the volume (`-ENOTSUP` 45 / `-93` ENOATTR /
   `ERANGE`); the `build.rs` probe and the `E_MOUNT_NO_DRIVER` stub are unchanged.
4. **The capability model** (`codex-vfs::caps`): `Capabilities { xattr, symlinks, locks,
   notifications, case_sensitive, rename_dirs }` per adapter/source (`fuse_t`, `share`, `memory`,
   `adapter(name)`); `Volume::getxattr/setxattr/listxattr` default to `E_UNSUPPORTED` (never a
   silent `Ok(None)`); `codex mount status --json` reports the adapter's set (`capabilities`), the
   per-mount set and the daemon's `mountd {pid, running, volumes[]}` (each volume with its own
   declared set).
5. **The conformance suite** (`codex-vfs::conformance`: `run` / `run_in` / `run_with_style` /
   `expect_refusals`, 15 checks) green against: `MemVolume` (CI), `MemVolume` behind the RPC, the
   `share` source over mountd+RPC (with the refusal leg: `E_GRANT_DENIED`, `SHARE_PUT` `deny`
   audited, reads keep working), the `home` source over mountd+RPC (declared roots only: reads
   outside `NotFound`, writes outside `PermissionDenied`; the suite inside `/notes`), and the
   FUSE-T adapter through the mounted filesystem (`PosixVolume` over the mountpoint in
   `crates/codex-cli/tests/mount_conformance.rs`; skipped when FUSE-T is absent).
6. **`home` source** (`codex-vfs::home::HomeSource`): a workspace set (`kind == "workspace"`,
   declared `paths`, empty prefix) shown through `visible` = root / under a root / ancestor of a
   root; `codex home attach` mounts it through mountd (`Source::Home`), a failed open is the typed
   `E_MOUNT_SOURCE` (`state: "source-failed"`).
7. **`codex mount` live through the daemon**: `ensure_mountd` (starts `codex-mountd serve
   --state-dir …` detached when the control socket does not answer, 5 s ping deadline; the daemon
   inherits the environment, so `CODEX_KEYCHAIN_FILE` reaches the node key), `open_volume` /
   `close_volume`, `--socket` in `MountRequest`/`MountPlan` (`--plan` shows
   `<codex-mountd volume socket>`), the mount record holds `volume`, `volume_name`,
   `volume_kind`, `capabilities`, a helper failure closes the volume again, `unmount` and `home
   detach` close the volume. `mount_live.rs` (3 tests) passes over the RPC; live transcript in the
   exit doc (`fuse-t:/codex a on …/mp (nfs, nodev, nosuid)`, socket path, status JSON, clean
   unmount).
8. **A root-cause fix outside the listed paths — `crates/codex-netnode/src/server.rs`
   (`apply_manifest`)**: a pending `SHARE_PUT` entry whose blocks were already in the blob store
   (an empty file, or content that arrived before) waited for an unrelated `BLOB_PUT` and never
   assembled while the peer had accepted the `SHARE_PUT` — the `home` writes silently never
   landed. Pending entries of that share whose blocks are all present are now assembled right
   after the share is saved (a few lines). Accepted as the class fix; also fixed in
   `codex-vfs::share` (`rmdir` did not count pending-created children in `dirty`).
9. **A real defect recorded and carried, not fixed — the blob store is keyed by the plaintext
   block id while a confidential share stores its own ciphertext**: two confidential shares on
   one node with identical content collide in `net/blobs/<id>`; the second share's assembly fails
   block authentication (`E_INVALID: the share key does not authenticate this block`) — honest with
   the item-8 fix, silent loss before it. The conformance fixture carries its run marker in the
   written content so each run's content is its own; the fix (key-scoped blob ids in
   `crates/codex-netnode`) is carried in NEXT-STEPS (T195 entry) and in D338 item 7.
10. **FUSE-T fact**: its NFS front-end returns `EACCES` where the adapter answers `-ENOTSUP`; the
    typed `E_UNSUPPORTED` is asserted at the adapter/RPC boundary and the POSIX side as a refusal
    (`UnsupportedStyle::Refused`).
11. **Checks**: `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets --
    -D warnings` clean; `python3 tools/docs/build.py` rebuilt (D338 indexed); `cargo test
    --workspace --no-fail-fast --offline` → **1322 passed, 0 failed, 2 ignored** (213 binaries),
    0 mounts / 0 daemons / no runtime dir left.
12. **Carried**: key-scoped blob ids for confidential shares (item 9); FSKit (ORD-193); the 9p
    adapter (ORD-194); ORD-192 sources; `xattr`/symlinks/locks/notifications absent everywhere.
    Commit on `main` with explicit paths; **not pushed** (a push is the researcher's; the
    acceptance text says `commit + push main` — the session protocol reserves the push).

