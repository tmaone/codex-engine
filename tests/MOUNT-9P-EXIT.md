# MOUNT-9P-EXIT — the 9P2000.L export adapter (T198 / ORD-194)

Date: 2027-01-01 · Order: ORD-194 · Record: D341 ·
Results: `docs/implementation/plans/MOUNT-9P-RESULTS.md` ·
Host: Apple M1, macOS 27.3.1, rustc 1.101.0 (no Linux host, CI not run in this session).

## Acceptance rows

| # | Criterion | Verdict | Evidence |
|---|---|---|---|
| 1 | A 9P2000.L server serves a mounted volume on a loopback socket: a 9P client test walks, reads, writes (through the gate), creates, removes, renames, reads directories, stats/twstats, and xattr-walks (`E_UNSUPPORTED`/`EOPNOTSUPP` where the source has none) | **PASS** | `crates/codex-9p/tests/conformance.rs` (4 tests, `cargo test -p codex-9p -- --test-threads=1` → 4 passed): the conformance suite through a `P9Volume` over the Unix socket (`root_is_a_dir`, `root_readdir`, `mkdir_and_dir_getattr`, `create_write_flush_read_lookup`, `read_slice_and_eof`, `readdir`, `truncate_down_and_up`, `statfs`, `rename_and_unlink`, `rmdir_empty_and_not_empty`, `error_taxonomy`, `xattr_unsupported`, `rename_dir_carried`); a raw client walks (d1 → a.txt), reads + reads at an offset + EOF, writes (`HELLO`) and `fsync`s, `lcreate`/`unlinkat`, `mkdir`/`renameat`/`unlinkat AT_REMOVEDIR`, reads a directory (`.`, `..`, `a.txt`) and at an offset, `getattr` (size, mode, uid/gid, blocks), `setattr` truncate down/up, `xattrwalk` ("" and a name) → `EOPNOTSUPP` (95), `xattrcreate` → `EOPNOTSUPP`, `statfs` (`V9FS_MAGIC`); a read-only volume answers `EROFS` (30) for a write open and a create and reads still work. The gate: a write through the exported share volume (below). |
| 2 | On the Linux CI leg: `mount -t 9p` works against the daemon (or, if the runner cannot mount, the pure-Rust client test is the acceptance and the limitation is recorded) | **RECORDED LIMITATION** | `crates/codex-9p/tests/v9fs_mount.rs` (`#[ignore]`, `cfg(target_os = "linux")`: starts the server on a Unix socket, `sudo -n mount -t 9p -o trans=unix,version=9p2000.L,uname=root,access=any,port=<socket>`, reads `hello.txt`, checks a dir, `umount`; if the runner cannot mount it prints why and returns). The CI step `9P v9fs mount (Linux kernel client, best-effort; ORD-194)` runs it on `ubuntu-24.04` and never fails the build. **Not run here** (macOS host; CI was not executed in this session) — the pure-Rust client tests are the acceptance taken, per the order's alternative. |
| 3 | A grant-denied write returns the 9P error and leaves the audit line | **PASS** | `crates/codex-cli/tests/mount_conformance.rs::the_nine_p_export_refuses_a_grant_denied_write_with_the_error_and_the_audit_line` (`cargo test -p codex-cli --test mount_conformance the_nine_p -- --test-threads=1 --nocapture` → ok, 4.4 s): a bob share volume from alice (`setup(false)`), exported in-process over 9P and through the shipped `codex-9p --socket … --listen …` binary: read `/notes.txt` = `v1 notes\n`; write `v2 notes\n` → flush → lands on alice; `revoke_writes`; the next write is `Err(PermissionDenied)` (9P `Rlerror` 13 `EACCES`), alice's file is still `v2 notes\n`, bob's outbound audit has a line with `"op":"SHARE_PUT"` and `"decision":"deny"`. The binary leg reads `v2 notes\n` through the `codex-9p` process. |
| 4 | `cargo fmt --check`, `clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace --no-fail-fast` green; exit doc; record D341; `## ACK` / `## RESULT`; commit + push `main` | **PASS (commit; push left to the researcher)** | § Checks and § Suite. |

## Checks

- `cargo fmt --all -- --check` → clean.
- `cargo clippy --workspace --all-targets --offline -- -D warnings` → clean (exit 0, log
  `t198-clippy4.log`).
- `python3 tools/docs/build.py` → see § Suite.

## Suite

- `cargo test --workspace --no-fail-fast --offline` → **1351 passed, 0 failed, 3 ignored**
  (222 test-result rows, exit 0; log `/Users/mds/.hermes/cache/scratch/t198-suite1.log`; a
  second run after the `stop_mountd` fallback edits — `t198-suite2.log` — the same 1351 / 0 / 3).
  The ignored ones: `m9_bench`, `audit_append_cost`, `adapters_bake_off` (plus the Linux-only
  `linux_v9fs_mounts_the_export`, compiled out on macOS).
- New tests: `codex-9p` in-crate 1 (`proto` frame round-trip + bad size), integration 4
  (`tests/conformance.rs`); `codex-cli` +1 (`the_nine_p_export_refuses_a_grant_denied_write…`).
- **Leftover-daemon flake (pre-existing, T195-era test-cleanup race; not introduced here):**
  after each of the two parallel workspace suites one `codex-mountd` survived its test's
  cleanup (`serve --state-dir <tmp>/bob/state`, the state dir already gone). `stop_mountd` in
  `mount_live.rs` and `mount_sources.rs` gained the `pgrep -f "codex-mountd serve --state-dir
  <state>"` fallback that `mount_conformance.rs` got in T197 (the three copies are now the same
  code); the daemon still survived once in `suite2`, so the race is not fully explained — it
  was stopped by pid and its `/tmp/codex-mountd-*` runtime dir trashed. Host left: 0 mounts,
  0 daemons, 0 runtime dirs. Carried.

## Notes

- 9P2000.L carries stat/wstat as `Tgetattr`/`Tsetattr` (the order's list is the 9P2000 name);
  the server implements the 9P2000.L set and the legacy `Trename`.
- Errors on the wire are Linux errno numbers (`codex_9p::linux_errno`: `ENOTEMPTY` 66 → 39,
  `ENOTSUP` 45 → `EOPNOTSUPP` 95); the client maps back for `P9Volume`.
- `Tlock`/`Tgetlock`, `Tsymlink`, `Tmknod`, `Tlink`, `Txattrcreate` answer `EOPNOTSUPP` (the
  capability model: no locks, no symlinks, no xattrs; the share model carries no hard links).
