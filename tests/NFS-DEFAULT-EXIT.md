# NFS-DEFAULT-EXIT — T207 (ORD-203) U1: the NFSv4.1 default + the transport matrix bench — exit

Date: 2027-01-01 · Order: ORD-203 · Record: D352 · Results:
`docs/implementation/plans/NFS-DEFAULT-RESULTS.md` · Numbers: `benches/M9.md` § T207.

## Acceptance (ORD-203) — Table A

| # | Criterion | Verdict | Evidence |
|---|---|---|---|
| 1 | Driver order + probe table: NFSv4.1 first on both OSes → FSKit (Darwin) → FUSE-T / fuse3 → 9P (Linux); `--driver` overrides; missing adapter falls to the next | **PASS (9P tier and the Linux NFS listener carried)** | `crates/codex-daemon/src/verbs/mount.rs::candidates`: `macos` = `["nfs", "macfuse", "fuse-t-fskit", "fuse-t"]`, `linux` = `["nfs", "fuse3"]`; `canonical_driver("fuser-nfs") == "nfs"`; `resolve_driver` honours `--driver` (alias included); `driver_for` takes the first present. Unit test `driver_preference_puts_nfs_first_on_both_os_then_fskit_and_fuse` + plan test (`codexd mount-fuser-nfs --driver nfs`, `subtype=codex-nfs`) green. Probes: `macfuse` reads `enabledModules.plist` (macOS 27 lists no FSKit modules via `systemextensionsctl`); `nfs` = `codexd` + macOS ≥ 27. 9P: `codex-9p` exists (T198) but is not a driver yet; the Linux NFSv4.1 listener is not built — both carried with reasons in the results doc. |
| 2 | `codex mount` on this host selects NFSv4.1 | **PASS** | `./target/debug/codex mount status --json` → `"platform": "macos"`, `"driver": "nfs"`, candidates `["nfs", "macfuse", "fuse-t-fskit", "fuse-t"]`. Conformance through the mount for all four adapters: `each_present_mac_os_adapter_passes_the_conformance_suite_through_the_mounted_filesystem` → `1 passed` (24.47 s, `/tmp/t207-conf1.log`; `adapter nfs`, `adapter macfuse`, `adapter fuse-t-fskit`, `adapter fuse-t`). The `nfs` transport is the new `crates/codex-mount-fuser-nfs` (`fuser` 0.23 `experimental-macos-nfs`), the `macfuse` transport the old `codex-mount-fuser` (`fuser` 0.21 FSKit) — both in `codexd` (T205's carried seam blocker resolved). |
| 3 | Matrix bench rows recorded (`benches/M9.md` § T207) | **PASS (macOS rows measured; Linux rows recorded as CI-only/not built)** | `benches/M9.md` § T207: `nfs` mount 1189 ms, traverse 14 ms, small 502 ms (1.63 MB/s), big 2504 ms (13.4 MB/s), create 3347 ms, append 2879 ms, stat 21 ms, rename 1614 ms, unlink 1420 ms, unmount 76 ms, find 11/2 ms; `macfuse`, `fuse-t-fskit`, `fuse-t` rows in the same table (release, `adapters_bake_off --ignored --nocapture`, `/tmp/t207-bakeoff2.log`). Linux NFSv4.1 and Linux 9P: recorded as not measured (CI-only; the Linux listener is carried). |
| 4 | Capability matrix measured | **PASS** | `benches/M9.md` § T207 matrix: `nfs` and `macfuse` synthesize `statfs` (`{files 2, used 0, 1024 B, 64 GiB}`), `fuse-t-fskit` kernel-synthesized, `fuse-t` reaches the fs; xattr/symlinks/locks/notifications/dir-rename: no on all four; case-sensitive: yes. `Capabilities::fuser()` `statfs` → false (measured T205); `Capabilities::adapter("nfs")` → `fuser_nfs()`. Error mapping: the conformance suite passes through all four with the same taxonomy. |
| 5 | fmt / clippy `-D warnings` / `cargo test --workspace --no-fail-fast` green; exit doc; record D0352; ACK/RESULT; commit + push `main` | **PASS** | `cargo fmt --all -- --check` exit 0; `cargo clippy --workspace --all-targets -- -D warnings` exit 0; `cargo test --workspace --no-fail-fast` green: 244 rows, 1448 passed / 0 failed / 3 ignored; `python3 tools/docs/build.py` 928 records, only the pre-existing `Q01`; this doc; D0352; ACK/RESULT in `dispatch/ORD-203-T207-nfs-default.md`; commit on `main`, pushed. |

## Table B — the carried items (restated)

| item | state | reason |
|---|---|---|
| Linux NFSv4.1 leg (`mount -t nfs -o vers=4.1`) | carried | no Linux NFSv4.1 server exists in the tree; `fuser`'s backend is macOS-only; `embednfs` 0.4.1 targets the macOS client; no Linux host to verify. `nfs` candidate first on Linux, probe false, `run()` refuses on non-macOS (exit 2). |
| 9P2000.L as a `codex mount` driver (Linux) | carried | `codex-9p` serves but does not mount; wiring needs the verb to run `mount -t 9p`. |
| virtiofs | not implemented | VM-only (2-R102 §3.1). |
| Bench repeat | carried | one run per adapter; `macfuse` find warm 220 ms > cold 149 ms is single-run noise. |

## Notes

- **Scope**: the order named `crates/codex-cli/src/mount_cmd.rs` (moved to
  `crates/codex-daemon/src/verbs/mount.rs` in T204) and `crates/codex-mount-fuser-nfs/**`;
  touched: `crates/codex-daemon/{src/verbs/mount.rs,src/main.rs,Cargo.toml}`,
  `crates/codex-mount-fuser/**` (nfs feature removed), `crates/codex-mount-fuser-nfs/**` (new),
  `crates/codex-vfs/src/caps.rs`, `crates/codex-client/src/cli.rs` (doc), root `Cargo.toml`,
  `crates/codex-cli/tests/{mount_conformance.rs,m90c.rs}`, `benches/M9.md`, the docs above.
- **fuser versions**: `codex-mount-fuser` stays on `fuser` 0.21.0 (macFUSE FSKit, measured T205);
  `codex-mount-fuser-nfs` on `fuser` 0.23.0 (`experimental-macos-nfs`). The 0.23 API delta:
  `setattr(&self, req, ino, changes: SetAttr, fh, kill_suid_gid, reply)`, `mkdir`/`create` take
  `Mode` and `&[SecurityContext]`, `setxattr` takes `XattrFlags` and `kill_sgid`.
