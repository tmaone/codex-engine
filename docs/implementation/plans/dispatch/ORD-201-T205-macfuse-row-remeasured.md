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

## RESULT
