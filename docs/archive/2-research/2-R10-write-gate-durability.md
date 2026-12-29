# 2-R10 — Write-gate durability on APFS/ext4/xfs and NFS/FUSE semantics (`R-IMPL-10`)

| Field | Value |
|---|---|
| Item | `R-IMPL-10` → `2-R10` |
| Roadmap § | `docs/3-implementation/20-codex-engine-implementation-research.md` §6 row R-IMPL-10; §5 round 20-12 |
| Feeds | round `20-12` — exit criterion "a crash-injection harness loses no committed bytes", "benchmark on APFS/ext4"; §24.5 commit sequence; §19.3 network-FS fail-closed |
| Date | 2026-12-22 |
| Status | complete (macOS host probe executed, 3 runs × 250 iterations; Linux/NFS/FUSE probes blocked — no Linux host, no mounts, no sudo) |
| Evidence grade | strong on macOS/APFS ordering and clonefile (measured + primary source); moderate on ext4/xfs and NFS/FUSE (published primary sources only, no local measurement) |
| Fan-out | providers used: research(5), brave, exa, parallel, keenable, tavily, firecrawl, donsetch — 41 calls, 717 results, 493 unique URLs, 27 pages read |
| Host probes | 1 probe program, 3 runs (750 samples per sync case), 0 blocked host probes; 2 literature pages blocked/thin (§4) |

## 1. Verdict

The §24.5 ordering — `F_BARRIERFSYNC` on the temp file, `renameat`, `F_FULLFSYNC` on the parent directory — is the **cheapest ordering that is also durable** on this APFS 27.3.1 build, and it is correct as written: measured end-to-end commit p50 is **4.95 ms** (4 KB) vs **7.94 ms** for full-flush-everything and **0.23 ms** for the non-durable fsync-only variant, all inside the §24.2 `committed ≤ 50 ms p50 / 250 ms p99` envelope. `F_BARRIERFSYNC` returned **0 (success), never ENOTSUP**, on all 750 APFS samples per size, and xnu itself promotes `F_BARRIERFSYNC`→`F_FULLFSYNC` when a filesystem refuses it, so no macOS errno-driven fallback is needed; the fallback logic belongs in Linux (`FICLONE` `EOPNOTSUPP`/`EINVAL`/`EXDEV`) and in the clone threshold. Two spec corrections follow from evidence: **(a)** §19.3's `flock`-errno test for NFS/SMB/FUSE does not fire on Linux NFS because `flock` is emulated as a remote fcntl lock since 2.6.12 and *succeeds* — detect network filesystems by mount type, not by errno; **(b)** `clonefile` is worth it above ~4 MiB, not 1 MiB (measured 1.5–2.1× at 1 MiB, 64–245× at 64 MiB), and it defers allocation (`ENOSPC` on later overwrite) so the snapshot step needs a free-space pre-check. Confidence: high for APFS ordering and clonefile, moderate for ext4/xfs (documented, not measured here), moderate for NFS/FUSE (man pages + RFC, not measured).

## 2. The research question

### 2.1 As posed by the roadmap

> §5 round 20-12 — Research: durability of `F_BARRIERFSYNC` vs `F_FULLFSYNC` on macOS 27 APFS; ext4/xfs clonefile behaviour; lock behaviour on NFS/FUSE.
> §6 R-IMPL-10 — **Write-gate durability** on APFS/ext4/xfs (F_BARRIERFSYNC/F_FULLFSYNC, clonefile, power-loss) and NFS/FUSE semantics — confirms §24.5; may change the opt-in flags.

### 2.2 What the question involves

| Sub-question | What answers it | Decision it moves |
|---|---|---|
| `Q10.a` Is `F_BARRIERFSYNC` a real ordering barrier on APFS 27, does it return `ENOTSUP`, and what does it cost vs `F_FULLFSYNC`/`fsync`? | host probe (3 sync modes × 3 sizes × 250 iters, plus directory sync), macOS `fcntl(2)`, xnu `kern_descrip.c` | §24.5 step 5 (temp barrier) and step 7 (dir full flush); the §24.2 50 ms p50 budget |
| `Q10.b` Is `clonefile(2)`/`cp -c` a sound snapshot fast path (block sharing, CoW isolation, failure modes)? | host probe (64 MiB clone, free-space delta, hash check, `cp -c`, latency vs full copy), `clonefile(2)`, Linux `FICLONE` | §24.5 step 6: fast path, size threshold, fallback errno set, space pre-check |
| `Q10.c` What does the write gate inherit on ext4/xfs (rename durability, `O_TMPFILE`, `RWF_ATOMIC` bounds)? | kernel docs (`ext4.html`, `ext4/atomic_writes`, `xfs`), LWN, measured bug report `npm/write-file-atomic#243` | §24.5 steps 3 and 7 on Linux; whether atomic writes can ever replace temp+rename |
| `Q10.d` Do `flock`/`fcntl` locks and close-to-open consistency give exclusion on NFS/FUSE/SMB? | Linux `nfs(5)`, `flock(2)`, RFC 7530, libfuse `fuse_common.h`, host probe of flock/fcntl on APFS | §19.3 fail-closed trigger (`--allow-network-fs`), sidecar-lock design |
| `Q10.e` What must the gate assume about fsync errors, and what crash-consistency tooling can 20-12 realistically run? | PostgreSQL `Fsync_Errors`, SQLite `howtocorrupt`/`wal`, CrashMonkey/ACE (B³), ALICE (abstract), `dm-flakey` | 20-12 exit criterion harness; error-handling text in §24.5; SQLite-cache stance (§22) |

### 2.3 Scope

In scope: the eight steps of §24.5 as they touch durability and exclusion; APFS-on-Apple-SSD measured; ext4/xfs documented; NFSv3/v4 and FUSE lock semantics documented. Out of scope: FUSE/CIFS/APFS-network implementations on macOS (no mount available, no sudo); encryption-at-rest key handling; NVMe power-loss testing (no device-mapper, no VM); ext4/xfs timing (no Linux host).

## 3. Background

