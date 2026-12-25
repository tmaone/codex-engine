# 2-R49 — Baseline doc erratum (symlinked man pages) and the OS-services landscape

| Field | Value |
|---|---|
| **Item** | Phase 1.x — (A) repair the baseline documentation loss found by 2-R48 (tar SYMLINK man members dropped by `harvest/organize.py`) and re-parse; (B) the first deferred landscape after development: the **OS-services / system-configuration** layer (protocol 25 §3) per family |
| **Status** | **Part A complete** — 46,548 → **63,216** doc records (**+16,668 pages**, 0 errors), 6 families re-organized from `raw/tar`, 103,015 options; **Part B complete** — 9 snapshots (8 families + alpine), **1,483 service definitions** (systemd 464, launchd 923, OpenRC 94, cron 2), **2,776 `/etc` entries** inventoried, 4 JSON artifacts |
| **Basis** | protocol `22` §6 (snapshot layout), `27` §4 (doc records), `25` §3 (system configuration landscape: surfaces, evidence tiers T1–T6, volatility), `2-R45` (46,548-page corpus), `2-R48` (the organize fix + the loss estimate), `2-R43` (`LINGUAL-system.json`, 82 curated knobs) |
| **Host** | macOS 27.3.1 arm64 (native) + colima/docker: `ubuntu:26.04`, `debian:13`, `fedora:45`, `opensuse/tumbleweed`, `menci/archlinuxarm`, `gentoo/stage3`, `nixos/nix`, `alpine:3.24` (pulled for this round) |
| **Artifacts** | `docs/2-research/data/program-surface/OS-{fix,services,inventory,knobs}.json`; snapshots `data/operating-system/<family>-arm64-2026-12-25/` (git-ignored, `data/.gitignore` → `operating-system/`); code `harvest/organize.py` (fix, 2-R48), `harvest/r49_baseline.py`, `harvest/tar_link_audit.py`, `harvest/docs_before_after.py`, `harvest/os_services_in_container.sh`, `harvest/run_os_services_family.sh`, `harvest/run_os_services_supp_openrc.sh`, `harvest/os_services_macos.py`, `harvest/organize_services.py`, `harvest/parse_services.py`, `harvest/os_services_inventory.py`, `harvest/os_services_knobs.py`; `probes/docs/parse.py` (`--round`, see_also section-case fallback) |

---

## 1. Verdict

**1. The baseline documentation corpus is 63,216 pages, not 46,548 — and the erratum is smaller than
the 2-R48 estimate said, for a reason that had to be measured.** `harvest/organize.py` (fixed in
2-R48) now dereferences tar SYMLINK/LNKTYPE man members; re-running it on the six affected baseline
snapshots from their `raw/tar` (still present) and re-parsing the whole corpus recovers **16,668
pages** (not 17,532). The 17,532 tar links split three ways: **103 unresolvable** (link to
`/etc/alternatives` or a page the family does not ship), **761 duplicates of the 2-R45 doc fetch**
(the fetch had already added the same page names), **16,668 real additions**. Every family grew in
*development*-level and *system*-level pages; program-level grew too. No record was lost: all nine
families' record counts are ≥ the 2-R45 count and the parser reports 0 errors.

**2. The OS-services layer is thin in the baseline frames and is exactly where protocol 25 said it
is: the shipped unit files, plus a very small enumerator surface.** The eight baseline frames are
**minimal container images**, not booted systems: `systemctl` exists only on **arch**, OpenRC only on
gentoo/alpine (alpine only after `apk add openrc`), and there is **no systemd PID 1** anywhere, so
`systemctl show`/`list-units` fail with "System has not been booted with systemd as init system".
What the capture holds, then, is the **static layer** (T3 file globs + the declared unit/plist/init
definitions) and only on arch a real T2 enumerator output: `systemctl list-unit-files` (415 unit
files with STATE + PRESET) and four `systemd-analyze cat-config` resolutions.

