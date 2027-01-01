---
id: "D340"
type: "dec"
title: "T197 (ORD-193) the macOS adapter bake-off — `fuse-t` (nfs), `fuse-t-fskit`, `macfuse` (fuser 0.21 + macFUSE 5.5 FSKit), `fuser-nfs` (fuser experimental-macos-nfs): one `codex-vfs` core over four transports, the measured candidate order, the capability matrix (a `statfs` field in the model), `codex mount --driver`, the numbers in `benches/M9.md`"
status: "agreed"
defined_in: "37.7 remote filesystem access; 2-R100 §13.1 the capability model, §13.5 roadmap, §14.3 the transport strategy, §14.4 the adapter table"
reason: "ORD-193 (T197) delivered; tests/MOUNT-ADAPTERS-EXIT.md; results docs/implementation/plans/MOUNT-ADAPTERS-RESULTS.md"
refs: ["37.7", "2-R100"]
---

ORD-193 delivered; `tests/MOUNT-ADAPTERS-EXIT.md` is the acceptance record, the account is
`docs/implementation/plans/MOUNT-ADAPTERS-RESULTS.md`, the numbers are in `benches/M9.md` (§ T197).

1. **Four adapters, one core.** The adapters hold no filesystem semantics: each connects to the
   `codex-mountd` volume endpoint as a `RemoteVolume` and maps its transport's callbacks onto the
   `Volume` calls.
   - `fuse-t` — FUSE-T 1.2.9, its NFS backend (go-nfsv4): `codex-mount-fuse` (ORD-190, unchanged);
   - `fuse-t-fskit` — FUSE-T's FSKit backend (`backend=fskit`, macOS 26+): the same helper, a new
     `--backend <nfs|fskit>` option;
   - `macfuse` — `fuser` 0.21 on macFUSE 5.5's FSKit backend (MFMount; no libfuse linkage):
     the new crate `codex-mount-fuser` (`fuser::Filesystem` over `RemoteVolume`, an inode table
     mapping inodes to volume paths);
   - `fuser-nfs` — the same crate built with `--features nfs` (`fuser`'s
     `experimental-macos-nfs`: an in-process NFSv4.1 server over a Unix socket, `mount_nfs`),
     installed as `codex-mount-fuser-nfs` (one transport per build; `fuser` selects it in
     `build.rs`).
2. **The candidate order is the measurement's**: `fuse-t`, `fuser-nfs`, `fuse-t-fskit`, `macfuse`
   on macOS. `fuser-nfs` measured fastest on nine of ten bench rows (1.5–2× over `fuse-t` nfs) and
   the large read a tie (12.1 vs 12.6 MB/s); `fuse-t` stays first because it is the shipped adapter
   the installer carries — `fuser-nfs` becomes the default once the installer ships
   `codex-mount-fuser-nfs` (carried). A host with only some adapters picks the first present.
3. **`codex mount --driver <name>`** selects the adapter explicitly (a candidate for the platform,
   else a validation error); the probe decides the default otherwise. `mount status --json`
   reports `driver`, `candidates` and the adapter's capability set.
4. **The capability model gained `statfs`** (ORD-191's model, a seventh field): `true` where the
   transport forwards `statfs`, `false` where the kernel/client synthesizes it — measured:
   `fuse-t-fskit` answers {files 1000000, block 1024, total 64 GiB, used 0}, `fuser-nfs`
   {files 2, used 0, 1024 B, 64 GiB}. `Capabilities::fuse_t_fskit()` and `fuser_nfs()` carry it;
   `Capabilities::adapter(name)` maps `fuse-t`/`fuse3`, `fuse-t-fskit`, `macfuse`, `fuser-nfs`.
   The conformance suite checks `statfs_synthesized` (it must answer, `block_size != 0`) in place
   of `statfs` when the capability is absent.
5. **Measurement findings recorded as facts of the transports** (not fixed — they are the
   transports'): FUSE-T's FSKit backend does not forward `statfs`; it keeps a refused create in the
   kernel's cached view (the create itself answers `ENOENT`, the peer never receives the file);
   its stat is kernel-cached after the first lookup. The NFS client (fuser-nfs) answers `statfs`
   itself and reports no xattrs; `deadtimeout=0` + `AutoUnmount` are set (macOS drops silent NFS
   mounts after five minutes).
6. **The probe refuses a non-mountable adapter**: `macfuse` requires macFUSE's FSKit file-system
   extension to be *enabled* (`systemextensionsctl list` → `io.macfuse … activated enabled`), not
   just macFUSE installed — on this host the extension is off, so the probe skips `macfuse` and it
   was not measured. `fuser-nfs` requires macOS 27 or later (the NFS server needs the OS's own
   `mount_nfs` and its client).
7. **Licences recorded** (not bundled): FUSE-T free non-commercial (install-time choice, no code
   in the tree, dylib linked by `codex-mount-fuse` only); macFUSE BSD-style, loaded at mount by
   `codex-mount-fuser`; `fuser` MIT, linked — the `fuser-nfs` adapter needs no third-party runtime.
8. **Tests**: adapter conformance through the mounted filesystem for every present adapter
   (`mount_conformance.rs::each_present_mac_os_adapter…`): `fuse-t`, `fuser-nfs`, `fuse-t-fskit`
   pass on this host; `macfuse` skipped (extension off). Unit tests: `codex-mount-fuser` (args,
   mount options, inode table), `codex-mount-fuse` (`--backend`), `caps` (the new sets), the
   candidate order.
