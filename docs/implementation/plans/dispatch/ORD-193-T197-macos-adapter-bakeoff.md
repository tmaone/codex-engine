# ORD-193 — T197: the macOS adapter bake-off — FUSE-T (nfs, fskit), `fuser` + macFUSE FSKit, `fuser` macos-nfs

status: queued · milestone: M9.1 follow-on (2-R100 §14.3; the transport strategy without an Apple account) · refs: 2-R100 §13–§14; ORD-190 (`codex-vfs`, the thin FUSE-T adapter), ORD-191 (`codex-mountd`, the capability model, the conformance suite)

**Scope note:** a *measurement and selection* order: four macOS adapters over the same
`codex-vfs` core, measured with the M9 bench harness; the default is chosen by what the host
provides; nothing is rewritten because the semantics are already transport-neutral. No Apple
Developer account is involved.

Host prerequisites (present 2026-12-31): FUSE-T 1.2.9 (extension enabled), macFUSE 5.5+ enabled.

## Goal

1. **Four adapters, one core.** Add the adapters behind `codex mountd`/`codex-vfs`:
   - `fuse-t` `backend=nfs` (ORD-190's) and `fuse-t` `backend=fskit` (a mount option; FUSE-T's
     own FSKit module — the "FSKit proxy");
   - `fuser` 0.21 with the macFUSE 5.5 **FSKit backend** (a `fuser::Filesystem` adapter over the
     same `Volume`/RPC);
   - `fuser` `experimental-macos-nfs` (no third party; no xattrs → `E_UNSUPPORTED` on that
     adapter).
   The driver probe in `mount_cmd.rs` picks the default from what is present, in an order the
   measurement sets; `codex mount status --json` names the adapter and its capability set.
2. **The bake-off numbers** — the same fixture volume and the same suite on every adapter:
   traversal of N files/dirs, small-file read, large-file read throughput, write create/append,
   metadata ops (stat/rename/unlink), attribute-cache behaviour under `find`, the mount time and
   the clean unmount. Numbers into `benches/M9.md` with host/commit/date and the caveats (load,
   caches), and a short verdict table.
3. **The capability matrix** — per adapter: xattr, symlinks, locks, notifications, rename
   semantics — expressed through the capability model (ORD-191), with the conformance suite run
   against each adapter on this host (recorded).
4. **The licence notes** — FUSE-T (free non-commercial, not bundled by us), macFUSE/fuser (MIT +
   BSD, no question): recorded so a future distribution decision is informed.
5. **Docs**: `docs/implementation/plans/MOUNT-ADAPTERS-RESULTS.md`, record `D0340`, `tests/MOUNT-ADAPTERS-EXIT.md`, `NEXT-STEPS.md`; 2-R100 §14.4 table updated.

## Scope (allowed paths)

`crates/codex-vfs/**`, `crates/codex-mountd/**`, `crates/codex-mount-fuse/**`,
`crates/codex-mount-fuser/**` (new if it is a separate binary), `crates/codex-cli/src/{mount_cmd.rs, …}`,
`crates/codex-cli/tests/**`, `benches/M9.md`, `docs/implementation/plans/MOUNT-ADAPTERS-RESULTS.md`,
record, `tests/MOUNT-ADAPTERS-EXIT.md`, `docs/implementation/plans/NEXT-STEPS.md`,
`docs/design/research/2-R100-macos-filesystem-transports.md` (§14.4 table only).

## Acceptance

1. Each present adapter mounts the fixture volume on this host and passes the conformance suite
   (or reports the capability as `E_UNSUPPORTED` where the transport cannot carry it).
2. The bake-off table in `benches/M9.md`: numbers per adapter, host/commit/date, caveats, and a
   verdict naming the default order (and why).
3. `codex mount status --json` names the adapter and its capabilities; a host with only some
   adapters installs picks the first present.
4. `cargo fmt --check`, `clippy --workspace --all-targets -- -D warnings`, `cargo test
   --workspace --no-fail-fast` green; exit doc; record; `## ACK` / `## RESULT`; commit + push
   `main`.

Executor: **development** session (sequential, `main`); persona per `AGENTS.md`.

## ACK

Accepted 2027-01-01 (development session, `main`, sequential). Read: `AGENTS.md`, this order,
2-R100 §13.1, §13.5, §14.1–§14.4, `crates/codex-vfs/src/{lib.rs, caps.rs, remote.rs,
conformance.rs}`, `crates/codex-mount-fuse/src/{main.rs, csrc/*}`, `crates/codex-mountd/src/lib.rs`,
`crates/codex-cli/src/{mount_cmd.rs, mount_live.rs, mount_conformance.rs}`, `benches/M9.md`,
the installed transports (FUSE-T 1.2.9 + its FSKit extension `org.fuset.fskit-srv`; macFUSE 5.5.0
at `/Library/Filesystems/macfuse.fs`; `fuser` 0.21.0 from crates.io). Scope taken as written:
`crates/codex-vfs/**`, `crates/codex-mountd/**`, `crates/codex-mount-fuse/**`,
`crates/codex-mount-fuser/**` (new), `crates/codex-cli/src/**` + `tests/**` (adds `--driver` to
`codex mount`: cli.rs/main.rs/mount_cmd.rs), `Cargo.toml` (workspace member) / `Cargo.lock`
(`fuser`), `benches/M9.md`, the docs named in the Goal, the 2-R100 §14.4 row, this order file.
Out of scope and untouched: `install.sh` / `packaging` (the installer does not ship the NFS
helper — recorded as carried), 9P (ORD-194), the parked own-FSKit-module order, `data/`, the GPU
job.

