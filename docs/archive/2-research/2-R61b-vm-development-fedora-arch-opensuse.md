# 2-R61b — The development landscape reproduced from the VMs: fedora-45, arch, opensuse-tumbleweed (batch 2 of 3)

| Field | Value |
|---|---|
| **Item** | Task 2-R61b — the container-derived development layer, batch 2: rebuild the 2-R48 development landscape for **fedora-45**, **arch** and **opensuse-tumbleweed** inside their native Lima VMs (dev-frame provision, capture, docs parse, cards, verification vs the container dev snapshots) |
| **Status** | **complete** — 3 VM dev snapshots `data/development/{fedora-45,arch,opensuse-tumbleweed}-arm64-2026-12-26` (`source: vm`); verify **PASS** all three (0 undocumented program losses, 0 doc-page losses, frames aligned, dev package versions identical); docs parse **94,389 records / 0 errors**; cards **12,188 valid / 0 invalid**; the three container dev snapshots + their container card dirs trashed; VMs trimmed (fstrim) and stopped |
| **Basis** | protocol `32` §4–§6 (VM pipeline), protocol `22` §6 (snapshot layout), protocol `27` §4 (doc records), protocol `23` (cards); reports `2-R48` (container dev landscape), `2-R53`/`2-R55`/`2-R56` (fedora/arch/opensuse VM baseline), `2-R61a` (dev VM pipeline, batch 1), `2-R60` (cutover, `harvest/snapselect.py`) |
| **Host** | macOS 27.3.1 arm64; VMs `codex-fedora-45`, `codex-arch`, `codex-opensuse-tumbleweed` (Lima vz, 4 GiB); dev frame installed on top of the already-provisioned baseline VM (protocol-32 provision) |
| **Artifacts** | `docs/2-research/data/program-surface/DEV-2R61b.json` (round record: frames, added packages, verify tables, inventory/parse/cards slices), `DEV-verify-2R61b.json`, `DEV-inventory.json` / `DEV-frame.json` / `DEV-parse.json` / `DEV-cards.json` refreshed; `data/vm/devprov-{fedora-45,arch,opensuse-tumbleweed}.json`, `data/vm/verify-dev-{…}.json`, `data/vm/trim-{…}.json` |
| **Code** | patched `harvest/vm/in_vm_provision_dev.sh` (**new** `rpm` branch — zypper + dnf5 — and **new** `pacman` branch, plus the post-provision ssh guard), `harvest/vm/provision_dev.sh` (`ROUND` env, shell-quoted `cfg_dev.env`, rpm/pacman package counts, `ssh_after` in the record), `harvest/vm/verify_dev.py` (`ROUND` env, documented doc removals, removals-key aliases, refuse-to-verify after retire), `harvest/vm/devframes.json` (three frames activated, `version_packages` aligned to the 2-R48 prep loops, opensuse +gdb/+strace, `install_note`s), `harvest/vm/removals.json` (fedora-45 container-prep artifacts + skew libs) |

---

## 1. Verdict

**1. The development landscape for fedora-45, arch and opensuse-tumbleweed is now VM-sourced and all three snapshots verify against the 2-R48 container dev snapshots with zero undocumented losses.** `fedora-45-arm64-2026-12-26` has **3,157 programs / 17,606 man pages** (container dev: 1,669 / 5,275), `arch-arm64-2026-12-26` **2,077 / 20,676** (1,932 / 19,944) and `opensuse-tumbleweed-arm64-2026-12-26` **1,768 / 7,222** (1,115 / 6,477). **Frames align exactly** on all three: `matched_with`, `docs_packages` and every resolved dev-frame package version are **identical** to the 2-R48 frames (fedora 15/15, arch 14/14, opensuse 15/15, 0 changed, 0 missing).