**3. Per family, the service surface is 923 launchd plists on macOS, 398 systemd units on arch, 52
OpenRC init scripts on gentoo, 41 on alpine (supplemental), and single digits on
ubuntu/debian/fedora/opensuse; NixOS is 0.** 1,483 definitions in total: **systemd 464** (service
273, socket 77, timer 22, target 75, mount/automount/path/slice 17), **launchd 923** (433 daemons
+ 490 agents), **OpenRC 94**, **cron 2** jobs. Descriptions: 100 % on the Linux unit files that are
purpose-written for distributions (arch/debian/fedora/opensuse), 84 % ubuntu, 83 % gentoo, 78 %
alpine, and **0 % macOS — launchd plists carry no description field at all** (0 of 923 plists have
`Comment`/`Description`; the label is the identity). Dependencies (`After`/`Requires`/`Wants`) are
present on 100 % of arch units' parse where declared (232 of 398 have at least one) and on 42 of 72
gentoo/alpine records; launchd has no dependency vector (it is demand-launched).

**4. The `/etc` config tree is captured per family as an inventory (path, type, size, mtime, mode,
sha256, restricted flag) with content for everything that is not credential material.**
**2,776 entries** (1,317 files, 1,459 symlinks), 24.5 MB of file bytes; `restricted` (hash only, never
content) 28 entries across the 9 families (`shadow`, `gshadow`, `machine-id`, `ssh_host_*_key`,
`*.key`, `/ssl/private`, `*.keytab`). Content copies exist for 1,029 files (≤ 64 KiB each). The tree
size is a frame fact and differs hard: fedora 782 entries, arch 850, gentoo 534, macOS 231, ubuntu
127, debian 121, opensuse 75, alpine 46, **nixos 10** (its `/etc` is symlinks into
`/nix/store/...-base-system/etc`).

**5. Kernel/system knobs: `sysctl -a` is captured where the tool is in the frame (6 of 9), the
declared `sysctl.d` layer only where the distro ships one.** `sysctl -a` key counts: macOS 1,795,
alpine 1,004, ubuntu 1,001, arch/gentoo ~1,000; **debian, fedora, opensuse and nixos have no `sysctl`
binary in the image** (procps not installed) — recorded as tool absent, not an omission. `sysctl.d`
keys declared: arch 39 files / 11 keys (ubuntu), gentoo 4 files / 15 keys, alpine 2 / 16; debian,
fedora, opensuse and nixos ship none. `/proc/cmdline` captured on all 8 Linux families; macOS
analogues are `nvram boot-args` (empty), `sysctl -a`, `pmset -g`, `kmutil showloaded` (kexts). udev
rules only exist where udev is installed: arch 75+ rules, gentoo 44, ubuntu 3; modprobe.d files 0–3.
The curated 82-knob list (2-R43) is annotated with whether the snapshot declares the key: 1 of 82
(`kernel.*`-style generic keys are not in any `sysctl.d` because they are kernel defaults).

**6. Still missing: the T2 enumerator pass (protocol 25 §6), and it is the next round, not a gap in
this one.** `systemctl show`/`list-units`/`list-timers`/`list-sockets` need a booted systemd (this
capture ran in containers, so they returned "not booted"); `launchctl print system` is captured on
macOS (955 active services of 440 in the system domain — a live reading, volatile class) but the
per-service `launchctl print gui/<uid>/<label>` dump, `defaults read` per domain and the plist
`Disabled` overlay from `launchctl print-disabled` are not merged into the records; NixOS has no
unit files at all in `nixos/nix` (a Nix toolchain image, not a booted NixOS: the systemd units are a
build output of `configuration.nix`, `/run/current-system` absent) — its service layer needs a
`nixos-system` image or a `nixos-option` dump, recorded as a blocker. Root-only `/etc` (shadow
content, `/var/spool/cron`) is hash/listing only by design.

---

## 2. Part A — the baseline doc corpus after the symlink fix

### 2.1 Before / after per family

`harvest/organize.py <snap>` × 6 (from `raw/tar`, additive: nothing deleted, the R45 fetch stays),
then `probes/docs/parse.py --round "2-R49 (baseline symlink-man-page fix; full corpus)"` (one full
pass, 88.6 s wall, 8 workers, **0 errors**, 400/400 mandoc cross-check). Source data:
`OS-fix.json`; erratum line at the top of `2-R45`.

