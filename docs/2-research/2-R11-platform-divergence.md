# 2-R11 — Platform divergence audit: macOS 27.3 vs Ubuntu 26.04 vs Alpine 3.24 (`R-IMPL-11`)

| Field | Value |
|---|---|
| Item | `R-IMPL-11` → `2-R11` |
| Roadmap § | `docs/3-implementation/20-codex-engine-implementation-research.md` §6 row R-IMPL-11; §5 round 20-13 (research line) |
| Feeds | round `20-13` — "watchers with parent-dir strategy", "`sys` background init never blocks the socket", "`codex doctor`"; round `20-12`/`20-20` service install; the CI fixture corpus |
| Date | 2026-12-22 |
| Status | complete (6 host probe programs on macOS 27.3.1; Linux cells documented from primary sources, not executed — no Linux host, no container engine here) |
| Evidence grade | strong on macOS (measured + xnu source) and on watcher semantics (measured + man pages); moderate on Ubuntu/Alpine (primary release notes, systemd/launchd/kernel docs, dated); thin on Alpine `musl` header details and OpenRC cgroup behaviour inside containers |
| Fan-out | providers used: research(8), brave, exa, parallel, keenable, tavily, firecrawl (8 each), donsetch (5) — 61 calls, 1,058 results, ~540 unique URLs (estimated, see §4), 17 pages fetched, 13 read |
| Host probes | 6 programs, 11 artifacts, 0 blocked (`data/R11-probe*`) |

## 1. Verdict

