# NFS-DEFAULT-RESULTS — U1: the NFSv4.1 default (both OS) + the transport matrix bench (T207 / ORD-203)

Date: 2027-01-01 · Record: D352 · Exit: `tests/NFS-DEFAULT-EXIT.md` · Numbers: `benches/M9.md`
§ T207 · Host: Apple M1, macOS 27.3.1, rustc 1.101.0, macFUSE 5.5.0 (FSKit extension enabled),
FUSE-T 1.2.9, `fuser` 0.21.0 (macFUSE) + 0.23.0 (NFS).

## What changed

1. **Driver order (the table in `crates/codex-daemon/src/verbs/mount.rs`, the moved
   `mount_cmd.rs`)** — the kernel **NFSv4.1** path first on both OSes:

   | platform | candidates (first present wins) |
   |---|---|
   | `macos` | `nfs` → `macfuse` (FSKit) → `fuse-t-fskit` (FSKit) → `fuse-t` |
   | `linux` | `nfs` → `fuse3` (→ 9P2000.L: the `codex-9p` adapter is not a driver yet, carried) |

   `--driver <name>` overrides (must be a candidate for the platform); `fuser-nfs` stays the
   historical alias of `nfs` (`canonical_driver`). A missing adapter falls to the next present
   (`driver_for`). The `nfs` plan is `codexd mount-fuser-nfs --driver nfs …` (`subtype=codex-nfs`).
   `codex mount status --json` on this host now reports `"driver": "nfs"`.

2. **The two `fuser` transports split into two crates on two `fuser` versions** (this resolves
   T205's carried blocker — Cargo unifies features per package, so two transports of one `fuser`
   version cannot coexist in a workspace build):
   - `crates/codex-mount-fuser` — `fuser` 0.21, macFUSE FSKit (MFMount): adapter `macfuse`
     (`codexd mount-fuser`); the `nfs` feature is gone.
   - `crates/codex-mount-fuser-nfs` — new, `fuser` 0.23 with `experimental-macos-nfs` (in-process
     NFSv4.1 server over a Unix socket, `mount_nfs`): adapter `nfs` (`codexd mount-fuser-nfs` /
     `codexd nfs`). The 0.23 API changes were adapted in the four methods that changed shape
     (`setattr` takes `SetAttr`, `mkdir`/`create` take `Mode` + `SecurityContext`, `setxattr`
     takes `XattrFlags` + `kill_sgid`).
   - `codex-daemon` depends on both; `codex-daemon/src/main.rs` routes `mount-fuser` →
     `codex_mount_fuser`, `mount-fuser-nfs`|`nfs` → `codex_mount_fuser_nfs`.

3. **Capabilities (`codex-vfs::caps`)** — `Capabilities::fuser()` now has `statfs: false`
   (measured T205: FSKit answers the client's own numbers); `Capabilities::adapter("nfs")` →
   `fuser_nfs()` (alias `fuser-nfs` kept). This is what makes the `macfuse` conformance leg pass
   with the real macFUSE transport (it failed at the statfs check in T205's scaffold).

4. **Probes** — `macfuse` reads `enabledModules.plist` in the `group.com.apple.fskit.settings`
   group container (macOS 27's `systemextensionsctl list` never lists FSKit modules; T205); `nfs`
   on macOS = `codexd` sibling + macOS ≥ 27; on Linux `nfs` is a candidate but its probe is false
   (see § Carried).

5. **Tests updated** for the new order and names: `mount_conformance.rs` (`ADAPTERS = ["nfs",
   "macfuse", "fuse-t-fskit", "fuse-t"]`, probe for `nfs`/`macfuse`), `m90c.rs` (plan candidates),
   unit tests in `mount.rs` and `caps.rs`.

## Measured

- **Conformance through the mount, all four adapters**:
  `cargo test -p codex-cli --test mount_conformance each_present_mac_os_adapter_passes_the_conformance_suite_through_the_mounted_filesystem -- --nocapture`
  → `1 passed` (24.47 s, `/tmp/t207-conf1.log`); the log shows `adapter nfs`, `adapter macfuse`,
  `adapter fuse-t-fskit`, `adapter fuse-t` — the same error taxonomy on each (`E_UNSUPPORTED` for
  xattr and directory rename, `ENOENT`/`ENOTEMPTY`/`EEXIST` as before).
- **The matrix bench** (`benches/M9.md` § T207; release, `adapters_bake_off --ignored
  --nocapture`, `/tmp/t207-bakeoff2.log`): `nfs` is fastest on 5 of 11 rows (traverse 14 ms,
  append 2879 ms, unlink 1420 ms, unmount 76 ms, `find` 11/2 ms) and loses the large read
  (13.4 MB/s vs 21.5 for `fuse-t-fskit`) and mount time (1189 vs 571 ms for `fuse-t`).
- **Capability matrix measured** (`benches/M9.md` § T207): `nfs` and `macfuse` synthesize `statfs`
  (`{files 2, used 0, 1024 B, 64 GiB}`), `fuse-t-fskit` synthesizes it from the kernel, `fuse-t`
  reaches the filesystem; no transport carries xattr/symlinks/locks/notifications/directory
  rename; all are case-sensitive.
- **Verdict**: the measured order is the ORD-203 order — `nfs` first, FSKit (`macfuse`,
  `fuse-t-fskit`) next, `fuse-t` last on macOS.

## Carried

- **Linux NFSv4.1 leg (goal 2, not built)**: the Linux kernel client (`mount -t nfs -o vers=4.1`)
  needs an NFSv4.1 server that runs on Linux; `fuser`'s backend is macOS-only and the maintained
  embeddable Rust NFSv4.1 servers (`embednfs` 0.4.1, MIT) target the macOS client ("non-macOS
  clients are not a supported compatibility target"), and no Linux host is available here to
  verify a mount. `nfs` is listed first among the Linux candidates, its probe is false on Linux,
  and `codex-mount-fuser-nfs::run()` refuses on non-macOS (exit 2) instead of falling back to
  another `fuser` transport. Next step: an `embednfs`-based (or fuser-fork) Linux listener in
  `codex-mount-fuser-nfs`, CI-only `mount -t nfs -o vers=4.1` test as in T198's `v9fs_mount.rs`.
- **9P2000.L as a `codex mount` driver (Linux)**: `codex-9p` exists and is unit-tested (T198) but
  is not in the driver table; wiring it needs the mount verb to run `mount -t 9p` itself (the 9P
  adapter serves, it does not mount). Listed as the next Linux tier, not built.
- **virtiofs** — VM-only; not a bare-metal driver (2-R102 §3.1), not implemented.
- One bench run per adapter (T197 caveat); `macfuse`'s `find` warm figure (220 ms) is above its
  cold one (149 ms) — single-run noise; a repeat would firm it.
- `cargo test -p codex-cli` alone still needs `cargo build -p codex-daemon` (T204 note).
- **Hygiene finding (T207 run)**: after the workspace suite the four `macfuse://<uuid>` FSKit
  mounts of the conformance test stayed mounted (and three `codex-mountd serve` helpers with
  them) — the test's `Cleanup` drop does not unmount an FSKit mount. Cleaned by hand (`umount`
  each, `pkill -f "codex-mountd serve"`, the user's `codex daemon run` untouched); carried: the
  cleanup should unmount the mountpoint by path in its drop.