## RESULT

Delivered 2027-01-01; `tests/MOUNT-ADAPTERS-EXIT.md` is the acceptance record, the account is
`docs/implementation/plans/MOUNT-ADAPTERS-RESULTS.md`, the numbers are in `benches/M9.md` § T197,
record D340.

1. **Four adapters over the same core, one `RemoteVolume` client each.**
   - `fuse-t` — unchanged (ORD-190's shim, FUSE-T 1.2.9 NFS backend);
   - `fuse-t-fskit` — the same shim with a new `--backend <nfs|fskit>` option (FUSE-T's FSKit
     backend, macOS 26+);
   - `fuser-nfs` — the new crate `crates/codex-mount-fuser` (`fuser::Filesystem` over the
     `Volume` calls, an inode table inodes ↔ paths) built with `--features nfs` (`fuser`'s
     experimental-macos-nfs, an in-process NFSv4.1 server + `mount_nfs`, no third party),
     installed as `codex-mount-fuser-nfs` (macOS 27+);
   - `macfuse` — the same crate, default build: `fuser` 0.21 on macFUSE 5.5's FSKit backend
     (MFMount, no libfuse linkage).
2. **The candidate order the measurement set**: `candidates("macos")` = `fuse-t`, `fuser-nfs`,
   `fuse-t-fskit`, `macfuse`. `fuser-nfs` was fastest on nine of ten bench rows (1.5–2× over
   `fuse-t` nfs on small reads, create/append, rename/unlink, mount/unmount; the large read a tie
   at 12.1 vs 12.6 MB/s); `fuse-t` stands first because it is the shipped adapter the installer
   carries — `fuser-nfs` becomes the default once the installer ships `codex-mount-fuser-nfs`
   (carried). A host with only some adapters picks the first present (`driver_for` unit-tested
   for every single-adapter host).
3. **`codex mount --driver <name>`** selects the adapter (candidate check; a non-candidate is
   `E_VALIDATION`); `codex mount status --json` names `driver`, `candidates` and the adapter's
   capability set.
4. **Capability model gained `statfs`** (seventh field): `fuse-t` true; `fuse-t-fskit` false
   (kernel: files 1000000, block 1024, total 64 GiB, used 0); `fuser-nfs` false (client: files 2,
   used 0); `macfuse` declared true (unmeasured). `caps::{fuse_t_fskit, fuser, fuser_nfs}` and
   `adapter(name)`; the conformance suite checks `statfs_synthesized` when the capability is
   absent.
5. **Probe**: `macfuse` requires the macFUSE FSKit file-system extension **enabled**
   (`systemextensionsctl list` → `io.macfuse … activated enabled`), `fuser-nfs` the helper +
   macOS ≥ 27, `fuse-t-fskit` FUSE-T + `/Applications/fuse-t.app`, `fuse-t` the `libfuse-t`
   dylib.
6. **Bake-off** (`mount_conformance.rs::adapters_bake_off`, `--release -- --ignored --nocapture`):
   the same loopback share fixture (200 × 4 KiB files, one 32 MiB file) and the same POSIX suite
   per adapter — mount time, traversal, small-read, large-read, create, append, stat, rename,
   unlink, `find` cold/warm, unmount — into `benches/M9.md` § T197 with host, commit, caveats and
   the verdict table.
7. **Conformance through the mounted filesystem** for each present adapter
   (`each_present_mac_os_adapter…`): `fuse-t` pass, `fuser-nfs` pass, `fuse-t-fskit` pass (with
   its two transport facts), `macfuse` skipped — macFUSE 5.5.0 is installed on this host but its
   FSKit file-system extension is not enabled (enabling needs System Settings + admin; the
   probe skips the host and the helper's own error names the step). **Host-blocked, not
   delivered live**: the `macfuse` bench rows and its conformance run.
8. **Capability matrix + licences** in `MOUNT-ADAPTERS-RESULTS.md` and `benches/M9.md`: xattr,
   symlinks, locks, notifications, case-sensitivity, directory rename, statfs per adapter;
   FUSE-T non-commercial and not bundled, macFUSE BSD-style not bundled, `fuser` MIT linked.
9. **Checks**: `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets --
   -D warnings` clean; `python3 tools/docs/build.py` rebuilt (D340); `cargo test --workspace
   --no-fail-fast --offline` → **1345 passed, 0 failed, 3 ignored** (217 test binaries), exit 0.
   The `mount_conformance` `stop_mountd` also gained a `pgrep -f` fallback by state dir: the
   suite no longer leaves a `codex-mountd` daemon behind when the control socket does not answer
   (the leak carried from T196). Commit on `main` with explicit paths; **not pushed** (a push is
   the researcher's; the acceptance text says `commit + push main`).
10. **Carried**: the installer ships `codex-mount-fuser-nfs`; the `macfuse` live leg once the
    extension is enabled; a second bake-off run to firm up the 5 % gaps; one transport per build
    of `codex-mount-fuser`; FUSE-T FSKit's synthesized statfs, cached refused create and cached
    stat (transport facts, in the matrix).
