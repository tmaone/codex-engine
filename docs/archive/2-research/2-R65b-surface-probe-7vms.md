# 2-R65b — the system-surface exhaustiveness probe: the other 7 VMs (debian, fedora, arch, opensuse, gentoo, alpine, nixos)

| Field | Value |
|---|---|
| Item | `R-IMPL-65b` → `2-R65b` (protocol `33` step 2, batch b) |
| Protocol | `docs/3-implementation/33-system-surface-exhaustiveness-protocol.md` — §4 census + diff + negatives + mode, §7 storage |
| Basis | `2-R65a` (probe + pilot), `2-R64` (catalogue), `2-R63` (claim ledger), `2-R57`/`2-R61c` (alpine + gentoo VM incidents) |
| Probe | `harvest/vm/surface_probe.py` (extended: per-group universe tables, openrc pair, group negatives, 3 placeholder overrides, classify fix) |
| Catalogue | `SYSTEM-catalogue.json` / `SYSTEM-enumerators.json` regenerated from `SYSTEM-src/` (**452** enumerators, +4; gentoo 184 / alpine 186 / nixos 233 applicable) |
| Claims | `claims/migrate_surface.py` → source `surface`, release `2026-12-26` (T2 census + negatives, T3 files) |
| Snapshots | `data/system/<family>-arm64-2026-12-26/surface/` for debian-13, fedora-45, arch, opensuse-tumbleweed, gentoo, alpine-3.24, nixos-26.11 |
| Date | 2026-12-26 |
| Status | **complete** — 7/7 VMs probed (one VM at a time, stopped after), surface claims written and validated, no blockers |

## 1. Verdict

All **7 remaining VMs ran the probe** and the proof per class is on disk: **357 class records** (51 × 7), **304 classes carry raw capture** (debian 45, fedora 45, arch 44, opensuse 44, gentoo 42, alpine 40, nixos 44), **220 universes measured**, **1,416 of 1,967 class-enumerator pairs succeeded** (0.31 MB on busybox alpine to 8.22 MB on fedora; **26.0 MB / 593,047 rows** total), **662 residue entries** of which **109 are gaps** (the rest are 553 checked-absent entries that are negatives, not gaps) and **844 negative claims**, each anchored to the command that proves it. Of the **18 classes that were zero-captured before this round**, 15 are captured on each systemd family and nixos, **13 on gentoo**, and **11 on alpine** (busybox has no `lsof`/`nft`/`who`/`loginctl`, so the gaps there are tool absences, not omissions — §6). Paired set diffs now cover the OpenRC init universe (`/etc/init.d` vs `rc-update show -v`): on gentoo 57 scripts vs 57 rc entries with **1 unregistered script (`functions.sh`) and 1 rc entry without a script (`user.mds`)**; on alpine 64/63 with the same `functions.sh` delta. **Claims: 4,631 surface claims** (census 459, raw files 3,175, negatives 997; **+3,652 from batch b**), migrator idempotent (re-run adds 0), parity exact, ledger validates (0 schema errors of 1,717,072, 100 % claim_id recompute, 204,657 anchors sha-ok). Batch b also **fixed the catalogue's per-family enumerator mapping for openrc/nixos** (the 2-R64 group-union list was being handed to gentoo/alpine/nixos too) and **added 4 enumerators** for the universes the probe needed (§2). No blockers. Residue: **109 gaps** across the 7 families, 10–19 each — reasons in §5.

## 2. What batch b changed

**Catalogue mapping (the real defect).** `r64_data.py` assigned each class's group-union enumerator list to every family of the group, so gentoo/alpine/nixos were executing the systemd union (`systemctl`, `dpkg -q*`, `update-alternatives`) and were **not** executing the rc-\*/nix enumerators that already existed in `SYSTEM-enumerators.json` (gentoo 318 pairs, none of them `rc-*`). Now:

