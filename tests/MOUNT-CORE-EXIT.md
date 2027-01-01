# MOUNT-CORE-EXIT — `codex-mountd`, the local RPC, the capability model, the conformance suite (T195 / ORD-191)

Date: 2027-01-01 · Order: ORD-191 (T195) · Record: D338 ·
Results: `docs/implementation/plans/MOUNT-CORE-RESULTS.md` ·
Host: macOS 27.3.1 arm64 (Apple M1), rustc 1.101.0, debug profile; FUSE-T 1.2.9 installed
(`/usr/local/lib/libfuse-t.dylib`, `/usr/local/include/fuse`).

## Acceptance rows

| # | Criterion | Verdict | Evidence |
|---|---|---|---|
| 1 | `codex mount <alias> --mountpoint <dir>` works through `codex-mountd` + the thin FUSE adapter on this host; the live test from ORD-190 still passes, now over RPC | **PASS** | § Live evidence: `codex mount a --share proj --mountpoint …/mp --json` → `"mounted": true`, `"socket": "/tmp/codex-mountd-368121f6f8b74af6/v1.sock"`, `"volume": "v1"`, `"pid": 91250`; `/sbin/mount` → `fuse-t:/codex a on …/mp (nfs, nodev, nosuid, mounted by mds)`; the mount reads `notes.txt` (`v1 notes`) and a mounted write appears in alice's share dir; `codex unmount` → `still_mounted: false`, `mount \| grep -c codex` = 0, and mountd's volume list is empty. `crates/codex-cli/tests/mount_live.rs` (3 tests) asserts the plan carries `--socket`, the record carries `volume`/`socket`/`capabilities`, status shows `mountd` with one serving volume (none after unmount), and the helper's `--capabilities --json`; it passes. |
| 2 | The RPC op set is complete for the share + home sources; a client library in `codex-vfs` is used by the adapter | **PASS** | `codex-vfs::rpc::Request` carries `hello`, `info`, `ping`, `lookup`, `getattr`, `readdir`, `read`, `write`, `flush`, `create`, `unlink`, `mkdir`, `rmdir`, `rename`, `truncate`, `statfs`, `getxattr`, `setxattr`, `listxattr`; `codex-vfs::remote::RemoteVolume` implements `Volume` over the framed protocol and is what `codex-mount-fuse` uses (its `codex_fs_*` callbacks answer from a `RemoteVolume`; `--socket` is required; `getxattr` forwards to the volume). The conformance suite runs the whole op set through the RPC for the `share` and `home` sources (`crates/codex-cli/tests/mount_conformance.rs`) and for the in-memory transport (`crates/codex-vfs/tests/conformance.rs`). |
| 3 | The capability model: an adapter's declared capability set is reported by `codex mount status --json`; an unsupported op returns `E_UNSUPPORTED` on that adapter | **PASS** | `codex mount status --json` → `"capabilities": {"xattr": false, "symlinks": false, "locks": false, "notifications": false, "case_sensitive": true, "rename_dirs": false}` (text: `capabilities: case_sensitive`); `codex-mount-fuse --capabilities --json` prints the same set. `E_UNSUPPORTED` is asserted by the suite for every transport that declares the capability absent: memory/RPC (`xattr_unsupported`), `share` and `home` (`xattr_unsupported`, `rename_dir_unsupported`), FUSE-T (`xattr_unsupported` through `xattr -p`; `rename_dir_unsupported` on the POSIX side is a refusal — FUSE-T's NFS front-end returns `EACCES` for `-ENOTSUP`, `UnsupportedStyle::Refused`, typed at the adapter/RPC boundary). |
| 4 | The conformance suite runs green against the in-memory transport in CI and against the FUSE-T adapter on this host (recorded in the exit doc) | **PASS** | § Conformance: `cargo test -p codex-vfs` 5/5 (memory direct, memory behind RPC, refusal legs, read-only endpoint); `cargo test -p codex-mountd` 3/3 (endpoint over the daemon's socket); `cargo test -p codex-cli --test mount_conformance` 2/2 (share + home over mountd+RPC, and the FUSE-T adapter through the mountpoint). |
| 5 | `cargo fmt --check`, `clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace --no-fail-fast` green; exit doc; record D0338; `## ACK` / `## RESULT`; commit + push `main` | **PASS (commit; push left to the researcher)** | § Checks and § Suite. Record `docs/implementation/records/dec/D0338-t195-mountd-rpc-capabilities-conformance.md`; `## ACK` / `## RESULT` in ORD-191; committed on `main` with explicit paths, not pushed (development-session protocol). |

## Live evidence

Two loopback daemons: alice holds `proj` (`sync`, `private`, `a-proj/notes.txt`); bob joins
alice (`--alias a`), binds alice→bob, has `share.*`/`blob.*` grants each way, and joins `proj`.
The transcript is `/Users/mds/.hermes/cache/scratch/t195-evidence.log` (script
`t195_evidence.sh`, state dir `/Users/mds/.hermes/cache/scratch/t195-live.vyJRx4`).

```
$ codex mount a --share proj --mountpoint …/mp --json        (bob)
{
  "alias": "a", "driver": "fuse-t", "platform": "macos",
  "socket": "/tmp/codex-mountd-368121f6f8b74af6/v1.sock",
  "argv": ["codex-mount-fuse", "--driver", "fuse-t", "--alias", "a", "--node", …, "--addr",
           "127.0.0.1:59392", "--share", "proj", "--prefix", "", "--socket",
           "/tmp/codex-mountd-368121f6f8b74af6/v1.sock", "--mountpoint", "…/mp"],
  "share": "proj", "mounted": true, "pid": 91250,
  "volume": "v1", "volume_name": "proj", "volume_kind": "share",
  "capabilities": {"xattr": false, "symlinks": false, "locks": false,
                   "notifications": false, "case_sensitive": true, "rename_dirs": false}
}
$ /sbin/mount | grep codex
fuse-t:/codex a on …/t195-live.vyJRx4/mp (nfs, nodev, nosuid, mounted by mds)
$ ls mp; cat mp/notes.txt
notes.txt
v1 notes
$ printf 'hello from the mount\n' > mp/from-mount.txt; ls …/a-proj; cat …/a-proj/from-mount.txt
from-mount.txt
notes.txt
hello from the mount
$ codex mount status --json        (bob, mounted)
{ "platform": "macos", "driver": "fuse-t", "candidates": ["fskit", "fuse-t"],
  "capabilities": {"xattr": false, "symlinks": false, "locks": false, "notifications": false,
                   "case_sensitive": true, "rename_dirs": false},
  "mountd": {"pid": 91248, "running": true, "volumes": [
      {"volume": "v1", "socket": "/tmp/codex-mountd-368121f6f8b74af6/v1.sock",
       "source": {"kind": "share", "alias": "a", "share": "proj", "prefix": "", "read_only": false},
       "name": "proj", "kind": "share", "read_only": false,
       "capabilities": {"xattr": false, …}, "state": "serving"}]},
  "mounted": true,
  "mounts": [{"alias": "a", "mountpoint": "…/mp", "driver": "fuse-t", "share": "proj",
              "pid": 91250, "volume": "v1", "capabilities": {…}, "mounted_now": true}] }
$ codex-mountd status --state-dir bob/state
codex-mountd pid 91248 (control protocol 1) — 1 volume(s)
  v1  share  proj  serving  /tmp/codex-mountd-368121f6f8b74af6/v1.sock
$ codex unmount …/mp --json
{"unmounted":"…/mp","was_mounted":true,"alias":"a","still_mounted":false}
$ /sbin/mount | grep -c codex ; codex mount status --json   (after)
0
{ … "mountd": {"pid": 91248, "running": true, "volumes": []}, "mounted": false, "mounts": [] }
$ codex-mountd stop --state-dir bob/state ; ls -d /tmp/codex-mountd-* ; ps … | grep codex-mount
codex-mountd stopping (pid 91248)
```

Without a daemon: `codex mount status --json` → `"mountd": {"pid": null, "running": false,
"volumes": []}`; `codex-mountd status` → `codex-mountd: the mount daemon is not running (no
control socket at /tmp/codex-mountd-<hash>/control.sock: No such file or directory (os error 2))`,
exit 1.

## Conformance

The suite (`codex-vfs::conformance`) checks: root dir + listing; mkdir + dir getattr; create,
write at two offsets, flush, read back, lookup, size; offset reads + EOF; readdir; truncate down
and up (zero-filled); statfs; rename (file) + unlink twice; rmdir of a non-empty dir (`NotEmpty`)
and of an empty one; the error taxonomy (missing path, read of a directory, `..` escape →
`Invalid`); xattr round-trip or `E_UNSUPPORTED`; directory rename carried or `E_UNSUPPORTED`.
The refusal leg (`expect_refusals`) asserts `create`/`write`/`flush` answer `E_GRANT_DENIED`,
reads still work and nothing lands.

| target | test | checks asserted |
|---|---|---|
| in-memory `MemVolume` | `codex-vfs`, `the_in_memory_transport_passes_the_conformance_suite` | all, `xattr_unsupported`, `rename_dir_carried` |
| in-memory behind the RPC (`RemoteVolume` + `rpc::serve_connection`) | `codex-vfs`, `the_rpc_transport_passes_the_conformance_suite_over_a_unix_socket` | all, `xattr_unsupported`, `rename_dir_carried`; read-only endpoint → `E_READ_ONLY` (`a_read_only_transport_…`) |
| `MemVolume` behind `codex-mountd` | `codex-mountd`, `mount_serves_one_endpoint_per_volume_and_unmount_closes_it` | all, `xattr_unsupported`, `rename_dir_carried`; unmount removes the socket |
| `share` source over mountd + RPC | `codex-cli`, `the_share_and_home_sources_pass_the_conformance_suite_over_mountd` | all, `xattr_unsupported`, `rename_dir_unsupported`; refusal leg (`SHARE_PUT` `deny` in `net/audit-out.jsonl`) |
| `home` source over mountd + RPC (workspace set, `/notes`) | same test | all inside a declared root; `outside.txt` invisible and refused; `E_UNSUPPORTED` for xattr and directory rename |
| FUSE-T adapter through the mountpoint (`PosixVolume`) | `codex-cli`, `the_fuse_t_adapter_passes_the_conformance_suite_through_the_mounted_filesystem` | all, `xattr_unsupported`, `rename_dir_unsupported` (`UnsupportedStyle::Refused`), denied write leaves nothing, clean unmount; skips where FUSE-T is absent |

## Checks

- `cargo fmt --all -- --check` → clean.
- `cargo clippy --workspace --all-targets --offline -- -D warnings` → clean (only the workspace's
  pre-existing future-incompat note for `nom`/`proc-macro-error2`).
- `python3 tools/docs/build.py` → `built: records 914 sections 507 …` (D338 indexed).

## Suite

- `cargo test --workspace --no-fail-fast --offline` → **1322 passed, 0 failed, 2 ignored** (exit 0;
  213 test binaries). Ignored (pre-existing measurements): `m9_bench`, `audit_append_cost`.
  Log: `/Users/mds/.hermes/cache/scratch/t195-suite1.log`.
- After the suite: 0 `fuse-t` mounts, 0 helper or mountd processes, no `/tmp/codex-mountd-*` dir.
- New tests: `codex-vfs` +5 (conformance), `codex-mountd` +3, `codex-cli` +2 (mount_conformance);
  `codex-mount-fuse` unit tests 2 (updated for `--socket`/`--capabilities`).

## Recorded, not fixed

The node's blob store is keyed by the plaintext block id while a confidential share stores its
own ciphertext: two confidential shares on one node with identical content collide, and the
second share's assembly fails block authentication (`E_INVALID: the share key does not
authenticate this block`). Carried to NEXT-STEPS (key-scoped blob ids in `codex-netnode`).
