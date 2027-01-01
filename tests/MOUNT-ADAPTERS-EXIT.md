# MOUNT-ADAPTERS-EXIT — the macOS adapter bake-off (T197 / ORD-193)

Date: 2027-01-01 · Order: ORD-193 · Record: D340 ·
Results: `docs/implementation/plans/MOUNT-ADAPTERS-RESULTS.md` · Numbers: `benches/M9.md` § T197 ·
Host: Apple M1, macOS 27.3.1, rustc 1.101.0, FUSE-T 1.2.9 (FSKit extension enabled), macFUSE
5.5.0 installed (FSKit file-system extension **off**).

## Acceptance rows

| # | Criterion | Verdict | Evidence |
|---|---|---|---|
| 1 | Each present adapter mounts the fixture volume and passes the conformance suite (or reports the capability as `E_UNSUPPORTED`) | **PASS (3 of 5 rows; `macfuse` host-blocked)** | `cargo test -p codex-cli --offline --test mount_conformance -- --test-threads=1 --nocapture` (log `t197-conf-run6.log`): `fuse-t` pass, `fuser-nfs` pass, `fuse-t-fskit` pass (`statfs_synthesized` + the refused create cached, recorded), `macfuse` skipped — the macFUSE FSKit file-system extension is not enabled on this host (`MFMount() failed: macFUSE's file system extension needs to be enabled in System Settings > General → Login Items & Extensions > File System Extensions`); the adapter builds and its unit tests pass. `fuse-t-fskit` declares `statfs: false`; every adapter declares xattr/symlinks/locks/notifications false, `E_UNSUPPORTED` asserted through the mount. |
| 2 | Bake-off table in `benches/M9.md`: numbers per adapter, host/commit/date, caveats, a verdict naming the default order | **PASS** | `benches/M9.md` § T197 — table (mount, traverse 200, small 200×4K, large 32 MiB, create 50, append 50, stat 200, rename 25, unlink 25, unmount, `find` cold/warm) for `fuse-t`, `fuser-nfs`, `fuse-t-fskit`; `macfuse` marked n/a (extension off); host/commit (`43ad0de` + T197 tree)/date given; caveats (single run, idle host, attribute cache, loopback peer) and the verdict (`fuse-t`, `fuser-nfs`, `fuse-t-fskit`, `macfuse`; `fuser-nfs` fastest on 9/10 rows; default stays `fuse-t` until the installer ships the NFS helper). |
| 3 | `codex mount status --json` names the adapter and its capabilities; a host with only some adapters picks the first present | **PASS** | `status --json` → `driver` (`fuse-t` on this host), `candidates` (`["fuse-t","fuser-nfs","fuse-t-fskit","macfuse"]`), `capabilities` (the `Capabilities::adapter(driver)` set incl. `statfs`); `driver_for` unit tests: each adapter present alone is picked, none present → `None`; `codex mount --driver <name>` forces one; the probe checks: `fuse-t` dylib, `fuser-nfs` helper + macOS ≥ 27, `fuse-t-fskit` + `/Applications/fuse-t.app`, `macfuse` + `systemextensionsctl list` `io.macfuse … activated enabled`. |
| 4 | `cargo fmt --check`, `clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace --no-fail-fast` green; exit doc; record; `## ACK` / `## RESULT`; commit + push `main` | **PASS (commit; push left to the researcher)** | § Checks and § Suite. |

## Checks

- `cargo fmt --all -- --check` → clean.
- `cargo clippy --workspace --all-targets --offline -- -D warnings` → clean (exit 0, log
  `t197-clippy1.log`; only the pre-existing future-incompat note).
- `python3 tools/docs/build.py` → see § Suite.
- Adapter conformance: `t197-conf-run6.log` — `2 passed; 0 failed; 1 ignored` (`each_present…`
  passes with 3 adapters; `the_share_and_home_sources…` passes; `adapters_bake_off` ignored).
- Bake-off (release): `cargo test -p codex-cli --release --test mount_conformance
  adapters_bake_off -- --ignored --nocapture` → `1 passed` (log `t197-bench1.log`), the three
  `ADAPTER …` rows copied into `benches/M9.md`.

## Suite

- `cargo test --workspace --no-fail-fast --offline` → **1345 passed, 0 failed, 3 ignored**
  (217 test binaries, exit 0; log `/Users/mds/.hermes/cache/scratch/t197-suite2.log`). Ignored
  (measurements): `m9_bench`, `audit_append_cost`, `adapters_bake_off` (the bake-off: it mounts
  three adapters and takes about a minute).