**2. The dev frame is the 2-R48 frame, installed by the same generic in-VM dev provisioner, now with the rpm and pacman owners.** `in_vm_provision_dev.sh` gained an `rpm` branch (zypper for openSUSE: `rpm.install.excludedocs = no` override re-asserted, `zypper refresh`, one `zypper install`; dnf5 for Fedora: `tsflags=nodocs` re-cleared, `dnf makecache --refresh`, the four frame **groups** as `dnf group install -y <id>` — `standard`, `development-tools`, `development-libs`, `c-development` — then the plain frame and doc packages, with the prep-dev-fedora compiler set installed explicitly if the groups leave `gcc` out) and a `pacman` branch (`pacman -Sy`, `pacman -S --needed <frame>`, doc packages one at a time so the missing `man-pages-posix` cannot abort the transaction). Every command is logged with its rc; the as-shipped vs added split is recorded. Packages added: fedora **574 → 1,027 (+453)**, arch **217 → 254 (+37)**, opensuse **383 → 447 (+64)** (passes 64: 57 first pass + 7 gdb/strace second pass, §5). Because the baseline VM provision already carries part of what the container prep had to add (`git`, `strace`, doc packages, `python` on Arch), frame-installed programs are **1,028 / 296 / 261** (container: 1,010 / 407 / 506); doc tooling 15 / 9 / 15.

**3. A VM dev snapshot is a superset of the container dev snapshot because the VM is a real server image, not just the dev frame.** Extra programs are the baseline VM's own system (lxd/lvm/udevadm/dnf5/cloud-init, systemd tooling), help/completions/doc-dirs grow accordingly (fedora help 3,098 programs / 30,980 forms vs 1,629 / 16,290; completions 284 / 204; arch 2,035 / 1,892 and 209 / 203; opensuse 1,719 / 1,084 and 180 / 141). Subcommands keep the 2-R48 contract (git `--list-cmds` seed, 4 forms, depth 1/2): fedora **2,824 records** (614 d1 / 92 d2 nodes, git 169 nodes / 736 records) vs 2,144; arch **2,312** (410 / 168, git 182 / 832) vs 1,680; opensuse **1,780** (422 / 23, git 167 / 668) vs 1,048.

**4. The canonical dev stores are rebuilt with `snapselect` and hold no container data for the three families.** `probes/docs/parse.py --dev --round 2-R61b` re-parsed all 8 dev families (43 s, 7 workers): **94,389 doc records, 0 errors** (+13,808), levels program 10,344 / system 12,732 / development 71,313; 216,439 doc options on 10,029 pages; mandoc cross-check 400/400; doc→card cross-links 8,550. `cards/build_cards.py --include-dev --out data/cards-development` rebuilt the 8-snapshot cross-family index (5,681 names) and all eight dev snapshots: **12,188 cards, 12,188 valid, 0 invalid, 217,784 options** (fedora 3,157 cards / 38,096 options / G8 desc 622; arch 2,077 / 27,252 / 432; opensuse 1,768 / 28,032 / 452). `DEV-inventory.json`/`DEV-frame.json` regenerated (`--round 2-R61b`). The container snapshots `data/development/{fedora-45,arch,opensuse-tumbleweed}-arm64-2026-12-25` and their `data/cards-development/*-2026-12-25` dirs were moved with `/usr/bin/trash -v` **after** verify.

**5. Trim and stop:** `fstrim -av` ran in all three VMs (arch `/boot` 285.2 MiB + `/` 23.2 GiB; fedora `/boot/efi` 85.5 MiB + `/` 25 GiB; opensuse `/boot/efi` 498.7 MiB + `/` 27.5 GiB discarded); instance dirs shrank a little (arch 4,535 → 4,243 MiB, fedora 2,953 → 2,725, opensuse 2,122 → 1,878 — discard only, no compaction) and all three VMs are **Stopped**. Disk free 80 GiB.

**6. Incidents, all fixed and recorded (§5):** (a) the first Fedora run mis-computed the added set — `comm` ran under the guest's UTF-8 locale on `LC_ALL=C`-sorted names (949 instead of 453); the script now prefixes `comm` with `LC_ALL=C` and the fedora record was rebuilt from the run's own before/after package DB snapshots; (b) the openSUSE frame omitted `gdb` + `strace` that the container's prep-dev-opensuse.sh installed as plain packages — the frame was corrected and the provision re-run (`FORCE_DEV=1`), the true pre-dev baseline restored from the pass-1 stash; (c) `bat` in the container dev snapshot is a **container-prep artifact** (the 2-R48 prep's base reinstall upgraded `less` 704 → `less-color` 710, whose Recommends is bat) — documented in `removals.json`, not installed; (d) the Fedora guest lost network egress mid-round (all hosts, `curl` rc 7; gateway reachable), so a `FORCE_DEV=1` pass that would have installed `bat` failed at `dnf makecache` (rc 1 on every dnf step, 0 packages added) and the `bat` entry was reverted from the frame; (e) re-running `verify_dev.py` after the container snapshots were trashed overwrote the three PASS records with a `frame_aligned` failure — the records were restored from the report and the script now refuses to verify when the comparison snapshot is absent.

