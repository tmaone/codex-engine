# 2-R61a — The development landscape reproduced from the VMs: ubuntu-26.04 + debian-13 (batch 1 of 3)

| Field | Value |
|---|---|
| **Item** | Task 2-R61a — the last container-derived layer, batch 1: rebuild the 2-R48 development landscape for **ubuntu-26.04** and **debian-13** inside their native Lima VMs (dev-frame provision, capture, docs parse, cards, verification vs the container dev snapshots) |
| **Status** | **complete** — 2 VM dev snapshots `data/development/{ubuntu-26.04,debian-13}-arm64-2026-12-26` (`source: vm`); verify **PASS** both (0 undocumented program losses, 0 doc-page losses, frames aligned); docs parse **80,581 records / 0 errors**; cards **9,902 valid / 0 invalid**; the two container dev snapshots + their container card dirs trashed; VMs trimmed (fstrim) and stopped |
| **Basis** | protocol `32` §4–§6 (VM pipeline), protocol `22` §6 (snapshot layout), protocol `27` §4 (doc records), protocol `23` (cards); reports `2-R48` (container dev landscape), `2-R52`/`2-R54` (ubuntu/debian VM baseline), `2-R60` (cutover, `harvest/snapselect.py`), `2-R62` (VM package landscape pattern) |
| **Host** | macOS 27.3.1 arm64; VMs `codex-ubuntu-26.04`, `codex-debian-13` (Lima vz, 4 GiB); dev frame installed on top of the already-provisioned baseline VM (protocol-32 provision) |
| **Artifacts** | `docs/2-research/data/program-surface/DEV-2R61a.json` (round record: frames, added packages, verify tables, inventory/parse/cards slices), `DEV-verify-2R61a.json`, `DEV-inventory.json` / `DEV-frame.json` / `DEV-parse.json` / `DEV-cards.json` refreshed; `data/vm/devprov-{ubuntu-26.04,debian-13}.json`, `data/vm/verify-dev-{ubuntu-26.04,debian-13}.json`, `data/vm/trim-{ubuntu-26.04,debian-13}.json` |
| **Code** | `harvest/vm/devframes.json` (new, generic dev frames), `harvest/vm/in_vm_provision_dev.sh` (new, idempotent in-VM dev provision), `harvest/vm/provision_dev.sh` (new), `harvest/vm/capture_dev.sh` (new), `harvest/vm/verify_dev.py` (new); patched `harvest/organize_dev.py` (VM branch: `source: vm`, pin, added packages, section-count docs), `harvest/dev_inventory.py` (`--round`, source fields) |

---

## 1. Verdict

**1. The development landscape for ubuntu-26.04 and debian-13 is now VM-sourced and both snapshots verify against the 2-R48 container dev snapshots with zero losses.** `data/development/ubuntu-26.04-arm64-2026-12-26` has **1,876 programs / 7,727 man pages** (container dev: 895 / 6,279) and `data/development/debian-13-arm64-2026-12-26` has **1,074 / 5,175** (container: 874 / 4,940). Program names lost vs the container dev snapshot: **ubuntu 4, debian 1 — all documented container image-build artifacts** (`initctl`, `man.REAL`, `pebble`, `policy-rc.d`; `policy-rc.d` on Debian), already in `harvest/vm/removals.json`; **0 undocumented losses, 0 doc pages lost**. Frames align exactly: `matched_with`, `docs_packages` and every resolved **dev package version** equal the 2-R48 frames (ubuntu 22/22 identical, debian 21 identical + `manpages-posix(-dev)` absent on both).

