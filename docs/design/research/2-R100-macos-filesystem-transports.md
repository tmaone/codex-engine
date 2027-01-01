# 2-R100 — User-space filesystem transports on macOS for the codex mount: FSKit, FUSE-T, macFUSE, NFS, File Provider

**Date:** 2026-12-31 · **Status:** draft (owner review) · **Related:** spec §37.7 (remote filesystem access), §37.9 (the network-resident home), SR-14/SR-15; ORD-159/T163 (`codex mount` plan, `crates/codex-cli/src/mount_cmd.rs`), ORD-184/T188 (`codex home attach`), D297, D331; host: macOS 27.3.1, FUSE-T 1.2.9 installed

---

## 1. Executive summary

The codex mount is an **optional convenience view** over the address layer (`node.<alias>.*`): the
spec (§37.7) already names the design — **FSKit primary, FUSE-T fallback, no kernel extension,
macFUSE's kext path not used**. What the code has today is the *plan*: `mount_cmd.rs` computes a
driver-agnostic argv (`codex-mount-fuse --driver fuse-t|fuse3 …`, `codex-mount-fskit …`) and
detects a driver; **the two helper binaries do not exist yet** — the mount is a typed gap
(`E_MOUNT_NO_DRIVER`), and the address layer carries every read/write.

This report evaluates the transports that could close that gap on macOS 27, and what each would
unlock beyond it:

1. **FUSE-T (installed, 1.2.9) — the shortest path to a working mount.** A kext-less runtime that
   converts FUSE protocol to a local NFSv4 (default), SMB3, or FSKit backend and lets macOS's own
   `mount` mount the volume. It exposes a **libfuse-compatible C ABI** (`libfuse-t.dylib`,
   headers in `/usr/local/include/fuse`), so a Rust helper needs a libfuse binding (or a small C
   shim) — **`fuser` does not support FUSE-T** (its README says so explicitly). Licence: free for
   non-commercial use, **commercial use or bundling requires a licence from the author**; the
   forked libfuse part is LGPL. Known limits: locks WIP, notifications only on the SMB backend,
   no ioctl/bmap/fallocate, attribute-cache pathologies under `find` (mitigated by
   `-o noattrcache`). Effort: **one order** (helper + live mount test).
2. **macFUSE 5.5 FSKit backend through `fuser` — the pure-Rust path.** `fuser` 0.21 mounts on
   macOS 27 with **macFUSE 5.5.0+ via its FSKit backend** (no kext, no Recovery Mode), speaking
   FUSE protocol 7.19; the user must enable the file-system extension in System Settings. It also
   has an **experimental `macos-nfs` feature** that needs no macFUSE at all (NFSv4.1 served from
   the process over a Unix socket, mounted with `mount_nfs`; no xattrs, no supplementary groups,
   5-minute deadtimeout unless `deadtimeout=0`). Effort: **half an order** plus a user install.
3. **FSKit directly (our own module) — the proper, modern, Apple-blessed path.** A Swift app
   extension (`com.apple.fskit.fsmodule`, `FSUnaryFileSystem` + `FSVolume` operations) inside a
   signed app; `FSGenericURLResource` (a `codex://…` URL scheme) is the resource type Apple
   designed for a network file system; mounted with `mount -F -t <shortname>` (Terminal) or, on
   macOS 27, `FSClient.mountSingleVolume` (needs `com.apple.developer.fskit.mount`). It is the
   only path that is **App Store-compatible** and needs **no third-party runtime**. The costs:
   a **restricted entitlement** (`com.apple.developer.fskit.fsmodule`) that only a **paid Apple
   Developer Program account** can authorise via provisioning profile; the extension is
   **sandboxed** and the user must switch it on once in System Settings; the API is **Swift**
   (Rust only via `objc2-fs-kit` bindings or the FSKitBridge pattern — Swift appex ↔ Rust backend
   over local TCP); FSKit is **unary-only** (one resource → one volume); and its performance and
   robustness are still young (26× slower `find` traversal than native; ~1/3 kext throughput for
   module I/O; fsync and per-file metadata cost; a data-corruption fix for empty/short reads on
   macOS 26/27 landed in macFUSE 5.5; a network-URL load path reported broken on 26.6). Effort:
   **2–3 orders** plus the account, signing, notarization and a Swift target in a Rust-first repo.
4. **Own NFS server in-process** (`nfsserve` NFSv3, `embednfs` NFSv4.1, or `fuser`'s
   `experimental-macos-nfs`) + `mount_nfs` — no third-party runtime at all, works on any macOS;
   the price is the kernel NFS client's semantics (no xattrs on v3, deadtimeout, no
   supplementary groups, performance).
5. **File Provider** (`NSFileProviderReplicatedExtension`) — the iCloud Drive/Dropbox model: a
   sync engine, not a mount; great Finder/Spotlight integration and App Store-native, but no
   POSIX mount point, a much larger build, and a different product (sync, not a live view).

**Recommendation (three phases, each optional):**

- **Phase 1 (now, one order):** build the **`codex-mount-fuse` helper** against the installed
  FUSE-T (`libfuse-t`), close the `E_MOUNT_NO_DRIVER` gap, and add the live-mount test to
  `home attach`. The driver preference stays `fskit → fuse-t`; the address layer stays the fast
  path.
- **Phase 2 (cheap experiment, half an order):** measure `fuser` with macFUSE 5.5's FSKit backend
  and `fuser`'s `experimental-macos-nfs` against FUSE-T on the host (same bench harness) — pick
  the default for users who do not install FUSE-T.