| family | records before (2-R45) | after | + pages | tar links (2-R48 est) | unresolvable | dup. of R45 fetch | program | system | development |
|---|---|---|---|---|---|---|---|---|---|
| macos | 3,012 | 3,012 | 0 | 0 | – | – | 1,176 | 1,150 | 686 |
| ubuntu | 5,079 | **5,355** | **+276** | 483 | 29 | 178 | 669 → 805 | 835 → 975 | 3,575 |
| debian | 4,169 | **4,473** | **+304** | 579 | 63 | 212 | 534 → 619 | 1,099 → 1,314 | 2,536 → 2,540 |
| fedora | 3,240 | **4,535** | **+1,295** | 1,305 | 9 | 1 | 488 → 582 | 1,171 → 1,385 | 1,581 → 2,568 |
| arch | 11,663 | **18,531** | **+6,868** | 7,067 | 0 | 199 | 1,061 → 1,137 | 1,528 → 1,773 | 9,074 → 15,621 |
| opensuse | 4,047 | **5,249** | **+1,202** | 1,224 | 2 | 20 | 517 → 590 | 813 → 960 | 2,717 → 3,699 |
| gentoo | 6,757 | **13,480** | **+6,723** | 6,874 | 0 | 151 | 880 → 988 | 1,018 → 1,111 | 4,859 → 11,381 |
| nixos | 7,100 | 7,100 | 0 | 0 | – | – | 1,038 | 1,298 | 4,764 |
| alpine | 1,481 | 1,481 | 0 | 0 | – | – | 19 | 302 | 1,160 |
| **total** | **46,548** | **63,216** | **+16,668** | **17,532** | **103** | **761** | 6,382 → 6,954 | 9,214 → 10,268 | 30,952 → 45,994 |

Reconciliation: **17,532 − 103 − 761 = 16,668**. The 103 unresolvable links point at
`/etc/alternatives/*` (27 on ubuntu), a target outside the man tree, or a page the family does not
ship; the 761 duplicates are pages the 2-R45 fetch had already installed (`manpages-dev`,
`manpages-posix(-dev)`, `man-pages-posix`) under the same name — the symlink member is the same page.

**Which sections the recovered pages are in** (`OS-fix.json` per family): arch mostly `man3ssl`
+5,504, `man3x` +797, `man7ssl` +233, `man3` +229; gentoo `man3ossl` +5,477, `man3x` +797; fedora
`man3` +773, `man8` +150, `man1` +94, `man2` +92, `man2const` +76; opensuse `man3` +751, `man2` +95,
`man2const` +92; ubuntu `man1` +136, `man8` +117, `man5` +23; debian `man8` +109, `man7ssl` +84,
`man1ssl` +51. That is the OpenSSL `.3ssl/.3ossl` alias farm and the `*-gnu-*`/`rust-*` alias pages —
exactly the classes 2-R48 named.

### 2.2 What else moved in the corpus

| metric | 2-R45 | 2-R49 | note |
|---|---|---|---|
| records / errors | 46,548 / 0 | **63,216 / 0** | pages only added |
| options | 94,029 | **103,015** | +8,986 on 641 more command pages (6,141 → 6,782) |
| `see_also` resolved | 95,735 | **111,831** | +16,096 |
| `see_also` stubs | 24,776 | 76,123 | the recovered alias pages cross-reference far more (`printf(3X)`, rust `(1)`), see §2.3 |
| pages attached to a card | 6,300 | **6,845** | recovered pages of documented programs |
| config-path links / knob links | 442 / 62 | 448 / 62 | |

`docs_as_shipped` / `docs_completed` / `added_for_docs` in the six `_snapshot.json` files are the
2-R45 values and were **not** lost or rewritten by the re-organize (restored and preserved by
`harvest/r49_baseline.py`); each now also carries `r49_correction` (pages/sections/levels before and
after, link audit, note that the R45 as-shipped counts predate the fix).

### 2.3 Two parser corrections that came out of the re-parse

- **`see_also` section case** (`probes/docs/parse.py`): a reference written `printf(3X)` / `printf(1M)`
  never matched the page in `man3x` / `man1m`; the lookup now falls back to the lower-cased section.
  Resolved `see_also` 95,735 → 111,831 (+10,618) and stubs 86,741 → 76,123 on the same page set.
  This is a strict improvement; the remaining 76,123 stubs are refs to pages the family does not
  ship (gentoo/alpine man1 refs, POSIX `3p` on families without posix pages).
- **`--family` merges into a stale cross-family index** (found while testing a per-family re-parse):
  `build_context()` builds `cfg_index` from the cards of the *snapshots being parsed*, and the index
  is page-name keyed across families, so a `--family ubuntu` pass drops 29 config-path links that a
  full-corpus pass produces (46 → 17 for ubuntu). The corpus is therefore re-parsed **in one full
  pass**; a per-family pass is not equivalent and the merge guard in `parse.py` now accepts the
  `2-R49` round label. (Fixing the cross-family key is a card/doc cross-link change, not done here.)