**2. The dev frame is the 2-R48 frame, installed by a generic in-VM dev provisioner.** `harvest/vm/devframes.json` carries the exact 2-R48 frame per family (taken from the dev snapshots' `_snapshot.json` frame + `harvest/prep-dev-*.sh`); `in_vm_provision_dev.sh` installs it on top of the baseline provision, logs every apt command/rc (`devprov.log`, `apt_commands.tsv`, `apt_rc.tsv`), records as-shipped vs added, and is idempotent (host/remote `devprov_finished` marker). Ubuntu added **53 packages** (685 → 738: build-essential/gcc-15/g++-15, cmake, pkg-config, python3-dev/pip, gdb, …); Debian added **79** (371 → 450: build-essential/gcc-14, git, cmake, pkg-config, python3-dev/pip, gdb, strace, …). Because the baseline VM already carries `git`, `libc6-dev`, `manpages-dev`, `manpages-posix(-dev)` (Ubuntu) from the baseline frame/doc packages, the dev frame adds **99 frame-installed programs on Ubuntu (container: 364)** and **141 on Debian (container: 498)**; doc tooling is 41 both.

**3. A VM dev snapshot is a superset because the VM is a real server image, not just the dev frame.** The extra programs are the baseline VM's own system (lxc/lvm/qemu-utils on Ubuntu, cloud-init/udevadm on Debian), not removed by the dev frame; help/completions/doc-dirs grow accordingly (Ubuntu help 1,827 programs / 18,270 forms vs 857 / 8,570; completions 386 vs 211; Debian 1,027 / 10,270 vs 833 / 8,330; completions 300 vs 266). Subcommands are covered with the 2-R48 contract (git `--list-cmds` seed, 4 forms, depth 1/2): Ubuntu **5,144 records** (1,212 depth-1 / 74 depth-2 nodes, git 167) vs 2,648; Debian **1,596** (391 / 8, git 163) vs 1,364.

**4. The canonical dev stores are rebuilt/refreshed with `snapselect` and contain no container data for the two families.** `probes/docs/parse.py --dev` re-parsed all 8 families (36 s, 7 workers): **80,581 doc records, 0 errors** (+1,683: ubuntu 7,727, debian 5,175), levels program 9,190 / system 11,168 / development 60,223; mandoc 400/400. `cards/build_cards.py --include-dev` rebuilt the 8-family cross-family index and built the two VM dev snapshots with `--reuse-index`: **ubuntu 1,876 cards / 52,869 options / G8 desc 681**, **debian 1,074 cards / 24,459 options / G8 desc 448**; merged store **9,902 cards, 9,902 valid, 0 invalid, 199,395 options**. `DEV-inventory.json`/`DEV-frame.json` were regenerated over the single-snapshot-per-family dev root (9,902 programs). The container snapshots `data/development/{ubuntu-26.04,debian-13}-arm64-2026-12-25` and their `data/cards-development/*-2026-12-25` dirs were moved with `/usr/bin/trash -v`.

**5. Trim and stop:** `fstrim -av` ran in both VMs (ubuntu: `/` 719.7 MiB + `/boot` 689.1 MiB + EFI 91 MiB discarded; debian: `/` 881.5 MiB + EFI 117.3 MiB); the sparse disk files reclaim little (ubuntu 5,419 → 5,420 MiB, debian 2,046 → 2,045 MiB — discard only, no compaction) and both VMs are **Stopped**. Disk free 93 GiB (was 98).

**6. One incident, fixed and recorded:** re-running the Debian `tasksel standard` task from the dev provision pulled `openssh-common` from trixie-backports (`1:10.6p2-1~bpo13+1`) and **removed openssh-server/client**; `ssh` stayed reachable only through Lima's ControlMaster. Fix: `tasks` removed from the debian-13 dev frame (the baseline protocol-32 provision already installed `@standard`), `openssh-server`/`sftp-server`/`ssh-import-id` reinstalled from trixie main (`1:10.0p1-7+deb13u4`, `ssh` active), and the pre-dev state of the Debian devprov record restored from the baseline VM snapshot + provision record (see §5). Lessons for batches b/c: never re-run a baseline task from a dev frame, and verify sshd after any apt step before stopping.

---

## 2. Frames (verbatim from 2-R48)

| field | ubuntu-26.04 | debian-13 |
|---|---|---|
| frame (`matched_with`) | ubuntu-standard build-essential git cmake pkg-config python3-dev python3-pip gdb strace | standard-task build-essential git cmake pkg-config python3-dev python3-pip gdb strace |
| docs packages | man-db manpages manpages-dev manpages-posix manpages-posix-dev info bash-completion groff | man-db manpages manpages-dev info bash-completion groff |
| installed in VM (`install`) | ubuntu-standard build-essential git cmake pkg-config python3-dev python3-pip gdb strace (+ doc packages) | build-essential git cmake pkg-config python3-dev python3-pip gdb strace (+ doc packages); task standard = baseline parity (not re-run) |
| packages installed before → after | 685 → 738 (**+53**) | 371 → 450 (**+79**) |
| resolved versions (dev_packages) | 22/22 identical to 2-R48 | 21 identical + manpages-posix(-dev) absent (same as 2-R48) |
| doc packages absent from repo | none | manpages-posix, manpages-posix-dev |
| reference | `harvest/prep-dev-ubuntu.sh` | `harvest/prep-dev-debian.sh` |

`harvest/vm/devframes.json` also records the six planned frames (fedora-45, arch, opensuse-tumbleweed, gentoo, nixos-26.11) with their 2-R48 `matched_with`/`docs_packages`/`notes` for batches 2-R61b/c; `in_vm_provision_dev.sh` currently implements the `dpkg` owner only.

---

## 3. VM vs container (2-R48), per family

| metric | ubuntu VM dev | ubuntu container dev | debian VM dev | debian container dev |
|---|---|---|---|---|
| snapshot | `ubuntu-26.04-arm64-2026-12-26` | `ubuntu-26.04-arm64-2026-12-25` | `debian-13-arm64-2026-12-26` | `debian-13-arm64-2026-12-25` |
| source | **vm** (`codex-ubuntu-26.04`) | container | **vm** (`codex-debian-13`) | container |
| programs | **1,876** | 895 | **1,074** | 874 |
| programs new / lost | +985 / 4 documented, **0 undocumented** | — | +201 / 1 documented, **0 undocumented** | — |
| frame-installed programs | 99 | 364 | 141 | 498 |
| doc-tooling programs | 41 | 40 | 41 | 41 |
| man pages (section dirs) | **7,727** | 6,279 | **5,175** | 4,940 |
| man pages new / lost | +1,448 / **0** | — | +235 / **0** | — |
| man2 / man3 | 861 / 3,038 | 860 / 2,821 | 712 / 1,930 | 712 / 1,930 |
| man1 / man8 | 1,567 / 1,205 | 1,279 / 356 | 981 / 633 | 894 / 521 |
| doc files (sections) as shipped → after | 7,487 → 7,727 | 0 → 6,279 | 4,743 → 5,175 | 828 → 4,940 |
| programs with help / help forms | 1,827 / 18,270 | 857 / 8,570 | 1,027 / 10,270 | 833 / 8,330 |
| with completions / completion files | 386 / 408 | 211 / 221 | 300 / 321 | 266 / 285 |
| programs with doc dir | 1,752 | 777 | 947 | 753 |
| subcommand records | **5,144** | 2,648 | **1,596** | 1,364 |
| subcommand nodes depth1 / depth2 | 1,212 / 74 | 2,822 / 174 (all 8 fam.) | 391 / 8 | — |
| git subcommand nodes | 167 | 167 | 163 | 163 |
| doc levels (program/system/development) | 1,568 / 2,259 / 3,900 | — | 982 / 1,551 / 2,642 | — |
| doc options / pages with options | 54,991 / 2,098 | — | 20,712 / 1,155 | — |
| cards / options / G8 desc | 1,876 / 52,869 / 681 | 895 / 38,082 / 363 | 1,074 / 24,459 / 448 | 874 / 20,455 / 378 |
| env / config records | 805 / 463 | — | 781 / 398 | — |

Documented removals (from `harvest/vm/removals.json`): ubuntu `initctl`, `man.REAL`, `pebble`, `policy-rc.d`; debian `policy-rc.d` — container image-build artefacts that the real VM does not carry (same list the baseline VM verify uses).

### Store totals after the two replacements

| store | 2-R48 | 2-R61a (ubuntu+debian VM) |
|---|---|---|
| dev programs (`data/development`, 8 snapshots) | 8,721 | **9,902** (+1,181) |
| dev doc records (`data/docs-development`) | 78,898 | **80,581** (+1,683), 0 errors |
| doc levels program / system / development | 8,815 / 10,078 / 60,004 | **9,190 / 11,168 / 60,223** |
| dev cards (`data/cards-development`) | 8,721 valid | **9,902 valid, 0 invalid** |
| card options | 180,604 | **199,395** |
| card cross-links in doc records | 6,347 | **7,393** |

---

## 4. What the VM adds (and where it differs)

- **Real system surface on top of the same dev frame:** VM baseline + dev frame is a superset of container base + dev frame (+985 Ubuntu programs, +201 Debian; man8 1,205 vs 356 on Ubuntu because the VM's system tools ship man8 pages its container image stripped). Nothing in the dev frame is missing.
- **The frame's own additions are smaller in the VM** because the baseline VM provision already installed part of what the container dev frame had to add (`git`, `strace`, `libc6-dev`, `manpages-dev`, `manpages-posix`, `manpages-posix-dev` on Ubuntu; `manpages-dev` on Debian): frame-installed flags 99/141 vs 364/498. Ubuntu's added package set is 53 packages (build-essential toolchain, cmake, gdb, pkg-config, python3-dev/pip); Debian 79.
- **Docs:** all 2-R48 man sections are present or larger; man2/man3 unchanged on both (Ubuntu man2 861 vs 860 = +1 from a package page), Debian man2/man3 identical; doc-owning packages are installed with docs enabled (`/etc/dpkg/dpkg.cfg.d/excludes` absent; the baseline VM provision had already reinstalled the base packages' docs).
- **Subcommands:** the dev capture seeds git with `git --list-cmds=builtins,main,others` and probes depth 1/2 with 4 forms (`harvest/probe_subcommands.sh`, `organize_subcommands.py`); Ubuntu inherits busybox/coreutils/lxc subcommand trees from the VM baseline (5,144 records), Debian git+loginctl+resolvectl+cloud-init+pip (1,596).

---

## 5. Verification and discrepancies

`harvest/vm/verify_dev.py <canonical>` (`data/vm/verify-dev-<canonical>.json`, `DEV-verify-2R61a.json`):

| check | ubuntu-26.04 | debian-13 |
|---|---|---|
| non_empty (`source=vm`, `development=true`, frame kind, programs>0, docs>0) | PASS | PASS |
| superset_programs (0 undocumented lost) | PASS — 1,876 vs 895, lost 4 documented, new 985 | PASS — 1,074 vs 874, lost 1 documented, new 201 |
| superset_docs (0 lost) | PASS — 7,727 vs 6,279, +1,448 | PASS — 5,175 vs 4,940, +235 |
| frame_aligned (matched_with, docs_packages, devframes.json, versions, absent parity) | PASS — 9/8 lists equal, 22 same, 0 changed | PASS — 9/6 lists equal, 21 same, 0 changed, posix absent both |
| as_shipped_added (added packages, frame/doc-tooling flags, docs diff) | PASS — 53 pkgs, 99 frame-installed, 41 doc tooling | PASS — 79 pkgs, 141, 41 |
| structural (dirs ↔ jsonl, meta drift, man files, help forms) | PASS — 1,876 dirs/jsonl, 0 drift, 0 missing/zero man | PASS — 1,074 / 0 / 0 |
| help/completions/subcommands (recorded) | PASS — help 1,827≥857, completions 386≥211, 5,144 records | PASS — 1,027≥833, 300≥266, 1,596 records |

Recorded discrepancies: only the documented removals above, plus deliberate metric semantics: `docs_files.as_shipped` on VM snapshots is the sum of the man-section counts from `docs_before.tsv` (the raw `find /usr/share/man -type f` count including locale trees is kept as `as_shipped_all_man_files`: Ubuntu 8,651, Debian 3,788).

Incident record (Debian): the first dev provision ran `tasksel --task-packages standard`; on 2026-12-26 trixie-backports' `openssh-common 1:10.6p2-1~bpo13+1` conflicted with and removed `openssh-server/client/sftp-server` (`/var/log/apt/history.log`). Fixed by removing the task from `harvest/vm/devframes.json` (baseline already has `@standard`), reinstalling the three packages from trixie main, and restoring the pre-dev package/program/docs baseline of the devprov record from `data/programs/debian-13-arm64-2026-12-26` + `data/vm/prov/debian-13` (note in `data/vm/devprov-debian-13.json` → `pre_dev_state_source`, `ssh_restore_note`); `ssh` active, verify PASS. `in_vm_provision_dev.sh` still supports `@task` entries for the rpm batches.

Harness changes: `harvest/vm/{provision_dev,capture_dev}.sh` fall back to a piped `limactl shell` stream when `limactl copy/scp` fails ("Connection closed" on a restarted VM whose ssh.config is stale), sha-verified binary-safe; `provision_dev.sh` is host-idempotent (skips a completed host/remote provision); `organize_dev.py` gained the VM branch; `dev_inventory.py` accepts `--round` and writes `source`/`vm`/`added_packages_count`; `capture_dev.sh` copies the pre-dev census (`programs_before.tsv`) and dev-frame meta from `data/vm/devprov/<canonical>/out`.

---

## 6. Trim

| family | fstrim (guest) | instance dir (MiB) | disk file (MiB) | state |
|---|---|---|---|---|
| ubuntu-26.04 | `/` 719.7 MiB, `/boot` 689.1 MiB, `/boot/efi` 91 MiB trimmed | 5,419 → 5,420 (−1) | 5,399 → 5,400 | Stopped |
| debian-13 | `/` 881.5 MiB, `/boot/efi` 117.3 MiB trimmed | 2,046 → 2,045 (+1) | 2,026 → 2,025 | Stopped |

`data/vm/trim-<family>.json` + `docs/.../VM-trim.json` updated (`passes` appended). The Lima sparse disks shrink little on trim alone (discard of free extents; no compaction); disk free 98 → 93 GiB (new dev snapshots 2.3 GB, cards +0.84 GB, docs +0.05 GB, VM disk growth).

---

## 7. Limits and blockers

- **Batches 2-R61b/c (fedora-45, arch, openSUSE, gentoo, nixos-26.11) are still container-derived** (`data/development/*-2026-12-25`, `data/cards-development/*-2026-12-25`, `data/docs-development/{fedora,arch,opensuse,gentoo,nixos}`) and were kept as instructed. `harvest/vm/devframes.json` already holds their frames; `in_vm_provision_dev.sh` needs one owner branch per family (rpm/pacman/emerge/nix) mirroring `in_vm_provision.sh` — the containers' `prep-dev-*.sh` doc-suppression/reinstall specifics apply (Fedora tsflags=nodocs + kernel exclusion, openSUSE excludedocs override, Gentoo USE=-systemd binhost + ACCEPT_LICENSE, NixOS configuration.nix profile).
- **Debian devprep record reconstruction:** the first-run pre-dev OUT was lost by an idempotency bug in the host script (now fixed); the restored pre-dev state is the baseline VM snapshot's exact package/program/docs state (371 packages, 1,868 program paths, 4,743 section pages), `devprov-debian-13.json` records the provenance.
- **`docs_files.as_shipped` metric** differs in kind from the container snapshots (0 on the Linux containers, 828 on Debian container): VM uses the section sum 7,487/4,743 (all-man-file find counts kept separately). The 2-R48 report's "6,279 / 4,940 pages" equal the VM's section page counts (7,727 / 5,175).
- **Graph/battery not rebuilt** for the dev store (out of scope for 2-R61a: docs + cards + verify); `data/graph/dev.db` remains the 2-R48 container-era graph until the dev batches complete.
- **`snapselect.select(include_dev=True)` collision:** the VM dev snapshot shares the name `<canonical>-arm64-2026-12-26` with the baseline VM snapshot in `data/programs`; the dev readers use `roots=[data/development]` only (`cards/build_cards.py --include-dev`, `probes/docs/parse.py --dev`), so selection is unambiguous; the combined CLI listing shows the baseline root entry for the same name.
- **macOS dev snapshot** (`macos-27.3-arm64-2026-12-25`, host-derived) untouched, as instructed.

---

## 8. Files

- **Snapshots** (git-ignored): `data/development/ubuntu-26.04-arm64-2026-12-26/`, `data/development/debian-13-arm64-2026-12-26/` (`programs/`, `os/man` + `os/{info,completions,docs,man-index,descriptions,package-db,licences}`, `programs.jsonl`, `subcommands/`, `raw/`, `devlog/`, `_snapshot.json` with `source: vm`, `vm`, `round: 2-R61a`, `frame`, `dev_packages`, `added_packages`, `docs_by_section`/`docs_files`, `frame_installed`, `doc_tooling`; `_image.txt` from the pin).
- **Retired** (moved to `~/.Trash`): `data/development/{ubuntu-26.04,debian-13}-arm64-2026-12-25`, `data/cards-development/{ubuntu-26.04,debian-13}-arm64-2026-12-25`.
- **Stores** (git-ignored): `data/docs-development/{ubuntu,debian}` (VM records), `data/cards-development/{ubuntu-26.04,debian-13}-arm64-2026-12-26` (+ merged `_manifest.json`, `_build_stats.json`, `_gates.json`, `_cross_family_index.json` over 8 dev snapshots).
- **VM records**: `data/vm/{devprov,verify-dev,trim}-{ubuntu-26.04,debian-13}.json`, `data/vm/devprov/{ubuntu-26.04,debian-13}/out/` (+ `devprov.log`), `data/vm/trim-*.fstrim.txt`.
- **Committed**: this report; `docs/2-research/data/program-surface/DEV-2R61a.json`, `DEV-verify-2R61a.json`, refreshed `DEV-inventory.json`, `DEV-frame.json`, `DEV-parse.json`, `DEV-cards.json`, `VM-trim.json`; `harvest/vm/devframes.json`, `harvest/vm/in_vm_provision_dev.sh`, `harvest/vm/provision_dev.sh`, `harvest/vm/capture_dev.sh`, `harvest/vm/verify_dev.py`; patched `harvest/organize_dev.py`, `harvest/dev_inventory.py`.
- **Reproduce:** per canonical family: `sh harvest/vm/provision_dev.sh <canonical>` → `sh harvest/vm/capture_dev.sh <canonical>` → `python3 harvest/vm/verify_dev.py <canonical>`; then `python3 probes/docs/parse.py --dev`, `python3 cards/build_cards.py --include-dev --index-only` + `--reuse-index --snapshots <family>,…`, merge store summaries (`cards/merge_store_summary.py` pattern), `python3 cards/check_cards.py --root data/cards-development --json docs/2-research/data/program-surface/DEV-cards.json`, `python3 harvest/dev_inventory.py --round …`, `sh harvest/vm/trim.sh <canonical>`.
