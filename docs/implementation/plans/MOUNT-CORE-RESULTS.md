# MOUNT-CORE-RESULTS — `codex-mountd`, the local RPC, the capability model, the conformance suite (T195 / ORD-191)

Date: 2027-01-01 · Order: ORD-191 (T195) · Record: D338 · Exit: `tests/MOUNT-CORE-EXIT.md`
Host: macOS 27.3.1 arm64 (Apple M1), rustc 1.101.0; FUSE-T 1.2.9 installed
(`/usr/local/lib/libfuse-t.dylib`, `/usr/local/include/fuse`).

## What landed

1. **`codex-vfs` grew the transport layer that sits between the core and the adapters**
   (`crates/codex-vfs`):
   - `src/caps.rs` — the **capability model**: `Capabilities { xattr, symlinks, locks,
     notifications, case_sensitive, rename_dirs }` with `fuse_t()`, `share()`, `memory()`,
     `adapter(name)`, `missing()`, `require_xattr(adapter)`, `require_rename_dirs(adapter)`
     (both answer `VfsError::Unsupported`, i.e. `E_UNSUPPORTED`). `Volume::capabilities()`
     returns `Option<Capabilities>` (default `None`).
   - `src/rpc.rs` — the **local RPC**: length-delimited frames (`u32` little-endian length +
     compact JSON), `RPC_VERSION = 1`, `MAX_FRAME = 16 MiB`, bytes as lowercase hex. `Request`:
     `hello`, `info`, `ping`, `lookup`, `getattr`, `readdir`, `read`, `write`, `flush`, `create`,
     `unlink`, `mkdir`, `rmdir`, `rename`, `truncate`, `statfs`, `getxattr`, `setxattr`,
     `listxattr`. `Response { ok, value | error: {code, errno, message} }`; `VfsError::code()`
     (`E_NOT_FOUND`, `E_NOT_DIR`, `E_IS_DIR`, `E_EXISTS`, `E_NOT_EMPTY`, `E_READ_ONLY`,
     `E_GRANT_DENIED`, `E_INVALID`, `E_UNSUPPORTED`, `E_IO`) and `VfsError::from_rpc` round-trip
     losslessly (code + errno). `dispatch` refuses every mutating op with `E_READ_ONLY` when
     `Info` says `read_only`; `serve_connection` answers until the client closes.
   - `src/remote.rs` — `RemoteVolume`: the RPC **client library** (`connect(socket)` → `Hello`
     + `Info`, `info()` / `capabilities()`), implementing `Volume`; the FUSE adapter is this
     client plus the libfuse translation.
   - `src/control.rs` — the **`codex-mountd` control protocol** (`CONTROL_VERSION = 1`):
     `ping {version}` → `{pong, pid, version}`, `mount {source}` → `{volume, socket, source,
     name, kind, read_only, capabilities, state}`, `unmount {volume}`, `list` → `{daemon,
     volumes}` (and `{daemon}` also on the `mount status` path), `stop`. `Source`:
     `share {alias, share, prefix, read_only}` | `home {alias, set}`. Runtime paths:
     `/tmp/codex-mountd-<16 hex FNV-1a of the state dir>` (0700; `control.sock`, `<id>.sock`) —
     Unix socket paths are capped at 104 bytes on macOS and a test state dir is long; the set is
     persisted at `<state>/mountd/volumes.json`.
   - `src/mem.rs` — `MemVolume`, the in-memory transport (`seed`, `refuse_writes`,
     `set_read_only`, `content`, `paths`); the CI conformance target and the fixture for the
     mountd tests.
   - `src/home.rs` — the **`home` source**: `HomeSource` wraps `ShareSource` over a workspace set
     (`kind == "workspace"`, declared `paths`, prefix must be empty) and shows only the declared
     roots and their trees (`visible` = root, under a root, or an ancestor of one); a read
     outside is `NotFound` (invisible), a write outside is `PermissionDenied`
     (`E_GRANT_DENIED`), a directory rename is `E_UNSUPPORTED`.
   - `src/conformance.rs` — the **conformance suite**: `run(target, volume, caps)`,
     `run_in(..., base)` (fixture inside a declared root, for the `home` source),
     `run_with_style(..., UnsupportedStyle)`, `expect_refusals(target, volume, existing)`;
     `Report { target, caps, checks }`. Checks: root is a dir; root listing; mkdir + dir getattr;
     create + write at two offsets + flush + read back + lookup + size; offset reads and EOF;
     readdir; truncate down and up (zero-filled); statfs; rename (file) + unlink twice; rmdir of
     a non-empty dir → `NotEmpty`, of an empty dir → ok; the error taxonomy (missing path,
     read of a directory, path escape `..` → `Invalid`); xattr either round-trips
     (`caps.xattr`) or `E_UNSUPPORTED`; a directory rename either works (`caps.rename_dirs`) or
     `E_UNSUPPORTED`. `UnsupportedStyle::Refused` accepts `EACCES` beside `E_UNSUPPORTED` where
     a POSIX/FUSE front-end flattens the errno (FUSE-T's NFS backend — see facts below).
   - `src/share.rs`: `kind()`, `workspace_paths()`, `capabilities()`; `rmdir` now counts a
     pending-created child (`dirty`) as non-empty; `Volume::getxattr/setxattr/listxattr` default
     to `E_UNSUPPORTED` (a volume without the xattr capability never answers `Ok(None)`).
2. **`crates/codex-mountd`** (new; lib + bin): the **mount daemon**.
   - `Daemon` owns the **volume set**: `with_opener(state_dir, opener)` (the opener is injected so
     tests mount an in-memory volume; `open_source_default` opens `share` → `ShareSource`,
     `home` → `HomeSource`), `bind_control()` (0700 runtime dir, `control.sock` 0600),
     `restore()` (reads `<state>/mountd/volumes.json`, re-opens each source, keeps the volume id
     so the endpoint path is stable across a restart; a source that fails is listed as
     `state: error: …`), `handle(ControlRequest)`, `serve_control(listener)`, `list_json()`,
     `cleanup()`.
   - One accept thread per volume: each connection is answered by `rpc::serve_connection` with
     the volume's `Info` (`name`, `kind`, `read_only`, `protocol`, `capabilities`); `unmount`
     stops the thread, removes the socket, persists the set.
   - `mount` is idempotent per source (same source → the same volume). Ids are `v1`, `v2`, ….
   - Bin: `codex-mountd <serve|status|stop> [--state-dir <dir>] [--json]`.
3. **`crates/codex-mount-fuse` is now a pure RPC client** (no semantics): `--socket <endpoint>`
   is required (`--capabilities [--json]` prints the declared capability set and exits 0,
   without FUSE-T). The libfuse callbacks answer from a `RemoteVolume`; `codex_fs_getxattr`
   forwards to `Volume::getxattr` (so `E_UNSUPPORTED` → `-ENOTSUP` = 45, `Ok(None)` → `-93`
   `ENOATTR`, a value is copied with `ERANGE` for a short buffer). `--node`, `--addr`, `--share`,
   `--prefix` are accepted for the log line; the endpoint's `Info` is the authority for name,
   kind, read-only and capabilities. The `build.rs` probe and the `E_MOUNT_NO_DRIVER` stub are
   unchanged.
4. **`codex mount` / `codex home attach` / `codex unmount`** (`crates/codex-cli/src/mount_cmd.rs`,
   `home_cmd.rs`): `ensure_mountd` (start `codex-mountd serve --state-dir …` detached when the
   control socket does not answer — the daemon inherits the environment, so the credential-store
   variables follow the state dir — and wait up to 5 s for the ping), `open_volume(state_dir,
   &Source)` → `{volume, socket, …}`, `close_volume`. `plan_for` takes the endpoint (`--socket`)
   in `MountRequest`/`MountPlan`; `--plan` shows the placeholder `<codex-mountd volume socket>`
   (the plan stays pure). `mount_via_plan` records `volume`, `volume_name`, `volume_kind` and
   `capabilities` in the mount registry and closes the volume again when the helper fails to
   mount. `unmount_mountpoint` and `run_unmount` close the volume after the mount ends.
   `codex mount status --json` adds `capabilities` (the adapter's declared set via
   `Capabilities::adapter(driver)`), `mountd: {pid, running, volumes[]}` and per-mount
   `volume`/`capabilities`; the text status prints `capabilities:` and a `mountd:` line.
   `home_cmd::mount_view` opens the `home` source in mountd (`Source::Home { alias, set }`), a
   failure there is the typed `E_MOUNT_SOURCE` with `state: "source-failed"`.
   `crates/codex-cli/Cargo.toml` gains the `codex-vfs` dependency.
5. **One defect fixed at the root in `codex-netnode`** (`src/server.rs::apply_manifest`): a
   pending entry whose blocks were already in the blob store (an empty file, or content that
   arrived before) waited for an unrelated `BLOB_PUT` and never assembled — the peer accepted the
   `SHARE_PUT` and then served a manifest without the file. After the share is saved, pending
   entries of that share whose blocks are all present are assembled at once.
6. **Tests**:
   - `crates/codex-vfs/tests/conformance.rs` (5): memory transport; its refusal leg; the RPC
     transport (`RemoteVolume` over a Unix socket with `MemVolume` behind it) — suite, refusal
     leg, `E_UNSUPPORTED` for xattr; a read-only endpoint (`Info` says read-only → writes
     `E_READ_ONLY`).
   - `crates/codex-mountd/tests/daemon.rs` (3): control `ping`/`mount`/`list`/`unmount` over the
     real socket with an in-memory source, the endpoint passes the conformance suite, `mount` is
     idempotent, `unmount` removes the socket and the persisted entry, `stop` removes the control
     socket; a restarted daemon restores the persisted set and keeps the volume id/path; a failed
     source is `E_MOUNT_SOURCE`, a wrong control version `E_UNSUPPORTED`, an unknown volume
     `E_NOT_FOUND`.
   - `crates/codex-cli/tests/mount_conformance.rs` (2): the `share` source over mountd + RPC
     (suite + xattr/rename-dir `E_UNSUPPORTED` + the gate refusal leg with the `SHARE_PUT deny`
     audit line); the `home` source (declared roots only: `.config`, `notes`; `outside.txt`
     invisible and refused; the suite inside `/notes`); the FUSE-T adapter through the mounted
     filesystem (`PosixVolume` over the mountpoint, `UnsupportedStyle::Refused`, denied write
     leaves nothing, clean unmount). Skips where FUSE-T is absent (the share/home test does not).
   - `crates/codex-cli/tests/mount_live.rs` updated for the RPC path (the plan names `--socket`,
     the mount record carries `volume`/`socket`/`capabilities`, status shows `mountd` with one
     serving volume and none after unmount, the helper's `--capabilities --json` is asserted);
     its `Cleanup` guard now stops the mount daemon of every state dir touched.

## Facts found live (and the decisions they led to)

1. **FUSE-T's NFS front-end flattens `-ENOTSUP` to `EACCES`.** A directory rename through the
   mount returns errno 13 although the adapter answers the FUSE op with `-45`; `xattr -p` through
   the mount does not report "not supported". The typed `E_UNSUPPORTED` holds at the adapter and
   on the RPC/Volume boundary (asserted there: share, home, memory, mountd); the POSIX side is
   asserted as a refusal (`UnsupportedStyle::Refused`, see `conformance.rs`).
2. **A pending `SHARE_PUT` entry with its blocks already present never assembled** (netnode
   `apply_manifest`). It shows up the moment two shares on one node carry the same content: the
   second share's `wanted` is empty, no `BLOB_PUT` follows, and the peer's manifest never shows
   the file while the local volume believes it committed. Fixed at the root (`server.rs`, item 5):
   after saving the share, pending entries whose blocks are all on disk are assembled
   immediately; an empty file (no blocks) now lands on the first `SHARE_PUT`.
3. **Cross-share blob collision for confidential shares (recorded defect, not fixed here).** The
   node's blob store is keyed by the plaintext block id (`net/blobs/<id>`), while a confidential
   share stores ciphertext encrypted with its own key. Two confidential shares on one node with
   identical content therefore share a blob path with different ciphertexts: the second share's
   assembly fails its block authentication (`E_INVALID: the share key does not authenticate this
   block`) — with the item-2 fix that failure is now honest and typed; before it, the write
   silently never landed. The conformance fixture keeps its content unique per run (the fixture
   name is part of the written bytes) so the suite stays a test of the interfaces, and the defect
   is recorded in D338 and NEXT-STEPS (key-scoped blob ids in `codex-netnode`).
4. **`rmdir` on a share ignored pending creates.** `ShareSource::rmdir` checked `files` and
   `dirs` but not `dirty`, so `rmdir` of a directory with a just-created file succeeded. Fixed
   (the conformance suite's `rmdir_non_empty` check failed on it first).
5. **`getxattr` defaults**: a volume that does not carry xattrs answers `E_UNSUPPORTED`, not
   `Ok(None)` — otherwise a declared-absent capability would look like "no attributes" instead of
   the typed gap the capability model promises.
6. **The daemon inherits the environment of the process that starts it.** For the node key in
   the credential store that means `CODEX_KEYCHAIN_FILE` (and `HOME`) must be in the environment
   of `codex mount` / `home attach` when mountd is spawned; the CLI passes its own environment
   through (verified: a test-spawned daemon without it reports `io: no node key in the state
   directory`).
7. **Unix socket paths are capped at 104 bytes** on macOS: the runtime dir is
   `/tmp/codex-mountd-<16 hex>` derived from the state dir (a test state dir under
   `/var/folders/…` is already ~85 bytes).
8. **`codex-mountd` cleans its runtime dir on `stop`** (the daemon's control loop sees the flag,
   `cleanup()` unlinks sockets and the dir). A `SIGTERM` leaves the dir behind; the next start
   removes a stale control socket before binding and re-binds volume sockets under the same ids.

## What is not in this order

- FSKit (ORD-193), the 9p adapter (ORD-194), the engine split (ORD-195), the graph/control-fs
  sources (ORD-192), `xattr`/symlinks/locks/notifications (declared absent by every transport
  here), the key-scoped blob ids for confidential shares (recorded above), `data/`.

**Sign-off (2026-12-31).** Verified by the researcher after the continuation: fmt clean, clippy
`-D warnings` clean, `cargo test --workspace --no-fail-fast` **1322 passed / 0 failed** (1302 +
20 net), no mount left behind, `tests/MOUNT-CORE-EXIT.md` rows 1–5 PASS. Accepted: the root-cause
fix in `crates/codex-netnode/src/server.rs` (pending-assembly, outside the order's paths), and
the carried defect recorded in D0338 — cross-share blob collision for confidential shares (the
blob store is keyed by the plaintext block id while each share encrypts with its own key →
key-scoped blob ids in `codex-netnode`). Commit `6f191dc`. Closed; next is ORD-192 (the mountable
sources — the graph control filesystem and the read-only sources).