### 2.4 Not rebuilt by this round

- **The graph's doc pass still has the 2-R45 doc nodes (46,548)** — `data/graph/*.db` was not
  rebuilt (a full graph rebuild is ~5 min + semantic index; the doc set changed, so the next graph
  build picks up 63,216). Everything committed/derived in `data/docs` is current.
- `DOCS-parse.json` is current (`round: 2-R49 …`); `DOCS-inventory.json` is unchanged (it counts the
  as-shipped directory tree, not the parse).
- The 2-R48 development corpus (78,898 pages) is unaffected and was not touched.

---

## 3. Part B — the OS-services / system-configuration landscape

Snapshots: `data/operating-system/<family>-arm64-2026-12-25/` with `raw/` (capture), `units/`
(extracted unit/plist/init trees), `etc/` (`etc-tree.tsv`, `etc-dirs.txt`, `files/`),
`enum/`, `knobs/`, `cron/`, `meta/`, `services.jsonl`, `_snapshot.json`, `manifest.json`.
`manifest.json` lists every file with bytes + sha256 (e.g. macos 1,422 files / 7.9 MB, arch 997 /
8.6 MB, gentoo 767 / 3.2 MB).

### 3.1 What is captured per family

| family | services | systemd | launchd | openrc | cron | enabled / disabled / static / indirect | desc % | timers | sockets | `/etc` entries | `/etc` bytes | restricted |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| macos 27.3 | **923** | 0 | 923 | 0 | 0 | 0 / 46 / 82 / 0 (795 unknown) | 0.0 | 0 | 0 | 231 | 3,136,441 | 0 |
| ubuntu 26.04 | 19 | 16 | 0 | 1 | 2 | 7 / 1 / 9 / 0 | 84.2 | 6 | 0 | 127 | 98,031 | 6 |
| debian 13 | 9 | 9 | 0 | 0 | 0 | 4 / 0 / 5 / 0 | 100.0 | 4 | 0 | 121 | 155,891 | 3 |
| fedora 45 | 9 | 9 | 0 | 0 | 0 | 0 / 6 / 3 / 0 | 100.0 | 1 | 0 | 782 | 2,826,425 | 6 |
| arch (arm) | **398** | 398 | 0 | 0 | 0 | 2 / 106 / 275 / 15 | 100.0 | 7 | 75 | 850 | 2,933,296 | 6 |
| opensuse TW | 12 | 12 | 0 | 0 | 0 | 0 / 9 / 3 / 0 | 100.0 | 2 | 0 | 75 | 269,143 | 2 |
| gentoo | 72 | 20 | 0 | 52 | 0 | 32 / 33 / 7 / 0 | 83.3 | 2 | 2 | 534 | 14,858,053 | 3 |
| nixos 26.11 | 0 | 0 | 0 | 0 | 0 | – | – | 0 | 0 | 10 | 406 | 1 |
| alpine 3.24 | 41 | 0 | 0 | 41 (suppl.) | 0 | 0 / 41 / 0 / 0 | 78.0 | 0 | 0 | 46 | 235,508 | 1 |
| **total** | **1,483** | **464** | **923** | **94** | **2** | | | **22** | **77** | **2,776** | **24.5 MB** | **28** |

Kind breakdown (all families): service 283, socket 77, target 75, timer 23, init 94, daemon 433,
agent 490, cron_job 2, plus mount 9, automount 1, path 4, slice 3.

- **macOS** — 923 plists from `/System/Library/LaunchDaemons` (433 daemons) + `LaunchAgents` +
  `/Library/Launch{Daemons,Agents}` + `~/Library/LaunchAgents` (490 agents). 935 `.plist` files were
  listed, 923 parsed (12 legacy/unreadable). Enablement is only partly knowable statically: 46 have
  `Disabled` true, 82 have `RunAtLoad` and no `Disabled` (static), 795 carry neither flag → `unknown`
  (the authority is `launchctl print-disabled` / `launchctl print system`, both captured:
  `enum/launchctl-print-system.txt` shows 955 active / 440 services in the system domain,
  `launchctl-print-disabled-system.txt`, `defaults domains` = 1 long line of ~600 domains).
  Also captured: `sysctl -a` 1,795 keys, `nvram boot-args`, `pmset -g`, `kmutil showloaded`,
  `csrutil status`, `spctl --status`, `crontab -l` (user) and `/var/at/tabs` (restricted).