* `gentoo`, `alpine`, `nixos` get a **family-filtered** list: an enumerator is listed for a family only when its `families` contains it → gentoo 213, alpine 216, nixos 266 pairs.
* The five **systemd-Linux families and macOS keep the 2-R64 group-union list, frozen** in the builder (`BATCHB_KEYS` / `BATCHB_ENUM`): `ubuntu-26.04`'s stored 2-R65a census stays valid (verified: `enumerators_family` for ubuntu/debian/fedora/opensuse/arch/macos is byte-identical to the 2-R64 catalogue). Filtering them means re-probing the 5 systemd VMs (batch c).
* **4 new enumerators** (E-449…E-452) for the universes the probe needs: gentoo installed packages (`/var/db/pkg/*/*`, no tool required), the openrc update channel (`os-release` + apk repositories/portage profile + `eselect news`), the nixos update channel (`nix-channel --list`, `nixos-version`), and the nixos bin registry (`/run/current-system/sw/bin` — NixOS has no `update-alternatives`). Keys added to `packages.installed` (`/var/db/pkg`, `qlist`), `update.channel` (`nix-channel`, `nixos-version`, `eselect news`), `registry.format` (`/run/current-system/sw/bin`), `init.services` (`systemd.services` → the declared nix set). `r64_md.py` now takes the enumerator count from the summary instead of a hard-coded 448; `r64_data.py` imports its own directory (it was importing stale scratch copies of the modules).
* **2-R64 report regenerated** with the derived numbers: 452 enumerators (89 root-gated, 57 conditional), 1,913 enumerator-family pairs (was 1,908).

**Probe (`harvest/vm/surface_probe.py`)**

| change | what it does |
|---|---|
| `UNIVERSE_OPENRC` | 51-class universe table for the openrc group: `ls /etc/init.d` (init.services), `ls /etc/runlevels/*/` (init.config-layers), `who/w/last` (sessions), `apk info` / `/var/db/pkg` (packages), os-release+repos (`update.channel`), `E-451`… ; `None` + attributable text for the classes with no enumerable universe |
| `UNIVERSE_NIXOS` | systemd table + nix universes: `nixos-rebuild list-generations` (image.generations), `nix-env -q`/`nix-store --requisites` closure size (packages.installed), `configuration.nix`+channels (packages.sources), `nix-channel`/`nixos-version` (update.channel), `/run/current-system/sw/bin` (registry.format) |
| `UNIVERSE_FAM` | gentoo vs alpine package overrides (`/var/db/pkg` vs `apk info`; portage repo vs apk repositories) |
| `negatives_for(group)` + `NEG_OPENRC` (21) / `NEG_NIXOS` (18) | group-specific feature checks (rc-status/rc-update/openrc softlevel/`/etc/init.d`/`/etc/runlevels`, `systemd` absent on openrc; `/nix/store`, generations, `nixos-rebuild`, `/run/current-system`, `/etc/nixos/configuration.nix`, `nixos-option`, `update-alternatives` absent on nixos …). `NEG_COMMON` still applies to the 5 systemd families; macOS keeps `NEG_MACOS` |
| `PAIRS_GROUP["openrc"]` + `etc_initd` / `rc_update_show` extractors | the openrc paired diff: `/etc/init.d` scripts (E-025) vs `rc-update show -v` entries (E-022) |
| overrides E-027, E-341, E-046 | instantiate the openrc/nix placeholders: `rc-service <svc> status` loops the first 25 init scripts, `apk info -L <pkg>` loops the first 5 packages, `system-<n>-link` loops the generation links |
| `TIMEOUTS` for nix | `nix eval`/`nix-store`/`nixos-rebuild` 90–240 s |
| `classify()` fix | **rc 127 (or `command not found`) with non-empty output is `ok-partial`, not `tool-absent`** — a compound command whose last tool is missing still captured its output (alpine `virt.machines` 2.8 KB, opensuse `storage.attributes` 103 KB, alpine update.channel 344 B were being thrown away as tool-absent). +6…+12 captures per family |
| `--as-root` (macOS host) | kept — added by the parallel macOS root-gated run, untouched |

## 3. Per-family census (51 classes each)