Every capability the round-20-13 exit criteria lean on exists on all three targets, but **three of the mechanisms are not what the spec sentence says they are**. (1) On macOS 27.3, `LOCAL_PEERTOKEN`/`LOCAL_PEERPID` are **not** connect-time attestations: XNU resolves them from the peer socket's `last_pid` at call time, and a probe shows the token's pid following a forked child that wrote on the inherited fd (25257 → 25261) and then failing `EINVAL` once that child exits; only `LOCAL_PEERCRED`/`getpeereid` is the connect-time record, and it truncates the group list at 16. (2) `kqueue` on a directory reports create/rename/unlink as a bare `NOTE_WRITE`, but **no event at all for an in-place content write or `utimes`**, while `inotify` on a directory does report `IN_MODIFY` — so §9.3's "directory is one of my children may have changed" model misses every content-only change on macOS unless the file inode is watched too (and that watch dies on the first atomic rename, measured as `NOTE_DELETE`). (3) The spec's floor for Linux peer identity, "`SO_PEERPIDFD` (Linux ≥ 5.13)", is wrong: the option landed in **6.5** (2023-06-12). Two further corrections fall out: macOS 27 **refuses to load a launchd plist carrying `com.apple.quarantine`** (Apple's own release note), which `codex service install` must strip and `codex doctor` must check; and `statvfs(3)` does not exist in the macOS SDK, so the `sys.storage.volumes` code path must be `statfs` on macOS and `statvfs` on Linux with an explicit unit mapping (`statfs.f_iosize` on Darwin is 1 MiB here, not a block size). Confidence: high for the macOS measurements and the three corrections; moderate for the Linux cells, which are documented, not measured here.

## 2. The research question

### 2.1 As posed by the roadmap

> §6 R-IMPL-11 — **Platform divergence audit** on macOS 27.3 and current Ubuntu/Alpine: peer token APIs, cgroup v2 scopes, kqueue, `defaults export` latency — the real fixture matrix.
> §5 round 20-13 — Research: per-platform `sys` source cost and failure modes (macOS 27.3, Linux systemd vs OpenRC); kqueue/FSEvents/inotify overflow; euid/peer token APIs on 27.x.

### 2.2 What the question involves

| Sub-question | What answers it | Decision it moves |
|---|---|---|
| `Q11.a` What do the macOS 27 peer-credential options return, when do they fail, and is the audit token a connect-time record? | `r11_peer`, `r11_lastpid` probes; XNU `uipc_usrreq.c`; `un.h` | §16.10/§19 "kernel-verified peer identity"; handshake caching rule |
| `Q11.b` What is Linux's equivalent record, and from which kernel? | `unix(7)`, LWN 2023, kernel commit | §16.10 "Linux ≥ 5.13" floor; feature gate |
| `Q11.c` Does a user daemon get a writable cgroup subtree on Ubuntu/Alpine? | systemd `CGROUP_DELEGATION`, `user@.service`, OpenRC issues/0.63 | §7.14 `sys.memory.effective_limit_bytes`; job tree kill on Alpine |
| `Q11.d` What are the watcher semantics, coalescing and overflow behaviour on each platform? | `r11_watch`, `r11_kqscale`; `kqueue(2)`, `inotify(7)` | §9.3 watcher strategy; the `IN_Q_OVERFLOW`/`MustScanSubDirs` rescan rule |
| `Q11.e` How do launchd, systemd and OpenRC differ in supervision and socket activation? | `launchd.plist(5)`, `launch(3)`, `systemd.socket(5)`, macOS 27 release notes | §18.1–§18.4 verb table, plist generation, doctor checks |
| `Q11.f` What do the `sys` sources cost and return on 27.3, and where do TCC/xattr/APFS differ? | `r11_exec`, `r11_stat`; Annex L; Apple security docs | Annex L cost column; `defaults export` TTL (§7.14); `sys.security.tcc` |
| `Q11.g` Which distro baselines must the fixture matrix name? | Ubuntu 26.04 / Alpine 3.23–3.24 release notes and package DB | Annex I.4 support matrix; CI images |

### 2.3 Scope

In scope: the mechanisms of round 20-13 on macOS 27.3.1 (26C91) measured on the host, and the same mechanisms on Ubuntu 26.04 LTS and Alpine 3.24 as documented by primary sources. Out of scope: Windows; FreeBSD (its `getpeereid` notes only as comparison); write-gate durability (`2-R10`); running Linux here (no Linux host, no container engine, no sudo — every Linux cell is *documented*).

## 3. Background

### 3.1 What the specification commits to

- **§16.10 (C87-30):** "Peer identity uses `SO_PEERPIDFD` (Linux ≥ 5.13) / `LOCAL_PEERTOKEN` (macOS) alongside connect-time `SO_PEERCRED`/`getpeereid`"; §19.9 and §1.4 (line 543) state identity is kernel-verified via `getpeereid`/`SO_PEERCRED`.
- **§9.3 (C87-13, C87-2):** parent-directory watches, never the file inode ("so atomic rename cannot detach it"); FSEvents "can coalesce or drop" so the handler re-lists; unified `IN_Q_OVERFLOW`/FSEvents stale-epoch rescan.
- **§10.4:** the launchd domain dictionary and the shell environment are not one plane (`launchctl getenv TMPDIR` empty).
- **§18.1–§18.4:** launchd LaunchAgent with `KeepAlive.SuccessfulExit=false` and `ThrottleInterval`; systemd user unit with linger, `Restart=on-failure`, `WatchdogSec`, `Type=notify-reload` on ≥ 253; OpenRC as a *system* service because "OpenRC has no user manager"; launchd socket activation is not used by the spec.
- **§7.14 / Annex L / INV18:** one `sys` schema across platforms, `unknown` + `@why` for a missing source; `system_profiler` never on the boot path; `sys.memory.effective_limit_bytes` exposes cgroup-v2 limits.
- Standing decisions respected: soft tiers are soft; no external daemon; no Python at runtime; nothing outside the user's directories unless `--system`.

### 3.2 State of the field

| Source | Date | Claim |
|---|---|---|
| xnu `bsd/sys/un.h` | fetched 2026-12-22 | `SOL_LOCAL 0`; `LOCAL_PEERCRED 0x001`, `LOCAL_PEERPID 0x002`, `LOCAL_PEEREPID 0x003`, `LOCAL_PEERUUID 0x004`, `LOCAL_PEEREUUID 0x005`, `LOCAL_PEERTOKEN 0x006`. No `LOCAL_PEERSEC` in the header. |
| xnu `bsd/kern/uipc_usrreq.c` | fetched 2026-12-22 | `LOCAL_PEERCRED` copies `unp_peercred` captured at connect (`UNP_HAVEPC`), `ENOTCONN` on a stream without it; `LOCAL_PEERPID` returns `peerso->last_pid`; `LOCAL_PEEREPID` returns `e_pid` **only** if `SOF_DELEGATED`, else `last_pid`; `LOCAL_PEERTOKEN` does `proc_find(peerso->last_pid)` then `task_info(TASK_AUDIT_TOKEN)`, `EINVAL` if the process is gone. |
| macOS 27 Golden Gate release notes | fetched 2026-12-22 | "Fixed: `launchd` no longer supports loading `launchd` property list files with the quarantine extended attribute. (166415497)" |
| Apple developer news, "Updates to Full Disk Access in macOS" | 2026-10-02 (date per secondary) | FDA will be grantable "only … with very explicit user action"; names autonomous AI agents as the reason. |
| `launchd.plist(5)` | fetched 2026-12-22 | `KeepAlive` dictionary: `SuccessfulExit`, `Crashed`, `PathState`, `AfterInitialDemand`; **`KeepAlive` implies `RunAtLoad`**; `WatchPaths` "highly discouraged … modifications may be missed"; `Sockets` dict with `SockPathName`, `SockPathMode`, `SockType`. |
| `launch(3)` | fetched 2026-12-22 | `launch_activate_socket(name,…)` returns a heap array of fds from the plist `Sockets` entry; `ESRCH` if the process is not launchd-managed. |
| `systemd.socket(5)` | fetched 2026-12-22 | `ListenStream=`/`ListenDatagram=`, `Accept=no` passes the *listening* socket(s) (default), `Accept=yes` passes one connection per instance; multiple sockets passed in configuration order. |
| systemd `CGROUP_DELEGATION` | fetched 2026-12-22 | delegation is available on **scope and service** units only, "expressly not available on slice units"; `Delegate=` accepts a controller list since v236. |
| `systemd 259`, Ubuntu 26.04 release notes | fetched 2026-12-22 | systemd 255 → 259; cgroup v1 (`legacy`, `hybrid`) removed; `rust-coreutils` default (`cp`, `mv`, `rm` still GNU); kernel 7.0. |
| Alpine 3.23.0 announcement | 2025-12-03 | Linux kernel 6.18 (Pi 6.12); GCC 15; apk-tools v3. Alpine 3.24 (2026-06-09) keeps 6.18; `openrc` 0.63.2 in v3.24 (pkgs.alpinelinux.org, 2026-06-14). |
| `unix(7)` | fetched 2026-12-22 | `SO_PEERCRED` returns `(pid, uid, gid)` "in effect at the time of the call to `connect(2)`, `listen(2)`, or `socketpair(2)`"; `SO_PASSCRED`/`SCM_CREDENTIALS` per message. |
| LWN "Add SCM_PIDFD and SO_PEERPIDFD" | 2023-05-17 | `SO_PEERPIDFD` is "direct analog of SO_PEERCRED" returning a pidfd; merged 2023-06-12 for **6.5**. |
| `inotify(7)`, `proc_sys_fs_inotify(5)` | fetched 2026-12-22 | identical successive events are coalesced ("can't use inotify to reliably count file events"); `IN_Q_OVERFLOW` (`wd = -1`) always generated on queue overflow; `max_queued_events` 16384, `max_user_instances` 128, `max_user_watches` per UID. |
| OpenRC issues #1012, #1138 (2026-05/12) | 2026 | OpenRC does not relocate PID 1 out of the root cgroup, so v2 controllers cannot be enabled (LXC); a fix for that broke Incus/LXC's controller delegation (open). |
| `statvfs(3)`, `f_bsize` threads (SO 54823541) | n.d. | On Darwin `statvfs.f_frsize` corresponds to `statfs.f_bsize` and `statvfs.f_bsize` to `statfs.f_iosize` — a 256× overestimate if multiplied blindly (1 MiB vs 4 KiB here). |

## 4. Fan-out method and yield

| Provider | Calls | Results | Unique URLs | Failures | Median latency |
|---|---|---|---|---|---|
| research (fused, 8 angles) | 8 | 160 | — | 0 | 6,837 ms |
| brave | 8 | 155 | — | 0 | 663 ms |
| exa | 8 | 160 | — | 0 | 446 ms |
| parallel | 8 | 160 | — | 0 | 567 ms |
| keenable (cap 10) | 8 | 80 | — | 0 | 435 ms |
| tavily | 8 | 160 | — | 0 | 760 ms |
| firecrawl | 8 | 153 | — | 0 | 4,796 ms |
| donsetch (`intent=code`, 12) | 5 | 60 | — | 0 | — |
| **total** | **61** | **1,058** | **≈540 (est.)** | **0** | — |

Queries (one angle each, per-provider loop used a shortened variant of the same query; all recorded verbatim in `data/R11-fanout.jsonl`): **A1** macOS `LOCAL_PEERTOKEN`/`LOCAL_PEERCRED`/`getpeereid`; **A2** Linux `SO_PEERCRED`/`SO_PEERPIDFD`/pidfd; **A3** systemd user cgroup v2 scopes vs OpenRC/Alpine; **A4** inotify `IN_Q_OVERFLOW` limits, dnotify; **A5** launchd `KeepAlive`/`Sockets` vs systemd socket units; **A6** TCC/Full Disk Access for LaunchAgents, quarantine xattr; **A7** APFS purgeable space, `statfs`/`statvfs`, `clonefile`/`FICLONE`, ext4/xfs; **A8** Ubuntu 26.04 and Alpine 3.23/3.24 baselines.

Fallbacks taken: `developer.apple.com/forums/thread/850777` returned `content.incomplete` (client-rendered); its claim ("is `LOCAL_PEERTOKEN` supported for AF_UNIX auth?") is answered from the XNU source instead. `clonefile(2)` and Apple's "Controlling app access to files" returned outline only; both were replaced by the `statfs` probe and the developer-news item. Two `donsetch_fetch` batches were sliced by the batch budget and were read again individually. Field thinness: none — the field is dense with first-party material (XNU, man pages, systemd/kernel docs, Apple release notes). One environment note: **firecrawl returned results on all 8 calls** although the briefing said no key is present on this host; results are recorded as returned. Unique URLs were not deduplicated by script (script execution was blocked in this unattended session): the ~540 figure is an estimate from 1,058 results with the fused route reporting 12–18 distinct domains and 1–3 duplicates per call.

## 5. Findings

### 5.1 `Q11.a` — macOS peer credentials: what is measured

| Option | Bytes | Measured value (uid 501) | After peer closes | Notes |
|---|---|---|---|---|
| `LOCAL_PEERCRED` | 76 | `xucred`: version 0, uid 501, **16 groups** | still returns the cached record | `EINVAL` on an unconnected dgram socketpair; XNU: `ENOTCONN` on stream w/o `UNP_HAVEPC` |
| `LOCAL_PEERPID` / `LOCAL_PEEREPID` | 4 | pid (15587) | `ENOTCONN` (57) | both resolved from `last_pid` (`PEEREPID` uses `e_pid` only if `SOF_DELEGATED`) |
| `LOCAL_PEERTOKEN` | 32 | `audit_token_t` auid 501, euid 501, egid 20, ruid 501, rgid 20, pid 15587, **asid 100016**, pidversion 31729 | `ENOTCONN` | NULL buffer returns rc 0 with len 0 (no length validation); `EINVAL` when the named process has exited |
| `getpeereid(3)` | 2×4 | uid 501, gid 20 | n/a | `EINVAL` on an unconnected dgram socketpair |

The token is a **lookup**, not an attestation. Serially sampling after a fork where the child writes on the inherited fd: peer pid 25257 (token pid 25257, pidversion 50635) → child write → peer pid **25261**, token pid 25261, pidversion 50642 → child exits → `EINVAL` for the token while `LOCAL_PEERPID` still answers the stale number (`data/R11-probe-lastpid.jsonl`). This matches XNU's code exactly and contradicts the common reading that a macOS peer token "cannot be forged and is invalidated on exec". Consequences: read the token **once, immediately after `accept(2)`**, keep it and the uid/gid on the connection record; never re-query later; treat the audit token's `pidversion` as the reuse guard (measured to change on fork: 50635 → 50642). Code-signing the peer is still possible from the captured token (`SecCodeCopyGuestWithAttributes` + `SecCodeCheckValidity`) — **not probed here**. The `xucred` group list truncates at 16 (measured `cr_ngroups = 16`); group gates must use `getgrouplist`/`mbr_check_membership`, not `LOCAL_PEERCRED`. A second, non-security quirk: `LOCAL_PEERCRED` on a TCP socket returns success with zero bytes because `SOL_LOCAL` is 0 and `IPPROTO_IP` is also 0 (secondary: port42.ai, Sep 2026) — our unconnected dgram probe reproduced the same family of failure as `EINVAL`, so the code must check the family.

### 5.2 `Q11.b` — Linux: connect-time record plus a real handle

`SO_PEERCRED` is the connect-time `(pid, uid, gid)` (documented, `unix(7)`); `SO_PEERPIDFD` returns a pidfd for the peer and landed in **6.5** (LWN 2023-05-17; commit `7b26952a91cf`, 2023-06-12) — both Ubuntu 26.04 (kernel 7.0) and Alpine 3.23/3.24 (kernel 6.18) are far past it. `SO_PEERPIDFD` is documented to fail with `ENODATA` when the socket has no peer credentials and to hold a reference that survives the peer's exit; it does **not** freeze the executable across `exec(2)` (secondary: zylos 2026-12-12, citing the commit). Across user namespaces `SO_PEERCRED` returns `pid = 0` for an unmappable pid (secondary, same source) — a daemon must treat pid 0 as "unmappable" and answer `unknown`, not "root". Neither Ubuntu nor Alpine was executed here: verdict *documented*.

### 5.3 `Q11.c` — cgroups: Ubuntu can delegate, Alpine mostly cannot

Ubuntu 26.04 removes cgroup v1 and ships systemd 259; `user@.service` carries `user.delegate: 1` and a `systemd-run --user --scope` is the supported way to get a delegated subtree (systemd docs; `Delegate=` takes a controller list since v236). So `sys.memory.effective_limit_bytes` and a per-job scope are real on Ubuntu. Alpine has kernel 6.18 with cgroup v2 and `openrc` 0.63.2 but **no user manager** (the spec's §18.1 already says so); OpenRC relocates PID 1 only partially — issue #1012 (2026-05-27) reports controllers silently not enabled inside LXC because OpenRC's PID 1 stays in the root cgroup, and the fix (#1014) then broke Incus/LXC delegation (#1138, open, 2026-12-16). ismael/cgroup-session exists precisely because sessions on non-systemd systems are not delegated. Verdict: on Alpine the daemon runs as a system service or in the foreground and `sys.memory.effective_limit_bytes` answers `unknown` with `@why = "no-cgroup-delegation"` unless the operator has arranged delegation. *Documented.*

### 5.4 `Q11.d` — watchers: the divergence is content writes, not the rename

Measured on 27.3.1 (`data/R11-probe-watch*.jsonl`, 5,000-file burst):

| Operation | `kqueue` on the directory | `kqueue` on the file inode | FSEvents (0.05 s latency, NoDefer) |
|---|---|---|---|
| create | 1 event, `NOTE_WRITE`, 0.24 ms | — | 1 event, `ItemCreated\|ItemModified\|ItemXattrMod`, 230 ms |
| append 4 KiB / truncate | **0 events** (dir untouched) | 1 event `NOTE_WRITE\|NOTE_EXTEND\|NOTE_ATTRIB`, 0.01 ms | 1 event `ItemModified` |
| `utimes` | **0 events** | — | 1 event |
| rename | 1 event `NOTE_WRITE`, 0.69 ms | 2 events (old path, new path) | 2 events |
| unlink | 1 event `NOTE_WRITE`, 0.54 ms | `NOTE_DELETE` after atomic replace; the watch is then **dead** (later unlink: 0 events) | 1 event `ItemRemoved` |
| duplicate events | 0 in a 50 ms re-drain | — | — |
| 5,000 files in 249 ms | **1** event | — | **544** events (541 with `ItemCreated`), **1** with `MustScanSubDirs\|UserDropped`, event-id span 3,111 → ~4,450 files never individually reported |

FSEvents latency tracked the parameter: 0.05 s+NoDefer → 225–239 ms; 0.001 s+NoDefer → 4–30 ms; 0.05 s without NoDefer → 13–74 ms; a ~25 ms floor appears at latency 0. So the macOS path needs **both** a directory watch (for membership) and a file-level signal for content, or FSEvents with `FileEvents` (which costs ~25 ms floor and per-event granularity) — the spec's blanket "watching the parent (never the file inode)" cannot see a config file edited in place. Linux `inotify` on a directory does deliver `IN_MODIFY` for children (documented), coalesces identical consecutive events, and cannot be used to count events (`inotify(7)`). kqueue never overflows (an event is a level on the fd; secondary LWN 2014 comment), but the cost is one fd per watch: with the host's `RLIMIT_NOFILE` soft limit of 4096, arming 5,000 per-file watches failed at **4,092** with `EMFILE` (measured; `kern.maxfilesperproc` 61,440, ~16–49 µs per registration). `inotify`'s limits are per real UID (`max_queued_events` 16,384; `max_user_instances` 128; `max_user_watches` clamped to 8,192…1,048,576 — kernel source quoted secondarily), and overflow is explicit (`IN_Q_OVERFLOW`, `wd = -1`). Both platforms need the same rule: on overflow/stale-epoch, rescan the directory and bump the epoch.

### 5.5 `Q11.e` — service managers: the plist is the risk, not the semantics

`KeepAlive` + `SuccessfulExit=false` + `ThrottleInterval` maps cleanly onto `Restart=on-failure`/`RestartSec`/`WatchdogSec`; the spec's §18.4 note that `KeepAlive` implies `RunAtLoad` is confirmed by `launchd.plist(5)`. The new macOS 27 hazard is installation, not supervision: a plist carrying `com.apple.quarantine` is **not loaded at all** (Apple release note 166415497; third-party KBs and an objective-see issue show the silent-failure symptom). `codex service install` must write or strip that xattr and `codex doctor --service` must test for it. Socket activation differs in shape: systemd passes the *listening* fds by default (`Accept=no`) with `ListenStream=`/`FileDescriptorName=`; launchd requires `launch_activate_socket(name, &fds, &cnt)` which returns an array that may hold IPv4+IPv6 sockets and fails `ESRCH` if the process was not launched by launchd (measured cost of a launchd-managed service was not probed). OpenRC has no socket activation. Status surfaces differ too: `launchctl print gui/501` is 8.6 ms / 119,672 bytes and exposes `active count`, `service count`, per-service pid and label, plus the domain `environment = {SSH_AUTH_SOCK => …}` — cheap enough for `codex doctor`, but §10.7/§19.5 mean its `environment` block must never be logged or indexed. `launchctl print gui/501/com.apple.dock` failed with exit 113 ("Could not find service … in domain for user gui: 501") — a label is not guaranteed to live in the user domain; searches must try `gui/<uid>/<label>` then `system/<label>` and treat "not found" as absence.

### 5.6 `Q11.f` — what things cost on 27.3.1 (median of 7)

| Source | ms | Bytes | | Source | ms | Bytes |
|---|---|---|---|---|---|---|
| `defaults export -g -` | 14.1 | 4,141 | | `system_profiler SPSoftwareDataType -json` | 267 | 430 |
| `defaults export com.apple.dock -` | 12.8 | 45,154 | | `system_profiler SPDisplaysDataType -json` | 405 | 1,221 |
| `defaults export com.apple.finder -` | 13.5 | 123,926 | | `system_profiler SPStorageDataType -json` | 587 | 9,379 |
| `defaults read -g` | 20.3 | 2,825 | | `system_profiler -listDataTypes` | 78 | 1,083 |
| `defaults read com.apple.dock` | 12.4 | 20,775 | | `diskutil info -plist /` | 163 | 5,012 |
| `defaults domains` | 107.8 (max 671) | 12,929 | | `diskutil list -plist` | 51 | 34,652 |
| `wc -c` dock plist (on disk 20,557 B) | 6.1 | — | | `launchctl print gui/501` | 8.6 | 119,672 |
| `sysctl -a` (1,794 keys) | 16.5 | 61,839 | | `launchctl print system` | 8.1 | 66,266 |
| `sysctl -n hw.memsize` | 5.7 | 12 | | `launchctl list` | 9.1 | 19,158 |
| `ioreg -c IOPlatformExpertDevice -d 1` | 19.3 | 1,851 | | `df -kP` | 6.3 | 8,065 |
| `mount` | 7.1 | 6,635 | | `vm_stat` | 5.5 | 1,247 |
| `pmset -g` | 12.9 | 337 | | `scutil --dns` | 9.5 | 1,943 |
| `ifconfig -a` | 8.1 | 4,777 | | `sw_vers` | 12.4 | 65 |
| `stat -s /etc/hosts` | 9.7 | 222 | | `stat -f …` | 6.4 | 37 |

`defaults export` is 12.8–14.1 ms and **45–124 KB per domain** (the earlier probe's 15 ms / 46,901 B dock figure reproduces), `defaults read -g` 20.3 ms as text; an unknown domain exports 181 bytes with exit 0 while `defaults read` exits 1 — export cannot be used as an existence check. `system_profiler -json` on 27.3.1 is 0.27–0.59 s per type (Annex L says 0.1–0.5 s), still fine for the background pass but not for a read path; `diskutil info` at 163 ms is the slowest storage source. The plist on disk (20,557 B) is half the exported XML — export is formatted, not canonical.

**statfs, measured** (`data/R11-probe-stat.jsonl`): on `/` (APFS) `f_bsize` 4096, **`f_iosize` 1,048,576**, `f_blocks` 120,699,413, `f_bfree` = `f_bavail` = 62,976,985 (240.24 GiB; `df -kP` agrees at 240.2 GiB), `f_fstypename "apfs"`, `f_type` 26. `statvfs(3)` is **absent from the SDK** (compile error: undeclared function); `stat(2)` carries `st_birthtimespec`, `st_flags`, `st_gen` while `/usr/bin/stat -s` omits `st_gen`. Therefore: read `statfs` on macOS and `statvfs` on Linux in-process, and never multiply Darwin's `f_bsize` by counts; a “volume free” cell must also say what it cannot see (purgeable space, snapshots, clones counted per file — documented, eclecticlight/`hop.tools`/dust #590). Also: Ubuntu 26.04 ships `rust-coreutils` as `stat`/`ls` while `cp`/`mv`/`rm` stay GNU (release notes) — parsing `stat` output from a shell is now a three-way portability bet, which Annex L.8 rule 5 already discourages.

### 5.7 `Q11.g` — baselines the matrix must name

Ubuntu **26.04.1 LTS** (2026-04-23, kernel **7.0**, systemd **259**, cgroup v2 only, glibc 2.43, Python 3.14, uutils coreutils); Alpine **3.24** (2026-06-09, kernel 6.18, musl, OpenRC 0.63.2) with 3.23 (kernel 6.18) still supported to 2027-11; macOS **27.3.1 (26C91)**, Darwin 27.3.0. Support matrix Annex I.4 still reads "macOS 26/27 arm64"; the Linux column does not name a distro at all — the fixture matrix below fixes that.

## 6. Try-outs and evaluation

| # | Try-out | Method | Result | Verdict | Artifact |
|---|---|---|---|---|---|
| 1 | Peer options on socketpair / accepted socket / dgram | C `getsockopt` model, 3 socket shapes | all six options behave; `PEERCRED` 76 B, token 32 B with asid/pidversion; `ENOTCONN` after close; `EINVAL` on unconnected dgram | pass — basis for §5.1 | `R11-probe-peer.{c,jsonl}` |
| 2 | Is the token a connect-time record? | fork; child writes on inherited fd; sample | pid follows the last writer (25257→25261); token `EINVAL` when that process exits | **fail for "attestation"**; pass as a lookup | `R11-probe-lastpid.{c,jsonl}` |
| 3 | kqueue dir vs file vs FSEvents | 5 ops each, 4 latency settings | table in §5.4; dir misses content writes; file watch dies on rename | pass — reveals the gap | `R11-probe-watch*.{c,jsonl}` |
| 4 | 5,000-file burst | create in 249 ms, count events | kqueue 1 event; FSEvents 544 events, 1 `MustScanSubDirs\|UserDropped`, id span 3,111 | pass — overflow is real | `R11-probe-watch.jsonl` |
| 5 | Per-file kqueue scale | arm 5,000 | 4,092 armed, 908 `EMFILE`; 16–49 µs each; soft limit 4,096 | pass — fd budget, not watch budget | `R11-probe-kqscale.{c,jsonl}` |
| 6 | Exec cost of 30 `sys` sources | fork/exec, 7 reps, bytes counted | table §5.6 | pass | `R11-probe-exec.{c,jsonl}` |
| 7 | `stat`/`statfs` fields | C `lstat`/`statfs` on three paths | §5.6; `statvfs` missing | pass | `R11-probe-stat.{c,jsonl}` |
| 8 | `launchctl print` shape and cost | capture 119 KB output | domain header, 473 services, env block | pass — with a secret-handling caveat | `R11-probe-exec-launchctl-print-gui.txt` |
| 9 | Linux probes | attempted? no | no Linux host, no container engine, no sudo | **blocked** — documented only | — |

## 7. Observations

- **§9.13 does not exist** in v2.6: §9 ends at §9.7; the watchers section is **§9.3**. The round-20-13 research line and the `20-13` deliverable list should cite §9.3.
- **The spec's §16.10 kernel floor is wrong** (5.13 vs 6.5) and its macOS token wording overstates the guarantee. Both are one-line fixes with direct security consequence.
- **`launchctl print` prints the domain environment** (measured `SSH_AUTH_SOCK`), so `codex doctor` and `sys.software.services` must reduce it to counts/fields and never store the body.
- **The audit token's `asid` is the launchd GUI domain handle** (100016 on this host, matching `launchctl print gui/501`'s `handle`) — a free, if undocumented, way to say which login domain a peer belongs to; do not rely on it (UNVERIFIED across session types).
- **Firecrawl works here** despite the briefing; provider yield figures should be read as measured on this host.
- `defaults domains` has a 671 ms tail against a 108 ms median: a domains enumeration in `codex doctor` should be cached or time-boxed, unlike `defaults export` which is steady at ~13 ms.
- `LOCAL_PEERCRED`'s 16-group cap and `LOCAL_PEERTOKEN`'s `EINVAL`-after-exit are both *fail-closed* behaviours; a daemon that re-queries the token per request will authenticate some requests and fail others at random after a client exits.

## 8. Suggestions

1. **S1 — Pin the peer record at `accept(2)`** (<1 h) — §19.4/§16.10: read `{audit_token, uid, gid, pid}` once per connection; cache on the connection; never re-query; on macOS require the peer's pid to be non-zero and the token's `pidversion` to be kept; document that the token is `last_pid`-resolved. Implies §16.10, §19.9, §1.4 wording changes.
2. **S2 — Correct the Linux floor** (<1 h) — §16.10: `SO_PEERPIDFD` is Linux **≥ 6.5**, not 5.13; gate on `uname` and answer `E_PEER_UNPINNED` (or accept `SO_PEERCRED` + a same-uid rule) below that; treat `pid = 0` across namespaces as unmappable.
3. **S3 — Two-signal watch on macOS** (days) — §9.3/§9.3 C87-13: keep the parent-directory watch for membership and add either a per-file `kqueue` watch re-armed after each event or one FSEvents stream with `FileEvents` for content, with the 4,096-fd soft limit as a documented budget and a rescan on `MustScanSubDirs`/`UserDropped`/stale event id. Update the "never the file inode" sentence to "never *only* the file inode".
4. **S4 — Quarantine check in install and doctor** (<1 h) — §18.2/§18.3: `codex service install` strips `com.apple.quarantine` from the generated plist (and refuses to `bootstrap` if present on 27+); `codex doctor --service` reports it as a finding. Implies §18.2 install row.
5. **S5 — One storage abstraction, two syscalls** (<1 h) — Annex L.4 `sys.storage.volumes`: `statfs` on macOS (use `f_bsize`, ignore `f_iosize`), `statvfs` on Linux; never shell out to `stat`; expose `free_bytes`, `free_is_upper_bound: true` where purgeable/snapshots exist. Implies Annex L.4/L.6.
6. **S6 — Alpine gets a typed `unknown`, not a probe** (<1 h) — §7.14: `sys.memory.effective_limit_bytes` on a host without a delegated cgroup answers `unknown` with `@why = "no-cgroup-delegation"`; `codex service install` on Alpine installs the OpenRC *system* service (already §18.1) and warns that job scopes are unavailable.
7. **S7 — Name the distros in the support matrix** (<1 h) — Annex I.4: add "Ubuntu 26.04 LTS (kernel 7.0, systemd 259)" and "Alpine 3.24 (kernel 6.18, OpenRC 0.63)" columns; keep the Linux column generic only for "works if it works".

## 9. Summary

- macOS peer credentials: `LOCAL_PEERCRED`/`getpeereid` = connect-time uid/gid (16-group cap); `LOCAL_PEERPID`/`LOCAL_PEERTOKEN` = `last_pid` lookup at call time; token `EINVAL` after the peer exits; `ENOTCONN` after close. Measured.
- Linux: `SO_PEERCRED` connect-time; `SO_PEERPIDFD` since **6.5**; `ENODATA` without peer creds; pid 0 across user namespaces. Documented.
- cgroup v2: Ubuntu 26.04 (systemd 259, v1 removed) delegates per-user scopes; Alpine (OpenRC 0.63, no user manager) does not, with open issues (#1012/#1138). Documented.
- Watchers: kqueue-dir sees membership only (no content/utimes events); kqueue-file dies on atomic rename; FSEvents 544 events for 5,000 files with one `MustScanSubDirs|UserDropped`; kqueue never overflows but costs an fd (EMFILE at 4,092 under the 4,096 soft limit); inotify overflows explicitly and coalesces. Measured.
- Service managers: semantics map; macOS 27 refuses quarantined plists; launchd socket activation requires `launch_activate_socket`; `launchctl print` is 8.6 ms/119 KB and prints the domain environment. Measured/documented.
- `sys` costs on 27.3.1: `defaults export` ~13 ms and 45–124 KB/domain; `defaults read -g` 20 ms; `system_profiler -json` 0.27–0.59 s/type; `sysctl -a` 16.5 ms; `statfs` `f_bsize` 4 KiB vs `f_iosize` 1 MiB; `statvfs` absent. Measured.
- Fixture matrix below; CI fixtures recommended in §13.2.

## 10. Conclusion

Position: adopt S1–S7 and the fixture matrix. The spec's platform story is architecturally right (one schema, typed absence, parent-dir plus rescan) but three mechanism claims need the corrections above; two of them (token attestation, content-write blindness) are latent correctness bugs in the round-20-13 deliverables if left as written. Confidence: high on everything marked *measured*; moderate on Ubuntu/Alpine cells (documented, one distro release old at most); low on Alpine/musl header availability of `SO_PEERPIDFD`, OpenRC task-kill semantics, and macOS peer code-signing checks — each has a named probe in §13.2. Evidence that would change the position: a macOS 27.x build where `LOCAL_PEERTOKEN` returns a connect-time token (would falsify §5.1), or an Alpine 3.24 host where OpenRC delegates controllers cleanly (would remove the `unknown` path in S6).

## 11. Sources

**Primary** — XNU `bsd/sys/un.h`, `bsd/kern/uipc_usrreq.c` (apple-oss-distributions, main; fetched 2026-12-22); macOS 27 Golden Gate release notes (developer.apple.com, fetched 2026-12-22); Apple developer news "Updates to Full Disk Access in macOS" (2026-10-02 per secondary); `getpeereid(3)`, `launchd.plist(5)`, `launch(3)`, `unix(7)`, `inotify(7)`, `proc_sys_fs_inotify(5)`, `systemd.socket(5)` (fetched 2026-12-22); systemd `CGROUP_DELEGATION` (fetched 2026-12-22); Ubuntu 26.04 LTS release notes (2026-04-23; fetched 2026-12-22); Alpine 3.23.0 announcement (2025-12-03) and Alpine release-branches page; pkgs.alpinelinux.org `openrc` 0.63.2 (v3.24, built 2026-06-14); Linux commit `7b26952a91cf` via LWN 2023-05-17/2023-06-08; kernel `inotify_user.c` (via heatware 2026-08-12 quote); host probes `data/R11-probe*` (measured 2026-12-22).
**Secondary** — spaceraccoon.dev "Race Against the (Mac)hine" (2026-11-15), port42.ai peercred (Sep 2026), varta.sh peer-authentication, abstraction-identity `identity_darwin.go`, zylos.ai "Unix Domain Socket Access Control…" (2026-12-12), OpenPMIx authentication docs, OpenRC issues #1012/#1138, ismael/cgroup-session, Stack Overflow 54823541 (`statvfs` `f_bsize`), eclecticlight.co purgeable-space series (2023–2026), dust #590 (clone accounting), FileWave KB (macOS 27 quarantine; 2026), objective-see BlockBlock #106 (2026-07-20), nick-liu.com launchd bootstrap (2026), launchd Pocket Reference (2026-06).

## 12. Proposed change list

| Target | Change |
|---|---|
| spec §16.10 (C87-30) | "`SO_PEERPIDFD` (Linux ≥ **6.5**)" ; macOS: "`LOCAL_PEERTOKEN` read once at `accept(2)` (a `last_pid` lookup, not a connect-time record), `LOCAL_PEERCRED`/`getpeereid` as the connect-time uid/gid". |
| spec §19.9 / §1.4 (line 543) | Same wording; add "cached on the connection record; `EINVAL`/`ENOTCONN` after the peer exits is normal, not an auth failure of a connected request". |
| spec §9.3 (C87-13) | Replace "watching the parent (never the file inode)" with the two-signal rule (parent for membership; per-file `kqueue` re-armed, or FSEvents with `FileEvents`, for content); add the macOS 4,096-fd soft-limit budget and the measured coalescing/`MustScanSubDirs` behaviour. |
| spec §18.2 / §18.3 | macOS 27: generated plist must carry no `com.apple.quarantine`; `launchctl print` output's `environment` block is secret-bearing and must not be logged/indexed. |
| spec Annex L.4 / L.6 | `sys.storage.volumes`: `statfs` on macOS (`f_bsize`; ignore `f_iosize`), `statvfs` on Linux; `stat(1)` not parsed; free bytes are an upper bound where purgeable/snapshots/clones exist. |
| spec §7.14 | `sys.memory.effective_limit_bytes` → `unknown` + `@why` when no delegated cgroup (Alpine/OpenRC, containers). |
| spec Annex I.4 | Add Ubuntu 26.04 LTS (kernel 7.0, systemd 259) and Alpine 3.24 (kernel 6.18, OpenRC 0.63) as named fixture rows. |
| roadmap §5 round 20-13 | Cite §9.3 (not §9.13) for watchers; add the last_pid probe to the acceptance list. |
| roadmap §6 R-IMPL-11 row | Point at this report and the matrix in §13. |
| register / Q94 (Annex L) | No change to the leaf list; add the `statfs`/`statvfs` mapping note to Annex L.8 rule 5. |

## 13. The fixture matrix (the roadmap deliverable)

Cell = mechanism + verdict. **M** = measured on this host / this report; **D** = documented (primary source, not executed here); **U** = UNVERIFIED (secondary only).

| # | Capability | macOS 27.3.1 (26C91) | Ubuntu 26.04 LTS (kernel 7.0) | Alpine 3.24 (kernel 6.18) |
|---|---|---|---|---|
| 1 | Peer uid/gid at connect | `getpeereid(3)` / `LOCAL_PEERCRED` (76 B `xucred`, 16-group cap) — **M** | `SO_PEERCRED` `ucred` (pid, uid, gid at connect) — **D** | same — **D** |
| 2 | Peer pid | `LOCAL_PEERPID` = last writer's pid — **M** | `SO_PEERCRED.pid` connect-time snapshot — **D** | same — **D** |
| 3 | Reuse-safe process handle | audit token (pid + pidversion) but resolved per call — **M** | `SO_PEERPIDFD` (≥ 6.5) — **D** | kernel has it; musl constant — **U** |
| 4 | Record after peer closes | token/pid `ENOTCONN`; `PEERCRED` retained — **M** | `SO_PEERCRED` retained; pidfd stays valid — **D** | same — **D** |
| 5 | Peer code identity | audit token → `SecCodeCheckValidity` (not probed) — **D** | none (`/proc/<pid>/exe` only) — **D** | none — **D** |
| 6 | uid→groups gate | `getgrouplist`/`mbr_check_membership` (xucred truncates) — **M** | `getgrouplist` — **D** | `getgrouplist` (musl) — **D** |
| 7 | User-session cgroup delegation | n/a | systemd 259 `user@.service` `Delegate=`; `systemd-run --user --scope` — **D** | no user manager; OpenRC PID-1 root cgroup (#1012/#1138) — **D** |
| 8 | Tree kill | `proc_listchildpids`/`kqueue NOTE_TRACK` — **D** | `cgroup.kill` — **D** | `cgroup.kill` if mounted; else process-group — **U** |
| 9 | Dir watch: membership | kqueue `NOTE_WRITE` 0.24–0.69 ms — **M** | inotify `IN_CREATE`/`IN_MOVED_TO`/`IN_DELETE`, name included — **D** | same (kernel) — **D** |
| 10 | Dir watch: content change | **no event** — **M** | `IN_MODIFY` delivered — **D** | same — **D** |
| 11 | File watch across atomic replace | `NOTE_DELETE`, watch dead — **M** | `IN_ATTRIB`/`IN_DELETE_SELF`, watch dies (`IN_IGNORED`) — **D** | same — **D** |
| 12 | Latency floor | kqueue ~0.0–0.7 ms; FSEvents ~25 ms (0-latency), 225–239 ms at 0.05+NoDefer — **M** | inotify read-side, no batching — **D** | same — **D** |
| 13 | Overflow / coalescing | 5,000 creates → 544 FSEvents, 1 `MustScanSubDirs\|UserDropped`; kqueue 1 event, never overflows — **M** | `IN_Q_OVERFLOW` (`wd=-1`); identical events coalesced; not countable — **D** | same — **D** |
| 14 | Watch budget | 1 fd/file; `RLIMIT_NOFILE` 4,096 → `EMFILE` at 4,092 — **M** | 1 fd/instance; `max_user_watches` 8,192–1,048,576, `max_queued_events` 16,384 — **D** | same, per-UID — **D** |
| 15 | Supervision semantics | `KeepAlive.SuccessfulExit=false`, `ThrottleInterval`, implies `RunAtLoad` — **D** | `Restart=on-failure`, `RestartSec`, `WatchdogSec`, `Type=notify-reload` (259) — **D** | `supervise-daemon` — **D** |
| 16 | Install gate | **plist with `com.apple.quarantine` is not loaded on 27** — **D** (release note) | none | none |
| 17 | Socket activation | `Sockets` + `launch_activate_socket` (array of fds; `ESRCH` if not launchd) — **D** | `.socket` unit `ListenStream=`/`Accept=` — **D** | none — **D** |
| 18 | Manager status cost | `launchctl print gui/501` 8.6 ms / 119,672 B, **prints domain env**; label may live in `system` domain — **M** | `systemctl show` — **D** | `rc-service status` — **D** |
| 19 | Hardware / firmware facts | `system_profiler -json` 0.27–0.59 s/type; `ioreg` 19 ms; `sysctl` 5–17 ms — **M** | `/sys/class/dmi`, `/proc`, `lscpu -J` 7 ms — **D** | same; busybox layout — **U** |
| 20 | Memory / load | `sysctl hw.memsize` 5.7 ms, `vm_stat` 5.5 ms — **M** | `/proc/meminfo`, PSI — **D** | same — **D** |
| 21 | Disk free space | `statfs`: `f_bsize` 4,096 vs `f_iosize` 1 MiB; `f_bavail == f_bfree`; **`statvfs` absent** — **M** | `statvfs` (`f_bsize`=`f_frsize`=4,096 ext4), `f_bavail < f_bfree` reserved blocks — **D** | same — **D** |
| 22 | Free-space blind spots | purgeable, snapshots, clones counted per file — **D** | ext4 no reflink; xfs `reflink=1` dynamic — **D** | same — **D** |
| 23 | CoW clone | `clonefile(2)` shares blocks; cost not measured here — **D** | `FICLONE` on xfs(reflink)/btrfs, `EOPNOTSUPP` on ext4 — **D** | same — **D** |
| 24 | `stat(1)` output parsing | BSD flags `-s`/`-f`; `-s` omits `st_gen` — **M** | **uutils `stat`** default (flags differ from GNU) — **D**; parse libc instead | busybox `stat` — **U** |
| 25 | TCC / privacy gate | responsible-process model; LaunchAgent needs own grant; FDA tightening announced — **D** | none | none |
| 26 | Path normalisation | APFS case-insensitive default, NFD — **D** | case-sensitive, byte-preserving — **D** | same — **D** |
| 27 | Config store latency | `defaults export` 12.8–14.1 ms, 45–124 KB/domain; `defaults read -g` 20 ms — **M** | file read (no cfprefsd) — **D** | same — **D** |

### 13.2 Recommended CI fixture set

| Fixture | Image / host | What it asserts | Priority |
|---|---|---|---|
| `peer-creds` matrix (socketpair, accepted stream, unconnected dgram) | macOS 27.3 arm64; Ubuntu 26.04 x86_64 + aarch64; `alpine:3.24` container | per-platform table §5.1/§5.2 rows 1–6: uid/gid, pid, token asid/pidversion, `ENOTCONN` after close, `EINVAL` on unconnected dgram, pid 0 across userns (Ubuntu, needs a userns) | P0 |
| `peer-last-pid` handoff | macOS 27.3 | S1 regression: token pid follows a forked writer, then `EINVAL`; daemon authenticates the whole connection from the record pinned at accept | P0 |
| `watch-semantics` (create/append/utimes/rename/unlink, dir + file) | all three | rows 9–12: event-or-none per cell; parent-dir + file-watch combination fires on content writes on macOS | P0 |
| `watch-burst-5000` | all three | rows 13–14: `MustScanSubDirs\|UserDropped` on macOS (and `IN_Q_OVERFLOW` under a lowered `max_queued_events` on Linux) triggers exactly one rescan and an epoch bump; no per-file event counting | P0 |
| `watch-fd-budget` | macOS 27.3 with `RLIMIT_NOFILE=1024` | arm > limit → `EMFILE` is reported as a doctor finding, not a crash; file watches are LRU-evicted to stat-on-read | P1 |
| `sys-cost-bench` (30 sources, 7 reps, median) | all three | Annex I.2: no source > 1 s on a read path; background-only set matches Annex L.4 cost classes | P1 |
| `statfs-map` unit + host test | macOS 27.3 (APFS), Ubuntu 26.04 (ext4, xfs) | `f_bsize`/`f_iosize` mapping; `statvfs` compiled only on Linux; `free_bytes` agrees with `df` on macOS (240.24 GiB measured) | P1 |
| `quarantine-plist` | macOS 27.3 | generated plist has no `com.apple.quarantine`; `codex doctor --service` flags one that does | P1 |
| `cgroup-delegation` | Ubuntu 26.04 (systemd 259, `--user`) | `sys.memory.effective_limit_bytes` equals the scope's `memory.max`; Alpine fixture asserts `unknown` + `@why` | P1 |
| `service-verbs` (pure unit) | any | §18.2 verb table; label lookup tries `gui/<uid>` then `system`; `launchctl print` environment never enters logs | P1 |
| `no-shell-stat` static check | CI | no `stat`/`cp`/`mv`/`rm` subprocess in `sys`/write paths (uutils/GNU drift on Ubuntu 26.04) | P1 |
| `tcc-doctor` | macOS 27.3, manual | `E_TCC_DENIED` with the exact pane; not automatable without an interactive grant | P2 (manual) |
| `alpine-openrc` | Alpine 3.24 VM (not container) | OpenRC system service install/start/status/stop; `codex service install` warns that job cgroups are unavailable | P2 |

---

## 13. Close-out probe update — P4 (Linux cells measured, 2026-12-22)

`data/closeout/P4-linux-cells.md`: Ubuntu 26.04.1 (kernel **7.0.0-44**, systemd 259.9), Ubuntu
24.04 (6.8.0), Alpine 3.24.4 (**6.18.60**, OpenRC 0.63.2, musl 1.2.6). The Linux column of the
fixture matrix (§13) is no longer "documented" for these rows:

| Cell | Measured |
|---|---|
| `SO_PEERCRED` | 12-byte connect-time record; on a **socketpair it is the creator's pid**, not the last writer; retained after close; unconnected socket → rc 0 with pid 0 / uid −1 (fail-open unless checked) |
| `SO_PEERPIDFD` | works on 6.8 / 6.18 / 7.0 (fd, `FD_CLOEXEC`, `anon_inode:[pidfd]`); `ENODATA` when unconnected; pidfd kept → `ESRCH` after exit; a **fresh `getsockopt` after peer exit**: 6.8 → `EINVAL`, 6.18/7.0 → rc 0. **musl 1.2.6 headers lack the constant** (row 3's unknown resolved: no fd-based peer pinning on musl without our own constant) |
| `SO_PEERGROUPS` | 4 B × ngroups |
| inotify | dir watch: `IN_MODIFY` on append **and same-size pwrite** (3–5 µs), `IN_ATTRIB` for `utimes`, `IN_MOVED_FROM`+`IN_MOVED_TO` with shared cookie, `IN_CLOSE_WRITE`; a file watch across an atomic replace gets `IN_ATTRIB`, `IN_DELETE_SELF`, `IN_IGNORED` then dies (0 further events) — the Linux analogue of the macOS `NOTE_DELETE` finding |
| inotify overflow | 5,000 files → 15,000 events, **no overflow**; 7,000 files → 16,384 + one `IN_Q_OVERFLOW` **with wd = −1** (same on 6.8/6.18); `max_user_watches` 14,955 (7.0) / 8,192 (6.18) / 1,048,576 (6.8); exhaustion → `ENOSPC` at limit; `add_watch` ≈ 4–5 µs (38.9 µs on 1-vCPU Alpine) |
| cgroup v2 | Ubuntu 26.04 delegates `cpuset cpu io memory pids` to `user@501.service`; `systemd-run --user --scope -p MemoryMax=64M` → `memory.max=67108864`, `cgroup.type=domain`, `cgroup.kill` present. Alpine: no user manager, uid 501 denied; per-service `openrc.<svc>` cgroups exist, root-only scope works, **operator chown + subtree delegation works** |
| `statvfs` | equals `statfs` on Linux, `f_bsize == f_frsize`; NFS `f_bsize` = rsize 262144; ext4 `f_bavail < f_bfree` (gap not a round 5 %); xfs/tmpfs no gap; Ubuntu 26.04's `stat` is **uutils 0.10.0** (rejects `-s`), Alpine is busybox |

**What this changes.** (a) Linux `SO_PEERPIDFD` is available from kernel 6.5 upward as the spec
says, but **musl-based builds must ship the numeric constant themselves** — glibc headers are not
the only target; (b) after a peer exits, a fresh `getsockopt(SO_PEERPIDFD)` on 6.8 errors but on
6.18/7.0 returns success — the "re-query" habit is unsafe on both; pin at `accept(2)`; (c) inotify
gives `IN_MODIFY` for same-size pwrite where kqueue gives nothing — the two-signal watch this
report recommends for macOS is not needed on Linux (inotify covers content), so the platform table
must say **Linux: single dir watch suffices; macOS: watcher needs the file-level companion**;
(d) `IN_Q_OVERFLOW` reports `wd = -1`: the rescan trigger must not assume the event names the
watched directory; (e) on Alpine, user-scope cgroups do not exist and the OpenRC path needs a
root-created `openrc.<svc>` cgroup or operator delegation — §29's cgroup row holds with that caveat.