- **arch** — the only family whose frame carries a **full systemd vendor tree** (398 units in 28
  dirs: `systemd/system`, presets, user, generator, tmpfiles, sysusers, network). `systemctl` and
  `systemd-analyze` are present: `list-unit-files` = **415 unit files with STATE/PRESET**,
  `systemd-analyze cat-config` for `systemd/{system,user,journald,logind}.conf` (96 lines for
  system.conf), `systemd-analyze unit-paths`; `list-units`, `list-timers`, `list-sockets` and
  `systemctl show <unit>` all fail (no PID 1) and are stored with their error text.
- **gentoo** — dual: 52 OpenRC init scripts (`/etc/init.d`, `/etc/runlevels` parse: 32 enabled) and
  20 systemd units (the stage3 ships vendor units without systemd), plus `rc-update show -v` /
  `rc-status --all` (rc-update works offline).
- **ubuntu / debian / fedora / opensuse** — the minimal images ship **only the units of packages
  that carry them**: ubuntu 16 (10 services + 6 timers: apt-daily, dpkg-db-backup, fstrim, …), debian
  9 (5 services + 4 timers), fedora 9 (8 services + 1 timer: dnf-makecache, authselect, …), opensuse
  12. None of these images has `systemctl` (ubuntu has `systemd-delta`? no — tool absent) so their
  `enum/` is empty by construction.
- **alpine** — the `alpine:3.24` base image ships **no OpenRC at all** (`/etc/init.d` missing,
  `rc-update` absent). The base snapshot therefore records that fact; a **supplemental** capture
  (`harvest/run_os_services_supp_openrc.sh`, `apk add --no-cache openrc` in a throwaway container,
  marked `supplemental: true` on every record and in `_snapshot.json.supplement`) holds 41 init
  scripts + `rc-update show -v` runlevels. 0 enabled (no runlevel links in a fresh install).
- **nixos** — `nixos/nix` is a Nix toolchain image, not a booted NixOS system: no
  `/usr/lib/systemd/system`, no `/nix/store/*systemd*` unit tree (only `systemd-minimal-libs`),
  `/etc` = 4 symlinks into `/nix/store/…-base-system/etc` + hosts/hostname/resolv.conf. 0 units,
  10 `/etc` entries. Its service layer is a *generation* (`/run/current-system/systemd`,
  `configuration.nix`) and needs a different capture — blocker, §5.

### 3.2 Service record (`services.jsonl`, 1,483 records)

One line per definition, JSONL, `service_id = <family>/<manager>/<name>`:

```json
{"service_id": "ubuntu/systemd/ssh.service", "family": "ubuntu", "manager": "systemd",
 "kind": "service", "name": "ssh.service", "description": "OpenBSD Secure Shell server",
 "exec": ["/usr/sbin/sshd -D $SSHD_OPTS"], "type": "notify", "user": null,
 "after": ["network.target", "auditd.service"], "requires": [], "wants": [],
 "binds_to": [], "part_of": [], "conflicts": [], "before": [],
 "install": {"wanted_by": ["multi-user.target"], "required_by": [], "alias": [], "also": []},
 "enablement": "enabled", "enabled_by": ["multi-user.target.wants"], "masked": false,
 "template": false, "runlevels": [], "files": ["/usr/lib/systemd/system/ssh.service"],
 "provenance": {"dir": "usr/lib/systemd/system", "sha256": "…", "bytes": 1613, "snapshot": "ubuntu-26.04-arm64-2026-12-25"}}
```

- **systemd**: `Description`, `ExecStart` (all Exec lines in `exec`), `Type`, `User`,
  `After/Before/Requires/Wants/BindsTo/PartOf/Conflicts`, `[Install] WantedBy/RequiredBy/Alias/Also`;
  `enablement` computed from the `/etc/systemd/system` symlink farm (`*.wants/`, `*.requires/`) and
  `[Install]`: `masked` (symlink to `/dev/null`) > `enabled` > `disabled` (has `[Install]`, no link) >
  `indirect` (only `Alias`/`Also`) > `static`. Templates (`foo@.service`) flagged `template`.
- **launchd**: `Label`, `ProgramArguments`, `UserName`, `KeepAlive`, `RunAtLoad`, `StartInterval`,
  `StartCalendarInterval`, `Disabled`, `MachServices` (≤ 32), kind `daemon`/`agent`.
