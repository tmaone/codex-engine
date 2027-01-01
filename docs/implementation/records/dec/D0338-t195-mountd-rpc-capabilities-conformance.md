---
id: "D338"
type: "dec"
title: "T195 (ORD-191) `codex-mountd` (the per-user mount daemon owning the volume set, one framed RPC endpoint per volume, restore on start), the codex-vfs RPC + client + capability model + `home` source + the conformance suite, `codex-mount-fuse` as a pure RPC client, `codex mount status --json` reporting the adapter's declared capabilities; the netnode pending-entry assembly fix"
status: "agreed"
defined_in: "37.7 remote filesystem access; 37.9 the network-resident home; 2-R100 §13 the transport-neutral mount architecture, §13.1 layers and the conformance suite"
reason: "ORD-191 (T195) delivered; tests/MOUNT-CORE-EXIT.md; results docs/implementation/plans/MOUNT-CORE-RESULTS.md"
refs: ["37.7", "37.9", "2-R100"]
---

ORD-191 delivered; `tests/MOUNT-CORE-EXIT.md` is the acceptance record, the account is
`docs/implementation/plans/MOUNT-CORE-RESULTS.md`.

1. **The daemon owns the volume set** (2-R100 §13.1). `crates/codex-mountd` (new, lib + bin)
   opens a volume per `mount` / `home attach`, serves **one RPC endpoint per volume** over
   `/tmp/codex-mountd-<16 hex of the state dir>/<id>.sock`, closes it on `unmount` / `detach`, and
   restores the persisted set (`<state>/mountd/volumes.json`) on start with the same volume ids.
   The control socket (`control.sock`, 0700 dir, 0600 socket, one request per connection):
   `ping {version}` → `{pong, pid, version}`, `mount {source}` → `{volume, socket, source, name,
   kind, read_only, capabilities, state}`, `unmount {volume}`, `list`, `stop`. `Source` is
   `share {alias, share, prefix, read_only}` or `home {alias, set}`. The opener is injected
   (`with_opener`) so the daemon's unit tests mount an in-memory volume; the production opener is
   `ShareSource` / `HomeSource` — the FS work stays in `codex-vfs` through the netnode client, the
   gate and the audit.
2. **The RPC is the transport-neutral op set** (`codex-vfs::rpc`): length-delimited frames (u32
   LE + compact JSON), `RPC_VERSION = 1`, bytes as hex; requests `hello`, `info`, `ping`,
   `lookup`, `getattr`, `readdir`, `read`, `write`, `flush`, `create`, `unlink`, `mkdir`, `rmdir`,
   `rename`, `truncate`, `statfs`, `getxattr`, `setxattr`, `listxattr`; responses carry either a
   value or `{code, errno, message}` where the code is the typed `VfsError::code()`
   (`E_NOT_FOUND`, `E_NOT_DIR`, `E_IS_DIR`, `E_EXISTS`, `E_NOT_EMPTY`, `E_READ_ONLY`,
   `E_GRANT_DENIED`, `E_INVALID`, `E_UNSUPPORTED`, `E_IO`). A read-only endpoint refuses every
   mutating op with `E_READ_ONLY` before the volume is called. `RemoteVolume` (`codex-vfs::remote`)
   is the client library implementing `Volume`; `codex-mount-fuse` is now only that client plus
   the libfuse translation (`--socket` is required; `--capabilities --json` prints the declared
   set without FUSE-T; `getxattr` forwards to the volume, `-ENOTSUP` = 45 for `E_UNSUPPORTED`).