- **Phase 3 (proper, when the paid account exists):** the **FSKit module** — Swift appex
  (`FSUnaryFileSystem` + `FSVolume`, `FSGenericURLResource` scheme `codex`), a Rust backend served
  to it over XPC/TCP (FSKitBridge pattern), signed Developer ID + notarized; `codex-mount-fskit`
  becomes real and the FUSE-T licence question disappears. This is the path that makes the mount
  "a volume like any other" (Finder, `mount`, Disk Arbitration, `diskutil`, Quick Look).

---

## 2. What we actually need from a mount

| Requirement | Why (spec / code) |
|---|---|
| A path that behaves like a filesystem | `codex home attach` mounts a host's declared home paths as the share (`§37.9`); `codex mount` serves `node.<alias>.*` |
| **No kernel extension** | SR-14; macOS 27 blocks third-party kexts by default on Apple silicon |
| Works for a **remote** source | the data lives on a paired node (`node.<alias>.share.<name>.files.*`) or a workspace set |
| POSIX enough | editors, `git`, `rg`, compilers; rename, symlink, xattrs where cheap, file locks not required |
| Finder-visible, optional | a volume in Finder; not required by the address layer |
| Distribution | Homebrew (macOS arm64 tarball, `install.sh`), notarized; App Store a possible future |
| No privileged setup | no Recovery Mode, no kext approval; a one-time System Settings toggle is acceptable |
| Cross-platform | Linux `fuse3` stays the Linux driver |
| Licence | no commercial bundling trap (FUSE-T's licence is the one to watch) |
| Performance | the address layer is the fast path; the mount is a convenience, so **correctness > speed**, but a 26× `find` is a real UX cost |
| Rust-first repo | 26 crates, Rust 2024; a Swift target is a real cost in build, CI and review |

---

## 3. The landscape at a glance

| # | Option | Mechanism | Kept out of kernel? | Dependency | Licence | Perf vs native | Effort from us |
|---|---|---|---|---|---|---|---|
| A | **FSKit module (ours)** | Swift app extension; FSKit ↔ kernel; volume mounted by `mount -F -t codex` or `FSClient.mountSingleVolume` | yes (user-space appex) | paid Apple account + restricted entitlement | ours | slow metadata (26× `find`), KOIO data near kext | **2–3 orders** + account/signing |
| B | **FUSE-T** (installed) | libfuse-t → local NFSv4 / SMB3 / FSKit server → `mount_nfs` etc. | yes | FUSE-T package (brew cask) | free non-commercial; **commercial licence for bundling**; libfuse LGPL | NFS round-trips; 4–9× slower than native reported | **1 order** (helper) |
| C | **macFUSE 5.5 + `fuser`** | `fuser` 0.21 → macFUSE `MFMount` → FSKit backend | yes (FSKit backend) | macFUSE 5.5+ (cask), user enables the extension | macFUSE (BSD-ish) + fuser MIT | FSKit-class | **0.5 order** + install |
| D | **`fuser` `experimental-macos-nfs`** | in-process NFSv4.1 server on a Unix socket → `mount_nfs` | yes | none (macOS 27+) | MIT | NFS client; no xattrs | 0.5 order (flag) |
| E | **Own NFS server** (`nfsserve`/`embednfs`) + `mount_nfs` | Rust NFS server → kernel NFS client | yes | none | MIT/BSD | NFS client | 1–1.5 orders |
| F | **File Provider** | `NSFileProviderReplicatedExtension` app extension; system materialises files | yes | Swift appex, App Store-native | ours | sync model, not a mount | 3+ orders, different product |
| G | macFUSE kext | kext | **no** | macFUSE, Recovery Mode | — | fast | ruled out (SR-14) |
| H | WebDAV (`mount_webdav`), 9P (`9pfuse`), VirtioFS | — | — | — | — | poor / VM-only / needs FUSE | not candidates |

---

## 4. Deep dive — FSKit (the proper, modern path)

### 4.1 What it is

FSKit is Apple's user-space file-system framework, **macOS 15.4+** (block devices only),
**macOS 26** adds `FSPathURLResource` and `FSGenericURLResource`, **macOS 27** adds
`FSClient.mountSingleVolume(resource:bundleID:options:)`. A module is an **app extension** with
extension point `com.apple.fskit.fsmodule`, delivered inside a signed app, sandboxed by
requirement. FSKit connects it to Disk Arbitration, NetFS and `mount(8)` — the volume is a volume
like any other (Finder, Terminal, Quick Look, `diskutil`).

The API shape (Swift; ObjC-visible classes):

- `@main struct MyAppEx: UnaryFileSystemExtension` → `FSUnaryFileSystem & FSUnaryFileSystemOperations`
  (`probeResource`, `loadResource`, `unloadResource`, `didFinishLoading`);
- `FSVolume` subclass conforming to `FSVolume.Operations` (`activate` → root item, `lookupItem`,
  `reclaimItem`, `getAttributes`/`setAttributes`, `create`, `remove`, `rename`, `enumerateDirectory`),
  plus optional `ReadWriteOperations`, `XattrOperations`, `AccessCheckOperations`,
  `OpenCloseOperations`, `PreallocateOperations`, `KernelOffloadedIOOperations` (KOIO);
- `FSItem` subclass (inode, parent, name, type, fd);
- Info.plist: `FSShortName` (the `mount -t <name>`), `FSSupportsPathURLs`,
  `FSSupportsBlockResources`, `FSSupportedSchemes`, `FSRequiresSecurityScopedPathURLResources`,
  option-syntax dictionaries.

**Unary only.** Apple's docs say the current FSKit supports only `FSUnaryFileSystem` (one resource
→ one volume); the fuller `FSFileSystem` is described but marked unsupported. That matches the
codex mount: one share (or one home set) is one volume; several volumes = several mounts.

