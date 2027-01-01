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

## RESULT
