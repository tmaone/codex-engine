# ORD-201 — T205: the macFUSE FSKit adapter row, re-measured (the extension is enabled)

status: queued · milestone: M9.7 (ORD-193 carry) · refs: ORD-193 RESULT, `MOUNT-ADAPTERS-RESULTS.md` "Carried", D0340; 2-R100 §14

**Why now:** the owner enabled macFUSE's file system extension in System Settings (Login Items &
Extensions → File System Extensions), which was the blocker recorded in D0340/T197; the
`macfuse` row (`codex-mount-fuser`, `fuser` 0.21 on macFUSE 5.5's FSKit `MFMount`) could not
mount before.

## Goal

1. **Re-run the `macfuse` row** of the T197 bake-off on this host: mount the fixture volume via
   `codex-mount-fuser` (driver `macfuse`), run the conformance suite through the mount, fill the
   `macfuse` column of the capability matrix (measured, not "declared"), and add the bake-off
   numbers to `benches/M9.md` § T197 (all ten rows) beside the other three adapters.
2. **The verdict**: name the driver order with the measured macFUSE row included (does `fuser-nfs`
   stay first? does `macfuse` beat `fuse-t`?) — record the recommendation and the default.
3. **If macFUSE still refuses**: record the exact `MFMount` error / System Settings state and
   carry it as a blocker (no guessing).
4. **Docs**: append to `docs/implementation/plans/MOUNT-ADAPTERS-RESULTS.md` (the row, the
   numbers, the updated verdict), update `tests/MOUNT-ADAPTERS-EXIT.md` row 1, a NEXT-STEPS
   entry; record `D0350` if the driver order changes (else a note in D0340's file is not needed —
   the RESULT carries it). Commit with explicit paths; do not push.

## Scope (allowed paths)

`crates/codex-mount-fuser/**`, `benches/M9.md`, `crates/codex-cli/src/mount_cmd.rs` (only if the
driver probe needs it), `docs/implementation/plans/MOUNT-ADAPTERS-RESULTS.md`,
`docs/implementation/records/dec/D0350-*.md`, `tests/MOUNT-ADAPTERS-EXIT.md`,
`docs/implementation/plans/NEXT-STEPS.md`, the order file.

## Acceptance

1. The `macfuse` row measured (or the blocker restated with the exact error).
2. Capability matrix `macfuse` column measured; `benches/M9.md` § T197 updated; verdict updated.
3. fmt, clippy `-D warnings`, `cargo test --workspace --no-fail-fast` green; `## ACK` / `## RESULT`;
   commit (no push).

Executor: **development** session (sequential, `main`); persona per `AGENTS.md`.

## ACK

Executor: development session (sequential, `main`), 2027-01-01. Goal: re-run the `macfuse` row of
the T197 bake-off now that the owner enabled macFUSE's FSKit file-system extension; fill the
capability matrix column (measured), add the numbers to `benches/M9.md` § T197, state the verdict
(order, default; `D0350` only if the order changes), or record the exact MFMount error / System
Settings state as a blocker. Out of scope: the other adapters' transports, `data/`, secrets, the
GPU job, other orders' files. No push.

## RESULT

**The `macfuse` row is measured** (extension verified enabled), but the measurement needed an
uncommitted scaffold because the T204 seam no longer builds the macfuse transport. D0350 is not
written — the order is unchanged. Docs only committed; gates re-run green.

1. **Extension enabled — verified.** `~/Library/Group Containers/group.com.apple.fskit.settings/
   enabledModules.plist` (mtime 08:42) lists `io.macfuse.app.fsmodule.macfuse` and `…-local`;
   driving `MFMount()` launches `io.macfuse.app.fsmodule.macfuse-local` (log 13:45:59), not the
   T197 error. Mount appears as `macfuse://<uuid> … (macfuse, …, fskit)`.
2. **The probe is obsolete**: on macOS 27.3.1 `systemextensionsctl list` prints only network
   extensions (1 extension) — `verbs/mount.rs::macfuse_fskit_enabled()` and the conformance
   `adapter_present("macfuse")` return false regardless of the real state.
3. **The seam blocks the row (T204 carry)**: `codex-daemon/Cargo.toml` pulls `codex-mount-fuser`
   with `features=["nfs"]`; `codexd mount-fuser --capabilities --json` → `statfs:false` =
   `Capabilities::fuser_nfs()`, so `codex mount --driver macfuse` runs the NFS transport. One
   workspace build cannot carry both fuser transports (Cargo feature unification; `fuser`'s
   `build.rs`). The macfuse transport is built nowhere.
4. **Measured with a scaffold (reverted)**: `codex-mount-fuser` dependency without `nfs`; conformance
   probe reads `enabledModules.plist`, `ADAPTERS=["macfuse"]`; `Capabilities::fuser().statfs=false`.
   Bake-off: mount 1116 ms, traverse 200 922 ms, small 200×4K 772 ms (1.06 MB/s), big 32 MiB
   1547 ms (21.7 MB/s), create 6541 ms, append 5987 ms, stat 200 107 ms, rename 3030 ms, unlink
   1651 ms, unmount 195 ms, find 143/135 ms. Conformance passes with statfs declared synthesized
   (1 passed); fails at the statfs check with the declared `fuser()` (`{files 2, used 0, 1024 B,
   64 GiB}`).
5. **Capability matrix `macfuse` column measured**: xattr no, symlinks no, locks no, notifications
   no, case-sensitive yes, directory rename no, **statfs synthesized** — `Capabilities::fuser()`
   (statfs true) is wrong.
6. **Verdict**: `fuser-nfs` still fastest on eight of ten rows; `macfuse` wins large read
   (21.7 MB/s) and unmount (195 ms), slowest on traversal/stat/rename/find. Order kept
   (`fuse-t`, `fuser-nfs`, `fuse-t-fskit`, `macfuse`), default `fuse-t`; **no D0350**.
7. **Docs**: `MOUNT-ADAPTERS-RESULTS.md` § T205, `tests/MOUNT-ADAPTERS-EXIT.md` row 1 update,
   `benches/M9.md` § T197 (table, verdict, T205 note, matrix), `NEXT-STEPS.md` § T205.
8. **Gates**: fmt exit 0; clippy exit 0; `cargo test --workspace --no-fail-fast` green (242 rows, 1445 passed / 0 failed / 3 ignored);
   `python3 tools/docs/build.py` / `check.py` 927 records, only the pre-existing `Q01`. Commit on `main`, not pushed.
   Carried for a decision: (a) macfuse transport in the seam — separate binary or retire the row;
   (b) `Capabilities::fuser()` statfs → false / `fuser_macfuse()`; (c) probe →
   `enabledModules.plist`.