---

## 2. Frames (verbatim from 2-R48)

| field | fedora-45 | arch | opensuse-tumbleweed |
|---|---|---|---|
| frame (`matched_with`) | @standard @development-tools @development-libraries @c-development git cmake python3-devel gdb strace | base-devel git cmake python pkgconf gdb strace | pattern:base pattern:enhanced_base pattern:devel_basis git cmake gawk |
| docs packages | man-db man-pages info bash-completion | man-db man-pages man-pages-posix bash-completion | man man-pages man-pages-posix info bash-completion |
| installed in VM (`install`) | groups standard, development-tools, **development-libs** (= "Development Libraries"), c-development; git cmake python3-devel gdb strace (+ docs) | base-devel git cmake python pkgconf gdb strace (+ docs) | patterns-base-base patterns-base-enhanced_base patterns-devel-base-devel_basis git cmake gawk **gdb strace** (+ docs) |
| packages before → after | 574 → 1,027 (**+453**) | 217 → 254 (**+37**) | 383 → 447 (**+64**) |
| resolved versions (dev_packages) | 15/15 identical to 2-R48 | 14/14 identical | 15/15 identical |
| doc packages absent from repo | man-pages-posix (`package man-pages-posix is not installed`, same as 2-R48) | man-pages-posix (`absent`, same as 2-R48) | none (and gcc-c++ / pkg-config not installed on both) |
| reference | `harvest/prep-dev-fedora.sh` | `harvest/prep-dev-arch.sh` | `harvest/prep-dev-opensuse.sh` |

Frame-definition notes (in `harvest/vm/devframes.json` `install_note`s): Fedora installs the dnf **group ids** (`development-libs`, not the 2-R48 `@development-libraries` spelling) and installs the compiler set explicitly if `@c-development`/the groups leave `gcc` out — on Fedora 45 it did not need to. openSUSE's `install` now carries `gdb` + `strace` (the 2-R48 matched_with string does not list them but the container snapshot has them and both are container-dev programs: gdb 17.2-2.1, strace 7.3-1.1 — **identical** versions in the VM). Each family's `version_packages` was aligned to the exact package list of the 2-R48 `prep-dev-*.sh` loop, because `verify_dev.py` compares the dev_packages **key sets** with the container snapshot.

---

## 3. VM vs container (2-R48), per family

| metric | fedora VM | fedora cont. | arch VM | arch cont. | opensuse VM | opensuse cont. |
|---|---|---|---|---|---|---|
| snapshot | `fedora-45-…-2026-12-26` | `…-2026-12-25` | `arch-…-2026-12-26` | `…-2026-12-25` | `opensuse-tumbleweed-…-2026-12-26` | `…-2026-12-25` |
| programs | **3,157** | 1,669 | **2,077** | 1,932 | **1,768** | 1,115 |
| programs new / lost | +1,514 / 26 documented, **0 undocumented** | — | +145 / 0 | — | +653 / 0 | — |
| frame-installed programs | 1,028 | 1,010 | 296 | 407 | 261 | 506 |
| doc-tooling programs | 15 | 15 | 9 | 9 | 15 | 15 |
| man pages (section dirs) | **17,606** | 5,275 | **20,676** | 19,944 | **7,222** | 6,477 |
| man pages new / lost | +12,335 / **0** (4 documented) | — | +739 / **0** (7 documented) | — | +745 / **0** | — |
| man2 / man3 | 502 / 12,396 | 502 / 1,956 | 517 / 15,299 | 513 / 14,680 | 541 / 2,654 | 515 / 2,653 |
| man1 / man8 | 1,974 / 1,092 | 951 / 763 | 1,283 / 792 | 1,235 / 758 | 762 / 741 | 679 / 212 |
| doc files (sections) as shipped → after | 6,030 → 17,606 | 0 → 5,275 | 19,419 → 20,676 | 8,056 → 19,944 | 6,019 → 7,222 | 0 → 6,477 |
| programs with help / help forms | 3,098 / 30,980 | 1,629 / 16,290 | 2,035 / 20,350 | 1,892 / 18,920 | 1,719 / 17,190 | 1,084 / 10,840 |
| with completions / completion files | 284 / 320 | 204 / 239 | 209 / 254 | 203 / 246 | 180 / 205 | 141 / 158 |
| programs with doc dir | 1,955 | 996 | 620 | 596 | 0 | 0 |
| subcommand records | **2,824** | 2,144 | **2,312** | 1,680 | **1,780** | 1,048 |
| subcommand nodes depth1 / depth2 | 614 / 92 | — | 410 / 168 | — | 422 / 23 | — |
| git subcommand nodes / records | 169 / 736 | 167 / — | 182 / 832 | — | 167 / 668 | — |
| doc levels (program/system/development) | 1,975 / 2,387 / 13,244 | — | 1,459 / 1,950 / 17,267 | — | 938 / 1,636 / 4,648 | — |
| doc options / pages with options | 37,656 / 1,764 | — | 28,766 / 1,335 | — | 28,456 / 1,120 | — |
| cards / options / G8 desc | 3,157 / 38,096 / 622 | 1,669 / — | 2,077 / 27,252 / 432 | 1,932 / 24,354 / 385 | 1,768 / 28,032 / 452 | 1,115 / — |