3. **The capability model** (`codex-vfs::caps`): `Capabilities { xattr, symlinks, locks,
   notifications, case_sensitive, rename_dirs }`; `fuse_t()`, `share()`, `memory()`,
   `adapter(name)`, `missing()`, `require_xattr` / `require_rename_dirs` → `E_UNSUPPORTED`. The
   `Volume` trait's xattr methods default to `E_UNSUPPORTED` (never a silent `Ok(None)`). The
   declared set is reported by `codex mount status --json` (`capabilities` for the adapter and per
   mount, the volume's own set in `mountd.volumes[]`), and the helper prints the same set for
   `--capabilities`.
4. **The conformance suite** (`codex-vfs::conformance`, one runner, every adapter): `run`,
   `run_in` (fixture inside a declared root, for `home`), `run_with_style` (unsupported-op
   style), `expect_refusals` (the gate refusal leg). Fifteen checks: root dir + listing, mkdir,
   create/write/flush/read/lookup/size, offset reads + EOF, readdir, truncate down/up, statfs,
   rename + unlink twice, rmdir non-empty/empty, the error taxonomy (missing, read of a dir,
   `..` escape), xattr round-trip or `E_UNSUPPORTED`, directory rename carried or
   `E_UNSUPPORTED`. Targets: `MemVolume` (CI), `MemVolume` behind the RPC, the `share` and `home`
   sources over mountd + RPC, and the FUSE-T adapter through the mounted filesystem (`PosixVolume`
   in `crates/codex-cli/tests/mount_conformance.rs`). `UnsupportedStyle::Refused` exists because
   FUSE-T's NFS front-end returns `EACCES` where the adapter answers `-ENOTSUP`: the typed form
   is asserted at the adapter/RPC boundary, the refusal on the POSIX side.
5. **The `home` source** (`codex-vfs::home::HomeSource`): a workspace set as a volume — `kind ==
   "workspace"`, declared `paths`, prefix must be empty; only the declared roots and their trees
   are visible (`.config` as an ancestor of `.config/fish`, `notes`); a read outside is
   `NotFound`, a write outside is `PermissionDenied` (`E_GRANT_DENIED`). `codex home attach`
   mounts it through mountd (`Source::Home`); a failure to open is `E_MOUNT_SOURCE`
   (`state: "source-failed"`).
6. **`codex mount` keeps the mount live through the daemon**: `ensure_mountd` starts
   `codex-mountd serve --state-dir …` detached when the control socket does not answer (5 s
   ping deadline; the daemon inherits the environment, which is how `CODEX_KEYCHAIN_FILE` reaches
   the node key), `open_volume` answers the endpoint, `plan_for` carries `--socket`, and the mount
   record holds `volume`, `volume_name`, `volume_kind`, `capabilities`; a helper failure closes
   the volume again. `unmount` and `home detach` close the volume after the mount ends. The live
   mount from ORD-190 now runs over the RPC and still passes (`mount_live.rs`).
7. **Two defects fixed / one recorded**:
   - Fixed at the root (`codex-netnode`, `server.rs::apply_manifest`): a pending entry whose
     blocks were already in the blob store (an empty file, or content that arrived before) waited
     for an unrelated `BLOB_PUT` and never assembled, while the peer had accepted the `SHARE_PUT`.
     Pending entries of the share whose blocks are all present are assembled right after the
     share is saved. Out-of-list file, touched because it is the root cause of `home` writes
     silently never landing.
   - Fixed (`codex-vfs`, `ShareSource::rmdir`): a pending-created child (`dirty`) did not count as
     non-empty.
   - Recorded, not fixed: the blob store is keyed by the plaintext block id while a confidential
     share stores its own ciphertext, so two confidential shares on one node with identical
     content collide and the second one's assembly fails `E_INVALID` (block authentication). With
     the assembly fix this is an honest typed error; the conformance fixture keeps its content
     unique per run; the fix (key-scoped blob ids in `codex-netnode`) is carried in NEXT-STEPS.
8. **Scope note**: the order's allowed paths did not list `crates/codex-netnode` or
   `crates/codex-cli/Cargo.toml`; the netnode change is the root-cause fix of item 7 (a few lines
   in `apply_manifest`), the Cargo change adds the `codex-vfs` dependency the CLI needs. Nothing
   else outside the paths was touched (`data/`, the address layer, the driver preference, FSKit,
   the 9p adapter, `xattr`/symlinks/locks are untouched; every transport here declares them
   absent).
