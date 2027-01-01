# MOUNT-EXIT — the FUSE-T mount helper, the live mount (T194 / ORD-190)

Date: 2026-12-31 · Order: ORD-190 (T194) · Record: D337 ·
Results: `docs/implementation/plans/MOUNT-FUSET-RESULTS.md` ·
Host: macOS 27.3.1 arm64 (Apple M1), rustc 1.101.0, debug profile; FUSE-T 1.2.9 installed
(`/usr/local/lib/libfuse-t.dylib`, `/usr/local/include/fuse`).

## Acceptance rows

| # | Criterion | Verdict | Evidence |
|---|---|---|---|
| 1 | The helper builds on macOS with FUSE-T present and builds (stub) where it is absent; `cargo test --workspace` green on both paths | **PASS** | `crates/codex-mount-fuse/build.rs` probes `fuse/fuse.h` + `libfuse-t.dylib` (`FUSE_T_INCLUDE`/`FUSE_T_LIB`, `/usr/local`, `/opt/homebrew`); present here: the shim compiles (`csrc/fuset_adapter.c`, libfuse 2.9 / `FUSE_USE_VERSION 26`) and `target/debug/codex-mount-fuse` links `libfuse-t` with an rpath. Absent: the shim is skipped and the binary prints `E_MOUNT_NO_DRIVER` and exits 2 (`crates/codex-mount-fuse/src/main.rs` `#[cfg(not(fuset))]`; asserted by `mount_live::the_helper_without_a_state_dir_is_a_typed_error` and `mount_live::mount_plan_names_the_helper_the_share_and_the_driver` on a host without a driver). `crates/codex-vfs` has no FUSE types (pure Rust, no build probe). Linux CI builds the stub. |
| 2 | `codex mount <alias> --mountpoint <dir>` on this host → the mount is visible (`mount \| grep codex`), a file written through the mount is readable on the peer, a file put by the peer is readable through the mount; a write without the grant fails | **PASS** | See § Live evidence (the real commands and output). `mount \| grep codex` → `fuse-t:/codex a on …/mp (nfs, nodev, nosuid, mounted by mds)`; `echo > mp/from-mount.txt` → alice's `a-proj/from-mount.txt` has it; alice's `net share push proj --to bob` → `cat mp/from-peer.txt` returns it; after revoking bob's write grants (`net/peers/<bob>.toml`: `share.*` → `share.read`, `blob.*` → `blob.read`) the write does not reach alice and bob's `net/audit-out.jsonl` records `{"capability":"share.write","op":"SHARE_PUT","path":"proj","decision":"deny"}`. Caveat: FUSE-T's NFS backend acknowledges the write before the flush, so the syscall may return success (the refusal is the lost write + the audit line + the dropped buffer); a `readdir` without `share.read` does surface `EACCES`. Recorded in D337 item 5. |
| 3 | `codex unmount` / process exit leaves no mount; `codex mount status` reports driver `fuse-t` | **PASS** | `codex unmount <mp> --json` → `{"unmounted":"…/mp","was_mounted":true,"alias":"a","still_mounted":false}`; `mount \| grep codex` → no match; `codex mount status --json` → `"mounted": false`; before the mount: `"driver": "fuse-t"`, `"candidates": ["fskit","fuse-t"]`, `"mounted": false`; mounted: `"driver":"fuse-t"`, `"share":"proj"`, `"mounted_now": true`. The live test also asserts the helper process is gone (`/bin/kill -0`). |
| 4 | `cargo fmt --check`, `clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace --no-fail-fast` green; exit doc; record D0337; `## ACK` / `## RESULT`; commit + push `main` | **PASS (commit; push left to the researcher)** | § Checks and § Suite. Record `D0337-t194-fuse-t-mount-helper-codex-vfs-core-libfuse-t-adapter-live-mount.md`; `## RESULT` in ORD-190; committed on `main` with explicit paths, not pushed (development-session protocol). |

## Live evidence

Two daemons on loopback: alice holds the share `proj` (`sync`, `private`, `a-proj/notes.txt`),
bob joins alice (`--alias a`) and binds alice→bob. Each `$` line is the command run (as the
named node) and the lines under it are its real output.