| family | group | classes | with capture | universes | enums ok/total | captured | rows | residue (gap / checked-absent) | negatives | surface dir |
|---|---|---|---|---|---|---|---|---|---|---|
| debian-13 | systemd | 51 | 45 | 36 | 230 / 318 | 2.18 MB | 62,862 | 105 (19 / 86) | 152 | 2.9 MB |
| fedora-45 | systemd | 51 | 45 | 36 | 249 / 318 | 8.22 MB | 176,520 | 87 (17 / 70) | 127 | 8.9 MB |
| arch | systemd | 51 | 44 | 32 | 224 / 318 | 5.82 MB | 105,907 | 112 (17 / 95) | 168 | 6.6 MB |
| opensuse-tumbleweed | systemd | 51 | 44 | 32 | 227 / 318 | 5.71 MB | 138,191 | 109 (15 / 94) | 165 | 6.5 MB |
| gentoo | openrc | 51 | 42 | 29 | 152 / 213 | 1.21 MB | 35,068 | 73 (10 / 63) | 75 | 1.7 MB |
| alpine-3.24 | openrc | 51 | 40 | 22 | 130 / 216 | 0.31 MB | 8,756 | 96 (13 / 83) | 93 | 0.8 MB |
| nixos-26.11 | nixos | 51 | 44 | 33 | 204 / 266 | 2.57 MB | 65,743 | 80 (18 / 62) | 64 | 3.4 MB |
| **total** | | **357** | **304** | **220** | **1,416 / 1,967** | **26.0 MB** | **593,047** | **662 (109 / 553)** | **844** | **30.8 MB** |

Per-class status after the run: `complete` (no gap residue) 10 debian / 15 fedora / 11 arch / 11 opensuse / 12 gentoo / 10 alpine / 12 nixos; the rest `partial`; the 5 macOS-only classes are `absent-mode` on all seven (checked negatives). Before: 33 partial + 18 zero-captured per family (2-R64).

### 3.1 Universes measured (the numbers worth keeping)

| class | debian | fedora | arch | opensuse | gentoo | alpine | nixos |
|---|---|---|---|---|---|---|---|
| init.services | 286 unit files | 504 | 457 | 347 | **57 init scripts** | **64** | 235 (+**49 declared** services via `nixos-option -r`) |
| init.config-layers | 16 | 22 | 28 | 37 | 41 runlevel links | 31 | 53 |
| kernel.knobs | 1,063 | 1,131 | 1,107 | 1,094 | 1,082 | 1,051 | 1,067 |
| kernel.modules | 1,083 | 2,912 | 3,702 | 556 | 5,666 | 887 | — (`/lib/modules` absent) |
| devices.inventory (udev `P:`) | 239 | 344 | 255 | 335 | 350 | — (no udevadm) | 315 |
| network.listeners | 28 | 33 | 29 | 18 | 15 | 5 | 14 |
| scheduling.jobs | 23 | 18 | — | — | — | — | — |
| registry.declarative | 56 | 78 | 19 | 429 | 43 | 127 | 152 |
| packages.installed | 450 | — | — | — | **358** | **328** | **768 closure** |
| packages.sources | 189 | — | — | — | 17 | 8 | 87 |
| image.generations | — | — | — | — | — | — | **5 rows / 4 generations** |
| registry.format | 339 | 34 | — | — | — | — | **1,093 sw/bin** |
| crypto.trust | 159 | 0 | 0 | 0 | 120 | 0 | 0 |
| diagnostics.capture | — | 19,966 | 14,657 | 10,014 | — | — | 74 |

A `0` or `—` is a **measured** source gap, not silence: `crypto.trust`'s universe source is `/etc/ca-certificates.conf` (debian/gentoo), which rpm/arch/nixos/alpine do not have — their anchors live in `/etc/ssl/certs` / `/etc/pki/ca-trust` (the file lists are captured by E-376); `registry.format`'s `update-alternatives` does not exist on openrc (no listing for `eselect`) or nixos (the sw/bin symlink farm replaces it); nixos has no `/lib/modules` tree (modules come from the booted system closure), so `kernel.modules` has no universe there (the loaded set is captured by `lsmod`/`/proc/modules`).

## 4. Paired set diffs (two enumerators, one set)

