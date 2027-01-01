# ORD-194 — T198: the 9P2000.L export adapter — the codex namespace over 9P (Linux `v9fs`, no FUSE)

status: queued · milestone: M9.1 follow-on (2-R100 §14.2; the Plan 9 lineage made real) · refs: 2-R100 §14; §37.7 (9P interop), 2-R96 §1 (the Plan 9 concept inventory); ORD-191 (`codex-mountd`, the RPC, the capability model)

**Scope note:** 9P is an **export adapter** of the same `codex-vfs` core (like the FUSE adapter) —
not the wire protocol (§37.2's DRISL stays) and not a second semantics implementation. Read/write
go through the same gate and audit.

## Goal

1. **`codex-9p`** — a 9P2000.L server in `codex-mountd` (or a sibling binary) over a local socket
   / TCP on loopback (opt-in), serving a mounted volume's `Volume` calls: `Tversion/Tattach/
   Twalk/Topen/Tread/Twrite/Tclunk/Tcreate/Tremove/Tstat/Twstat/Tmkdir/Trmdir/Trename/Treaddir/
   Txattrwalk/Txattrcreate/Tfsync/Tflush` — the 9P2000.L set with the Linux `v9fs` client as the
   primary consumer; the Linux host mounts with `mount -t 9p -o trans=unix,version=9p2000.L,
   uname=<user>,access=any aname=<alias>` (documented command, no FUSE).
2. **The semantics** — the same gate/audit/conflict rules as the FUSE adapter; unsupported ops
   (where the transport cannot carry them) are typed `E_UNSUPPORTED` as 9P errors, consistent
   with the capability model (ORD-191).
3. **macOS read path (optional)** — document that `9pfuse` (plan9port) over FUSE-T/macFUSE reaches
   the same export; the macOS default stays the native FUSE adapter(s) (ORD-193).
4. **The conformance suite** must run against the 9P adapter on Linux (CI `rust · ubuntu-24.04`
   leg: mount with `v9fs` if the runner allows it — else a pure-Rust 9P client test asserting the
   message exchange and the gate behaviour), recorded in the exit doc.
5. **Docs**: `docs/implementation/plans/MOUNT-9P-RESULTS.md`, record `D0341`,
   `tests/MOUNT-9P-EXIT.md`, `NEXT-STEPS.md`; 2-R100 §14.4 row updated; §37.7's 9P sentence
   folded (read-only courtesy → the export adapter exists).

## Scope (allowed paths)

`crates/codex-vfs/**`, `crates/codex-mountd/**`, `crates/codex-9p/**` (new), `crates/codex-cli/src/{mount_cmd.rs, …}`,
`crates/codex-cli/tests/**`, `.github/workflows/ci.yml` (the Linux leg, if a mount is added),
`docs/implementation/plans/MOUNT-9P-RESULTS.md`, record `D0341`, `tests/MOUNT-9P-EXIT.md`,
`docs/implementation/plans/NEXT-STEPS.md`,
`docs/design/research/2-R100-macos-filesystem-transports.md` (§14.4 row only).

## Acceptance

1. A 9P2000.L server serves a mounted volume on a loopback socket: a 9P client test walks, reads,
   writes (through the gate), creates, removes, renames, reads directories, stats/twstats, and
   xattr-walks (E_UNSUPPORTED where the source has none).
2. On the Linux CI leg: `mount -t 9p` works against the daemon (or, if the runner cannot mount,
   the pure-Rust client test is the acceptance and the limitation is recorded).
3. A grant-denied write returns the 9P error and leaves the audit line.
4. `cargo fmt --check`, `clippy --workspace --all-targets -- -D warnings`, `cargo test
   --workspace --no-fail-fast` green; exit doc; record D0341; `## ACK` / `## RESULT`; commit +
   push `main`.

Executor: **development** session (sequential, `main`); persona per `AGENTS.md`.

## ACK

## RESULT

ACK 2027-01-01 — goal: a 9P2000.L export adapter of the same `codex-vfs` core (the `codex-mountd`
volume over 9P, gate/audit/conflict unchanged; Linux `v9fs` as the primary consumer; pure-Rust
client as the acceptance client); scope: `crates/codex-9p` (new), `codex-cli` tests + dev-dep,
`.github/workflows/ci.yml` (the best-effort Linux leg), the results/record/exit/NEXT-STEPS docs,
the 2-R100 §14.4 row. Out of scope: the spec source (the §37.7 sentence is carried), the DRISL
wire protocol, the macOS FUSE adapters' behaviour, another order's files, `data/`, secrets.

RESULT 2027-01-01 — delivered.
- `crates/codex-9p`: `proto` (9P2000.L codec), `server` (9P2000.L over any `Volume`: Tversion,
  Tauth refused, Tattach, Twalk, Tlopen, Tlcreate, Tread, Twrite, Tclunk, Tremove, Tgetattr,
  Tsetattr, Treaddir, Tmkdir, Trenameat (+ Trename), Tunlinkat, Tfsync, Tflush, Tstatfs,
  Txattrwalk, Txattrcreate; `EOPNOTSUPP`/`ENOSYS`/`EBADF` typed), `client` (`P9Client` +
  `P9Volume`), `main` (`codex-9p --socket <volume endpoint> --listen <unix socket> [--tcp addr]`).
  Linux errno mapping (`ENOTEMPTY` 66→39, `ENOTSUP` 45→95).
- Acceptance 1 PASS: `cargo test -p codex-9p` → 4 integration tests (conformance suite through
  a `P9Volume`, a full client pass, the wire exchange, a read-only volume → `EROFS`).
- Acceptance 2 RECORDED LIMITATION: `tests/v9fs_mount.rs` (`#[ignore]`, Linux-only) + the CI
  step on `ubuntu-24.04` (best-effort); not run in this session (macOS host) — the pure-Rust
  client test is the acceptance taken, per the order.
- Acceptance 3 PASS: `mount_conformance.rs::the_nine_p_export_refuses_a_grant_denied_write…`
  (share volume through 9P and the `codex-9p` binary: write → gate → revoke → `PermissionDenied`
  (9P `EACCES`) + `SHARE_PUT deny` in bob's outbound audit; alice's file unchanged).
- Acceptance 4: `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets --
  -D warnings` exit 0; `cargo test --workspace --no-fail-fast` 1351 passed / 0 failed / 3
  ignored; `tests/MOUNT-9P-EXIT.md`, `MOUNT-9P-RESULTS.md`, D341, NEXT-STEPS, 2-R100 §14.4 row;
  commit on `main` — **not pushed** (the researcher pushes).
Carried: the CI `v9fs` mount leg verified on a Linux runner; `9pfuse` on macOS; §37.7's 9P
sentence fold at the next spec rebuild; `Tlock`/`Tgetlock` (locks false).