```
$ codex net init netm --node alice --json
node=hxfy3eut2bnkymyqd5li3aux7htnu5uiyiu34dhxd4wfq7vshuxa
alice daemon: 127.0.0.1:56614
$ codex net invite --roles member --json   (alice)
code=g5h7-beqx-xsue
$ codex net join <code> --peer <alice> --alias a --name bob --json   (bob)
node=mkhbomita27hr2mor5q3d65et2a4iad3w4tjmudh352rb2gcritq
bob daemon: 127.0.0.1:56616
$ codex net share create proj --path <a-proj> --mode sync --visibility private --json   (alice)
{
  "name": "proj",
  "kind": "files",
  "paths": [],
$ codex mount status --json   (bob, before the mount)
{
  "platform": "macos",
  "driver": "fuse-t",
  "candidates": [
    "fskit",
    "fuse-t"
  ],
  "mounted": false,
  "mounts": []
}
$ codex mount a --share proj --mountpoint <mp> --json   (bob)
  "mountpoint": "/Users/mds/.hermes/cache/scratch/t194-evidence/mp",
  "driver": "fuse-t",
  "share": "proj",
  "mounted": true,
  "pid": 56293,
$ mount | grep codex
fuse-t:/codex a on /Users/mds/.hermes/cache/scratch/t194-evidence/mp (nfs, nodev, nosuid, mounted by mds)
$ ls mp; cat mp/notes.txt
notes.txt
v1 notes
$ echo "hello from the mount" > mp/from-mount.txt; ls a-proj; cat a-proj/from-mount.txt
from-mount.txt
notes.txt
hello from the mount
$ codex net share push proj --to bob --json   (alice, with a new file in a-proj); cat mp/from-peer.txt
{
  "share": "proj",
  "to": "bob",
  "accepted": [
    "from-mount.txt",
    "from-peer.txt"
from-mount.txt
from-peer.txt
notes.txt
hello from the peer
$ codex mount status --json   (bob, mounted)
  "driver": "fuse-t",
  "mounted": true,
      "alias": "a",
      "driver": "fuse-t",
      "share": "proj",
      "mounted_now": true
$ revoke bob's write grants on alice (net/peers/<bob>.toml: share.* → share.read, blob.* → blob.read)
capability = "share.read"
capability = "blob.read"
$ echo "should not land" > mp/denied.txt; ls a-proj; tail -1 bob/state/net/audit-out.jsonl; cat mp/notes.txt
from-mount.txt
from-peer.txt
notes.txt
{"seq":6,"at":1798763214,"direction":"out","epoch":5,"principal":"a","capability":"share.write","op":"SHARE_PUT","path":"proj","decision":"deny","peering":"","prev":"f86a3ce980ed05f258458134b48f0092",
v1 notes
$ codex unmount <mp> --json   (bob); mount | grep codex; codex mount status --json
{"unmounted":"/Users/mds/.hermes/cache/scratch/t194-evidence/mp","was_mounted":true,"alias":"a","still_mounted":false}
no codex mount in the mount table
  "mounted": false,
```

Notes on the evidence: the grant revocation is a direct edit of alice's `net/peers/<bob>.toml`
because there is no `net grant --revoke` verb yet (the gate re-reads the file per request); the
`accepted` list shows no AppleDouble `._from-mount.txt` — the NFS client's side file is held in
the volume's shadow map and never pushed; `codex net get` / `codex net put` are the config-store
and bundle verbs, so the round trip is shown through the share holder's directory and
`codex net share push` (see `MOUNT-FUSET-RESULTS.md` § Where the order's wording is narrower).

## Automated live test

`cargo test -p codex-cli --test mount_live --offline -- --test-threads=1`

| test | this host (FUSE-T) | CI without FUSE-T |
|---|---|---|
| `live_mount_round_trips_through_fuse_t_and_a_grant_denied_write_fails` | ok | returns early (skipped) |
| `mount_plan_names_the_helper_the_share_and_the_driver` | ok | ok (asserts the no-driver branch) |
| `the_helper_without_a_state_dir_is_a_typed_error` | ok | ok (asserts `E_MOUNT_NO_DRIVER`) |

Result: **3 passed, 0 failed** (run repeatedly; each run leaves 0 `fuse-t` mounts and no helper
process — the test's `Cleanup` guard unmounts on panic too, and `crates/codex-cli/tests/m91b.rs`
now unmounts the `home attach` view on this host and at the end of the test).

## Checks

- `cargo fmt --all -- --check` → clean.
- `cargo clippy --workspace --all-targets --offline -- -D warnings` → clean.
- `cargo build -p codex-vfs -p codex-mount-fuse -p codex-cli --offline` → clean.
- `python3 tools/docs/build.py` → `built: records 913 sections 507` (D337 indexed; unknown ids 1
  is pre-existing).

## Suite

- `cargo test --workspace --no-fail-fast --offline` → **1302 passed, 0 failed, 2 ignored** —
  run twice (run 3 and run 4 of this session), exit 0 both; 207 test binaries. Leave behind: 0
  `fuse-t` mounts, 0 helper processes, 0 daemons.
- Ignored (pre-existing measurements): `m9_bench`, `audit_append_cost`.
- New tests: `crates/codex-mount-fuse` 2 unit tests (plan argv parse, mount options),
  `crates/codex-cli/tests/mount_live.rs` 3 tests (live 1 + plan/helper 2).
- `crates/codex-cli/tests/m91b.rs` (`home_attach_status_detach_over_a_workspace_set_...`) is now
  driver-aware: with FUSE-T present `home attach` mounts for real, the test accepts the mounted
  state, checks `detach` unmounted the view, and detaches at the end (it had hung at the temp-tree
  cleanup once the mount was real; the re-attach path unmounts an earlier view first).
- `crates/codex-cli/tests/tui_wiring_a.rs` pty SIGKILL leg: failed twice inside the workspace
  suite (60 s wait on `session show --json`) while passing standalone in ~4 s; the wait now polls
  the session file directly (no `session show` process per 25 ms tick — the fork storm starved the
  writer under suite load) and re-sends Enter while the line sits in the prompt. Passed
  standalone 3/3 and in runs 3 and 4.

## Open / carried

- FSKit (2-R100 §10 Phase 3, `codex-mount-fskit`): signing + appex + bridge daemon; the `Volume`
  core is what it will call.
- Linux `fuse3`: the shim is libfuse 2.9 / FUSE-T-shaped; on Linux the helper builds as the stub.
- `xattr`: not carried by the share model (`getxattr` → `-ENOTSUP`); a directory rename is
  `VfsError::Unsupported` (`E_UNSUPPORTED`).
- A grant-denied write does not surface as an errno through FUSE-T's NFS backend (D337 item 5).
- ORD-191 (`codex-mountd` + local RPC, the conformance suite) is queued.