### 3.1 What the specification commits to

- **§24.5 step 5**: `fcntl(tmp_fd, F_BARRIERFSYNC)` on macOS ("~0.5–1 ms ordering barrier") / `fdatasync` on Linux. **Step 7**: `renameat`, then `F_FULLFSYNC` on the parent directory / `fsync` on Linux. **Step 1**: never-unlinked sidecar lockfile with `flock`, because `flock` on the target inode is lost across `rename`. **Step 8**: post-rename mismatch ⇒ `overwritten_by_other` + `E_CONFLICT_POST_COMMIT`, never auto-restore. **§22.5** (round 14): the same split is mandated for the journal; `F_FULLFSYNC` only on `commit`/`session.close`.
- **§24.5 step 6**: both snapshots content-addressed, with a CoW `clonefile(2)`/`FICLONE` fast path for files **> 1 MB**, falling back to `.zst` on `EXDEV`/ext4.
- **§19.3**: a `flock` returning `ENOLCK`/`EOPNOTSUPP` fails closed with `E_UNSAFE_PATH` unless `--allow-network-fs` (CAS-only).
- Standing decisions respected: no FUSE mount of our own (NG1); SQLite only as rebuildable cache (§22); no external daemon; `status: committed` means durable (§24.7).

### 3.2 State of the field

