# P4 — Linux cells of the platform and write-gate matrices (R-IMPL-11 §13 / R-IMPL-10 §6–§7)

**Date.** 2026-12-22. **Item.** `R-IMPL-11` §13 fixture matrix (Linux cells) and `R-IMPL-10` §6 row 6
(ext4/xfs timing, FICLONE, RWF_ATOMIC, NFS locks, dm-flakey) — the cells both reports could only
document. **Outcome:** all Linux cells were executed in real Linux guests; the write-gate rows
(ext4/xfs, NFS, dm-flakey) are measured; the only cells still documented-only are named in §6.

## 1. What environment worked

| Step | What happened | Result |
|---|---|---|
| colima | `colima start --cpu 2 --memory 4 --disk 30` answered `already running, ignoring` — a colima VM was already up since 17:16 (4 vCPU / 8 GB / 19 GB root, serving a foreign `dockhand` container). Used as-is, never rebooted. | works: **Ubuntu 24.04.5 LTS, kernel 6.8.0-155-generic aarch64, systemd 255** |
| lima VM (the matrix's named target) | `limactl create --name=p4-u2604 --tty=false --cpus=2 --memory=2 --disk=15 template:ubuntu-26.04` + `limactl start` (image `cloud-images.ubuntu.com/releases/resolute/release-20261129/ubuntu-26.04-server-cloudimg-arm64.img`) | works: **Ubuntu 26.04.1 LTS, kernel 7.0.0-44-generic aarch64, systemd 259 (259.9-0ubuntu0.1)**, 2 vCPU / 1950 MB, root `/dev/vda1` ext4 (4 K blocks, 5 % reserved), page size 4096 — primary environment |
| lima Alpine VM | `template:alpine-3.24`, 1 vCPU / 1 GB | works: **Alpine 3.24.4, kernel 6.18.60-0-virt, OpenRC 0.63.2, BusyBox 1.37.0, musl 1.2.6-r3** |
| docker images | `ubuntu:26.04` (`sha256:a8417def…`), `alpine:3.24` (`sha256:f59abe65…`), both arm64 | pulled into the colima VM's docker for the container cells |
| guest installs | `xfsprogs nfs-kernel-server gcc make util-linux e2fsprogs` (Ubuntu guests), `gcc musl-dev` (Alpine VM) | all installed; mkfs.xfs 6.18.0, mke2fs 1.47.2, gcc 15 |
| loop mounts | 1 GB sparse images, `losetup --direct-io=on`, `mkfs.ext4 -b 4096` (has_journal, 64bit, orphan_file, 13107 reserved blocks), `mkfs.xfs` default (`reflink=1 crc=1 sectsz=512 agcount=4 inode64`), `mount -o noatime` | both mounted and usable |
| NFS | `nfs-kernel-server` in the same Ubuntu 26.04 VM, export `/srv/nfs/p4 127.0.0.1(rw,sync,no_subtree_check,no_root_squash,fsid=0,insecure)`, client `mount -t nfs4 -o vers=4.1,proto=tcp 127.0.0.1:/` | works (rsize/wsize 262144, hard, sec=sys, `local_lock=none`). A first `vers=4.2` mount before `exportfs -ra` returned "access denied by server"; 4.1 succeeded after it |
| dm-flakey | module present at `/lib/modules/7.0.0-44-generic/kernel/drivers/md/dm-flakey.ko.zst`; 512 MB image → loop → ext4 → `dmsetup create … flakey …` | works, including `error_writes` and `drop_writes` injection |
| images built | all five probes compiled and run (glibc on Ubuntu, musl on Alpine) | `P4-src/*.c`, `P4-src/p4_flakey*.sh` |

Artifacts: `P4-env.txt` (versions/paths/rebuild lines), `P4-peer-*.jsonl`, `P4-inotify-*.jsonl`,
`P4-statvfs.jsonl`, `P4-fsync-*.jsonl`, `P4-locks.jsonl`, `P4-cgroup-*.txt`, `P4-dmflakey-*.txt`,
`P4-nfs-mount.txt`, `P4-loop-mounts.txt`, `P4-alpine-env.txt`, `P4-misc.txt`, sources in `P4-src/`.
Raw VM logs stayed in `/Users/mds/.hermes/cache/scratch/closeout-P4/`.

All timings below are inside a 2-vCPU VM whose block device is virtio-blk on the host's SSD and whose
filesystem sits on a loop device (`--direct-io=on`) — VM-relative, not bare-metal NVMe.

## 2. Peer credentials (R11 matrix rows 1–4, 6)

`P4-src/p4_peer.c` → `P4-peer-lima-7.0.jsonl`, `P4-peer-colima-6.8.jsonl`, `P4-peer-alpine-6.18.jsonl`.
Measured on kernel 7.0.0-44 (Ubuntu 26.04), re-measured on 6.8.0-155 and 6.18.60 (musl build).

| Option | stream socketpair | accepted stream (peer = child process) | dgram socketpair | unconnected socket |
|---|---|---|---|---|
| `SO_PEERCRED` | rc 0, optlen **12**, pid/uid/gid | rc 0, len 12, **pid = connecting child** (18769) | rc 0, len 12 | rc 0 (!), **pid 0, uid = gid = 4294967295** |
| `SO_PEERPIDFD` | rc 0, optlen **4**, fd with `FD_CLOEXEC` (`fdflags` 1), `readlink` → `anon_inode:[pidfd]` | rc 0, pidfd for the child | rc 0 | rc −1 **ENODATA (61)** |
| `SO_PEERGROUPS` | rc 0, len = 4 × ngroups (8 B / 2 gids here, 12 B / 3 gids on the colima VM) | rc 0 | rc 0 | rc −1 **ENODATA (61)** |

- **`SO_PEERCRED` is the connect/create-time record, not the writer**: on a socketpair the pid stayed
  the *creating* parent (18698) while a forked child (18736) wrote on the other end — the opposite of
  macOS `LOCAL_PEERPID`, which followed the last writer (2-R11 §5.1). On an accepted socket the pid is
  the connecting process. The record survives the peer closing/exiting (`rc 0`, same pid/uid/gid).
- **Unconnected socket is not an error for `SO_PEERCRED`**: it returns rc 0 with `pid = 0`,
  `uid = gid = (uid_t)-1`. Code must treat `uid == (uid_t)-1` (not a non-zero rc) as "no record".
- **`SO_PEERPIDFD` works on all three kernels** (floor is 6.5; 6.8, 6.18, 7.0 all present), with
  one measured kernel difference after the peer exits: a *fresh* `getsockopt` on the accepted socket
  returns rc 0 and a pidfd that signals `ESRCH` on **7.0 and 6.18**, but rc −1 **EINVAL (22)** on **6.8**.
  A pidfd captured *before* the exit is valid on every kernel; `pidfd_send_signal(fd, 0)` and
  `SIGTERM` both return −1 `ESRCH` after exit — no pid reuse hazard, no signal to a reused pid.
- **musl 1.2.6 headers do not define `SO_PEERPIDFD`** (`/usr/include/sys/socket.h` has `SO_PEERCRED 17`,
  `SO_PEERGROUPS 59`, zero matches for `SO_PEERPIDFD`); the 6.18 kernel implements it, so the musl build
  only worked because the probe fell back to the number 77. Row 3's "U" is resolved: the kernel has it,
  musl's headers lack it — Rust/libc-musl builds must declare it.

## 3. inotify (R11 matrix rows 9–14)

`P4-src/p4_inotify.c` → `P4-inotify-lima-7.0.jsonl`, `-alpine-6.18.jsonl`, `-colima-6.8.jsonl`.
Directory watch mask `0xfce` (IN_CREATE|IN_DELETE|IN_MOVED_TO|IN_MOVED_FROM|IN_MODIFY|IN_ATTRIB|IN_CLOSE_WRITE|IN_DELETE_SELF|IN_MOVE_SELF).
Latency = time from the syscall returning to the event being readable (CLOCK_MONOTONIC, 7.0.0-44).

| Operation | Events on the directory watch | `since_op_us` (7.0 / 6.18) |
|---|---|---|
| create + write + close | `IN_CREATE`, `IN_MODIFY`, `IN_CLOSE_WRITE` (name `f1`) | 37 / 32 |
| in-place append 6 bytes | `IN_MODIFY`, `IN_CLOSE_WRITE` | 5 / 3 |
| in-place `pwrite` 5 bytes at offset 0 (same size) | `IN_MODIFY`, `IN_CLOSE_WRITE` | 4 / 3 |
| `utimensat` | `IN_ATTRIB` (1) | 3 / 3 |
| `rename(f1→f2)` | `IN_MOVED_FROM` f1 + `IN_MOVED_TO` f2, one shared **cookie 4484** (no `IN_CREATE`/`IN_DELETE`) | 7 / 8 |
| `unlink(f2)` | `IN_DELETE` (name `f2`) | 11 / 11 |
| `mkdir` / `rmdir` | `IN_CREATE|IN_ISDIR`, `IN_DELETE|IN_ISDIR` | 3 / 12 |

- **Content writes are delivered** (rows 10): `IN_MODIFY` for both append and a same-size overwrite —
  the macOS kqueue gap does not exist on Linux; a directory watch alone is sufficient for content.
- **File watch across atomic replace** (row 11): watch on `target`; `rename(tmp→target)` →
  `IN_ATTRIB`, `IN_DELETE_SELF`, `IN_IGNORED` (3 events, 31 µs); the watch is dead — a second replace
  and a later `unlink` produced **0 events**. `IN_IGNORED` is the explicit "watch removed" signal Linux
  gives and kqueue does not.
- **Overflow** (row 13, `IN_Q_OVERFLOW`): identical on 7.0, 6.8 and 6.18.

| Run | Files created (3 events each) | Events read | `IN_Q_OVERFLOW` | Overflow event |
|---|---|---|---|---|
| default queue 16384 | 5000 → 15000 events | 15000 | 0 | — |
| default queue 16384 | 7000 → 21000 events | **16385** (16384 named + 1 overflow) | 1 | **`wd = -1`, `len = 0`** |
| queue lowered to 512 (`sysctl -w`) | 500 → 1500 events | 513 | 1 | `wd = -1`, `len = 0` |
| default queue, kernel 6.8 | 7000 | 16385 | 1 | `wd = -1` |
| default queue, kernel 6.18 (Alpine) | 7000 | 16385 | 1 | `wd = -1` |

  The queue keeps the first 16384 events and drops the rest; exactly one `IN_Q_OVERFLOW` with
  `wd = -1` follows. **5000 files is not enough to overflow the default queue** (15000 < 16384) —
  the R11 fixture description ("`IN_Q_OVERFLOW` under a lowered `max_queued_events`") is the right way
  to test it deterministically.
- **Watch budget** (row 14): `max_queued_events` 16384 and `max_user_instances` 128 on every guest.
  `max_user_watches` is **kernel/distro-dependent, not the 8192…1048576 clamp as a fixed value**:
  14955 on Ubuntu 26.04 / 7.0, 8192 on Alpine 3.24 / 6.18, 1048576 on Ubuntu 24.04 / 6.8 (and inside
  its containers). It is per real UID and writable: with `max_user_watches = 2048`, arming stopped at
  **2028** (20 already in use) with `errno 28 ENOSPC` — `inotify_add_watch` reports ENOSPC, not EMFILE.
- **add_watch cost**: 1000 watches on distinct directories, mean **3.98 µs** and **5.12 µs** per call
  in two runs on 7.0 (loop 4.0 / 5.1 ms); **38.9 µs** mean on the 1-vCPU Alpine VM.
  Creating 7000 files: 73 ms (7.0, tmpfs), 483 ms (6.8, tmpfs), 161–355 ms (Alpine VM ext4, 1 vCPU).

## 4. cgroup v2 (R11 matrix rows 7–8)

`P4-cgroup-ubuntu2604.txt`, `P4-cgroup-alpine324.txt`, `P4-cgroup-containers.txt`.

**Ubuntu 26.04 (systemd 259.9, kernel 7.0):** `/sys/fs/cgroup` is `cgroup2fs`; root controllers
`cpuset cpu io memory hugetlb pids rdma misc dmem`, root subtree `cpuset cpu io memory pids`; PID 1 in
`init.scope`. User manager running, `Linger=yes`; `user.slice/user-501.slice` and
`user@501.service` each list `cpuset cpu io memory pids` as delegated controllers.
`systemd-run --user --scope -p MemoryMax=64M -p MemorySwapMax=0` produced
`/user.slice/user-501.slice/user@501.service/app.slice/p4-scope-3.scope` with **`memory.max` =
67108864 exactly**, `cgroup.type = domain`, `cgroup.kill` present, 61 controller files —
`sys.memory.effective_limit_bytes` is directly answerable. `cgroup.kill` does **not** exist in the
root cgroup (only in non-root cgroups). The same commands on the colima VM (24.04, systemd 255, 6.8)
gave the same result (`memory.max` 67108864).

**Alpine 3.24.4 (OpenRC 0.63.2, kernel 6.18):** no `systemctl`/`loginctl`/`systemd-run`; PID 1 (`init`)
sits in the root cgroup (`0::/`). OpenRC's `/etc/init.d/cgroups` creates **per-service cgroups**
`/sys/fs/cgroup/openrc.sshd`, `openrc.lima-guestagent` — 86 files each, `memory.max=max`, all
controllers listed. But an unprivileged user (uid 501) cannot create a cgroup anywhere:
`mkdir /sys/fs/cgroup/usersub` → Permission denied; `mkdir /sys/fs/cgroup/openrc.sshd/usersub` →
Permission denied; writing `openrc.sshd/cgroup.subtree_control` → Permission denied. So a user
daemon has **no delegated subtree**: `sys.memory.effective_limit_bytes` must be `unknown` with
`@why = "no-cgroup-delegation"` (2-R11 S6 confirmed).
Two paths that *do* work on Alpine, measured: as root, `mkdir /sys/fs/cgroup/p4scope; echo 67108864 >
memory.max; <pid> > cgroup.procs` (a system-service scope; OpenRC already places services this way),
and **operator-arranged delegation**: root `mkdir p4deleg; chown 501:1001; echo +memory >
cgroup.subtree_control` → uid 501 can then `mkdir p4deleg/userjob` and set `memory.max=33554432`.
So the `unknown` verdict is about the default, not an impossibility.

**Containers (colima VM, 6.8):** `alpine:3.24` has no OpenRC at all (`/etc/init.d` empty, no
`/sbin/openrc`, PID 1 = `sh`, packages: busybox, musl, apk-tools, …); `ubuntu:26.04` has no
`systemctl` (PID 1 = `bash`). Both see `0::/` as their cgroup and an **empty `cgroup.subtree_control`**
at their namespace root — no delegation inside a container by default. (In Alpine 3.24 the
busybox initscripts are the packages `busybox-openrc`, `busybox-mdev-openrc`, `busybox-suid`; there is
no package literally named `busybox-initscripts`.)

## 5. Write-gate cells (R-IMPL-10 §5.2–5.4 / §6 row 6)

### 5.1 statvfs / statfs / statx (R11 row 21–23)

`P4-statvfs.jsonl`. `statvfs` and `statfs` agree field-for-field on Linux; `f_bsize == f_frsize` on
every local filesystem (no Darwin-style `f_iosize` surprise).

| Path (fs) | f_bsize = f_frsize | f_blocks | f_bfree | f_bavail | f_bfree − f_bavail | f_files | f_type | f_flag |
|---|---|---|---|---|---|---|---|---|
| `/` ext4 (`/dev/vda1`, 14 G) | 4096 | 3535889 | 2677579 | 2673483 | 4096 blks | 1835008 | `0xef53` | 4096 |
| loop ext4 (1 G image) | 4096 | 249195 | 249125 | 231922 | 17203 blks | 65536 | `0xef53` | 1024 |
| loop xfs (1 G image) | 4096 | 245760 | 232778 | 232778 | **0** | 524288 | `0x58465342` | 1024 |
| NFSv4.1 loopback | **262144** | 55249 | 41412 | 41348 | 64 | 1835008 | `0x6969` | 4096 |
| tmpfs `/tmp` | 4096 | 249677 | 249653 | 249653 | 0 | 1048576 | `0x1021994` | 6 |

- `f_bsize` on NFS is the **rsize (256 KiB)**, not a block size; `f_blocks × f_bsize = 14143744 KiB`
  which equals `df -kP` exactly. `df -kP` agreed on every row (loop ext4 996780 KiB, loop xfs 983040,
  root 14143556).
- ext4 reports `f_bavail < f_bfree`; xfs and tmpfs have none; NFS shows a 64-block gap. The gap is
  **not simply the 5 % reserved count**: the loop image has 13107 reserved blocks (`dumpe2fs`) but a
  17203-block gap, and the root fs has reserved count 0 with a 4096-block gap — ext4 also subtracts
  a fixed 4096-block (16 MiB) reservation (delayed-allocation reserve), so only the sign of
  `f_bavail − f_bfree` is portable, not a `0.95 ×` formula.
- `statx`: `stx_blksize` 4096 on local fs (262144 on NFS), `stx_mask` `0x4fff`,
  **`STATX_WRITE_ATOMIC` never set** (see 5.3), `atomic_write_unit_min/max` and `dio_*_align` all 0.
- `stat(1)`: Ubuntu 26.04 ships **uutils coreutils 0.10.0** at `/usr/lib/cargo/bin/coreutils/stat` —
  `-c %s` works, **`-s` is rejected** ("unexpected argument '-s'"); Alpine ships busybox `stat`
  (no `-s`, no `--version`). Parsing `stat` output is a three-way bet, as 2-R11 concluded.

### 5.2 fsync latency and the §24.5 commit sequence

`P4-src/p4_fsync.c` → `P4-fsync-ext4-loop.jsonl`, `P4-fsync-xfs-loop.jsonl`,
`P4-fsync-nfs4-loopback.jsonl`. 100 iterations per cell, 0 errors in every cell; 4 KiB pwrite.

| fs (kernel 7.0.0-44) | `fsync` p50 / p99 | `fdatasync` p50 / p99 | `O_DSYNC` write p50 / p99 | write only p50 |
|---|---|---|---|---|
| loop ext4 (journal on) | **1.338 / 2.346 ms** | 0.205 / 1.107 ms | 0.188 / 1.161 ms | 0.4 µs |
| loop xfs (reflink=1) | **0.160 / 0.705 ms** | 0.160 / 0.704 ms | 0.150 / 0.462 ms | 0.5 µs |
| NFSv4.1 loopback (sync export) | 0.168 / 1.038 ms | 0.155 / 1.337 ms | 0.222 / 2.370 ms | 0.5 µs |

Commit sequence = create temp `O_CREAT|O_EXCL|O_NOFOLLOW` → write 4 KiB → sync temp → close → `rename`
→ open dir + `fsync(dir)`; 100 iterations, p50 / p99:

| fs | fsync + dir fsync (**§24.5** ) | fdatasync + dir fsync | fsync only (no dir sync) | sub-phase p50: temp / rename / dir |
|---|---|---|---|---|
| loop ext4 | **3.136 / 4.230 ms** | 2.391 / 3.781 ms | 1.196 / 1.951 ms | 1.541 / 0.071 / 1.325 ms |
| loop xfs | **0.830 / 1.795 ms** | 0.801 / 2.007 ms | 0.506 / 1.067 ms | 0.511 / 0.020 / 0.240 ms |
| NFSv4.1 loopback | **2.746 / 9.073 ms** | 3.708 / 12.166 ms | 2.763 / 9.407 ms | 0.731 / 0.743 / **0.0008 ms** |
| APFS (2-R10, for comparison) | 4.95 / 7.99 ms | — | 0.23 / 0.37 ms | barrier 0.43 / — / 3.62 ms |

- The §24.5 sequence is far inside the 50 ms p50 budget on both Linux filesystems (3.1 ms ext4,
  0.8 ms xfs); ext4's `fsync` is ~8× xfs's here because the ext4 journal commit goes to the loop
  device twice (journal + home block), and the directory fsync is the same cost again (1.33 ms).
- **On NFS `fsync(dir)` is a ~0.8 µs no-op** — it returned success without a round trip, and the
  commit p50 equals "fsync only". Rename durability on NFS comes from the server's own semantics
  (close-to-open/synchronous rename), which is another reason the gate must classify the mount
  (2-R10 S3) rather than trust the directory sync.

### 5.3 FICLONE and RWF_ATOMIC

`p4_fsync` phase `ficlone` / `rwf_atomic`, 4 MiB source.

| Test | loop ext4 | loop xfs (reflink=1) | NFSv4.1 |
|---|---|---|---|
| `ioctl(FICLONE)` | **rc −1, errno 95 `EOPNOTSUPP`**, dst_blocks 0 | **rc 0**, dst_blocks 8192 = src 8192 (4 MiB shared), content equal | rc −1 `EOPNOTSUPP` |
| `ioctl(FICLONERANGE)` | rc −1 `EOPNOTSUPP` | rc 0 | rc −1 `EOPNOTSUPP` |
| `pwritev2(RWF_ATOMIC)` 512…65536 B, `O_DIRECT` and buffered | **rc −1, errno 95 `EOPNOTSUPP`** (every size) | rc −1 `EOPNOTSUPP` | rc −1 `EOPNOTSUPP` |
| `pwritev2(RWF_ATOMIC|RWF_DSYNC)` 4096 B, `O_DIRECT` | rc −1 `EOPNOTSUPP` | rc −1 `EOPNOTSUPP` | — |
| `statx` `STATX_WRITE_ATOMIC` | not set (`stx_mask 0x4fff`, units 0) | not set | not set |

- The spec's ext4 → `.zst` fallback is confirmed by measurement: ext4 refuses FICLONE with
  `EOPNOTSUPP`, xfs accepts it and shares blocks (`dst_blocks == src_blocks`), so the fallback errno
  set must contain `EOPNOTSUPP` (it does in 2-R10 S2).
- **`RWF_ATOMIC` could not be exercised positively in this environment, and the reason is measured**:
  the block devices advertise no atomic-write limits — `/sys/block/loop0/queue/atomic_write_max_bytes
  = 0` (and virtio-blk `vda` exposes none either; `logical_block_size` 512). With
  `atomic_write_max_bytes = 0`, both ext4 and xfs disable atomic writes and the kernel returns
  `EOPNOTSUPP`, even though kernel 7.0.0 is past the 6.11 interface and the 6.13 ext4 support. The
  positive path (a device with non-zero atomic limits, e.g. NVMe) remains **documented-only**; the
  negative path (`EOPNOTSUPP`, no `STATX_WRITE_ATOMIC`) is measured.

### 5.4 flock / fcntl on ext4, xfs, tmpfs and NFS

`P4-locks.jsonl` (identical on all four mounts):

| Test | Result |
|---|---|
| parent `flock(LOCK_EX|LOCK_NB)`, second fd in same process | rc −1 `EAGAIN` (11) |
| parent `fcntl(F_SETLK, F_WRLCK)`, second fd same process | rc 0 (per-process) |
| `fcntl` after an `flock` on the same fd | rc 0 |
| parent holds `flock`, forked **child** `flock(LOCK_EX|LOCK_NB)` | rc −1 `EAGAIN` (11) |

**NFSv4.1 with `local_lock=none`**: `flock` conflicts across processes (`EAGAIN`), i.e. the
`ENOLCK`/`EOPNOTSUPP` fail-closed test in §19.3 does not fire — confirmed by measurement, not just
documented. Cross-client behaviour and `local_lock=all` were not tested (one client only).

### 5.5 dm-flakey crash harness (§6 row 6 / §24.5 failure path)

`P4-src/p4_flakey.sh` + `p4_commit.c`; 512 MB ext4 image on loop → `dmsetup flakey` → mount.
Two fault modes, kernel 7.0.0-44.

| Phase | Injection | What the commit saw | What was on the device afterwards |
|---|---|---|---|
| A — `error_writes` (down forever) | every write fails EIO | temp `open()` → **−1 EIO (5)**; `rename` ENOENT; `dir fsync` rc 0 (nothing dirty); second attempt: `open` → **EROFS (30)**, `dir fsync` EROFS. dmesg: `JBD2: I/O error …`, `EXT4-fs error … aborted journal`, `Remounting filesystem read-only` | target still V1 (`P4-dmflakey-errw.txt`) |
| B — `drop_writes` (down forever), whole commit | every write silently discarded | `open` 0, `write` 0, **`fsync` 0**, `rename` 0, **`fsync(dir)` 0**; page-cache readback shows V2 / B2 | after **hard stop** (`limactl stop --force`, SIGKILL of the vz process) and reboot: **target.txt = V1, b.txt = B1**, no temp — the "committed" V2/B2 never persisted (`P4-dmflakey-prepB.txt`, `-checkB.txt`) |
| C — temp durable, rename dropped | temp write + fsync in pass-through; then `drop_writes` for rename + dir fsync | `fsync(temp)` 0; `rename` 0; `fsync(dir)` 0 | after hard stop: **target.txt = V1, `.p4.tmp` = V3 present**, b.txt = B1 — the rename was lost, the fsynced temp survived (the `write-file-atomic#243` pattern), measured (`-prepC.txt`, `-checkC.txt`) |

- The positive use of the harness is the failure path: on `error_writes` the first metadata write
  already returns EIO and ext4 escalates to an aborted journal + read-only remount, so "abort the
  commit, never retry-and-succeed" (2-R10 S1) is the only possible behaviour and is observable.
- Under `drop_writes` every step of §24.5 returns success and the data is gone: fsync cannot detect a
  lying device. Phase C shows the exact consequence the gate must tolerate: an old target with a
  stranded, fsynced temp (`E_CONFLICT`/cleanup sweep, not data loss of the old version).
- dm-flakey semantics measured along the way (needed to read the tables right): when no feature is
  listed the target defaults to `error_reads error_writes`; `down_interval = 0` ⇒ always up
  (pass-through); `up_interval = 0` with `drop_writes` ⇒ always down; in the down state reads return
  the old device content (raw `dd` saw zeros, no error) while writes are dropped.
- **`sync` + `drop_caches` under a live mount is not a crash proxy.** It was tried first and gave the
  opposite result for phase C (the rename appeared to have landed); only the hard stop of the VM
  gives disk truth. Discarded, not recorded as a result.

## 6. What remains documented-only

| Cell | Why |
|---|---|
| R11 row 5 (peer code identity) | no Linux equivalent beyond `/proc/<pid>/exe` + `SO_PEERSEC`; not probed |
| R11 rows 15–18 (systemd unit semantics, install gate, socket activation, `systemctl show` cost) | unit files and verb tables were not exercised — only cgroup behaviour was |
| R11 row 19–20 (`lscpu -J`, `/proc/meminfo`, DMI) | present (`lscpu -J` 3131 B, `/sys/class/dmi/id` populated, meminfo read ≤10 ms) but not benchmarked like the macOS `sys` sources |
| R11 row 25–27 (TCC, case folding, config-store latency) | TCC n/a; Linux path case/byte behaviour and plain-file config latency not probed |
| inotify coalescing of identical consecutive events | documented (`inotify(7)`), not provoked |
| `RWF_ATOMIC` positive path | needs a block device advertising atomic-write limits; loop/virtio here report `atomic_write_max_bytes = 0` |
| NFS cross-client locking, `local_lock=all`/`nolock`, SMB and FUSE mounts | single client, no FUSE/SMB mount in the guest |
| ext4/xfs timings on bare-metal NVMe | VM + loop device only |
| OpenRC `supervise-daemon` / systemd `Restart=on-failure` semantics | not exercised |

## 7. Pitfalls recorded

1. `colima start` reported `already running, ignoring`; the pre-existing VM (4 vCPU / 8 GB) was used
   as-is and never rebooted because it hosts a foreign container. Kernel work went to a dedicated
   lima VM, which was hard-stopped three times for the crash harness.
2. 5000 files × 3 events = 15000 events does **not** overflow the default 16384 queue — use >16384
   events (7000 files) or lower `max_queued_events`.
3. dm-flakey prints `num_features`/features back in `dmsetup table`; omitting them sets the default
   `error_reads error_writes`. Always echo the full table and read it back.
4. `dmsetup reload` must be bracketed by `suspend`/`resume`; `dmsetup remove` fails with "busy" while a
   mount or an open fd remains.
5. A probe that `fork()`s and calls `_exit()` must `fflush(stdout)` (or the duplicated stdio buffer
   prints the parent's earlier lines twice) — `P4-locks.jsonl` was deduplicated for this.
6. NFS mount needed `exportfs -ra` after starting `nfs-server`; the first `vers=4.2` attempt was
   refused, `vers=4.1` succeeded.