Documented removals (from `harvest/vm/removals.json`, per family):
- **fedora-45** — 26 program names and 4 doc pages. 19 program names were already documented for the baseline VM verify (versioned shared-library filenames where the VM's newer rolling updates differ: c-ares, dbus, expat, gcc_s, glib2 family, gpgme, ndr, ntfs-3g, tevent, unbound, liburing, zck). New in 2-R61b: `bat`, `archive_color`, `libgit2.so.1.9(.8)`, `libssh2.so.1(.0.1)`, `libllhttp.so.9.4(.4)` — the **container-prep artifact** chain (`less-color` 710 Recommends `bat`; bat → libgit2_1.9 → libssh2, llhttp) — plus the rolling-update skew `libnghttp3.so.9.9.0` (VM 9.9.1), `libpcre2-8.so.0.15.0` and `libpcre2-posix.so.3.0.7` (VM pcre2 10.49 → .0.16.1), `libzstd.so.1.5.7` (VM 1.6.0); doc pages `man1/bat.1` (bat), `man3/Pod::perldoc.3pm` (case-collision alias on APFS; VM keeps `Pod::Perldoc.3pm`), plus the already-documented `man2/_exit.2` and `man5/lesskey.5`.
- **arch** — 0 program names; 7 doc pages (case-collision aliases and man-page naming of the rolling Arch packages, documented under the `archlinux` removals key — `verify_dev.py` now resolves the `arch` → `archlinux` key).
- **opensuse-tumbleweed** — 0 / 0.

### Store totals after the three replacements

| store | 2-R61a | 2-R61b (5 VM dev snapshots) |
|---|---|---|
| dev programs (`data/development`, 8 snapshots) | 9,902 | **12,188** (+2,286) |
| dev doc records (`data/docs-development`) | 80,581 | **94,389** (+13,808), 0 errors |
| doc levels program / system / development | 9,190 / 11,168 / 60,223 | **10,344 / 12,732 / 71,313** |
| dev cards (`data/cards-development`) | 9,902 valid | **12,188 valid, 0 invalid** |
| card options | 199,395 | **217,784** |
| doc options / pages with options | 200,836 / 9,028 | **216,439 / 10,029** |
| card cross-links in doc records | 7,393 | **8,550** |

---

## 4. What the VM adds (and where it differs)

- **Real system surface on top of the same dev frame:** VM baseline + dev frame is a superset of container base + dev frame (+1,514 fedora / +145 arch / +653 opensuse programs). Fedora's man3 jump (12,396 vs 1,956) and man8 (1,092 vs 763) are the VM's own system and library trees (boost/graphviz/kernel-headers/glibc-devel from the frame's groups, which the container's `@development-libraries` installed too but the container image stripped docs for at build time).
- **The frame's own additions are smaller in the VM** because the baseline VM provision already installed part of what the container dev frame had to add (`git`, `strace`, `python`, the doc packages): frame-installed flags 1,028 / 296 / 261 vs 1,010 / 407 / 506. openSUSE's added set is 64 packages (devel_basis members: gcc, gcc16, binutils, make, glibc-devel, libstdc++ devel, cmake, git, + gdb/strace); Fedora's is 453 (the four groups expand to boost-devel, clang-libs, doxygen, graphviz, gettext-devel, kernel-headers, libicu-devel …).
- **Docs:** all 2-R48 man sections are present or larger; no section lost a page. openSUSE's `doc_dir` is 0 on both sides (the SUSErpm file list has no /usr/share/doc dirs linked per program).
- **Subcommands:** the dev capture seeds git with `git --list-cmds=builtins,main,others` and probes 4 forms depth 1/2; the VM baseline adds cloud-init/multicall/udevadm/lvm/dnf5 trees (fedora 2,824 records; arch 2,312 with netctl; opensuse 1,780).

---

## 5. Verification and discrepancies

`ROUND=2-R61b harvest/vm/verify_dev.py <canonical>` (`data/vm/verify-dev-<canonical>.json`, `DEV-verify-2R61b.json`):

| check | fedora-45 | arch | opensuse-tumbleweed |
|---|---|---|---|
| non_empty | PASS — 3,157 programs / 17,606 pages | PASS — 2,077 / 20,676 | PASS — 1,768 / 7,222 |
| superset_programs | PASS — 1,669 → 3,157, lost 0 (26 documented), new 1,514 | PASS — 1,932 → 2,077, lost 0, new 145 | PASS — 1,115 → 1,768, lost 0, new 653 |
| superset_docs | PASS — 5,275 → 17,606, lost 0 (4 documented), new 12,335 | PASS — 19,944 → 20,676, lost 0 (7 documented), new 739 | PASS — 6,477 → 7,222, lost 0, new 745 |
| frame_aligned | PASS — 9/4 lists equal, devframes.json equal, 15 versions same, 0 changed, absent parity | PASS — 7/4 equal, 14 same, 0 changed | PASS — 6/5 equal, 15 same, 0 changed |
| as_shipped_added | PASS — +453 pkgs, 1,028 frame-installed, 15 doc tooling, docs 6,030 → 17,606 | PASS — +37, 296, 9, 19,419 → 20,676 | PASS — +64, 261, 15, 6,019 → 7,222 |
| structural | PASS — 3,157 dirs/jsonl, 0 drift, 0 missing/zero man, 0 help mismatch | PASS — 2,077 / 0 / 0 / 0 | PASS — 1,768 / 0 / 0 / 0 |
| help/completions/subcommands (recorded) | PASS — help 3,098 ≥ 1,629, completions 284 ≥ 204, 2,824 records | PASS — 2,035 ≥ 1,892, 209 ≥ 203, 2,312 | PASS — 1,719 ≥ 1,084, 180 ≥ 141, 1,780 |

**Harness changes made for this batch** (all committed):
- `verify_dev.py`: (i) `ROUND` env selects `DEV-verify-<ROUND>.json`; (ii) **documented doc removals** — `superset_docs` now subtracts `kind: doc` entries of `removals.json` like `verify_vm.py` does (2-R61a's ubuntu/debian had zero doc losses, so it never needed it); (iii) removals-key aliases (`arch` → `archlinux`, `nixos-26.11` → `nixos`); (iv) refuses to run (exit 2, record untouched) when the container comparison snapshot is absent — it must be verified **before** the container snapshot is retired.
- `in_vm_provision_dev.sh`: `rpm` (zypper + dnf5) and `pacman` branches; post-provision **ssh guard** (`meta/ssh_after.txt`: unit, state before/after, `systemctl restart` if down, sshd process count, `:22` listeners). All three families: `sshd state_before=active state_after=active`, `listen22=2` (arch/fedora 4 sshd procs, opensuse 3) — the 2-R61a Debian failure mode cannot recur silently.
- `provision_dev.sh`: `ROUND` env, shell-quoted `cfg_dev.env` (an image string with parentheses broke the sourced file: `IMAGE=archlinuxarm (base-devel image)` → syntax error), rpm/pacman package before/after counts (the dpkg-only row filter returned 0), `ssh_after` in the record.
- `in_vm_provision_dev.sh`: `LC_ALL=C comm` for the added-package diff.

### Incidents and what they changed

1. **Fedora added-set mis-computed (first run).** `comm -13` ran in the guest's UTF-8 collation on `LC_ALL=C`-sorted name lists (`comm: file 1 is not in sorted order`) → 949 added instead of 453. The in-VM script now sets `LC_ALL=C` for `comm`; the fedora record was rebuilt from the two package-DB snapshots the same run captured (`meta/packages_before.tsv` 574 → `meta/packages.tsv` 1,027 = **453**); `data/vm/devprov/fedora-45/predev/` keeps the pass-1 baseline files.
2. **openSUSE frame incomplete (gdb + strace).** First pass installed the patterns + git + cmake + gawk and recorded `gdb`/`strace` as `package … is not installed`; the 2-R48 container snapshot **has** both (gdb 17.2-2.1, strace 7.3-1.1) and both are container-dev programs, so the frame would have lost two programs. `devframes.json` `install` gained `gdb` + `strace` (matched_with unchanged: it must equal the container frame), and the provision was re-run with `FORCE_DEV=1` (all steps rc=0, +7 packages). Because a re-run sees the post-pass-1 state as "before", the pass-1 baseline (`predev/packages_before.tsv` 383, `programs_before.tsv` 2,564, `docs_before*`) was restored into the stage and the record rebuilt: **383 → 447, +64**; `devprov-opensuse-tumbleweed.json` keeps both passes' commands (`pass: 1|2`) and a `second_pass_note`.
3. **`bat` / `archive_color` / libgit2 chain (fedora).** Container-only packages: `bat`, `less-color`, `libgit2_1.9`, `libssh2`, `llhttp`, `fedora-release-container`, `fedora-release-identity-container`, `systemd-standalone-sysusers`. `dnf repoquery --whatrecommends bat` → `less-color`; the 2-R48 container prep's `dnf reinstall` of the base set upgraded `less` 704 → `less-color` 710, whose Recommends pulled `bat` (and bat requires `libgit2.so.1.9` → libssh2, llhttp). None of it is in the frame or in today's `development-tools` comps (`dnf group info`). The VM dev provision does **not** reinstall/upgrade the base set (2-R53: that reinstall rewrote the ESP grub stub and dropped the initramfs), so the VM keeps the pinned image's `less` 704 and no bat. Documented in `removals.json` (program names + `man1/bat.1` + libros). `bat-0.26.1-4.fc45` **is** in the repo and was added to `install` for a second pass, but the guest had **no network egress** (`dnf makecache` rc 1, `curl` rc 7 to github/debian/fedora; gateway 192.168.5.2 reachable, so the host-side vmnet NAT was the break — it survived a VM restart and losing the sibling VM); the pass installed nothing (0 packages added, all dnf steps rc 1), `bat` was reverted from the frame so the definition equals what the VM carries, and the record was rebuilt from pass 1. Recovering bat is a one-line frame edit (`bat` in `install`) plus a re-run + re-capture on a working network.
4. **Verify-after-retire overwrote the records.** Re-running `verify_dev.py` after the container snapshots were trashed produced `frame_aligned` FAIL on all three (the comparison snapshot was gone) and replaced the PASS records. `DEV-verify-2-R61b.json` (the mis-named report) was recovered from `~/.Trash`, split back into `data/vm/verify-dev-<family>.json` and renamed `DEV-verify-2R61b.json`; the script now exits 2 when the container snapshot is absent. **Order is part of the protocol: provision → capture → verify → retire.**
5. **Cards rebuild into the wrong store (self-inflicted, repaired).** `build_cards.py --include-dev` without `--out` writes to `data/cards` (the *system* store) — and the dev snapshot names `fedora-45-arm64-2026-12-26`, `arch-…-2026-12-26`, `opensuse-tumbleweed-…-2026-12-26`, `debian-13-…`, `ubuntu-26.04-…` collide with the baseline VM snapshot names, so the first attempt overwrote system cards for arch/debian/fedora and left two dev-named dirs. Repaired: the five touched dirs were trashed and the **whole system store rebuilt** (`--index-only` + `--reuse-index`, 9 snapshots, **12,877 cards valid, 0 invalid**, index 5,893 names), then the dev cards were built with `--out data/cards-development`. (`snapselect --include-dev` now lists one snapshot per dev family, no duplicates.)

---

## 6. Trim

| family | fstrim (guest) | instance dir (MiB) | disk file (MiB) | state |
|---|---|---|---|---|
| arch | `/boot` 285.2 MiB, `/` 23.2 GiB trimmed | 4,535 → 4,243 (−292) | 4,515 → 4,222 | Stopped |
| fedora-45 | `/boot/efi` 85.5 MiB, `/` 25 GiB trimmed | 2,953 → 2,725 (−228) | 2,933 → 2,704 | Stopped |
| opensuse-tumbleweed | `/boot/efi` 498.7 MiB, `/` 27.5 GiB trimmed | 2,122 → 1,878 (−244) | 2,101 → 1,857 | Stopped |

`data/vm/trim-<family>.json` + `VM-trim.json` updated (`passes` appended). Disk free 84 → 80 GiB after the three new dev snapshots (≈3.9 GB), the rebuilt cards and docs.

---

## 7. Limits and blockers

- **Batch 3 (gentoo, nixos-26.11) is still container-derived** (`data/development/{gentoo,nixos-system-26.11}-arm64-2026-12-25`, `data/cards-development/…-2026-12-25`) and was kept, as instructed; their frames stay `planned` in `devframes.json`. `in_vm_provision_dev.sh` still needs `emerge` and `nix` owner branches (2-R58/2-R59 specifics: openrc USE, binhost, nixos-rebuild).
- **bat / archive_color / libgit2 chain on fedora** — documented, recoverable; see §5.3. Needs a re-provision (the `bat` line) + a re-capture of the fedora dev snapshot (~12 min) when the guest has egress.
- **`data/graph/dev.db`** still the 2-R48 container-era graph until the dev batches complete (out of scope, as in 2-R61a).
- **macOS dev snapshot** (`macos-27.3-arm64-2026-12-25`, host-derived) untouched.
- **The system cards store** (`data/cards`, 12,877 cards) was rebuilt during this round (see §5.5); its content is deterministic from `data/programs`, verified by `check_cards.py`.

---

## 8. Files

- **Snapshots** (git-ignored): `data/development/{fedora-45,arch,opensuse-tumbleweed}-arm64-2026-12-26/` (`programs/`, `os/man` + `os/{info,completions,docs,man-index,descriptions,package-db,licences}`, `programs.jsonl`, `subcommands/`, `raw/`, `devlog/`, `_snapshot.json` with `source: vm`, `vm`, `round: 2-R61b`, `frame`, `dev_packages`, `added_packages`, `docs_by_section`/`docs_files`, `frame_installed`, `doc_tooling`; `_image.txt` from the pin).
- **Retired** (moved to `~/.Trash`): `data/development/{fedora-45,arch,opensuse-tumbleweed}-arm64-2026-12-25`, `data/cards-development/{fedora-45,arch,opensuse-tumbleweed}-arm64-2026-12-25`.
- **Stores** (git-ignored): `data/docs-development/{fedora,arch,opensuse}` (VM records), `data/cards-development/{fedora-45,arch,opensuse-tumbleweed}-arm64-2026-12-26` (+ merged `_manifest.json`, `_build_stats.json`, `_gates.json`, `_cross_family_index.json` over 8 dev snapshots, 12,188 cards).
- **VM records**: `data/vm/{devprov,verify-dev,trim}-{fedora-45,arch,opensuse-tumbleweed}.json`, `data/vm/devprov/{…}/out/` (+ `devprov.log`; `predev/` stashes + first-pass records for fedora and opensuse), `data/vm/trim-*.fstrim.txt`.
- **Committed**: this report; `docs/2-research/data/program-surface/DEV-2R61b.json`, `DEV-verify-2R61b.json`, refreshed `DEV-inventory.json`, `DEV-frame.json`, `DEV-parse.json`, `DEV-cards.json`, `R-PROG-SUBCOMMANDS-{arch,fedora,opensuse}.md`, `VM-trim.json`; `data/vm/devprov-*.json`, `data/vm/verify-dev-*.json`, `data/vm/trim-*`; `harvest/vm/{devframes.json,in_vm_provision_dev.sh,provision_dev.sh,verify_dev.py,removals.json}`.
- **Reproduce:** per canonical family: `ROUND=2-R61b sh harvest/vm/provision_dev.sh <canonical>` → `sh harvest/vm/capture_dev.sh <canonical>` → `ROUND=2-R61b python3 harvest/vm/verify_dev.py <canonical>` (**before** retiring the container snapshot); then `python3 probes/docs/parse.py --dev --round 2-R61b`, `cards/build_cards.py --include-dev --out data/cards-development --index-only` + `--reuse-index`, `cards/check_cards.py --root data/cards-development --json docs/2-research/data/program-surface/DEV-cards.json`, `python3 harvest/dev_inventory.py --round 2-R61b`, `sh harvest/vm/trim.sh <canonical>`. Note `--out data/cards-development` on the dev card build: without it `--include-dev` writes into the system store `data/cards` and overwrites the same-named baseline VM snapshots.