| class | pair | debian | fedora | arch | opensuse | gentoo | alpine | nixos |
|---|---|---|---|---|---|---|---|---|
| init.services | unit files vs loaded units | 286/287 → 99∖100 | 504/395 → 243∖134 | 457/321 → 254∖118 | 347/335 → 150∖138 | **57/57 → 1∖1** (scripts vs rc) | **64/63 → 1∖0** | 235/301 → 88∖154 |
| kernel.knobs | `sysctl -aN` vs `/proc/sys` files | 1,044/1,063 → 0∖19 | 1,113/1,131 → 0∖18 | 1,089/1,107 → 0∖18 | 1,076/1,094 → 0∖18 | 1,064/1,082 → 0∖18 | skipped (no `sysctl -N`) | 1,050/1,067 → 0∖17 |
| kernel.modules | lsmod vs `.ko` files | 71/1,083 | 46/2,912 | 46/3,702 | 66/556 | 51/5,666 | 98/887 | skipped (no `/lib/modules`) |
| storage.mounts | findmnt vs mountinfo | 3/29 | 6/33 | 3/29 | 3/27 | 3/21 | skipped (no `findmnt`) | 4/27 |
| storage.block | blkid vs lsblk | 3/4 | 4/5 | 3/4 | 3/4 | skipped (no `blkid`) | skipped | 3/4 |
| identity.accounts | getent passwd vs `/etc/passwd` | 28/28 (0) | 33/33 | 22/22 | 12/12 | 18/18 | 21/21 | 44/44 |
| registry.format | alternatives vs `/var/lib/dpkg/alternatives` | 35/74 | 1/21 | skipped | skipped | skipped | skipped | skipped |