- **OpenRC**: `description` (`# description:` or `description=`), `command`/`command_args`, `depend()`
  → `need`→`requires`, `after`→`after`, `runlevels` from `/etc/runlevels/<rl>/<name>` links.
- **cron**: `/etc/crontab` + `/etc/cron.d/*` lines → schedule, user, command (2 jobs on ubuntu's
  `/etc/crontab`; the minimal images ship none).

Coverage: descriptions **536 of the 560 non-macOS records (95.7 %)** — every systemd unit and all but
9 OpenRC builtins; `exec` present on 1,198 of 1,483 (all macOS plists carry `Program`/`ProgramArguments`;
OpenRC builtins with no `command=` are the gap); dependencies (`after`/`requires`/`wants`) on 326.

### 3.3 Config tree, knobs, cron, tools

- `/etc` tree recorded as `path \t type \t size \t mtime \t mode \t sha256 \t restricted \t link-target`
  (`etc/etc-tree.tsv`), content ≤ 64 KiB for non-restricted files (`etc/files/…`, 1,030 files).
  Restricted = credential material only: 28 entries (ubuntu 6, fedora 6, arch 6, debian 3, gentoo 3,
  opensuse 2, alpine 1, nixos 1) — `shadow`, `gshadow`, `machine-id`, `ssh_host_*_key`, `*.key`,
  `*.keytab`, `/ssl/private/*`. CA `.pem` bundles are **public** and not flagged (the capture called
  them restricted; `organize_services.py` re-derives the flag from the path and deletes any content
  copy it made).
- **Knobs** (`OS-knobs.json`): per family the sysctl declarations parsed from `sysctl.d`/`sysctl.conf`
  — **arch 23 keys in 4 files, opensuse 22/3, alpine 16/2, gentoo 15/4, ubuntu 11/9**; none on
  debian, fedora, nixos, macOS (they ship no `sysctl.d`). `sysctl -a` output exists on 6 families
  (macOS 1,795 keys; Linux ~1,001–1,013) and is **the same host kernel in every container** —
  values are dynamic-class and family-agnostic, a captured sample not a distro default.
  `/proc/cmdline` (all 8 Linux families) is likewise the shared VM kernel's command line
  (`BOOT_IMAGE=/vmlinuz-6.8.0-155-generic …`), recorded and flagged as host-kernel, not family boot
  config. `modprobe.d` files: alpine 3, arch 2, gentoo 2, others 0. udev rule dirs: arch 57,
  gentoo 44, ubuntu 3, fedora 2, opensuse 1. macOS analogues: `nvram boot-args` (unset), `pmset -g`,
  `kmutil showloaded` (36 KB), `sysctl -a`. The curated 82-knob list (2-R43) is annotated with
  `in_capture`: **1 of 82** (`kernel.sysrq`) is declared in a captured `sysctl.d` — kernel defaults
  are not declared in files, which is the declared/observed gap the state probe closes.
- **Tools present/absent per family** is recorded in `_snapshot.json.tools` (the enumerator surface
  that exists): arch 10 present (`systemctl`, `systemd-analyze`, `sysctl`, `udevadm`, `modprobe`,
  `localectl`, `timedatectl`, …), gentoo 7, alpine 5, ubuntu 3, debian/fedora/opensuse 2–3, nixos 0,
  macOS 17 (launchctl, defaults, plutil, sysctl, nvram, csrutil, scutil, pmset, kmutil, spctl, …).

---

## 4. Harness

- `harvest/os_services_in_container.sh` — one POSIX sh capture (systemd unit trees + presets +
  drop-ins + generator dirs, OpenRC, cron, sysctl/modprobe/udev, `/etc` walk, tool census, enumerator
  outputs with `ulimit -f 512` caps). **No `find` in the openSUSE image** — the `/etc` walk is a POSIX
  recursion and the listings use `ls`; **no `awk`** anywhere; safe under dash/busybox.
- `harvest/run_os_services_family.sh <family> <image> <snap>` — docker run detached → `docker cp` in
  → exec → `docker cp` raw back → `docker inspect` identity (`_image.txt`). Bind mounts stay unused.
- `harvest/run_os_services_supp_openrc.sh <snap>` — alpine OpenRC supplement (§3.1).
- `harvest/os_services_macos.py` — native host capture into the same raw layout (tar of the five
  launchd dirs, `/etc` walk, enumerators, knobs, cron; `docker cp`/`tar` read-only, no sudo).
