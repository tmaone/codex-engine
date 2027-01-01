---
id: "D352"
type: "dec"
title: "T207 (ORD-203) U1 — the kernel NFSv4.1 client is the default mount transport on both OSes; the two fuser transports split into codex-mount-fuser (fuser 0.21, macFUSE FSKit) and codex-mount-fuser-nfs (fuser 0.23, experimental-macos-nfs); driver order nfs → FSKit → FUSE-T (macOS), nfs → fuse3 (Linux)"
status: "agreed"
defined_in: "37.7 remote filesystem access; 2-R100 §14.3 the transport strategy, §14.4 the adapter table; 2-R102 §3.1 the file view per OS, §5.2"
reason: "ORD-203 (T207) delivered; tests/NFS-DEFAULT-EXIT.md; results docs/implementation/plans/NFS-DEFAULT-RESULTS.md; numbers benches/M9.md § T207"
refs: ["37.7", "2-R100", "2-R102", "D0340", "D0349"]
---

The implementation of ORD-203 / T207 (U1).

1. **Driver order** (`crates/codex-daemon/src/verbs/mount.rs::candidates`, the moved
   `mount_cmd.rs`): `macos` = `nfs` → `macfuse` → `fuse-t-fskit` → `fuse-t`; `linux` = `nfs` →
   `fuse3`. The kernel NFSv4.1 client is first because it is the only cross-OS kernel-native
   transport (2-R102 §3.1) and it is the fastest on most measured rows (benches/M9.md § T207).
   `--driver` overrides; a missing adapter falls to the next present; `fuser-nfs` is the alias of
   `nfs`.
2. **Two crates, two `fuser` versions.** `fuser`'s mount implementation is selected by a package
   feature and Cargo unifies features per package, so the macFUSE FSKit transport and the NFS
   transport cannot share one `fuser` build. `crates/codex-mount-fuser` keeps `fuser` 0.21
   (macFUSE FSKit, adapter `macfuse`, `codexd mount-fuser`); the new
   `crates/codex-mount-fuser-nfs` uses `fuser` 0.23 with `experimental-macos-nfs` (adapter `nfs`,
   `codexd mount-fuser-nfs` / `codexd nfs`). This closes T205's carried seam blocker: the
   `macfuse` row is again a real transport through `codexd` and passes conformance.
3. **Capabilities.** `Capabilities::fuser()` `statfs` is false (measured T205);
   `Capabilities::adapter("nfs")` = `fuser_nfs()` (alias `fuser-nfs`).
4. **Probes.** `macfuse` reads `enabledModules.plist` (`group.com.apple.fskit.settings`), because
   macOS 27's `systemextensionsctl list` no longer lists FSKit modules; `nfs` on macOS needs
   `codexd` and macOS ≥ 27.
5. **Linux leg — not built (carried).** The `mount -t nfs -o vers=4.1` kernel client needs an
   NFSv4.1 server that runs on Linux: `fuser`'s backend is macOS-only, `embednfs` 0.4.1 (the only
   maintained embeddable NFSv4.1 server, MIT) targets the macOS client, and no Linux host is
   available to verify a mount here. `nfs` is listed first among the Linux candidates, its probe
   is false on Linux, and `codex_mount_fuser_nfs::run()` refuses on non-macOS (exit 2) rather than
   falling back to another transport. The 9P2000.L adapter (`codex-9p`) is not a `codex mount`
   driver yet. Both are carried in `NFS-DEFAULT-RESULTS.md`.
6. **Numbers.** `benches/M9.md` § T207: `nfs` fastest on 5 of 11 rows (traverse 14 ms, append
   2879 ms, unlink 1420 ms, unmount 76 ms, `find` 11/2 ms); `fuse-t` fastest mount (571 ms) and
   small read (1.95 MB/s); `fuse-t-fskit` best large read (21.5 MB/s) and kernel-cached `stat`.
   Capability matrix measured for all four adapters.
7. **Touched outside the order's listed paths (necessary):** `crates/codex-daemon/**` (the mount
   verb and `main.rs` — `mount_cmd.rs` moved there in T204), root `Cargo.toml` (workspace member
   `codex-mount-fuser-nfs`), `crates/codex-client/src/cli.rs` (the `--driver` help text).
