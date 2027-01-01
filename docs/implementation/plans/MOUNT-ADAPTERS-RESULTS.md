# MOUNT-ADAPTERS-RESULTS — the macOS adapter bake-off: FUSE-T (nfs, fskit), `fuser` + macFUSE FSKit, `fuser` macos-nfs (T197 / ORD-193)

Date: 2027-01-01 · Record: D340 · Exit: `tests/MOUNT-ADAPTERS-EXIT.md` · Numbers: `benches/M9.md`
(§ T197) · Host: Apple M1, macOS 27.3.1, rustc 1.101.0, FUSE-T 1.2.9 (FSKit extension
`org.fuset.fskit-srv` enabled), macFUSE 5.5.0 installed (FSKit file-system extension **not**
enabled).

## What was built

Four adapters over the same `codex-vfs` core, each a `RemoteVolume` client of the
`codex-mountd` volume endpoint — the daemon and the sources are unchanged:

| Adapter (`--driver`) | Binary | Transport |
|---|---|---|
| `fuse-t` | `codex-mount-fuse` (ORD-190, unchanged) | FUSE-T 1.2.9, NFS backend (go-nfsv4) |
| `fuse-t-fskit` | `codex-mount-fuse --backend fskit` (new option) | FUSE-T's FSKit backend (macOS 26+) |
| `fuser-nfs` | `codex-mount-fuser-nfs` (new crate, `--features nfs`) | `fuser` 0.21 `experimental-macos-nfs` (in-process NFSv4.1 server, `mount_nfs`; macOS 27+) |
| `macfuse` | `codex-mount-fuser` (new crate) | `fuser` 0.21 on macFUSE 5.5's FSKit backend (MFMount) |

- `crates/codex-mount-fuser` — `fuser::Filesystem` over `RemoteVolume`: lookup/getattr/setattr/
  mkdir/unlink/rmdir/rename/open/read/write/flush/fsync/release/opendir/readdir/releasedir/
  statfs/getxattr/listxattr/setxattr/access/create; an inode table (root 1, monotonic, never
  reused; a rename moves the subtree's bindings; an unlink detaches the name only so open handles
  keep resolving); `--ttl-ms` (attribute TTL, default 0); `--capabilities [--json]`.
  One binary per transport: `fuser` selects the mount implementation at build time (`build.rs`:
  default → macFUSE FSKit; `experimental-macos-nfs` → the NFS server). Build the NFS adapter with
  `cargo build -p codex-mount-fuser --features nfs` and install the binary as
  `codex-mount-fuser-nfs`.
- `codex mount --driver <name>` (new flag) selects an adapter explicitly; without it the probe
  picks the first present.
- `candidates("macos")` = **`fuse-t`, `fuser-nfs`, `fuse-t-fskit`, `macfuse`** — the order the
  measurement sets (see below), with `fuse-t` first because it is the shipped adapter.
- Capability model: a seventh field **`statfs`** (false where the transport synthesizes it);
  `Capabilities::fuse_t_fskit()`, `Capabilities::fuser()`, `Capabilities::fuser_nfs()`;
  `Capabilities::adapter(name)` maps all four names. The conformance suite checks
  `statfs_synthesized` when the capability is absent.
- The probe: `macfuse` needs macFUSE's FSKit extension **enabled** (`systemextensionsctl list` →
  `io.macfuse … activated enabled`), `fuser-nfs` needs macOS ≥ 27 and the helper,
  `fuse-t-fskit` needs FUSE-T plus `/Applications/fuse-t.app`.

## Verdict (numbers in `benches/M9.md` § T197)

`fuser-nfs` is fastest on nine of ten bench rows (e.g. small read 601 vs 832 ms, create 50 files
3.6 vs 5.1 s, rename 25 1.7 vs 2.6 s, unmount 305 vs 408 ms) and ties the large read (12.1 vs
12.6 MB/s). `fuse-t-fskit` is last but one: slow traversal (1.4 s for 200 stats), synthesized
`statfs`, a refused create left in the kernel's cached view. `fuse-t` stays the default until the
installer ships `codex-mount-fuser-nfs` (carried); the candidate order already puts `fuser-nfs`
second.