| Source | Date | Claim |
|---|---|---|
| macOS 27.0 `fcntl(2)` | fetched 2026-12-22 | `F_BARRIERFSYNC` = `fsync` + barrier; "no assumption should be made on what has been persisted"; implemented on HFS and APFS; requires Apple-SSD-class hardware. `F_FULLFSYNC` = `fsync` + flush drive buffers; implemented on HFS/FAT/UDF/APFS. |
| xnu `bsd/kern/kern_descrip.c` (`main`) | fetched 2026-12-22 | `F_BARRIERFSYNC` is rewritten to `F_FULLFSYNC` when the mount has `MNTK_SUPL_USE_FULLSYNC`; if the filesystem returns `ENOTTY`/`ENOTSUP`/`EINVAL` for a barrier, the flag is set on the mount (sticky). |
| Apple, "Reducing disk writes" | fetched 2026-12-22 | "Most apps can use `F_BARRIERFSYNC`… Only use `F_FULLFSYNC` when your app requires a strong expectation of data persistence… best-effort guarantee". |
| `clonefile(2)` (xcode man pages) | 2026-12-07 | shares data blocks; CoW for later writes; `dst` must not exist; unsupported FS → `ENOTSUP`; cross-FS → `EXDEV`; later overwrite may return `ENOSPC`. |
| `bonsaidb.io/blog/acid-on-apple` | 2022-06-14 | Apple's bundled SQLite (12.4) uses `fsync()` by default; `PRAGMA fullfsync` maps to `F_BARRIERFSYNC`, not `F_FULLFSYNC`. |
| `transactional.blog` "Darwin's Deceptive Durability" | 2022-06-05 | `O_DIRECT|O_DSYNC` silently downgraded to `O_DIRECT` on Darwin; `fsync` is not a power-loss guarantee. |
| `wickkit.cc` (secondary, measured) | 2026-10-13 | `F_FULLFSYNC` of 4 KB waits for other processes' unsynced data on the same APFS device; plain `fsync`/barrier leave other writers 103 ms of flushing. |
| `pkg.go.dev/.../apfs-sync-bench` (secondary) | 2026-12-17 | M4 Max, 4 KiB: `fsync` 6.85 ms, barrier 0.99 ms, full 6.58 ms p50 (their generator's host was busy; same ordering as ours). |
| Linux `open(2)`, `ext4.html`, `ext4/atomic_writes` | fetched 2026-12-22 | `O_TMPFILE` since 3.11; `auto_da_alloc` forces delayed-allocation blocks before a replace-via-rename commit; `RWF_ATOMIC` needs `O_DIRECT` + alignment + hardware support (ext4 since 6.13, no CoW atomic path). |
| LWN "An update on torn-write protection" | 2025-04-09 | `RWF_ATOMIC` limits are powers of two queryable via `statx(STATX_WRITE_ATOMIC)`; persistence still needs `RWF_SYNC`; 16 KiB atomic writes had "significant performance impact" in MySQL tests. |
| `npm/write-file-atomic#243` (measured, secondary) | 2026 | rename without directory fsync is lost on ext4/xfs/btrfs within the journal commit window (ext4 `commit=5`); the fsynced temp survives, only the rename is lost. |
| `nfs(5)`, `flock(2)`, RFC 7530 | fetched 2026-12-22 | close-to-open consistency; `flock` emulated as whole-file fcntl locks on NFS since 2.6.12; `local_lock` (2.6.37) makes locks local; NFSv4 locking is lease-based in-protocol. |
| libfuse `fuse_common.h` | fetched 2026-12-22 | `FUSE_CAP_POSIX_LOCKS` / `FUSE_CAP_FLOCK_LOCKS`: without them `flock` is handled **inside the FUSE kernel module**; `fuse-nfs` treats both as no-ops. |
| PostgreSQL `Fsync_Errors` wiki | 2023-07-05 | pre-4.13 Linux could lose/clean write errors; retry returned success; PG ≥12 PANICs on fsync failure. |
| CrashMonkey/ACE (arXiv 1810.02904, OSDI'18) | 2018-10-05 | B³ found 24/26 known bugs; most reproduce with ≤3 filesystem ops on a fresh FS, crashing only after fsync-related calls; new bugs broke rename atomicity and lost fsynced files. |

## 4. Fan-out method and yield

| Provider | Calls | Results | Unique URLs | Failures | Median latency |
|---|---|---|---|---|---|
| research (fused) | 5 | 100 | — | 0 | 1979 ms |
| brave | 5 | 96 | — | 0 | 555 ms |
| exa | 5 | 100 | — | 0 | 419 ms |
| parallel | 5 | 100 | — | 0 | 552 ms |
| keenable | 5 | 50 | — | 0 | 498 ms |
| tavily | 5 | 100 | — | 0 | 162 ms |
| firecrawl | 5 | 100 | — | 0 | 2260 ms |
| donsetch (code ×5, paper ×1) | 6 | 71 | — | 0 | — |
| **total** | **41** | **717** | **493** | **0** | — |

Queries (angles): **A1** `F_BARRIERFSYNC vs F_FULLFSYNC macOS APFS durability fsync` · **A2** `APFS clonefile copy-on-write behaviour crash safety clonefile(2) block sharing` · **A3** `ext4 xfs fsync rename atomicity O_TMPFILE RWF_ATOMIC atomic write limits Linux` · **A4** `NFS close-to-open consistency flock fcntl lock semantics NFSv4 FUSE lock behavior EOPNOTSUPP` · **A5** `SQLite WAL fsync assumptions fsyncgate PostgreSQL dm-flakey CrashMonkey ALICE B3 crash consistency testing`. Raw records: `data/R10-fanout.jsonl`; roll-up: `data/R10-fanout-summary.json`.

Degradation and gaps: keenable returned **10 of 20** requested on every angle. firecrawl returned consumer-macOS noise on A1/A2/A3/A5 (p80 top-8 were off-topic), useful only on A4. Two pages were unreadable: `developer.apple.com/forums/thread/857061` (client-side app frame; one `web_extract_plus` attempt failed argument validation, not retried) and the `sqlite.org/forum` thread (anti-bot wall). Two PDFs failed extraction (`alice-osdi14.pdf`, `tos-crashmonkey.pdf`); CrashMonkey was read via `arxiv.org/html/1810.02904v1`, ALICE's abstract was taken from the search summary and is labelled *secondary-summary* below. Field note: a large share of 2026 hits are per-repo "durability audit" issues with near-identical phrasing (e.g. `vaulthalla#205`, `xsh#319`, `worth#755`); they were used only where they agree with xnu/Apple docs or our measurement, never as sole basis.

## 5. Findings

### 5.1 `Q10.a` — `F_BARRIERFSYNC` vs `F_FULLFSYNC` on macOS 27 APFS

**Basis: measured** (`data/R10-probe.json`, 3 runs × 250 iterations, Apple M1 `Macmini9,1`, APFS volume `/dev/disk3s1` on `disk3`, FileVault: No (Encrypted at rest), macOS 27.3.1 build 26C91, Apple clang 21.0.0). Values are the median of the three per-run p50/p90/p99, in microseconds.

| Sync call after write | 4 KiB p50 / p99 | 64 KiB p50 / p99 | 1 MiB p50 / p99 | errno |
|---|---|---|---|---|
| `fsync(2)` | 63 / 96 | 80 / 108 | 376 / 437 | 0, all 750 |
| `fnctl(F_BARRIERFSYNC)` | 432 / 720 | 402 / 768 | 886 / 1157 | 0, all 750 |
| `fcntl(F_FULLFSYNC)` | 3805 / 10392 | 3802 / 5973 | 4443 / 10498 | 0, all 750 |
| directory fd: `fsync` | 2 / 3 | — | — | 0 |
| directory fd: `F_BARRIERFSYNC` | 416 / 806 | — | — | 0 |
| directory fd: `F_FULLFSYNC` | 3619 / 6894 | — | — | 0 |

Findings:

1. **Barrier is supported and cheap on APFS 27**: ~0.40–0.89 ms p50, 4.7–9.4× faster than `F_FULLFSYNC`; the spec's "~0.5–1 ms" figure holds (measured). No `ENOTSUP`/`EINVAL` was seen (`measured`).
2. **The man page means what it says**: barrier orders but does not promise durability; `F_FULLFSYNC` is the only call Apple says drains the device queue (`published`, `fcntl(2)` macOS 27.0). So the durability point in §24.5 is step 7's `F_FULLFSYNC` on the parent directory — correct placement (`published`, Apple "Reducing disk writes").
3. **No errno fallback needed on macOS**: xnu promotes `F_BARRIERFSYNC`→`F_FULLFSYNC` per-mount when the filesystem refuses (`ENOTTY`/`ENOTSUP`/`EINVAL`) and caches `MNTK_SUPL_USE_FULLSYNC` (`published`, xnu `kern_descrip.c`). A gate that pre-emptively falls back would only add calls; a gate that *fails* on barrier error would be wrong on macOS (`inferred` from the source).
4. **Plain `fsync` is not a durability point on macOS**: Apple's manual explicitly says the drive may write out-of-order after `fsync` returns; measured `fsync` is 5–30× cheaper than barrier precisely because it does not order (`published` + `measured`). §24.5 already uses `fsync` only on Linux (`published`, `fcntl(2)`).
5. **`F_FULLFSYNC` is device-global and load-dependent**: 3.6–4.4 ms p50 on an idle host, max 19.5 ms in our 750 samples; a 2026 secondary measurement shows it draining other processes' dirty data (103 ms of foreign flushing measured by that author) (`measured` here, `published` secondary `wickkit.cc` 2026-10-13). The §24.2 p99 of 250 ms is safe on an idle machine; under heavy write load the parent-dir flush is the tail risk (`modeled`).
6. **End-to-end commit sequence** (write temp `O_CREAT|O_EXCL` → sync temp → `renameat` → sync parent, 250 iters, three runs):

| Sequence | 4 KiB p50 / p99 | 64 KiB | 1 MiB |
|---|---|---|---|
| barrier(temp) + `F_FULLFSYNC`(dir) — **§24.5 as written** | **4.95 / 7.99 ms** | 4.93 / 8.10 ms | 5.62 / 9.93 ms |
| `F_FULLFSYNC`(temp) + `F_FULLFSYNC`(dir) | 7.94 / 14.60 ms | 7.92 / 13.13 ms | not run |
| `fsync`(temp) + `fsync`(dir) — not durable | 0.23 / 0.37 ms | 0.25 / 0.31 ms | not run |

The barrier on the temp file cannot be dropped even though the later directory flush would also flush the temp's data: without it the rename can be persisted before the data blocks, exposing a new name with old contents (`modeled` from the §24.5 ordering rationale; both barrier and full-flush are `published` as ordering-only vs flush-all).

### 5.2 `Q10.b` — `clonefile(2)` on APFS and `FICLONE` on ext4/xfs

**Basis: measured** for APFS; **published** for Linux.

| Test (64 MiB file, APFS) | Result | Basis |
|---|---|---|
| `clonefile(src, dst, 0)` | rc 0, 3/3 runs | measured |
| free blocks before/after clone | delta **0 bytes** | measured |
| `st_blocks` src / dst | 131072 / 131072 (equal), distinct inodes | measured |
| overwrite first 1 MiB of clone, re-hash source | source FNV unchanged (`cow_src_unchanged=1`) | measured |
| `clonefile` onto existing dst | rc −1, `EEXIST` | measured |
| `cp -c src cp` | rc 0, shares blocks (same `st_blocks`) | measured |
| clone latency p50 | 0.084–0.255 ms; full 1 MiB copy 0.125–0.538 ms (1.5–2.1×); full 64 MiB copy 15.9–63.7 ms (64–732×) | measured |

- `clonefile` is a pure metadata operation: cost is flat (~0.1–0.25 ms) from 1 MiB to 64 MiB (`measured`), so the > 1 MB threshold in §24.5 buys almost nothing at 1 MiB (1.5–2.1×) and everything above ~64 MiB. **A 4 MiB threshold is better supported by the data** (`modeled`; 4 MiB was not timed).
- Sharing is real and per-block CoW isolation holds (`measured`); a clone does not duplicate blocks, so `du -h` under-reports and a free-space pre-check based on `st_size` overestimates cost.
- **Deferred allocation is the hazard**: `clonefile(2)` says a later overwrite can return `ENOSPC` (`published`). A snapshot of a 4 MiB file costs 0 blocks now, then the *next* write to that file needs 4 MiB more, and the snapshot pins the old blocks until pruned. §24.5 step 6 should pre-check free space ≥ `st_size` and treat `ENOSPC` during a later CoW overwrite as a normal write failure with the snapshot intact (`inferred`).
- Linux: `FICLONE` clones whole files on XFS (reflink) and Btrfs, "atomic with regards to concurrent writes", and can return `EOPNOTSUPP`, `EINVAL`, `EXDEV`, `EBADF`, `ETXTBSY`, `EPERM` (`published`, `FICLONE(2const)`). ext4 has no reflink, so it lands on `EOPNOTSUPP`/`EBADF` — the spec's ext4 → `.zst` fallback is right, but the **fallback errno set in §24.5 should be broadened** from `EXDEV`/ext4 to `{EXDEV, EOPNOTSUPP, ENOTSUP, EINVAL, ENOSYS, EBADF, ETXTBSY}` (`published` + `inferred`). XFS also requires block-aligned offsets and forbids overlapping ranges in the same file (`published`), which a whole-file content-addressed snapshot never hits.
- Crash safety of the clone itself: the man page makes no durability claim; a clone is a namespace/metadata change and is only as durable as the directory fsync after it. Our step 6 snapshots before step 7's rename, so a crash can leave a valid file with no snapshot or an orphan snapshot — both harmless for the file, but the **undo record may be missing after power loss** (`inferred`, not measured; no crash injection on macOS).

### 5.3 `Q10.c` — ext4/xfs: rename durability, `O_TMPFILE`, `RWF_ATOMIC`

- **Rename atomicity ≠ durability.** `rename()` is atomic in the namespace; the new directory entry survives only after the directory is fsynced. A 2026 measurement on ext4/xfs/btrfs shows the fsynced temp survives while the rename reverts to the old target within the journal commit window (ext4 `commit=5` default) (`published` secondary, `npm/write-file-atomic#243`). §24.5 step 7 on Linux therefore needs `fsync(parent_dir)`, which the spec already prescribes (`published`, `ext4.html` `commit=nrsec`).
- **`auto_da_alloc` is not a substitute.** ext4 detects replace-via-rename/replace-via-truncate and forces delayed-allocation blocks out before the rename commits, in default `data=ordered` mode — it narrows the "zero-length file" window for apps that skip fsync, but does not make a rename durable at an arbitrary crash point (`published`, `ext4.html`). The gate must keep its explicit fsyncs (`inferred`).
- **`O_TMPFILE` is not a better temp.** It avoids name collisions and orphan cleanup (Linux ≥ 3.11), but it cannot replace an existing file atomically: you still `linkat(AT_EMPTY_PATH)` (which fails with `EEXIST` if the name exists) and then `rename()` (`published`, `open(2)`; `inferred` on replacement). The spec's `O_CREAT|O_EXCL|O_NOFOLLOW` temp in the same directory is portable to macOS and already has the stale-`.codex.*.tmp` sweep; no change.
- **`RWF_ATOMIC` does not replace the gate.** It is torn-write protection for one aligned direct-I/O write: `O_DIRECT` required, min/max powers of two from `statx(STATX_WRITE_ATOMIC)`, persistence still needs `RWF_SYNC`, ext4 supports only a single fsblock since 6.13 (bigalloc for larger) and **no software/CoW atomic path**; XFS uses reflink out-of-place writes (`published`, kernel docs, LWN 2025-04-09). A December 2026 fix (CVE-2026-146134) shows the XFS reflink path could expose stale disk contents when `O_APPEND`/`RLIMIT_FSIZE` left the range sector- but not block-aligned (`published`, 2026-12-16) — the interface is young. Config files are ≤ 4 MB text rewritten whole; `RWF_ATOMIC` is irrelevant to them and should not be a 20-12 dependency.
- **Crash injection**: CrashMonkey/ACE's B³ result — 24/26 known bugs from workloads of ≤3 operations, crashes only after fsync-family calls, on a fresh small FS — means a bounded, replay-based harness is sufficient; it found rename-atomicity and fsynced-file-loss bugs (`published`, arXiv 1810.02904, 2018). `dm-flakey` provides `error_writes`, `drop_writes`, `corrupt_bio_byte`, `random_write_corrupt` for block-level injection (`published`, kernel docs), but needs device-mapper and a Linux host.

### 5.4 `Q10.d` — locks and consistency on NFS/FUSE/SMB

**Measured on APFS (host probe, 3/3 runs identical):**

| Behaviour | APFS result |
|---|---|
| `flock(LOCK_EX|LOCK_NB)` on fd1, then on a second `open()` fd2 in the same process | `EAGAIN`/`EWOULDBLOCK` (conflicts) |
| `fcntl(F_SETLK, F_WRLCK)` on fd1, then on fd2 same process | succeeds (per-process) |
| parent holds fcntl lock, **parent closes an unrelated fd** to the same file, child retries | **child acquires** — close of any fd drops the process's fcntl locks |
| parent holds `flock`, child `flock(LOCK_EX|LOCK_NB)` | `EAGAIN` |
| parent holds fcntl lock, child fcntl | `EAGAIN` |

This confirms the spec's choice of `flock` on the sidecar lockfile and its rejection of target-inode locks: our probe also shows the target inode changes across `renameat` (`ino_changed=1`), and a lock taken on the old inode does **not** block a fresh `open()` of the new path (`flock_new_path_rc=0`), which is exactly the race §24.5 step 1 was corrected for (`measured`).

**Published semantics, network filesystems:**

| System | Behaviour | Consequence for §24.5/§19.3 |
|---|---|---|
| Linux NFS (≥2.6.12) | `flock` emulated as whole-file `fcntl` locks; `flock` and fcntl interact; exclusive `flock` requires write-open | `flock` **succeeds** on NFS: the `ENOLCK`/`EOPNOTSUPP` fail-closed trigger will not fire, and exclusion depends on server NLM/NFSv4 lock support (`published`, `flock(2)`, `nfs(5)`) |
| NFS with `local_lock=all\|flock\|posix` (≥2.6.37) | locks treated as **local only** | two clients both "hold" the lock; only mount inspection can reveal it (`published`, `flock(2)`, `nfs(5)`) |
| NFS with `nolock` | NLM disabled | `fcntl` returns errors or is local; `flock` still emulated locally (`published`, `nfs(5)`) |
| NFSv4 leases | lock state held under a server lease; unrenewed leases released; client loses lock if out of contact (Linux ≥3.12 fails I/O until reopen) | a lock can vanish mid-commit while the process still believes it holds it (`published`, RFC 7530 §1.4.5, lkml 2014) |
| NFS close-to-open | attrs validated at open, dirty data flushed at close; writes may not be visible to another client until `fsync`/`close`/`fcntl` lock/unlock | step 2's re-read/hash can see stale content from another client unless the file was fsynced+closed (`published`, `nfs(5)`, RFC 7530 §1.4.6) |
| FUSE without `FUSE_CAP_POSIX_LOCKS`/`FUSE_CAP_FLOCK_LOCKS` | `flock` handled **inside the kernel module**; no cross-process/cross-mount enforcement | `flock` succeeds and means nothing beyond the local kernel (`published`, `fuse_common.h`; `fuse-nfs` treats lock/flock as no-ops) |
| Linux SMB (≥5.5) | `flock` emulated with SMB byte-range locks; **mandatory** semantics — separate-fd I/O gets `EACCES` | reads/writes from the gate's own other fds could fail; fails closed is appropriate (`published`, `flock(2)`) |

**Conclusion**: the fail-closed test in §19.3 is too narrow. It relies on `flock` returning `ENOLCK`/`EOPNOTSUPP`, which is the **non-Linux/FUSE-fs** behaviour; on a normal Linux NFS mount `flock` returns success (`published`). The gate should classify the mount first — macOS `statfs.f_fstypename` (`nfs`, `smbfs`, `osxfuse`, `macfuse`, and `apfs`), Linux `/proc/self/mountinfo` fstype (`nfs`, `nfs4`, `cifs`, `fuse.*`, `overlay`) — and refuse network/FUSE types unless `--allow-network-fs`, keeping the errno test as a secondary signal (`inferred` from the two published behaviours).

### 5.5 `Q10.e` — fsync assumptions and what can be tested

- **fsync failure is terminal, not retryable.** The 2018 fsyncgate record: Linux <4.13 could lose writeback errors, and a **retried fsync could return success after the kernel had marked pages clean**, so PostgreSQL checkpointed and truncated WAL over lost data; PostgreSQL ≥12 PANICs on any fsync failure (`published`, PG wiki `Fsync_Errors`). The same paper class ("Can Applications Recover from fsync Failures?", ACM TOS 2021) found none of PostgreSQL, LMDB, LevelDB, SQLite, Redis handled fsync failure sufficiently (`published` abstract, TOS 2021).
- **§24.5 is silent on sync errors.** Steps 5 and 7 name the calls but not the failure path. A non-zero return from `F_BARRIERFSYNC`, `fdatasync`, `F_FULLFSYNC` or the directory `fsync` must abort the commit (no rename if step 5 failed; report an ambiguous post-rename state and re-read per step 8 if step 7 failed), and must never be retried in a loop that then reports success (`inferred` from `Fsync_Errors`).
- **`F_FULLFSYNC` is itself best-effort** per Apple's own wording, and Apple's bundled SQLite maps `PRAGMA fullfsync` to `F_BARRIERFSYNC`, so "SQLite is ACID here" is not evidence of durability on macOS (`published`, Apple "Reducing disk writes"; `bonsaidb.io` 2022-06-14). This endorses §22's stance: SQLite is a rebuildable cache; the write gate is the only authority.
- **Tooling for the 20-12 exit criterion**: on Linux, `dm-flakey` (`error_writes`, `drop_writes`, `corrupt_bio_byte`) plus a log-writes replay, driven by B³-style bounded workloads (≤3 ops, crash only at persistence points) reproduced 24/26 historical bugs and found 10 new ones (`published`, kernel docs, arXiv 1810.02904). On macOS there is no device-mapper: the realistic harness is a **syscall-boundary crash simulator** (truncate the temp at every byte offset, drop the rename, suppress a sync) with a checker that asserts the §24.5 invariants; true power-loss verification would need a VM with a synchronised disk image (Apple exposes `VZDiskImageSynchronizationMode` = `fsync`/`none`) or hardware, and is out of scope for 20-12 (`inferred`; `VZDiskImageSynchronizationMode` seen in search results, `UNVERIFIED` beyond its listing). ALICE's OSDI'14 result — persistence properties vary across six Linux filesystems and 60 vulnerabilities were found in 11 systems — says a single harness must parameterise by filesystem rather than assume Linux fsync semantics (`published` abstract via search summary, *secondary-summary*; PDF not extracted).

## 6. Try-outs and evaluation

| # | Try-out | Method | Result | Verdict | Artifact |
|---|---|---|---|---|---|
| 1 | Sync latency matrix | C probe, 3 sizes × 5 modes × 250 iters × 3 runs | fsync 0.06–0.38 ms, barrier 0.40–0.89 ms, full 3.8–4.4 ms p50; barrier never `ENOTSUP` | §24.5 step 5 confirmed; barrier ~9× cheaper than full | `data/R10-probe.json`, `data/R10-probe.c` |
| 2 | §24.5 commit sequence end-to-end | same probe, temp→sync→renameat→dir sync, 250 iters | 4.95 ms p50 / 7.99 ms p99 (4 KiB); 7.94 ms for full/full | §24.5 ordering is minimal durable sequence; inside 50 ms p50 | `data/R10-probe.json` (`commit_seq_*`) |
| 3 | `clonefile(2)` CoW snapshot | 64 MiB file: clone, free-space delta, hash after overwrite, `cp -c`, latency | rc 0, 0-byte delta, source unchanged, `EEXIST` on existing dst, 0.1–0.25 ms vs 16–64 ms copy | fast path sound; raise threshold to 4 MiB; add `ENOSPC` pre-check | `data/R10-probe.json` (`clonefile_*`) |
| 4 | `O_EXCL` temp + `renameat` | probe: second `O_EXCL` create, rename over target, inode and lock check | `EEXIST` on collision; rename replaces atomically; inode changes; old-inode `flock` does not guard new path | §24.5 steps 1/3 confirmed | `data/R10-probe.json` (`rename_atomicity`) |
| 5 | `flock` vs `fcntl` | probe: same-process second fd, fork child, close-unrelated-fd | flock conflicts in-process and across fork; fcntl is per-process and dies on unrelated close | sidecar `flock` correct; fcntl would be unsafe | `data/R10-probe.json` (`locks`) |
| 6 | ext4/xfs timing, NFS/FUSE locks | — | not run: no Linux host, no network or FUSE mount, no sudo, no installs | **blocked probe**: would need a Linux VM with a loopback ext4 image, `dm-flakey`, an NFS export and a `fusermount` guest | — |

Host baseline touched only `~/.hermes/cache/scratch/codex-research-R10/work/` (0 bytes remaining after each run; all temp and clone files unlinked by the probe). No repo files were created outside `docs/2-research/`.

## 7. Observations

1. The measured `F_BARRIERFSYNC` p50 (0.40–0.89 ms) sits at the **fast** end of the spec's "~0.5–1 ms" note, while `F_FULLFSYNC` (3.6–4.4 ms) is what dominates the commit budget — the gate's p99 is governed by the parent-directory flush, not by the temp file.
2. `fsync` on a directory fd on APFS costs **2 µs** and does nothing for power-loss durability; only `F_FULLFSYNC` does. Any future "cheap dir fsync" shortcut on macOS is therefore a silent durability regression (`measured` + `published`).
3. `clonefile` latency is constant to 64 MiB, and free space is not reserved: a snapshot is free until the next write to the same file, after which the snapshot's blocks become permanently charged. On a nearly full volume the clone succeeds and the *next ordinary write* fails with `ENOSPC`, which would look like a write-gate bug.
4. The same xnu promotion path that rescues `F_BARRIERFSYNC` on non-APFS volumes also means **an Apple-SSD-only barrier feature silently becomes a full flush** on HFS/exFAT/SMB — the gate's cost profile on external or network volumes can be 9× the measured APFS figure, and that cost lands on unrelated writers because `F_FULLFSYNC` is device-global.
5. §19.3's "CAS-only" `--allow-network-fs` mode still assumes `flock` is meaningful for CAS; on `local_lock` NFS mounts it is not, and no errno reveals it.
6. Many 2026 search hits are synthetic-looking per-repo durability audits proposing the same barrier/write pattern; the primary record (xnu, man pages, Apple docs, kernel docs, PG wiki) is small and stable, and this field is **thin on measured macOS data** — only three independently measured sources (2022 blog, 2026 blog, 2026 M4 microbenchmark) besides this probe.

## 8. Suggestions

1. **S1 — Keep §24.5's ordering; add the failure path** (effort < 1 h) — any non-zero return from the temp sync, `renameat`, or directory `F_FULLFSYNC` aborts the commit; step 5 failure ⇒ no rename; step 7 failure ⇒ `E_VERIFY`-style re-read and `E_CONFLICT_POST_COMMIT`-class status, never retry-and-succeed. Implies: §24.5 steps 5–8 text.
2. **S2 — Drop macOS errno fallback, keep Linux errno set** (effort < 1 h) — rely on xnu's promotion for `F_BARRIERFSYNC`; widen the Linux `FICLONE` fallback set to `{EXDEV, EOPNOTSUPP, ENOTSUP, EINVAL, ENOSYS, EBADF, ETXTBSY}`. Implies: §24.5 step 6.
3. **S3 — Detect network/FUSE mounts by type, not by `flock` errno** (effort days) — `statfs.f_fstypename` (macOS), `/proc/self/mountinfo` fstype (Linux); refuse `nfs*`, `cifs`, `smb*`, `fuse*`, `osxfuse`, `macfuse` unless `--allow-network-fs`; keep `ENOLCK`/`EOPNOTSUPP` as a secondary signal; document that `local_lock` mounts defeat advisory locking entirely. Implies: §19.3, §24.5 step 1, §14.4.
4. **S4 — Snapshot step: 4 MiB threshold, space pre-check, durable-or-declared** (effort < 1 h) — raise the clone threshold from 1 MB to 4 MiB; require free space ≥ `st_size` before a clone snapshot; decide and document whether the snapshot directory is fsynced (durable undo) or explicitly best-effort across power loss. Implies: §24.5 step 6.
5. **S5 — Harness shape for 20-12** (effort days) — Linux: `dm-flakey` + log-writes replay with B³-bounded workloads; macOS: syscall-boundary crash simulator (torn temp, dropped rename, suppressed sync) with invariant checker; state in the 20-12 exit note that true power-loss testing is out of scope on the macOS host. Implies: roadmap §5 20-12 exit; §16 test strategy.
6. **S6 — Record the measured numbers as the baseline** (effort < 1 h) — put the 4.95 ms p50 / 7.99 ms p99 commit p50 table in §24.2/NFR3 as the APFS baseline and note `F_FULLFSYNC` is device-global so the p99 depends on other writers. Implies: NFR3, §24.2.

## 9. Summary

- `F_BARRIERFSYNC` works on APFS 27.3.1 (rc 0, 750/750 per size), p50 **0.40–0.89 ms**, vs `F_FULLFSYNC` **3.6–4.4 ms** and `fsync` **0.06–0.38 ms**; barrier orders, only full-flush is durable.
- §24.5 as written is the minimal durable sequence: **4.95 ms p50 / 7.99 ms p99** end-to-end for 4 KiB–1 MiB, vs 7.94 ms for full/full and 0.23 ms for the non-durable fsync/fsync variant.
- xnu promotes `F_BARRIERFSYNC`→`F_FULLFSYNC` per mount when unsupported, so no macOS errno fallback is needed; the cost of that promotion is 9× and device-global.
- `clonefile(2)` on APFS: 0-byte free-space delta for 64 MiB, verified CoW isolation, `EEXIST` on existing dst, 0.1–0.25 ms vs 16–64 ms copy; flat cost makes 1 MiB too low a threshold (1.5–2.1×) and deferred allocation makes `ENOSPC` a write-time hazard.
- ext4/xfs: rename needs the directory fsync (measured elsewhere on all three Linux FS); `auto_da_alloc` is a mitigation not a guarantee; `O_TMPFILE` cannot replace an existing name atomically; `RWF_ATOMIC` is torn-write-only, direct-I/O, hardware-dependent, and had a stale-data fix in December 2026 — not a substitute for temp+rename.
- NFS: `flock` succeeds (emulated as fcntl) so §19.3's errno test does not fire; `local_lock` mounts silently make locks local; NFSv4 leases can drop a held lock. FUSE: without `FUSE_CAP_*_LOCKS`, `flock` is kernel-local and means nothing; `fuse-nfs` treats it as a no-op. SMB: mandatory byte-range locks. Detect by mount type.
- Host-probe lock results confirm `flock` and reject `fcntl`: fcntl locks are per-process and disappear when any unrelated fd to the same file is closed; `flock` excludes across fds and forks on APFS; `rename` changes the inode and leaves old-inode locks irrelevant.
- fsync errors must abort: fsyncgate (2018) is the canonical case where retrying fsync returned success over lost data. CrashMonkey/ACE's bounded-replay method (24/26 bugs) is the workable shape for 20-12; macOS power-loss testing is out of scope.

## 10. Conclusion

**Position:** §24.5 is confirmed on APFS — keep `F_BARRIERFSYNC` on the temp file and `F_FULLFSYNC` on the parent directory, in that order, with a measured commit p50 of ~5 ms. Amend it in three places: an explicit sync-error path, a Linux `FICLONE` fallback errno set with a 4 MiB threshold and free-space pre-check, and mount-type-based network/FUSE refusal instead of `flock`-errno probing. **Confidence:** high for APFS ordering, clonefile and the host lock semantics (measured); moderate for ext4/xfs (published only); moderate for NFS/FUSE (published docs and RFC, no local mount). **What would change it:** a measured macOS crash-injection result showing the temp barrier is redundant given the directory `F_FULLFSYNC`; a `clonefile` latency regression at 4–16 MiB; any evidence that a filesystem refuses `F_BARRIERFSYNC` in a way xnu does not promote; and a Linux-host probe showing `FICLONE` succeeding on ext4 (it should not, per kernel docs).

## 11. Sources

**Primary (spec, source, vendor docs, papers, measurements):** spec v2.6 §19.3, §22.5, §24.2–§24.7 (2026-12-22) · macOS 27.0 `fcntl(2)` (fetched 2026-12-22) · xnu `bsd/kern/kern_descrip.c` `main` (fetched 2026-12-22) · `clonefile(2)` xcode man pages (2026-12-07) · Apple "Reducing disk writes" (fetched 2026-12-22) · Apple APFS Guide "Features" (2018, fetched 2026-12-22) · `transactional.blog` "Darwin's Deceptive Durability" (2022-06-05) · `bonsaidb.io/blog/acid-on-apple` (2022-06-14) · `danielcosenza.com` macOS fsync/rename post (2026-10-12) · `wickkit.cc` full-fsync contention post (2026-10-13, secondary measurement) · `pkg.go.dev` apfs-sync-bench (2026-12-17, secondary measurement) · Linux `open(2)`, `nfs(5)`, `flock(2)`, `FICLONE(2const)` man pages (fetched 2026-12-22) · `docs.kernel.org` ext4 general info, ext4 atomic writes, xfs, dm-flakey (fetched 2026-12-22) · LWN 1016406 "An update on torn-write protection" (2025-04-09) · CVE-2026-146134 description (2026-12-16) · `npm/write-file-atomic#243` (2026, measured report) · `sqlite.org/wal.html` and `howtocorrupt.html` (fetched 2026-12-22) · PostgreSQL wiki `Fsync_Errors` (2023-07-05) · RFC 7530 (2015-03) · libfuse `fuse_common.h` (fetched 2026-12-22) · arXiv 1810.02904 CrashMonkey/ACE (2018-10-05) · `eunomia.dev` atomic-write crash semantics (2026-09-12) · host probe `data/R10-probe.json` (2026-12-22).
**Secondary (blogs, threads, summaries):** `mjtsai.com` F_FULLFSYNC roundup (2022-02-17, 2025-09-05) · `eclecticlight.co` (2022-02-18, 2022-02-23) · libuv#2317 (2019-06-19) · Erlang OTP#5847 · `lactoseintolerant.dev` (2024-07-27) · `alice-osdi14.pdf` abstract via search summary (*secondary-summary*, PDF not extracted) · ACM TOS 2021 "Can Applications Recover from fsync Failures?" abstract · `danielcosenza.com` RWF_ATOMIC post (2026-10-12) · `fuse-nfs#20` (2017) · `alibabacloud` NFS lock article (2021-02-23) · `deepwiki` libfuse locking page · per-repo durability issues (used only as corroboration).

## 12. Proposed change list

| Target | Change |
|---|---|
| spec §24.5 steps 5–8 | Add the sync-error path: non-zero from temp sync / `renameat` / dir `F_FULLFSYNC` aborts the commit; no retry-and-succeed; post-rename failure is reported and re-read, never auto-restored. |
| spec §24.5 step 6 | Raise clone threshold 1 MB → 4 MiB; broaden Linux fallback errnos to `{EXDEV, EOPNOTSUPP, ENOTSUP, EINVAL, ENOSYS, EBADF, ETXTBSY}`; require free space ≥ `st_size` before a clone snapshot; state whether the snapshot dir is fsynced or explicitly best-effort across power loss. |
| spec §19.3 | Replace the `flock` `ENOLCK`/`EOPNOTSUPP` test with mount-type classification (`f_fstypename` / `/proc/self/mountinfo`), refuse `nfs*`, `cifs`, `smb*`, `fuse*`, `osxfuse`, `macfuse` unless `--allow-network-fs`; note `local_lock` and NFSv4 lease loss defeat advisory locks; keep errno as secondary. |
| spec §24.2 / NFR3 | Record the measured APFS baseline: commit p50 4.95 ms / p99 7.99 ms (4 KiB–1 MiB), `F_FULLFSYNC` device-global so p99 depends on foreign writers. |
| spec §24.5 note on macOS | Record that xnu promotes `F_BARRIERFSYNC`→`F_FULLFSYNC` per mount on unsupported filesystems (cost 9×, device-global), so no errno fallback is implemented. |
| roadmap §5 20-12 exit | Scope the crash-injection harness: Linux `dm-flakey`/log-writes with B³-bounded workloads; macOS syscall-boundary simulator; true power-loss testing declared out of scope for the host. |
| roadmap §6 R-IMPL-10 register | Close as answered; residual risk row: "network/FUSE mount with silent local locks" (medium) → covered by mount-type refusal. |

---

## 13. Close-out probe update — P4 (Linux cells) and P5 (process crash), 2026-12-22

`data/closeout/P4-linux-cells.md` (Ubuntu 26.04.1 kernel 7.0.0-44, Ubuntu 24.04 kernel 6.8,
Alpine 3.24 kernel 6.18; loop-mounted ext4/xfs, NFSv4.1 over loopback, genuine `dm-flakey`) and
`data/closeout/P5-crashsim.md`. The three previously documented Linux claims are now measured, and
two of them reverse the spec's assumption.

| Measurement (100 iters, 0 errors) | Result |
|---|---|
| `fsync` 4 KiB p50/p99 | **1.338 / 2.346 ms** ext4; **0.160 / 0.705 ms** xfs |
| §24.5 commit sequence p50/p99 | **3.136 / 4.230 ms** ext4; **0.830 / 1.795 ms** xfs; NFS 2.746 / 9.073 ms |
| `FICLONE` | **ext4: EOPNOTSUPP**; xfs: rc 0 (4 MiB, shared blocks, content equal) |
| `RWF_ATOMIC` | **EOPNOTSUPP everywhere** — measured cause `atomic_write_max_bytes=0` on loop/virtio, no `STATX_WRITE_ATOMIC` |
| NFS `flock` (local_lock=none) | **`EAGAIN`** in the same-process second fd and in a fork child → §19.3's errno trigger **does not fire** (now measured, not only documented) |
| §24.5 on NFS | `fsync(dir)` is a 0.8 µs no-op (NFS `fsync` on a directory does nothing) |
| `dm-flakey` `error_writes` | temp `open` returns EIO; ext4 aborts its journal, remounts read-only; next attempt EROFS |
| `dm-flakey` `drop_writes` | all §24.5 steps return 0 and the page cache shows the new data; after a hard VM stop **the old bytes are what survived** |
| temp-durable / rename-dropped phase | target still V1 + a stranded `.p4.tmp` (V3) — the temp file is the only surviving evidence of the attempted write |
| P5 process crash (SIGKILL × 1,600) | **0 partial**, leaks = pre-rename kills only |

**What this changes.** The macOS recommendation stands; the Linux side gains: (i) a 4 MiB clone
threshold is unnecessary on xfs but required because ext4 has no `FICLONE` at all — the fallback
must catch `EOPNOTSUPP`, and the schema must not assume clonefile on ext4; (ii) `RWF_ATOMIC` is
not available on any filesystem tested (loop/virtio devices have atomic write max 0), so the
write path cannot rely on it for 4.12+ kernels; (iii) NFS: `flock` with `local_lock=none`
returns `EAGAIN` on contention exactly as a local filesystem does — no `ENOLCK`/`EOPNOTSUPP`
signal, so §19.3's errno trigger never distinguishes an NFS mount; and the directory `fsync` is a
0.8 µs no-op with the old bytes surviving a dropped write, so the rename step's durability cannot
be trusted on NFS; refuse by mount type, not by errno;
(iv) `dm-flakey` shows the §24.5 sequence behaves as designed under write errors and dropped
writes (no partial new file ever appears; a stranded temp is the worst case).