**The resource type for us is `FSGenericURLResource`** — "a completely abstract resource … a
single URL … a network address for a remote file system"; the module declares its schemes in
`FSSupportedSchemes` (e.g. `codex`). The app passes `codex://<alias>/<prefix>`; the module parses
it and opens the share over our wire protocol. (`FSPathURLResource` is for a local path; the
security-scoped variant is only relevant to a local-folder passthrough.)

**Mounting.** From Terminal: `mount -F -t <FSShortName> <resource> <mountpoint>` (Apple's sample
uses `mount -t passthrough …`). From a sandboxed app on macOS 27: `FSClient.shared.mountSingleVolume(
resource:bundleID:options:)` — the call needs the `com.apple.developer.fskit.mount` entitlement;
`FSClient` has no unmount call (Finder Eject works). On macOS 26 a sandboxed app cannot call it;
the `mount` command works from Terminal. A network-URL load path was reported failing on macOS
26.6 for Apple's own modules as well (Mountit), so **macOS 27 is the realistic floor** for a
sandboxed-app, network-resource module.

### 4.2 What it costs us

| Item | Cost |
|---|---|
| Apple Developer Program (paid, $99/yr) | **required** — the entitlement `com.apple.developer.fskit.fsmodule` is restricted; macOS only honours it from a provisioning profile issued to a paid team; an ad-hoc/self-signed build compiles and passes `codesign --verify` but `fskitd` refuses it (open_ext4 SIGNING.md; Apple forums) |
| Swift target + Xcode project | the workspace is Cargo-only; this is the first non-Rust target — CI needs macOS runners with Xcode 26+, build/sign steps, a bundle with the appex |
| Sandbox | app extensions must be sandboxed; the extension needs network client (our TCP to the node) and security-scoped access where a path is involved |
| User setup | one-time toggle: System Settings → General → Login Items & Extensions → By Category → File System Extensions → on. A rebuild that changes Info.plist turned the toggle off (Corey Daley) |
| Distribution | Developer ID signing + notarization of the app bundle; App Store possible (Apple: "compatible with Mac App Store distribution") but the mount entitlement for the host app is untested for App Review |
| Rust integration | either `objc2-fs-kit` (bindings exist, including `FSUnaryFileSystemOperations`; the entry point is still an appex) or the **FSKitBridge pattern**: a thin Swift appex implementing `FSUnaryFileSystem` + `FSVolume`, talking to our Rust daemon over a local socket (the `fskit-rs` crate is the protocol layer for that pattern) |
| Performance engineering | FSKit metadata is per-file cross-process; a 20,000-file create was 3.72 s vs 1.07 s kext vs 0.49 s APFS; `rm -rf` 10.94 s vs 1.15 s (Falconry Labs, module I/O); the kernel drops a directory's attribute cache after every namespace change |
| Bugs / maturity | no FUSE notification API; most mount options not implemented; "I/O performance of FSKit volumes is not on par with the kernel extension" (macFUSE wiki); a **data-corruption issue in FSKit on macOS 26 and 27** (empty and short reads) that macFUSE 5.5 mitigates; a 256 KiB write hang found on 27.3 with mixed KOIO + module I/O; the System Settings toggle inert on macOS 26 (git-lazy-mount, Apple DTS confirmed "awaits more fixes") |

### 4.3 What FSKit unlocks (features + examples)

- **A real volume**: `mount -F -t codex codex://build-box/home ~/CodexHome` → Finder sidebar, Quick
  Look, `diskutil list`, Disk Arbitration notifications, `cp -R`, `git`, editors, `rsync -x`.
- **App Store distribution** of the codex app with a mounted home — no FUSE-T licence, no macFUSE
  install, no kext.
- **`FSClient.mountSingleVolume` from our own sandboxed app** (macOS 27): `codex home attach`
  becomes one API call with `options: ["-o", "rdonly"]`; mount returned in ~0.09 s in a ZIP spike.
