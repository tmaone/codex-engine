# ORD-203 — T207: U1 — the NFSv4.1 default (both OS) + the transport matrix bench

status: queued · milestone: M10.1 (owner-approved architecture, 2-R102) · refs: 2-R102 §3.1, T197 verdict (`MOUNT-ADAPTERS-RESULTS.md`), 2-R101 §11, D0340

**Goal**
1. **Driver order**: `codex mount` prefers the kernel NFSv4.1 path on both OSes — `fuser-nfs`
   server + kernel client (`mount_nfs` Darwin, `mount -t nfs -o vers=4.1` Linux) → FSKit (Darwin:
   native or macFUSE FSKit backend when present) → FUSE-T (Darwin) / fuse3 (Linux) → 9P2000.L
   (Linux) → (virtiofs only in a VM). The probe order is a table in `mount_cmd.rs`; `--driver`
   overrides; a missing adapter falls to the next.
2. **Linux leg**: `codex mount --driver nfs` serves the same `codex-vfs` volume to the Linux kernel
   client; the Linux leg is CI-only where the runner cannot mount (recorded, as in T198).
3. **Matrix bench** (`benches/M9.md` § T207): same fixture volume — NFSv4.1 (Darwin + Linux rows
   where possible), FUSE-T, macFUSE FSKit, fuser-nfs (already), 9P (Linux) — sequential read/write,
   200-stat traversal, create/rename/unlink, unmount; capability matrix measured; error mapping
   identical across transports.
4. Docs: `docs/implementation/plans/NFS-DEFAULT-RESULTS.md`, record `D0352`, `tests/NFS-DEFAULT-EXIT.md`,
   NEXT-STEPS.

**Scope**: `crates/codex-cli/src/mount_cmd.rs`, `crates/codex-mount-fuser-nfs/**`,
`crates/codex-mount-fuser/**`, `crates/codex-mount-fuse/**`, `crates/codex-mountd/**`,
`crates/codex-vfs/**`, `crates/codex-cli/tests/**`, `benches/M9.md`, docs above.

**Acceptance**: driver order + probe table; `codex mount` on this host selects NFSv4.1; matrix bench
rows recorded; capability matrix measured; fmt/clippy/tests green; exit doc; record D0352; ACK/RESULT;
commit + push `main`.

## ACK

Executor: development session (sequential, `main`), 2027-01-01. Goal: U1 — `codex mount` prefers
the kernel NFSv4.1 path on both OSes (`nfs` → FSKit → FUSE-T / fuse3 → 9P), `--driver` overrides,
a missing adapter falls to the next; the Linux leg `codex mount --driver nfs` serves the same
`codex-vfs` volume to the Linux kernel client (CI-only where the runner cannot mount); the
transport matrix bench in `benches/M9.md` § T207 with the capability matrix measured and the
error mapping identical; docs `NFS-DEFAULT-RESULTS.md`, D0352, `tests/NFS-DEFAULT-EXIT.md`,
NEXT-STEPS; commit + push `main`. Out of scope: `data/`, secrets, the GPU job, other orders'
files.

## RESULT

Delivered; D0352; results `docs/implementation/plans/NFS-DEFAULT-RESULTS.md`; exit
`tests/NFS-DEFAULT-EXIT.md`; numbers `benches/M9.md` § T207. The Linux NFSv4.1 leg is **not
built** (carried — see 4).

1. **Driver order + probe table** (`crates/codex-daemon/src/verbs/mount.rs`, the moved
   `mount_cmd.rs`): macOS `["nfs", "macfuse", "fuse-t-fskit", "fuse-t"]`, Linux `["nfs",
   "fuse3"]`; `--driver` overrides (alias `fuser-nfs` → `nfs`); first present wins. `nfs` plan =
   `codexd mount-fuser-nfs --driver nfs …`, `subtype=codex-nfs`. `codex mount status --json` on
   this host → `"driver": "nfs"`.
2. **Two fuser transports in two crates on two fuser versions** (resolves T205's seam carry):
   `codex-mount-fuser` (`fuser` 0.21, macFUSE FSKit, adapter `macfuse`, `codexd mount-fuser`) and
   new `crates/codex-mount-fuser-nfs` (`fuser` 0.23 `experimental-macos-nfs`, adapter `nfs`,
   `codexd mount-fuser-nfs` / `codexd nfs`); the 0.23 API delta adapted. `Capabilities::fuser()`
   statfs → false (measured T205); `adapter("nfs")` → `fuser_nfs()`. `macfuse` probe reads
   `enabledModules.plist` (macOS 27).
3. **Measured**: conformance through the mount for all four adapters — 1 passed (24.47 s,
   `/tmp/t207-conf1.log`), same error taxonomy; bench (`/tmp/t207-bakeoff2.log`): `nfs` fastest on
   5 of 11 rows (traverse 14 ms, append 2879 ms, unlink 1420 ms, unmount 76 ms, find 11/2 ms),
   slower big read (13.4 vs 21.5 MB/s) and mount (1189 vs 571 ms); capability matrix measured for
   all four (`nfs` and `macfuse` synthesize statfs).
4. **Carried — Linux leg**: `nfs` is the first Linux candidate but its probe is false there and
   `codex-mount-fuser-nfs::run()` refuses on non-macOS (exit 2): `fuser`'s NFS backend is
   macOS-only, the maintained embeddable NFSv4.1 server (`embednfs` 0.4.1, MIT) targets the macOS
   client, and no Linux host is available to verify a `mount -t nfs -o vers=4.1` leg. 9P2000.L
   (`codex-9p`, T198) is not a `codex mount` driver yet; virtiofs is VM-only.
5. **Gates**: fmt exit 0; clippy exit 0; `cargo test --workspace --no-fail-fast` green: 244 rows, 1448 passed / 0 failed / 3 ignored;
   `python3 tools/docs/build.py` 928 records, only the pre-existing `Q01`. Commit on `main`, pushed.