- Host after: 0 `fuse-t`/`nfs` mounts, 0 `codex-mountd`/helper processes, no `/tmp/codex-mountd-*`.

## Live transcript excerpts

```
$ codex mount --source seed --driver fuse-t-fskit --mountpoint …/mp --json     → mounted true, fsname codex:seed
/sbin/mount | grep mp
file:///private/tmp/fuset-session-1030907557/session.json on …/mp (fuse-t, local, nodev, nosuid, read-only, mounted by mds)
$ codex mount --source seed --driver fuser-nfs --mountpoint …/mp2 --json      → mounted true
</var/folders/…/T/fuser-7ef45a6159850e4f/nfs>:/fuser on …/mp2 (nfs, nodev, nosuid, read-only, mounted by mds)
$ codex mount --source seed --driver macfuse --mountpoint …/mp3 --json
E_VALIDATION: E_MOUNT_HELPER: the macfuse helper did not mount … (pid 30000); helper log:
codex-mount-fuser: adapter macfuse, volume seed (seed 1), 5 bytes declared missing … | MFMount:
MFMount(_:_:_:_:): File system extension not found | codex-mount-fuser: the mount failed:
MFMount() failed: macFUSE's file system extension could not be found
$ codex-mount-fuser-nfs --capabilities --json
{"xattr":false,"symlinks":false,"locks":false,"notifications":false,"case_sensitive":true,"rename_dirs":false,"statfs":false}
$ codex-mount-fuse --backend fskit --capabilities --json
{"xattr":false,"symlinks":false,"locks":false,"notifications":false,"case_sensitive":true,"rename_dirs":false,"statfs":false}
```

## Recorded, not fixed

- `macfuse` (fuser 0.21 + macFUSE 5.5 FSKit) — not mountable on this host until the macFUSE
  file-system extension is enabled in System Settings (GUI, admin). The enabling step is written
  in the results doc; the probe skips a host in that state.
- The installer (`install.sh` / packaging, outside this order's paths) does not yet ship
  `codex-mount-fuser-nfs` (the crate built with `--features nfs`); until it does, `fuse-t` is the
  default and `fuser-nfs` is second in the candidate order.
- FUSE-T's FSKit backend: `statfs` synthesized by the kernel, a refused create cached in the
  mount's view, kernel-cached `stat` — transport facts, recorded in the capability matrix.
- One transport per build of `codex-mount-fuser` (`fuser`'s `build.rs` picks macFUSE FSKit or the
  NFS server at compile time).
- The bake-off ran once per adapter on an idle host (caveat in `benches/M9.md`).

## T205 update — row 1 re-checked with the extension enabled (2027-01-01 · ORD-201)

| # | Criterion | Verdict | Evidence |
|---|---|---|---|
| 1 (update) | the `macfuse` row measured through the mounted filesystem | **PASS (measured via scaffold) — but unreachable from the shipped `codexd`** | Extension enabled: `enabledModules.plist` lists `io.macfuse.app.fsmodule.macfuse`/`-local`; `MFMount()` launches `io.macfuse.app.fsmodule.macfuse-local` (log 13:45:59). Measured with an uncommitted scaffold (daemon's `codex-mount-fuser` dep without `nfs`; test probe reads the plist; `ADAPTERS` = `[macfuse]`; `Capabilities::fuser().statfs = false`): bake-off row `mount 1116 ms, traverse 922 ms, small 772 ms, big 1547 ms (21.7 MB/s), create 6541 ms, append 5987 ms, stat 107 ms, rename 3030 ms, unlink 1651 ms, unmount 195 ms`, `find` 143/135 ms; mount `macfuse://… (macfuse, …, fskit)`; conformance passes with statfs declared synthesized; fails at statfs with the declared `fuser()` (`{files 2, used 0, 1024 B, 64 GiB}`). The shipped `codexd` builds `codex-mount-fuser` with `features=["nfs"]` → `mount-fuser --capabilities` = `fuser_nfs` (statfs false), so `--driver macfuse` would run the NFS transport under that name; the macfuse transport is built nowhere (one workspace build cannot hold both fuser transports). Verdict: order unchanged (`fuser-nfs` first on the rows; `macfuse` wins large read and unmount), default `fuse-t`; no D0350. Carried: seam decision (separate binary or retire the row), `Capabilities::fuser()` statfs, probe fix (`enabledModules.plist`). |

Full record: `docs/implementation/plans/MOUNT-ADAPTERS-RESULTS.md` § T205; numbers `benches/M9.md`
§ T197 (+ T205 note).