- **KOIO (kernel-offloaded I/O)** for a large read-only share: the module maps extents and the
  kernel moves bytes (77–96 % of kext throughput in Falconry's numbers) — a path to fast
  read-mostly mounts (seed, model store, an exported graph).
- **Format/check/disk flows** (`FSCheck`, format, `newfs_fskit`) — not needed for a network
  share, but available.
- **Future uses we might actually consider** (each is a read-only or gate-written volume):
  1. **`/Volumes/codex-graph`** — the graph as files: `…/domain/env/<name>.json`,
     `…/facet/<name>`; write a value file → the write goes through the same gate and audit
     (`codex set` semantics), like `/proc/sys` for the codex graph. This is the "control
     filesystem" idea; it needs a writable module with careful attribute semantics.
  2. **`/Volumes/codex-home`** — the network-resident home (§37.9): the share's files as a real
     volume; conflict copies and history from the share machinery (`.codex-history/…`).
  3. **`/Volumes/codex-sessions`** — the session journals as files for `rg`, `jq`, an editor; a
     read-only view with the card as the first line (D40–D46).
  4. **`/Volumes/codex-seed`** — the seed pack (types, schema, rules) as a read-only volume any
     tool can browse.
  5. **`/Volumes/codex-models`** — the model store with provenance files next to the weights
     (`<id>.json` manifest, `weights.sha256`).
  6. **`/Volumes/codex-claims`** — the claim ledger as JSONL per shard for external scripts.
  7. **Time travel**: `…/.codex-snap/<epoch>/…` — a share's history (blocks are content-addressed)
     mounted as a snapshot view.
- **System integration**: `diskutil unmount`, Finder Eject, Disk Arbitration events feeding the
  `daemon`/`node` domains; volume name and short name in `mount` output.

---

## 5. Deep dive — FUSE-T (the installed fallback, 1.2.9)

### 5.1 What it is

FUSE-T is a **kext-less FUSE runtime**: libfuse starts a local server that converts FUSE protocol
to **NFSv4 (default), SMB3, or FSKit (macOS 26+)** and lets macOS mount the volume with its own
tools (`mount_nfs`). Drop-in for macFUSE at the **API header level** (libfuse 2.9-era headers,
libfuse3 support too); the server terminates and unmounts when the filesystem process dies.
Installed on this host: `libfuse-t.dylib` → `libfuse-t-1.2.9.dylib`, headers in
`/usr/local/include/fuse`, backends in `/Library/Application Support/fuse-t`, packages
`org.fuse-t.core.1.2.9` and `org.fuse-t.fskit.1.2.9`.

### 5.2 What it costs us

- **Rust binding**: `fuser` does **not** support FUSE-T ("not tested with it, and does not speak
  its socket protocol"). Options: a libfuse2-ABI crate (`fuse`), a libfuse3-ABI crate (`fuse3`)
  or a small C shim over `fuse_operations` — FUSE-T ships both ABI generations. The helper is a
  separate binary (`codex-mount-fuse --driver fuse-t --alias … --node … --addr … --prefix …
  --mountpoint …`), which `mount_cmd.rs` already plans.
- **Licence**: free for non-commercial use; **bundling with commercial software requires a
  commercial licence from the authors**; the forked libfuse is LGPL. Homebrew users installing
  FUSE-T themselves is fine; shipping it inside our app is the question.
- **Known gaps** (wiki): locks WIP (macOS locks bypass FUSE), notifications only on the SMB
  backend, no ioctl / bmap / fallocate / access, no volume icons; attribute cache pathologies
  under heavy `find` (`-o noattrcache` avoids; issue #105), FSKit backend on macOS 26 reported
  flaky (issue #98: free space 0, `ls: Illegal seek`), NFS backend's SETATTR scans its attribute
  cache (slicefs issue #16).
- **Perf**: NFS/SMB round trips; a 4–9× slowdown vs native was cited in one build-tool epic
  (turnkey), though that predates FUSE-T 1.2.x.

### 5.3 What it unlocks

A working mount **today**, with `-o volname=…`, `-o ro`, `-o nobrowse`, `-o noattrcache`,
`-o backend=nfs|smb|fskit`, and xattrs/locks through NFSv4. The volume appears in Finder as a
network volume (`fuse-t:/<volname>`), mounts without root, unmounts when the process exits.

---

## 6. Deep dive — `fuser` + macFUSE 5.5 FSKit backend (pure Rust, no C)

`fuser` 0.21 on macOS **requires macFUSE 5.5.0+ on macOS 27+**, loads macFUSE's `MFMount`
framework at mount time, and mounts with **macFUSE's FSKit backend** (`-o backend=fskit` only;
the kext is refused). Nothing but Rust to build; macFUSE must be installed and its file-system
extension enabled in System Settings. Differences from Linux (README): mount as the logged-in
user; do not `fork()` after mounting; unmount is not lazy (`EBUSY` while in use); a crashed
process leaves the mount until `umount`; `AutoUnmount` ignored; no `allow_other`; `chown`
succeeds without reaching the FS; protocol 7.19; no notification API.

**Experimental `macos-nfs` feature**: no macFUSE at all on macOS 27+ — `fuser` serves the
filesystem over **NFSv4.1 on a Unix-domain socket** (only the user can reach it) and mounts with
`mount_nfs`. It carries less than FUSE: no extended attributes, no supplementary groups,
notifications only invalidate cached data within a second; macOS drops a mount that answers
nothing for five minutes (`deadtimeout=0` keeps it; `AutoUnmount` recommended).

**Effort**: the filesystem implementation is the same `fuser::Filesystem` trait either way — one
Rust crate, no C, no licence. The cost is a macFUSE install for the FSKit-backend route; the
`macos-nfs` route needs nothing but is experimental and loses xattrs.

---

## 7. Deep dive — own NFS server (`nfsserve`, `embednfs`)

`nfsserve` (huggingface, Rust NFSv3, BSD-3) is the engine behind `hf-mount`'s NFS backend and
`flockfs`; `embednfs` is an NFSv4.1 Rust server targeting localhost macOS. Mount with
`mount_nfs -o vers=3,tcp,port=P,mountport=P,rsize=…,nolocks,soft,intr,actimeo=…,nobrowse
127.0.0.1:/ DIR` — no sudo, no FUSE, no third-party runtime. The price is the kernel NFS client:
**NFSv3 has no xattrs** (v4 named attributes are partial), path lookups cost round trips unless
attribute caching is tuned (flockfs's `acdirmin/acregmin` notes), `deadtimeout` can drop a silent
mount, locks need `nolocks`/`locallocks`. Effort 1–1.5 orders; benefit: zero dependency, works on
any macOS version.

---

## 8. Deep dive — File Provider (for completeness)

`NSFileProviderReplicatedExtension` (macOS 11+) is how iCloud Drive, Dropbox, Google Drive and
OneDrive appear in Finder: a sync engine with enumerators, `NSFileProviderItem` metadata,
on-demand materialisation into `~/Library/CloudStorage/…`. It is **not a mount**: no
`/Volumes` volume, no arbitrary path, the file provider protocol decides what is local; the app
must own upload/download/conflict logic. It is App Store-native and Spotlight/Finder-integrated.
For codex this would be a *second product* (a synced home), not the mount — noted, not
recommended for §37.7.

---

## 9. Comparison on the features that matter

| Feature | FSKit (ours) | FUSE-T | macFUSE+`fuser` | `fuser` macos-nfs | own NFS | File Provider |
|---|---|---|---|---|---|---|
| kext-free | ✅ | ✅ | ✅ (FSKit backend) | ✅ | ✅ | ✅ |
| POSIX path mount | ✅ `/Volumes` or any dir | ✅ | ✅ | ✅ | ✅ | ❌ (CloudStorage) |
| Finder / Quick Look | ✅ | ✅ (network volume) | ✅ | ✅ | ✅ | ✅ |
| xattrs | ✅ (`XattrOperations`) | ✅ (NFSv4 named attrs) | ✅ (FUSE) | ❌ | ❌ (v3) | n/a |
| symlinks | ✅ | ✅ | ✅ | ✅ | ✅ | partial |
| locks | own | WIP | FUSE-level | NFS client | `nolocks` | n/a |
| notifications/FSEvents | n/a (kernel polls) | SMB only | ❌ (FSKit) | invalidate ≤1 s | no | n/a |
| App Store | ✅ | ❌ (licence) | n/a | ✅ | ✅ | ✅ |
| user setup | System Settings toggle | install FUSE-T | install macFUSE + toggle | none | none | enable in Settings |
| licence | ours | **commercial bundling needs licence** | BSD/MIT | MIT | MIT | ours |
| perf (metadata) | slow (26× find) | NFS round trips | FSKit-class | NFS client | NFS client | n/a |
| Rust effort | Swift appex + bridge | C ABI crate | `fuser` trait | `fuser` trait | NFS server crate | Swift, large |

---

## 10. Recommended path

**Phase 1 — one order, now: `codex-mount-fuse` against FUSE-T 1.2.9 (installed).**

- A Rust binary implementing the share filesystem over the existing netnode client (read/write
  through the gate and audit), exposed via libfuse-t (2.9 ABI, the headers FUSE-T ships; a small
  `build.rs`/C shim or a libfuse-ABI crate). `mount_cmd.rs` already plans the argv and the
  options (`fsname=codex:<alias>`, `volname=codex <alias>`, `subtype=codex-fuse-t`,
  `default_permissions`, `-o backend=nfs` default).
- Acceptance: `codex home attach` over a live share actually mounts (Finder shows the volume),
  a file round-trips, unmount on process exit, the address layer unchanged; the driver probe
  reports `fuse-t`; `E_MOUNT_NO_DRIVER` no longer hit on this host.
- Keep the spec's preference order (`fskit → fuse-t`) and the plan unchanged.
- **Landed (T194 / ORD-190):** `crates/codex-vfs` (the `Volume` core + `ShareSource` over the
  netnode share through the gate and audit) and `crates/codex-mount-fuse` (the thin libfuse-t
  adapter; a stub printing `E_MOUNT_NO_DRIVER` where FUSE-T is absent); `codex mount` mounts a
  peer's share live on this host, `codex mount status` reports the driver `fuse-t`, and the live
  round trip is `crates/codex-cli/tests/mount_live.rs` — account
  `docs/implementation/plans/MOUNT-FUSET-RESULTS.md`, evidence `tests/MOUNT-EXIT.md`, record
  D337. The daemon, the conformance suite and the other sources are ORD-191/192.

**Phase 2 — half an order, cheap measurement: `fuser` with macFUSE 5.5 FSKit and `macos-nfs`.**

- Implement the same filesystem behind `fuser::Filesystem`; run the M9 bench harness against
  both backends and FUSE-T; record the numbers in `benches/M9.md`. This decides the default for
  users who do not install FUSE-T (macos-nfs needs nothing) and tells us whether FSKit-class
  performance is acceptable for the mount view.

**Phase 3 — 2–3 orders + paid Apple account: the FSKit module (`codex-mount-fskit`).**

- Swift appex: `UnaryFileSystemExtension` + `FSUnaryFileSystem` (`probeResource`/`loadResource`)
  + `FSVolume` operations; `FSGenericURLResource` scheme `codex://<alias>/<prefix>`; `FSShortName
  codex`; the module talks to a Rust backend daemon (the FSKitBridge pattern: length-delimited
  protobuf over a local socket) that serves the share through the netnode client and the gate.
- Signing: Developer ID Application + the `com.apple.developer.fskit.fsmodule` provisioning
  profile; notarize the app bundle; the user toggles the extension once.
- Acceptance: `mount -F -t codex codex://<alias>/ /Volumes/codex-<alias>`; Finder + `diskutil`;
  read/write through the gate; `FSClient.mountSingleVolume` from a sandboxed host app on 27;
  the FUSE-T licence and the macFUSE dependency both gone.

**When to skip Phase 3**: if the mount stays a convenience and the address layer carries the
product, Phase 1 + 2 is enough; FSKit's metadata cost and maturity (data corruption on 26/27,
network-URL path on 26.6, toggle bugs) argue against making it the *only* driver today.

---

## 11. Risks and open questions

- **Spotlight indexing** of a mounted network volume (FSKit vs FUSE-T/NFS) is not verified — a
  bench item for Phase 2/3.
- **FSKit data integrity**: the empty/short-read corruption on macOS 26/27 (fixed/mitigated in
  macFUSE 5.5) must be verified for our module's read paths before any default flip.
- **FSKit network-URL path** on macOS 26.6 reported failing for Apple's own modules; macOS 27 is
  the floor we can test (host is 27.3.1).
- **FUSE-T licence** if we ever bundle it; the brew cask install by the user is the clean route.
- **`fuser` refuses `backend=fskit` only** on macOS: the kext is out; the experimental NFS
  backend is the dependency-free fallback if macFUSE is not installed.
- **File Provider** is not a mount; if a "synced home" is ever wanted, that is a separate report.

---

## 12. Sources

- Apple — FSKit documentation: <https://developer.apple.com/documentation/fskit> (framework,
  FSModule, unary-only note, resources); `FSGenericURLResource`,
  `FSClient.mountSingleVolume(resource:bundleID:options:)`, entitlement
  `com.apple.developer.fskit.fsmodule` (macOS 15.4+), `com.apple.developer.fskit.mount`.
- Apple — *Building a passthrough file system* (macOS 26.0+): extension target, entitlement,
  `FSShortName`, System Settings toggle, `mount -t`.
- GHFS `FSKIT.md` (indragiek) — FSKit framework reference: extension entry point, Info.plist keys,
  `FSVolume` operations, attributes, resource types (read 2026-12-31).
- SideMount — *FSKit: how apps add file systems to macOS* (2026-10-16, upd. 2026-11-30): 15.4/26
  resource types, kext vs module table, toggle path.
- Corey Daley — *I mounted a ZIP from a sandboxed Mac app with FSKit* (2026-11-08): macOS 27
  `mountSingleVolume`, 0.09 s mount, sandbox, no unmount call, FSKit floor, macFUSE 5.5
  corruption fix note.
- Falconry Labs — *Writing a file system that writes: what we learned on FSKit* (2026-11-26):
  KOIO vs module I/O numbers, fsync 8.72 vs 1.62 ms, 20,000-file metadata timings, caches, 256 KiB
  hang on 27.3.
- firefly-engineering/turnkey issue #25 (2026-09): `find` 282 files 5 ms native vs 132 ms FSKit
  (~26×); `cat` 4.3×.
- macFUSE 5.0.7 / 5.1.0 / 5.2.0 release notes (macfuse.github.io, 2025-09-30, 2025-10-30,
  2026-04-09): FSKit backend, `-o backend=fskit`, `MFMount` framework, non-local volumes.
- macFUSE wiki — *FUSE Backends*: FSKit API limitations (notifications, mount options, I/O
  performance).
- `fuser` README (cberner/fuser): macOS support (macFUSE 5.5.0+, macOS 27+, FSKit backend),
  FUSE-T not supported, experimental `macos-nfs` details.
- FUSE-T README, wiki, `License.txt`, fuse-t.org (v1.2.9): NFSv4/SMB3/FSKit backends, mount
  options, unsupported features, licence (free non-commercial; commercial licence for bundling;
  libfuse LGPL).
- FUSE-T issues #98 (FSKit backend on 1.2.0), #105 (attribute cache after `find`), #16
  (slicefs: SETATTR cache scan), gMountie PR #146, juicefs PR #7438 (FUSE-T backends via
  cgofuse).
- `huggingface/nfsserve` README; `PeronGH/embednfs`; flockfs *Mount* docs (NFS mount options,
  attribute cache tuning).
- `fskit-rs` / FSKitBridge (debox-network): Swift appex ↔ Rust backend over TCP protobuf;
  `objc2-fs-kit` (docs.rs) Rust bindings.
- open_ext4_for_mac `docs/SIGNING.md`; Apple Developer Forums (FSKit sample, restricted
  entitlement, sandboxing); git-lazy-mount macOS 26 FSKit toggle report; Mountit macOS 26.6
  network-URL note.
- File Provider: Apple WWDC21 session 10182 *Sync files to the cloud with FileProvider on macOS*.

---

## 13. Addendum (owner review, 2026-12-31) — the transport-neutral mount architecture

The owner's steer: **avoid FUSE-T as the long-term foundation** (it reads as an ad-hoc solution),
prefer the native path, and **never let a transport swap reduce functionality**; fewer rewrites.
The answer is to make the *filesystem* one implementation and the *transports* thin, swappable
adapters.

### 13.1 Layers

| Layer | Crate / binary | Owns | Knows about transports? |
|---|---|---|---|
| **VFS core** | `crates/codex-vfs` — `Volume` trait, `MountSpec`, sources | the semantics: path ↔ cell, permissions, write → gate + audit, conflict copies, history, statfs | no |
| **Sources** (the "what" is mounted) | in `codex-vfs`: `share`, `home`, `graph`, `sessions`, `seed`, `models`, `claims` | a directory view over a cell namespace — every source is the same shape: `domain/<name>@facet` ⇄ path | no |
| **Mount daemon** | `codex-mountd` (or the codex daemon's mount role) | the volume set, the per-volume RPC endpoint, lifetime (mount on attach, unmount on detach) | no |
| **Adapters** (the "how") | `codex-mount-fuse` (FUSE-T; fuse3 on Linux), `codex-mount-fskit` (Swift appex), optional `codex-mount-nfs` | protocol translation only: FUSE callbacks / FSVolume ops → `Volume` calls (over local RPC once the daemon exists) | yes, and only this |
| **Capability + conformance** | `crates/codex-vfs/tests/conformance.rs` | each adapter declares what the transport carries (xattr, symlinks, locks, notifications, case); the **same** conformance suite runs against every adapter | — |

The rule that keeps the feature set stable across transports: a capability the transport cannot
carry is a **typed `E_UNSUPPORTED` at that adapter**, never a silent difference in the core; the
address layer (`node.<alias>.*`) is always the complete path.

### 13.2 Why this makes the unlocks attainable

- **`/Volumes/codex-graph`** (the control filesystem) is one `MountSpec` with source `graph`:
  `…/domain/<d>/<name>@<facet>` files; a write to a value file is `codex set` through the gate
  and audit (like `/proc/sys`); a refused write is `EACCES`/`EINVAL`. Same core, every adapter.
- **Snapshots** (`.codex-snap/<epoch>/…`) are a source over the content-addressed share history.
- **Sessions / claims / seed / models** are read-only sources — one small module each.
- **FSKit later** is an adapter, not a rewrite: the Swift appex implements `FSUnaryFileSystem` +
  `FSVolume` ops and forwards to the same `Volume` calls (FSKitBridge pattern: length-delimited
  protobuf over a local socket).

### 13.3 Signing and the paid account (the real prerequisite)

`com.apple.developer.fskit.fsmodule` is a **restricted entitlement**: macOS honours it only from
a provisioning profile issued to a **paid** Apple Developer Program team ($99/yr) — a locally
generated, self-signed certificate has no Team ID, so no profile can be issued for it; ad-hoc or
self-signed builds compile and pass `codesign --verify` but `fskitd` refuses to load the module
(open_ext4 SIGNING.md; Apple forum thread 817501; Apple's supported-capabilities table lists
FSKit Module for Apple Developer Program and Developer ID, not free accounts). Disabling SIP can
force it on a dev machine — not a product path. *Development* signing inside a paid team is
enough locally (automatic signing issues the profile; no request to Apple needed).

The same account also gives **Developer ID + notarization** — which the release pipeline needs
anyway: today the release tarball is unsigned and `install.sh` does not clear the quarantine
attribute, so a downloaded `codex` hits Gatekeeper. One $99/yr account therefore buys both the
FSKit entitlement and notarized macOS releases.

### 13.4 Elevation

`codex-elevated` (T191) is the escape hatch for the few privileged filesystem operations —
mounting at a system path under `/Volumes`, mount-root ownership, `diskutil`, `chflags`, loading
the app extension (`pluginkit`). It is **not** needed for the normal path: FUSE-T mounts as the
user, FSKit's `FSClient.mountSingleVolume` runs in the sandbox, `mount -F -t` from Terminal runs
as the user. It cannot grant TCC: Full Disk Access is user-granted in System Settings (and root
does not bypass TCC) — relevant only when codex *serves* local protected folders, never when it
mounts a remote share.

### 13.5 Roadmap

| order | T | what | needs |
|---|---|---|---|
| ORD-190 | T194 | `codex-vfs` (Volume trait + share source) + the thin `codex-mount-fuse` adapter on FUSE-T; the live mount test on this host | FUSE-T installed (yes) |
| ORD-191 | T195 | `codex-mountd` + local RPC (the daemon owns the volume set), the capability model + the conformance suite, `home` and `share` sources; the FUSE helper becomes a thin RPC client | — |
| ORD-192 | T196 | the read-only sources (`graph`, `sessions`, `seed`, `models`, `claims`) + `MountSpec` in config/graph + the control-FS write path (`graph` volume, writes → `codex set`) | — **built 2027-01-01**: sources in `codex-vfs`, opened by `codex-mountd`, `codex mount --source <name>`; `MountSpec` in `<state>/mountd/specs.json`; a `graph --rw` value write is `codex set` through `codex_write`'s gate + audit; the conformance suite grew the read-only leg (D0339) |
| ORD-193 | T197 | the **FSKit module** (`codex-mount-fskit`): Swift appex + RPC to the daemon, `FSShortName codex`, `FSGenericURLResource` scheme `codex`; signing + notarization in the release workflow | paid Apple Developer Program account |

---

## 14. Addendum (owner direction, 2026-12-31) — the Plan 9 alignment, and the transports without an Apple account

The owner's steer: **no Apple Developer subscription for now** (the attachment is not wanted), so
the FSKit module of our own is **parked**; **FUSE-T may act as a proxy that reaches FSKit** (its
`-o backend=fskit` module — enabled on the host); **macFUSE is enabled** on the host for further
experiments; Linux is assumed to work more or less effortlessly. The aim: **rock solid**, and
conceptually aligned with **Plan 9 / 9front** — networked system resources transparently available
as if local, the machine boundary blurred; two queryable daemons alone are not that.

### 14.1 What the Plan 9 lineage means here (from 2-R96 §1 — what generalises, what not to copy)

| Plan 9 idea | Codex reading | Status |
|---|---|---|
| **One protocol for every resource** (9P), FS code in user-space servers, none in the kernel | the wire protocol is §37.2's (DRISL); everything is a *cell* / a *file view* of the same namespace; the mount is a **local projection** of it | holds in design; the mount projection is what ORD-190–192 build |
| **Per-process namespaces; mount = bind** | one mount per view (alias / prefix / grant); `codex mount --prefix` is `bind`; a future `--union` is `bind -a` | `--prefix` exists in the plan; union later |
| **Everything is a file** (devices, `/net`, `/proc`) | the **graph control filesystem** (ORD-192): a write to a value file is `codex set` through the gate and audit | planned (ORD-192) |
| **`/srv` — a file descriptor as the service handle** | `codex mountd`: one stable local socket per volume (`codex mount status` shows it); another process attaches without re-dialling | planned (ORD-191) |
| **`dial` — the network is a namespace too** | `node.<alias>.*` is the dial string; the address layer is the `/net` | built (M9) |
| **Limits not to copy** (2-R96 §1): plaintext, trusted-LAN, chatty protocol, no caching, no multi-writer | encrypted transport, explicit grants, block lists, audit | built (M9) |

The two daemons (node daemon + mount daemon) are the plumbing; **what closes the gap to the
philosophy is the path-level view**: unmodified tools (`cat`, `rg`, `git`, an editor) reading and
writing codex resources as files — the mount. The address layer stays the authority; the mount
never becomes the only path.

### 14.2 9P as an *adapter*, not the core

The lineage becomes real if we export the same `Volume` over **9P2000.L** from `codex-mountd` (a
new adapter beside FUSE, same core): Linux's kernel `v9fs` mounts it **without FUSE at all**
(`mount -t 9p`), which is the "Linux just works" path; macOS reaches it through `9pfuse`
(plan9port — needs FUSE anyway) or our FUSE adapter. The wire stays DRISL; 9P is an export format,
consistent with §37.7 ("9P interop optional"). It also gives the cleanest "one protocol, many
servers" story of the lineage.

### 14.3 macOS adapters available without the paid account (to be measured, not assumed)

| adapter | what it reaches | licence | note |
|---|---|---|---|
| FUSE-T `backend=nfs` (today's ORD-190) | FUSE-T's libfuse → local NFSv4 → `mount_nfs` | FUSE-T: free non-commercial; **not bundled** by us — the user installs it | the working default now |
| FUSE-T `backend=fskit` | FUSE-T's libfuse → **their FSKit module** (enabled) | same | the "FSKit proxy" the owner named; measure against nfs |
| `fuser` 0.21 + macFUSE 5.5 FSKit backend | `fuser::Filesystem` → macFUSE `MFMount` → FSKit | **MIT + BSD** — no licence question | macFUSE now enabled; pure Rust, one crate; a candidate default for distribution |
| `fuser` `experimental-macos-nfs` | in-process NFSv4.1 → `mount_nfs` | MIT | no third party at all; no xattrs |

Because ORD-190 put the semantics in `codex-vfs` and kept the adapter thin, these are **adapters
+ a measurement**, not rewrites. `codex mount status` reports which adapter this host provides.

### 14.4 Roadmap update (supersedes §13.5)

| order | T | what | needs |
|---|---|---|---|
| ORD-190 | T194 | `codex-vfs` core + the thin FUSE-T adapter; live mount | in flight |
| ORD-191 | T195 | `codex-mountd` + local RPC, capability model, conformance suite, `home` source | — |
| ORD-192 | T196 | the sources: `graph` (control FS), `sessions`, `seed`, `models`, `claims`; `MountSpec` | — |
| **ORD-193** | T197 | **the adapter bake-off** — **done** (D340, `MOUNT-ADAPTERS-RESULTS.md`, `benches/M9.md` § T197): four adapters over one core (`fuse-t` nfs, `fuse-t-fskit`, `macfuse` = `fuser` 0.21 + macFUSE 5.5 FSKit, `fuser-nfs` = `fuser` experimental-macos-nfs); measured order `fuse-t`, `fuser-nfs`, `fuse-t-fskit`, `macfuse`; `fuser-nfs` fastest on 9/10 rows; `macfuse` not mountable here (macFUSE FSKit extension off); capability model gained `statfs`; `codex mount --driver` | done; carried: installer ships `codex-mount-fuser-nfs`, `macfuse` live leg once the extension is enabled |
| **ORD-194** | T198 | **the 9P2000.L export adapter** of the same core (Linux `v9fs`, no FUSE) — **done** (D341, `MOUNT-9P-RESULTS.md`, `tests/MOUNT-9P-EXIT.md`): `crates/codex-9p` (9P2000.L server over a `Volume`, `codex-9p --socket --listen [--tcp]`), pure-Rust `P9Client` + `P9Volume`, Linux errno mapping, conformance through 9P, grant-denied write → `Rlerror` 13 + `SHARE_PUT deny`; the Linux `mount -t 9p` leg is an ignored test + best-effort CI step on `ubuntu-24.04` (not run in the session: macOS host) | done; carried: the CI v9fs leg verified on a Linux runner, `9pfuse` on macOS, §37.7 sentence fold at the next spec rebuild |
| ~~ORD-193 (old)~~ | — | **parked**: the FSKit module of our own — needs the paid account; re-open if it is ever taken | — |