`a∖b` = available but never loaded (`init.services`: static/template/never-started units; debian 99, fedora 243, arch 254, opensuse 150; on openrc `functions.sh` is a library, not a service; on nixos 88 unit files are never loaded), `b∖a` = runtime objects without a unit file (device/scope instances, generated; fedora 134, nixos 154 — nixos's own `nixos-option -r` declared set is 49 services). `kernel.knobs` again shows the 17–19 `/proc/sys` files `sysctl` does not name in every family.

## 5. Residue by family with reasons

| reason | debian | fedora | arch | opensuse | gentoo | alpine | nixos |
|---|---|---|---|---|---|---|---|
| **gap reasons** | | | | | | | |
| `partial-permission` | 9 | 7 | 8 | 6 | 4 | 4 | 7 |
| `skipped-placeholder` | 3 | 3 | 3 | 3 | 0 | 0 | 2 |
| `skipped-observable` (behavior.dynamic, §4.4) | 2 | 2 | 2 | 2 | 2 | 2 | 2 |
| `skipped-derived` (lynis/oscap/systemd-analyze -H) | 2 | 2 | 2 | 2 | 1 | 1 | 2 |
| `skipped-mutating` (sos report) | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| `skipped-denylist` (lynis --check-all) | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| `error` | 1 | 1 | 0 | 0 | 0 | 3 | 3 |
| `no-enumerators-in-catalogue` | 0 | 0 | 0 | 0 | 1 | 1 | 0 |
| **checked-absent (negatives, not gaps)** | | | | | | | |
| `tool-absent` | 46 | 33 | 58 | 49 | 33 | 51 | 25 |
| `absent-file` | 32 | 26 | 27 | 33 | 23 | 27 | 26 |
| `empty` (checked, empty set) | 8 | 11 | 10 | 12 | 7 | 5 | 11 |
| **residue total** | 105 | 87 | 112 | 109 | 73 | 96 | 80 |

What the gap entries are:

* **`partial-permission`** — captured but one path in the command is root-only: `/boot/efi` (debian/fedora/arch/opensuse), `/var/log/private`, `/etc/polkit-1/rules.d`, `/sys/module/*/parameters/*`, `/etc/netplan/50-cloud-init.yaml`; on gentoo `/etc/default/passwd` absent, `/var/log/sandbox`; on nixos `/etc/pki/tls`, `/var/log/private`.
* **`skipped-placeholder`** — the systemd families still carry the 3 cross-family placeholders (`nix eval …<host>…` E-044, `rpm -qc <pkg>` E-336, `pacman -Qi <pkg>` E-340) because their mapping is frozen to 2-R64 (§2); nixos has 2 (`E-044` twice). E-027/E-341/E-046 are now instantiated (overrides) and no longer placeholder on openrc/nixos.
* **`error`** — debian/fedora `systemd-analyze transient-settings service` (E-015) and `crontab -l -u root` (E-251); alpine 3 = busybox gaps (`sysctl -aN`, `dmesg -H`, `ps -eo …`); nixos 3 = `crontab -l -u root` (E-251) and `nix-instantiate` evaluation of `systemd.services` (E-045 → `error: stack overflow; max-call-depth exceeded`; the declared set is captured by `nixos-option -r` instead, E-043, 267 KB / 4,332 lines).
* **`no-enumerators-in-catalogue`** — `image.generations` on gentoo and alpine: both are non-transactional (no generations), mode `attributable`; the catalogue has no enumerator for them and N-085/N-086 check ostree/snapper absent — the one class where the probe has nothing to run.
* **checked-absent** — `tool-absent` is dominated by the other families' tools in the frozen systemd list (dpkg/rpm/pacman/nix on the wrong family, `rc-*` on systemd, `sos`, `lynis`, `auditctl`, `docker`, `podman`, `lvs`), and on alpine by busybox (no `lsof`, `nft`, `findmnt`, `blkid`, `who`, `loginctl`, `timedatectl`, `getfacl`, `lsattr`, `ip`); on gentoo by the OpenRC base (no `loginctl`, `timedatectl`, `pkaction`, `apparmor`, `nft`, `findmnt` present but `blkid` absent).

## 6. The 18 previously-uncovered classes, per family

`enumerators_ok / total · rows [· universe]`

| class | debian-13 | fedora-45 | arch | opensuse | gentoo | alpine-3.24 | nixos-26.11 |
|---|---|---|---|---|---|---|---|
| `storage.attributes` | 1/2 · 510 | 2/2 · 13,577 | 2/2 · 13,137 | 2/2 · 7,286 | 2/2 · 2,848 | 1/2 · 230 | 2/2 · 2,151 |
| `identity.privilege` | 3/3 · 1,011 · u92 | 3/3 · 1,779 · u165 | 2/3 · 54 | 2/3 · 27 | 2/3 · 16 | 1/3 · 10 | 1/3 · 2 |
| `policy.mac` | 4/6 · 214 · u105 | 4/6 · 472 | 2/6 · 2 | 4/6 · 469 | 3/6 · 3 | 2/6 · 2 | 2/6 · 2 |
| `policy.firewall` | 4/5 · 53 · u13 | 3/5 · 24 · u1 | 4/5 · 63 · u13 | 3/5 · 38 · u1 | 1/3 · 19 | **0/3 · 0** | 2/4 · 107 |
| `policy.audit-integrity` | 5/10 · 7 | 6/10 · 23 · u3 | 5/10 · 3,617 · u2 | 6/10 · 36 · u3 | 1/4 · 1 | 3/6 · 334 | 1/4 · 1 |
| `runtime.limits` | 7/7 · 966 · u98 | 7/7 · 1,036 · u94 | 7/7 · 934 · u94 | 6/7 · 272 · u34 | 7/7 · 340 · u34 | 6/7 · 793 · u92 | 6/7 · 268 · u34 |
| `runtime.sessions` | 3/3 · 108 · u72 | 3/3 · 122 · u84 | 3/3 · 105 · u67 | 3/3 · 101 · u62 | 1/1 · 45 · u44 | **0/1 · 0** | 3/3 · 102 · u64 |
| `registry.declarative` | 3/3 · 357 · u56 | 3/3 · 408 · u78 | 3/3 · 330 · u19 | 3/3 · 775 · u429 | 1/1 · 47 · u43 | 1/1 · 151 · u127 | 3/3 · 487 · u152 |
| `registry.subsystems` | 2/6 · 4 | 3/6 · 103 · u2 | 2/6 · 4 | 2/6 · 95 | 1/6 · 0 | 1/6 · 0 | 2/6 · 4 |
| `image.generations` | 2/5 · 3 | 3/5 · 4 | 3/5 · 4 | 2/5 · 3 | 0/0 · 0 | 0/0 · 0 | **5/5 · 190 · u5** |
| `update.channel` | 1/3 · 12 · u12 | 2/3 · 51 · u23 | 1/3 · 13 · u13 | 2/3 · 28 · u18 | 1/1 · 22 · u22 | 1/1 · 9 | 1/1 · 1 · u1 |
| `cloud.provisioning` | 4/4 · 260 · u105 | 4/4 · 243 · u94 | 4/4 · 232 · u89 | 4/4 · 232 · u90 | 2/3 · 4 | 3/3 · 228 · u96 | 4/4 · 137 · u47 |
| `crypto.trust` | 9/11 · 400 · u159 | 8/11 · 124 · u0 | 8/11 · 460 · u0 | 8/11 · 445 · u0 | 8/9 · 274 · u120 | 6/9 · 35 · u0 | 8/10 · 69 · u0 |
| `virt.containers` | 3/9 · 161 · u32 | 5/9 · 359 · u32 | 5/9 · 166 · u32 | 3/9 · 162 · u32 | 2/6 · 129 | 1/6 · 1 | 5/9 · 166 · u32 |
| `macos.ioreg-profile` | — absent-mode (negative) | — | — | — | — | — | — |
| `macos.mdm` | — absent-mode (negative) | — | — | — | — | — | — |
| `policy.posture` | 2/5 · 30 | 1/5 · 49 | 1/5 · 34 | 1/5 · 29 | 0/2 · 0 | 0/2 · 0 | 1/4 · 25 |
| `behavior.dynamic` | 0/2 (deferred, §4.4) | 0/2 | 0/2 | 0/2 | 0/2 | 0/2 | 0/2 |

Captured of 18: debian 15, fedora 15, arch 15, opensuse 15, gentoo 13, alpine 11, nixos 15. The three Linux-only zero rows behave as predicted: `image.generations` is nixos-only (5 generations, 190 rows), `policy.firewall` on alpine has no nft/iptables (0/3 → 3 negatives), `runtime.sessions` on alpine has no `who`/`loginctl` (0/1 → negative). `policy.posture` is derived (only `systemd-analyze security` runs; 30–49 rows on the systemd families, none on openrc where systemd-analyze is absent).

## 7. Negatives

844 negative claims across the 7 families (each an anchored check with its command):

| family | feature checks (present / absent) | tool-absent | file-absent | checked-empty | total negatives |
|---|---|---|---|---|---|
| debian-13 | 106 (40 / 66) | 46 | 32 | 8 | 152 |
| fedora-45 | 106 (49 / 57) | 33 | 26 | 11 | 127 |
| arch | 106 (33 / 73) | 58 | 27 | 10 | 168 |
| opensuse-tumbleweed | 106 (35 / 71) | 49 | 33 | 12 | 165 |
| gentoo | 21 (9 / 12) | 33 | 23 | 7 | 75 |
| alpine-3.24 | 21 (11 / 10) | 51 | 27 | 5 | 93 |
| nixos-26.11 | 18 (16 / 2) | 25 | 26 | 11 | 64 |

The 21 openrc checks (`N-301…N-321`) give the group's shape: gentoo — rc-status, rc-update, openrc softlevel, `/etc/init.d`, `/etc/runlevels`, `/etc/conf.d`, emerge, `/var/db/pkg`, eselect present; `systemd`/`loginctl`/`systemd-detect-virt`/`coredumpctl`/`update-alternatives`/`apk`/`/etc/periodic` absent. Alpine — rc-\*, init.d, runlevels, `/etc/apk/repositories`, `/etc/periodic` present; emerge, `/var/db/pkg`, eselect, systemd absent. The 18 nixos checks (`N-401…N-418`) confirm the declared-system surface: `/nix/store`, `nix-store`, `nix-env`, `nixos-rebuild`, `nix-channel`, `/run/current-system`, `/run/current-system/sw/bin`, `/etc/nixos/configuration.nix`, systemd all present; `update-alternatives` **absent**; `/etc/nixos/flake.lock` absent (channel-based system), `/boot/loader/loader.conf` present (systemd-boot). On the systemd families the feature checks separate them sharply: SELinux is present on fedora + opensuse (`N-001`), AppArmor on debian (`N-002`/`N-004`); `auditctl` on fedora + arch only (`N-005`); `update-alternatives` on debian + fedora only (`N-094`); `rsyslogd` only on fedora (`N-119`); `chronyd` on fedora + opensuse (`N-123`); `efivars` on all four (`N-010`) and no TPM device (`N-011`) and no battery (`N-070`) anywhere; `ufw`/`firewalld` absent everywhere (the nft/iptables binaries are present, the ruleset is 1 row on fedora/openSUSE, 13 on debian/arch).

## 8. Claims

`claims/migrate_surface.py` (source `surface`, release `2026-12-26`, T2 census/negatives, T3 files; licence `host-observation (T2/T3 system surface probe; factual state, NOASSERTION)`). The migrator reads **every** snapshot with a `surface/` dir, so batch b was one run:

| claim | subject | tier | a (ubuntu+macos) | b (7 VMs) | total |
|---|---|---|---|---|---|
| census record per class | `system:<family>:class/<class>` | T2 | 102 | 357 | 459 |
| raw enumerator capture | `system:<family>:surface/<class>/<E-id>` | T3 | 724 | 2,451 | 3,175 |
| negative (checked absent) | `system:<family>:absent/<class>/<id>` | T2 | 153 | 844 | 997 |
| **surface claims** | | | **979** | **+3,652** | **4,631** |

Per snapshot (census / files / negatives): debian-13 51/424/152 · fedora-45 51/424/127 · arch 51/424/168 · opensuse 51/424/165 · gentoo 51/234/75 · alpine-3.24 51/237/93 · nixos-26.11 51/284/64 (+ ubuntu 51/424/137 and macos 51/300/16 unchanged).

Verified: migrator re-run → **added 0, duplicates 4,631** (idempotent); `claims/parity.py --stores surface` → census 459/459, files 3,175/3,175, negatives 997/997, **mismatch 0, counts_ok true**; `claims/cli.py validate` → 1,717,072 claims, **0 schema errors, 0 claim_id mismatches, 204,657 anchors sha-ok (0 missing / 0 bad), 0 licence gaps, 0 orphan option claims**; `cli.py stats` → surface 4,631 (T2 4,666 incl. pre-existing + T3 18,839), ledger 1,717,072 claims on 140,286 subjects (was 1,713,420 / 135,655).

## 9. Verification

* **Sample re-read** (`SURFACE-run.json.verify_sample`): 16 files per systemd/nixos family and 15 per openrc family re-read from disk — byte count and line count equal the meta record, sha256 recorded: **16/16** (debian, fedora, arch, opensuse, nixos) and **15/15** (gentoo, alpine). All families: 0 files truncated.
* **Sizes**: 30.8 MB of surface dirs, 26.0 MB captured. Largest single captures: fedora `coredumpctl list` 2.6 MB (`diagnostics.capture`, 19966 rows — VM coredump history), `systemd-analyze dump` 1.1–1.9 MB, `file --version`/magic 1.9 MB on fedora/openSUSE, nixos `nixos-option -r systemd.services` 267 KB. Nothing hit the 8 MB cap.
* **Nothing installed**: missing tools are negatives (`tool-absent`), not installs. 7 VMs run one at a time, each stopped after its probe (`limactl stop -f`).
* **Redaction**: E-138 hash-only (unchanged), no private-key block surfaced; `redacted` counters 0 for this batch (no secret-like lines matched on these families' outputs).

## 10. Limitations and incidents

1. **Alpine's VM was dead on arrival (the documented 2-R57 §7 open item, reproduced).** `limactl start` booted but never became SSH-reachable (hostagent "Waiting for port to become available on 192.168.5.15:22" for 10 min, then `kex_exchange_identification: read: Connection reset by peer`): the busybox multicall sweep had left the guest without networking/sshd. The instance was **deleted and recreated from the same cached pin** (`harvest/vm/create.sh alpine-3.24` + `harvest/vm/provision.sh alpine-3.24`: 4 s, 211 → 594 programs, 3,088 man pages — identical to 2-R57), and the probe ran on that fresh instance. Its frame is the 2-R57 baseline frame, not the 2-R61c dev frame; on a rolling v3.24 the apk index is current (`v3.24.4-418-gfadb9acd04e`), so package versions may have rolled since the snapshot date. The probe's data goes to `data/system/alpine-3.24-arm64-2026-12-26/surface/` only; no other alpine snapshot was touched.
2. **Gentoo restarts need the cidata boot hook (2-R61c §5.2).** `limactl start codex-gentoo` boots but waits forever at "User session to be ready for SSH"; the guest was reached over `~/.lima/codex-gentoo/ssh.config`, `boot.sh` was run from a writable copy of the cidata ISO with `LIMA_CIDATA_MNT` set, `/run/lima-ssh-ready` appeared and the hostagent finished. The probe then ran normally (14 s).
3. **NixOS `nix-instantiate` evaluation (E-045) fails** with `error: stack overflow; max-call-depth exceeded` after the 240 s budget; the declared service set is captured by `nixos-option -r systemd.services` (E-043, 49 top-level services, 4,332 lines) instead. `E-044`/`E-349`'s flake form keeps an `<host>` placeholder (2 placeholder entries on nixos).
4. **NixOS has no `/lib/modules/<release>`** (`find` returns nothing) and no `blkid` in the openrc families, so `kernel.modules` (nixos) and `storage.block` (gentoo/alpine) have no measured universe; the loaded module set is still captured.
5. **`crypto.trust` universe 0** on fedora/opensuse/arch/nixos/alpine — `/etc/ca-certificates.conf` does not exist there (measured, §3.1); the anchor universe needs a per-family source (an `ls /etc/ssl/certs | wc -l` or `p11-kit trust` form) in a later catalogue pass.
6. **The five systemd families still use the 2-R64 group-union mapping**, so their residue keeps the other families' tools (`rc-service`, `apk`, `rpm`, `pacman`, `nix` placeholders). Filtering them (as done here for gentoo/alpine/nixos) needs a re-probe of the 5 systemd VMs and a re-migration of ubuntu's census claims — batch c.
7. **`classify()` fix**: rc 127 (or `command not found`) with output is now `ok-partial`. Re-running the 7 families after the fix added 6–12 captures each (debian 224 → 230 ok, gentoo 141 → 152, alpine 118 → 130, nixos 202 → 204); ubuntu/macos stores were left on the old classification (they are unchanged).
8. **Pipes still mask exit codes** for a few enumerators (`lsinitramfs … | head`, `apk info | head`); classified `ok`/`empty` from the output, as in batch a.

## 11. Files

| file | role |
|---|---|
| `docs/2-research/data/program-surface/SYSTEM-src/r64_data.py` | family-filtered enumerator mapping for gentoo/alpine/nixos, frozen 2-R65a mapping for the rest, own-directory import |
| `docs/2-research/data/program-surface/SYSTEM-src/r64_classes.py`, `r64_enum_d.py` | 4 new enumerators (E-449…E-452) and the keys that attach them (`/var/db/pkg`, `qlist`, `nix-channel`, `nixos-version`, `eselect news`, `/run/current-system/sw/bin`, `systemd.services`) |
| `docs/2-research/data/program-surface/SYSTEM-src/r64_md.py` | enumerator count from the summary (no hard-coded 448) |
| `docs/2-research/data/program-surface/SYSTEM-{catalogue,enumerators}.json`, `2-R64-system-spectrum-taxonomy.md` | regenerated (452 enumerators, 1,913 pairs; ubuntu/debian/fedora/opensuse/arch/macos lists unchanged) |
| `harvest/vm/surface_probe.py` | `UNIVERSE_OPENRC` / `UNIVERSE_NIXOS` / `UNIVERSE_FAM`, `PAIRS_GROUP` + `etc_initd` / `rc_update_show`, `NEG_OPENRC` / `NEG_NIXOS` + `negatives_for()`, E-027/E-341/E-046 overrides, nix timeouts, `classify()` fix (and the parallel `--as-root` macOS change, untouched) |
| `data/system/{debian-13,fedora-45,arch,opensuse-tumbleweed,gentoo,alpine-3.24,nixos-26.11}-arm64-2026-12-26/surface/` | 51 classes + `_negatives` + `SURFACE-{census,diff,negatives,run}.json` (30.8 MB, git-ignored) |
| `data/claims/surface/2026-12-26.jsonl` | 4,631 claims (git-ignored) |
| `docs/2-research/data/program-surface/SURFACE-2R65b.json` | committed compact summary of all 9 families (`harvest/vm/surface_report_data.py --tag 2R65b`, 300 KB) |