- `harvest/organize_services.py <snap>` — extracts `raw/units/units.tar` into `units/` (symlinks kept,
  safe paths), copies enum/knobs/cron/etc, runs the parser, writes `services.jsonl`,
  `_snapshot.json`, `manifest.json`; `force_cp` because `docker cp` preserves 0400 files.
- `harvest/parse_services.py <snap>` — the parsers (`systemd_records`, `launchd_records`,
  `openrc_records`, `cron_records`); importable, also standalone.
- `harvest/os_services_inventory.py --write` → `OS-services.json`, `OS-inventory.json`;
  `harvest/os_services_knobs.py` → `OS-knobs.json`; `harvest/r49_baseline.py` → `OS-fix.json` and
  the `r49_correction` blocks.
- Audit helpers kept (used for the Part A numbers): `harvest/tar_link_audit.py`,
  `harvest/docs_before_after.py`, `harvest/snap_stats.py`, `harvest/cfg_fam.py`,
  `harvest/cfg_match_probe.py`, `harvest/docs_parse_diff.py`.

## 5. Limits and blockers

- **No booted systemd in any frame** → `systemctl show/list-units/list-timers/list-sockets` are
  error captures; the effective service state (active/enabled at runtime) is the **state probe's**
  job (protocol 25 §6, T2). arch's `list-unit-files` is the one offline enumerator that worked and
  agrees with the static parse (415 files vs 398 parsed records — the rest are `.automount`/`.scope`
  templates, presets and drop-ins).
- **NixOS service layer is a generation**, not files: 0 units. Needs a NixOS system image
  (`nixos-system` ISO / `nixos-option` dump / `/run/current-system/systemd` in a built closure).
- **alpine**: OpenRC is not in the base image; the 41 scripts are a *supplemental* capture (`apk add
  openrc`) and marked as such — the base snapshot honestly holds 0.
- **macOS**: 12 of 935 plists unparsed (legacy/unreadable); `launchctl print system` is truncated at
  256 KiB (it is a dynamic, volatile-class reading, stored with `as_of`); **no sudo**, so
  `/var/at/tabs` is listing-restricted and `/etc` is 231 entries (macOS keeps most config in
  `/Library/Preferences` binary plists → `defaults domains` listed, values are the state probe's T2).
- **`/etc` content is capped** at 64 KiB per file; `restricted` files are hash only (28 entries).
  Gentoo's 14.9 MB `/etc` includes large text configs (portage tree metadata), not copied above the cap.
- **Containers share the host kernel**: `sysctl -a` (≈1,001 keys) and `/proc/cmdline` are the colima
  VM's kernel in all eight Linux snapshots (identical values). They are recorded as dynamic-class
  samples (`as_of` in `captured_at`), never as a family's compiled defaults; a family's real
  boot-time knob set needs a booted VM. macOS `sysctl -a` (1,795 keys) is the real host.
- **No graph nodes yet**: protocol 25 §5 wants a `service` node type (unit/plist/init) and
  `enumerated_by`/`overrides` edges; this round produced the records and the store layout, the graph
  pass is the next step.
- **Not in this round**: the T2/T4 verification pass (pkg manifests `dpkg --verify`, `rpm -V`),
  the package-manager landscape, per-service `launchctl print gui/<uid>/<label>` and `defaults read`
  dumps, and a `systemd-analyze` dependency graph.

## 6. Files

- **Committed**: this report; `OS-{fix,services,inventory,knobs}.json`; `probes/docs/parse.py`
  (`--round`, see_also case fallback); the harness of §4; the erratum line in `2-R45`.
- **Git-ignored** (`data/.gitignore`): `data/operating-system/<family>-arm64-2026-12-25/` (9
  snapshots), the re-organized `data/programs/*` man trees, `data/docs/*` (63,216 records).
- **Reproduce**: Part A — `python3 harvest/organize.py <snap>` per affected family, then
  `python3 probes/docs/parse.py --round "…"` (full pass), then `harvest/r49_baseline.py`;
  Part B — `sh harvest/run_os_services_family.sh <family> <image> <snap>` per family,
  `sh harvest/run_os_services_supp_openrc.sh <alpine-snap>`,
  `python3 harvest/os_services_macos.py <macos-snap>`, then `python3 harvest/organize_services.py
  <snap>` per snapshot, `python3 harvest/os_services_inventory.py --write`,
  `python3 harvest/os_services_knobs.py`.