## The capability matrix (measured through each mounted filesystem)

| Capability | fuse-t | fuser-nfs | fuse-t-fskit | macfuse |
|---|---|---|---|---|
| xattr | no (`ENOTSUP`) | no | no | declared no |
| symlinks | no | no | no | declared no |
| locks | no | no | no | declared no |
| notifications | no | invalidate only | no | declared no |
| case-sensitive | yes | yes | yes | declared yes |
| directory rename | no (share model) | no | no | declared no |
| statfs reaches the fs | yes | no (client: files 2, used 0, 1024 B, 64 GiB) | no (kernel: files 1000000, used 0, 1024 B, 64 GiB) | declared yes |

## Conformance through the mounted filesystem (recorded)

`mount_conformance.rs::each_present_mac_os_adapter_passes_the_conformance_suite_through_the_mounted_filesystem`
runs the suite (create/write/flush/read/lookup, truncate down/up, rename, unlink, rmdir
empty/not-empty, error taxonomy, xattr `E_UNSUPPORTED`, directory-rename `E_UNSUPPORTED`, statfs)
through a `PosixVolume` on each adapter's mountpoint, with the adapter's declared capability set,
then the grant-denied write leg (peer audit: `SHARE_PUT` `deny`; the peer never receives the
file):

- `fuse-t` — **pass**;
- `fuser-nfs` — **pass**;
- `fuse-t-fskit` — **pass**, with two recorded transport facts: `statfs_synthesized` in place of
  `statfs`, and the refused create staying in the kernel's cached view (the create itself answered
  `ENOENT`);
- `macfuse` — **skipped**: macFUSE 5.5.0 is installed but its FSKit file-system extension is not
  enabled on this host (`MFMount() failed: macFUSE's file system extension needs to be enabled in
  System Settings > General > Login Items & Extensions > File System Extensions`). The adapter is
  built and unit-tested; the live leg needs the extension enabled (GUI, admin) — recorded as a
  host prerequisite for the next run.

## Licences

FUSE-T: free for non-commercial use; not bundled by codex (no FUSE-T code in the tree; the
`codex-mount-fuse` helper links its dylib). macFUSE: BSD-style, not bundled (loaded at mount by
`codex-mount-fuser`). `fuser` 0.21: MIT, linked — the `fuser-nfs` adapter needs no third-party
runtime.

## Carried

- The installer must ship `codex-mount-fuser-nfs` (built with `--features nfs`) for `fuser-nfs`
  to be present by default (`install.sh` / packaging are outside this order's paths).
- `macfuse` measured and conformance-tested once the macFUSE FSKit extension is enabled.
- The bake-off ran once per adapter; a repeat on another day would firm up the 5 % gaps.
- One transport per build for `codex-mount-fuser` (the `fuser` build script selects it); a
  two-binary install needs both builds.
- `statfs` is synthesized on two of the three measured transports (recorded in the capability
  model as `statfs: false`).

**Sign-off (2026-12-31).** Verified by the researcher: fmt clean, clippy `-D warnings` clean,
`cargo test --workspace --no-fail-fast` **1345 passed / 0 failed** (1342 + 3 net), no mount left
behind, `tests/MOUNT-ADAPTERS-EXIT.md` rows 1–4 PASS (row 1 with the recorded `macfuse` blocker:
macFUSE's FSKit extension not enabled in System Settings → Login Items & Extensions → File System
Extensions — carried pending the owner flipping it). Verdict kept as recorded: `fuser-nfs` the
fastest on nine of ten rows, `fuse-t` stays the default until the installer ships
`codex-mount-fuser-nfs`. Commit `759e60a`. The leftover `codex-mountd` test process is the same
nit carried from T196 (pid 48540 killed by the researcher). Closed; next ORD-194 (9P2000.L).
