# 2-R61c — The development landscape reproduced from the VMs: alpine-3.24, gentoo, nixos-26.11 (batch 3 of 3)

| Field | Value |
|---|---|
| **Item** | Task 2-R61c — the container-derived development layer, batch 3 and the last: rebuild the 2-R48 development landscape for **alpine-3.24** (new frame — no container counterpart), **gentoo** and **nixos-26.11** inside their native Lima VMs (dev-frame provision, capture, docs parse, cards, verification vs the container dev snapshots, retire, trim) |
| **Status** | **complete** — 3 VM dev snapshots `data/development/{alpine-3.24,gentoo,nixos-26.11}-arm64-2026-12-26` (`source: vm`); verify **PASS** all three (0 undocumented program losses, 0 doc-page losses, frames aligned); docs parse **102,223 records / 0 errors**; cards **13,586 valid / 0 invalid**; the two container dev snapshots + their container card dirs trashed; `data/cards` (system store) untouched; gentoo + nixos trimmed (fstrim) and stopped; alpine trim skipped (see §7, the 2-R57 §7 alpine sshd item) |
| **Basis** | protocol `32` §4–§6 (VM pipeline), protocol `22` §6 (snapshot layout), protocol `27` §4 (doc records), protocol `23` (cards); reports `2-R48` (container dev landscape), `2-R57`/`2-R58`/`2-R59` (alpine/gentoo/nixos VM baseline), `2-R61a`/`2-R61b` (dev VM pipeline, batches 1–2), `2-R60` (cutover, `harvest/snapselect.py`) |
| **Host** | macOS 27.3.1 arm64; VMs `codex-alpine-3.24`, `codex-gentoo`, `codex-nixos-26.11` (Lima vz, 4 GiB); dev frame installed on top of the already-provisioned baseline VM (protocol-32 provision). The round was interrupted at 11:43 by an abrupt host reboot and resumed (§5) |
| **Artifacts** | `docs/2-research/data/program-surface/DEV-2R61c.json` (round record: frames, added packages, verify tables, inventory/parse/cards slices, trim), `DEV-verify-2R61c.json`, `DEV-inventory.json` / `DEV-frame.json` / `DEV-parse.json` / `DEV-cards.json` refreshed; `data/vm/devprov-{alpine-3.24,gentoo,nixos-26.11}.json`, `data/vm/verify-dev-{…}.json`, `data/vm/trim-{gentoo,nixos-26.11}.json`, `data/vm/trim-*.fstrim.txt`, `data/vm/devprov/gentoo/predev/` (the pre-crash failed pass) |
| **Code** | `harvest/vm/in_vm_provision_dev.sh` (**new** `apk`, `emerge` and `nix` owner branches; OpenRC ssh guard; emerge per-atom fallback + `--nodeps` + frame smoke test), `harvest/vm/verify_dev.py` (VM-baseline mode for a family with no container dev snapshot; `blocked_in_container_resolved`; `regressed`), `harvest/vm/devframes.json` (alpine frame **new**; gentoo + nixos `install`/`version_packages`/`install_note`s pinned to the 2-R48 frames, all three `active`) |

---

## 1. Verdict

**1. The development landscape for alpine-3.24, gentoo and nixos-26.11 is now VM-sourced and all three snapshots verify with zero undocumented losses.** `alpine-3.24-arm64-2026-12-26` has **742 programs / 4,225 man pages**, `gentoo-arm64-2026-12-26` **1,565 / 15,135** (container dev: 1,476 / 14,619) and `nixos-26.11-arm64-2026-12-26` **1,093 / 9,317** (526 / 6,224). Frames align exactly on all three: `matched_with` and `docs_packages` equal the curated definition and — for gentoo/nixos — the 2-R48 container frame, byte for byte.

**2. Alpine is the one family with no container counterpart, so its frame is new and its comparison is the VM baseline.** 2-R48 §8 kept alpine out of the container development landscape (a container-extension target). `devframes.json` now carries an alpine frame modelled on the arch/opensuse ones — `build-base git cmake pkgconf gdb strace` + docs `man-pages man-pages-posix mandoc texinfo bash-completion` — installed by the new `apk` branch (one `apk add` transaction; absent doc packages recorded, none absent). Packages **213 → 265 (+52)**; the frame adds **148 programs** (gcc 15.2.0, g++ , binutils 2.45.1, musl-dev, git 2.54.1, cmake 4.2.3, gdb 16.3, pkgconf 2.5.1, strace 6.19), docs 3,088 → **4,225** pages, ≥ the VM baseline (594 programs / 3,086 pages) in every section. `verify_dev.py` compares it against the VM **baseline** snapshot (`comparison: vm-baseline`) and against its own definition, since there is no container snapshot to retire.

**3. Gentoo's frame is the 2-R48 frame and the VM now carries what the container had to record absent.** `dev-vcs/git 2.56.1` and `dev-build/cmake 4.3.6` are present in the VM where the container dev snapshot has `absent` (the 2-R48 systemd-binhost block) — verify counts both as **`blocked_in_container_resolved`**, not as version drift. `dev-debug/gdb 18.1-r5` is the atom `::gentoo` ships (`sys-debug/gdb` does not exist; both snapshots record that key absent). Packages **299 → 305 (+6)**: `dev-vcs/git`, `dev-build/cmake`, `dev-libs/jsoncpp`, `dev-libs/libuv`, `app-crypt/rhash`, `dev-debug/gdb`. One version skew, documented: `sys-apps/man-pages-posix` is **2013a** in the VM vs 2017a-r1 in the container (rolling tree); the container's 6 openssl case-collision doc aliases are documented in `removals.json` (already there from 2-R58) and 522 more pages arrive.

**4. NixOS's frame is the 2-R48 `nixpkgs.*` frame, applied through `/etc/nixos/configuration.nix` (2-R59 mechanism).** `environment.systemPackages` gained `gcc gnumake cmake pkg-config python3 gdb` + `man-pages-posix` (the other five doc attrs — man-pages, texinfoInteractive, bash-completion, zsh, fish — are already in the baseline); one `nixos-rebuild switch` built the closure from cache.nixos.org and switched generation 4. Packages **555 → 576 (+22)** (`gcc-wrapper` 16.2.0, `binutils` 2.51, `cmake` 4.5.0, `gdb` 17.2, `gnumake` 4.4.1, `python3.14` 3.14.10, `pkg-config` 0.29.2, `gmp/mpfr/mpc1/isl/libmpc/libipt/rhash/linux-headers`, `man-pages-posix` 2017a, `source-highlight`, `expand-response-params`, `setup-debug-info-dirs-hook`); programs 1,093 (+567 over the container's 526), docs 9,317 pages (+3,094). No git in the frame: the 2-R48 nixos frame has none (the image carries `gitMinimal`; `nixpkgs.git` collides on `bash-completion/completions/git-prompt.sh`), so the VM's git is the image's own.

**5. The canonical dev stores are rebuilt with `snapselect` and hold one VM snapshot per family for the three.** `probes/docs/parse.py --dev --round 2-R61c` re-parsed all 9 dev families (46 s): **102,223 doc records, 0 errors** (+7,834 vs 2-R61b), levels program 11,385 / system 14,086 / development 76,752; 230,984 doc options on 10,910 pages; mandoc 400/400; doc→card cross-links **card 9,228 / config 457 / knobs 62** (re-parsed after the cards build so alpine links resolve). `cards/build_cards.py --include-dev --out data/cards-development` built the 9-snapshot index (5,890 names) and all nine snapshots: **13,586 cards, 13,586 valid, 0 invalid, 236,497 options** (alpine 742 / 7,029 / G8 88; gentoo 1,565 / 22,757 / 333; nixos 1,093 / 24,448 / 445). `dev_inventory.py --round 2-R61c` regenerated `DEV-inventory.json` / `DEV-frame.json` (13,586 programs). **`data/cards` was not touched** — its manifest is byte-identical (`built_at 2026-12-26T10:06:47Z`, 12,877 cards, sha256 `640bac14…`). The container snapshots `data/development/{gentoo-arm64,nixos-system-26.11-arm64}-2026-12-25` and their `data/cards-development/*-2026-12-25` dirs were trashed **after** verify.

**6. Trim and stop:** gentoo `fstrim` `/boot` 424.9 MiB + `/` 3.9 GiB (instance 3,436 → 3,231 MiB, disk file 3,416 → 3,211); nixos (5,327 → 5,057 MiB, disk file 5,307 → 5,036); both VMs **Stopped**. Alpine: the VM does not bring sshd back after the dev sweep (2-R57 §7, reproduced), so it was stopped with `--force` and **not trimmed** this round. Disk free 85 → 76 GiB.

**7. Seven incidents, all recorded (§5):** the host reboot (fseventsd wedged → `limactl` hung; worked around without root); the gentoo image has no cloud-init boot hook (manual `boot.sh`); gentoo pass 1 had no route (0 packages) and pass 2 was blocked by the systemd-USE binhost (per-atom fallback, `git --nodeps`, smoke-tested); `nixos-rebuild` rc=4 from the pre-existing failed `cloud-final.service`; the alpine sshd item; a cosmetic store-path name in the nixos added-package list.

---

## 2. Frames (verbatim from 2-R48)

| field | alpine-3.24 (**new**) | gentoo | nixos-26.11 |
|---|---|---|---|
| frame (`matched_with`) | build-base git cmake pkgconf gdb strace | stage3-toolchain dev-vcs/git dev-build/cmake dev-util/pkgconf dev-debug/gdb | nixpkgs.gcc nixpkgs.gnumake nixpkgs.cmake nixpkgs.pkg-config nixpkgs.python3 nixpkgs.gdb |
| docs packages | man-pages man-pages-posix mandoc texinfo bash-completion | sys-apps/man-pages sys-apps/man-pages-posix sys-apps/man-db sys-apps/texinfo app-shells/bash-completion app-portage/gentoolkit | man-pages man-pages-posix texinfo-interactive bash-completion zsh fish |
| installed in VM (`install`) | build-base git cmake pkgconf gdb strace (+ docs) | dev-vcs/git dev-build/cmake dev-util/pkgconf dev-debug/gdb (+ docs, already present) | gcc gnumake cmake pkg-config python3 gdb (+ man-pages-posix; the other doc attrs were in the baseline) |
| packages before → after | 213 → 265 (**+52**) | 299 → 305 (**+6**) | 555 → 576 (**+22**) |
| resolved versions (dev_packages) | 17 keys, linux-headers `absent` | 11 identical, 3 changed, 1 new (`dev-debug/gdb`), `sys-debug/gdb` + `sys-devel/make` absent on both | 12 keys (container dev_packages is `{}`) |
| doc packages absent from repo | none | none | none |
| reference | `harvest/vm/devframes.json` | `harvest/prep-dev-gentoo.sh` | `harvest/prep-dev-nixos.sh` |

Frame-definition notes (in `devframes.json` `install_note`s): alpine has no 2-R48 counterpart — the frame is new, `container_snapshot: null`, and `verify_dev.py` compares it with the VM baseline snapshot + the definition itself. Gentoo's `version_packages` is the 2-R48 container `dev_packages` key set plus `dev-debug/gdb` (the atom `::gentoo` actually ships). NixOS's `install` lists nixpkgs **attributes** (the same ones `prep-dev-nixos.sh` installed in its one `nix-env` call); `docs_packages` keeps the container's spelling `texinfo-interactive`, which the provisioner maps to the attribute `texinfoInteractive`.

---

## 3. VM vs container (2-R48), per family

| metric | alpine VM | alpine baseline | gentoo VM | gentoo cont. | nixos VM | nixos cont. |
|---|---|---|---|---|---|---|
| snapshot | `alpine-3.24-…-2026-12-26` | `…-2026-12-26` (VM baseline) | `gentoo-…-2026-12-26` | `…-2026-12-25` | `nixos-26.11-…-2026-12-26` | `nixos-system-26.11-…-2026-12-25` |
| programs | **742** | 594 | **1,565** | 1,476 | **1,093** | 526 |
| programs new / lost | +148 / 0 | — | +89 / 0 | — | +567 / 0 | — |
| frame-installed programs | 148 | — | 40 | 20 | 45 | 524 |
| man pages (section dirs) | **4,225** | 3,086 | **15,135** | 14,619 | **9,317** | 6,224 |
| man pages new / lost | +1,139 / **0** | — | +522 / **0** (6 documented) | — | +3,094 / **0** (1 documented) | — |
| doc files (sections) as shipped → after | 3,088 → 4,225 | — (baseline 3,086 pages) | 14,894 → 15,135 | 7,788 → 14,619 | 8,164 → 9,317 | 0 → 6,224 |
| programs with help / help forms | 676 | 528 | 1,513 | 1,438 | 1,039 | 509 |
| with completions / completion files | 144 / 146 | 0 / 0 | 157 / 153 | 153 | 370 | 126 |
| subcommand records | **1,904** | 1,244 | **1,308** | 752 | **1,480** | 804 |
| subcommand nodes depth1 / depth2 | 465 / 11 | 300 | 312 / 15 | 135 | 355 / 15 | 201 |
| git subcommand nodes / records | 165 / 660 | — | 179 / 776 | — | 178 / 712 | — |
| doc levels (program/system/development) | 194 / 375 / 3,656 | — | 1,355 / 1,220 / 12,560 | — | 1,465 / 1,512 / 6,340 | — |
| doc options / pages with options | 937 / 145 | — | 17,934 / 995 | — | 24,115 / 1,247 | — |
| cards / options / G8 desc | 742 / 7,029 / 88 | — | 1,565 / 22,757 / 333 | — | 1,093 / 24,448 / 445 | — |

Documented removals (from `harvest/vm/removals.json`, unchanged this round — the same entries that covered the baseline VMs cover the dev snapshots):
- **alpine-3.24** — 0 programs, 0 doc pages.
- **gentoo** — 0 programs, 6 doc pages: the `dev-libs/openssl` 3.6.x case-collision aliases in man3 (`OPENSSL_VERSION_MINOR`, `OPENSSL_version_build_metadata`, `OPENSSL_version_patch`, `OPENSSL_version_pre_release`, `OSSL_TRACE_BEGIN`, `OSSL_TRACE_STRING`) — both spellings alias one page.
- **nixos-26.11** — 0 programs, 1 doc page: `man3/_Exit.3` (glibc ships it as `_exit.3` in the default NixOS system; the container's nix-env glibc had the capitalised name).

### Store totals after the three replacements

| store | 2-R61b (8 families) | 2-R61c (9 families) |
|---|---|---|
| dev programs (`data/development`) | 12,188 | **13,586** (+1,398) |
| dev doc records (`data/docs-development`) | 94,389 | **102,223** (+7,834), 0 errors |
| doc levels program / system / development | 10,344 / 12,732 / 71,313 | **11,385 / 14,086 / 76,752** |
| dev cards (`data/cards-development`) | 12,188 valid | **13,586 valid, 0 invalid** |
| card options | 217,784 | **236,497** |
| doc options / pages with options | 216,439 / 10,029 | **230,984 / 10,910** |
| card cross-links in doc records | 8,550 | **9,228** |
| dev snapshot dirs | 8 | **9** (macos is host-derived, 2026-12-25) |

---

## 4. What the VM adds (and where it differs)

- **Alpine is small in the program census but man3-heavy:** build-base + gdb pull the musl/gcc man pages — man3 2,602, man2 514, man2const 341 of the 4,225 pages; 135 programs have a man page and 676 a help capture (busybox multicall, 306 candidates).
- **Gentoo's tree is a full system:** the dev frame itself is only 6 packages (40 frame-installed programs) because the stage3 already carries gcc/binutils/make/python and the baseline provision the doc stack; the dev snapshot's man3 is 10,624 pages and 910 programs have man pages.
- **NixOS:** the closure grew by 22 packages and 45 frame-installed programs; 977/1,093 programs have man pages (the dev frame's man-pages/man-pages-posix add the POSIX 0p/1p/3p level: man3p 882, man3 4,349).
- **Subcommands:** all three use the 2-R48 contract (git `--list-cmds` seed, 4 forms, depth 1/2): alpine 1,904 records (git 165 nodes / 660 records, busybox 270 depth-1 nodes), gentoo 1,308 (git 179 / 776), nixos 1,480 (git 178 / 712). Timeouts: gentoo 7, nixos 5, alpine 0.
- **`doc_dir` is 0 on every side** (the three families' package metadata carries no per-program /usr/share/doc dirs); help forms and completions grow with the frame.

---

## 5. Verification, harness changes, incidents

`ROUND=2-R61c harvest/vm/verify_dev.py <canonical>` (`data/vm/verify-dev-<canonical>.json`, merged into `DEV-verify-2R61c.json`):

| check | alpine-3.24 (vs VM baseline) | gentoo (vs container dev) | nixos-26.11 (vs container dev) |
|---|---|---|---|
| non_empty | PASS — 742 programs / 4,225 pages | PASS — 1,565 / 15,135 | PASS — 1,093 / 9,317 |
| superset_programs | PASS — 594 → 742, lost 0, new 148 | PASS — 1,476 → 1,565, lost 0, new 89 | PASS — 526 → 1,093, lost 0, new 567 |
| superset_docs | PASS — 3,086 → 4,225, lost 0, new 1,139 | PASS — 14,619 → 15,135, lost 0 (6 documented), new 522 | PASS — 6,224 → 9,317, lost 0 (1 documented), new 3,094 |
| frame_aligned | PASS — 6/5 equal, definition equal, 17 versions new, absent parity | PASS — 5/6 equal, 11 same / 3 changed / 0 missing / 1 new, blocked-in-container resolved: cmake, git | PASS — 6/6 equal, 12 versions new |
| as_shipped_added | PASS — +52 pkgs, 148 frame-installed, docs 3,088 → 4,225 | PASS — +6, 40, 14,894 → 15,135 | PASS — +22, 45, 8,164 → 9,317 |
| structural | PASS — 742 dirs/jsonl, 0 drift, 0 missing/zero man, 0 help mismatch | PASS — 1,565 / 0 / 0 / 0 | PASS — 1,093 / 0 / 0 / 0 |
| help/completions/subcommands (recorded) | PASS — 676 / 144 / 1,904 | PASS — 1,513 / 157 / 1,308 | PASS — 1,039 / 370 / 1,480 |

**Harness changes for this batch:**
- `verify_dev.py`: (i) **VM-baseline mode** — a family whose `devframes.json` entry has `container_snapshot: null` is verified against the newest VM baseline snapshot in `data/programs` and against the definition itself (`comparison: vm-baseline`, record fields `baseline_snapshot`, `no_container_dev_snapshot`); every other family still refuses to run (exit 2) when its container snapshot is absent; (ii) `blocked_in_container_resolved` — a key the container recorded `absent` and the VM carries is an improvement, reported in `frame_aligned`; `regressed` (VM absent, container present) stays blocking.
- `in_vm_provision_dev.sh`: new **`apk`** branch (doc-package availability check, one `apk add` transaction, `apk info -v` before/after, `dev_packages.tsv` via `apk list --installed`, `LC_ALL=C comm` added set, `makewhatis`); new **`emerge`** branch (package DB = `/var/db/pkg/*/*`, `dev_packages`/descriptions from the vdb, doc packages re-listed with the frame) with a **per-atom fallback**: the combined `emerge` is tried first; on failure each atom is tried clean and, if still blocked by the systemd-USE binhost, merged `--nodeps` (recorded in `meta/nodeps_atoms.txt`); a **frame smoke test** (`git/cmake/gdb/pkgconf/make --version` → `meta/frame_smoke.txt`) proves the binaries actually run; new **`nix`** branch (append the missing attrs to `environment.systemPackages`, one `nixos-rebuild switch` with `NIX_PATH`, package diff via `nix_sys_pkgs`, attr versions/descriptions via `nix-instantiate`); the post-provision **ssh guard** gained an OpenRC path (`rc-service sshd status`, restart if down).
- `devframes.json`: alpine frame added and `active`; gentoo + nixos frames `active` with `install`/`version_packages`/`install_note`s pinned to the 2-R48 frames; round label 2-R61c.

### Incidents and what they changed

1. **Host crash, then `fseventsd` wedged (host-level, no repo change).** After the abrupt reboot the host's `fseventsd` never answered its mach RPC (`FSEventsGetCurrentEventId` blocks; `ps` state `Us`); `limactl` creates an fsnotify store watcher at start-up, so **every** `limactl` command hung (`limactl list` > 420 s, `limactl start` never booted). No root was available (`fseventsd` is root-owned, `sudo` needs a password). Workaround: a sandbox profile that denies only `mach-lookup com.apple.FSEvents` (the RPC then fails fast and fsnotify carries on without watch events) and a `limactl` wrapper that runs the real binary under `sandbox-exec -f <profile>`; put first in `PATH` for the harvest scripts. `limactl list` then returns in 0.06 s. Nothing in the repo depends on it; on a healthy host it is not needed.
2. **Gentoo restarts need the cidata boot script (image has no cloud-init, 2-R58).** After a reboot `limactl start codex-gentoo` boots the VM but waits forever at "User session to be ready for SSH" — nothing in the guest mounts the cidata ISO or writes `/run/lima-ssh-ready`. Fix inside the guest over ssh: mount `/dev/disk/by-label/cidata`, copy it to a writable dir (ISO files are mode 0644), `chmod +x` the `boot.*.sh` scripts and run `boot.sh` with `LIMA_CIDATA_MNT` pointing at the copy; `boot.sh` then writes `/run/lima-ssh-ready` with the instance-id and the waiting hostagent proceeds to READY. Worth a `gentoo_start` note in the README if gentoo is restarted again.
3. **Gentoo dev provision: no route (pass 1, before the crash) and the systemd-USE binhost (pass 2).** Pass 1 (10:36Z) ran `emerge --getbinpkg` while the guest had no default route (`<urlopen error [Errno 101] Network is unreachable>`), 0 packages added; the record and log are kept in `data/vm/devprov/gentoo/predev/`. After the resume egress worked, but the combined `emerge` still failed: the official arm64 binhost is built with the systemd profile's USE, and `dev-vcs/git[keyring]` → `gnome-keyring` → `gcr` → `colord`/`at-spi2-core` → `sys-apps/systemd`, which soft-blocks the OpenRC stage3's `sysvinit` (`--binpkg-respect-use=n` does not help: the binpkg's own USE drives the depgraph). The script now does per-atom merges: `dev-build/cmake`, `dev-util/pkgconf`, `dev-debug/gdb` and the doc packages resolve cleanly (they pulled `rhash`, `jsoncpp`, `libuv`), `dev-vcs/git` merged **`--nodeps`** (recorded in `meta/nodeps_atoms.txt`; `ldd` shows no missing library, `git --version` = 2.56.1, `git` 165 subcommand nodes are in the snapshot). The probe install made while bisecting the block was removed with `emerge -C dev-vcs/git` before the recorded pass so the record shows the real path (299 → 305, +6).
4. **NixOS `nixos-rebuild switch` rc=4, frame installed anyway.** The closure was built and the generation switched (`/run/current-system` → `nixos-system-nixos-26.11.2320.ff8c1669a92f`, generation 4; `gcc 16.2.0`, `cmake 4.5.0`, `gdb 17.2`, `make 4.4.1`, `python3 3.14.10`, `pkg-config 0.29.2` all in `/run/current-system/sw/bin`); `switch-to-configuration` returned 4 because `cloud-final.service` is in `failed` — the pre-existing degraded unit of this image (2-R59 §). Recorded as-is in `apt_commands` (rc 4); the snapshot's frame and programs are the switched system.
5. **Alpine never brings sshd back after the sweep (2-R57 §7, reproduced).** The pre-crash run captured the alpine dev snapshot (harvest 10:21:05Z → 10:21:53Z) and verified it; after the reboot the guest booted but `sshd` never listened (hostagent stuck at "Waiting for port to become available on 192.168.5.15:22", both a plain start and a 7-minute wait). This is the open item 2-R57 recorded for the busybox multicall subcommand probe. Consequences: the alpine **trim was skipped** (started, no SSH, `limactl stop --force`; the VM is Stopped, present) — the 2-R57 fstrim of this VM reclaimed nothing anyway (287 MiB at baseline) and the dev VM is 697 MiB. The snapshot, verify and all store work are unaffected.
6. **One cosmetic artifact in the nixos added-package list.** `nix_sys_pkgs` (the baseline nix branch) emits store-path names; one nixpkgs source path (`9i063…5j`) has no `-<digit>` boundary, so `added_packages` carries it and the count is 22 where 21 packages were added. The derivation count in the frame is 6 (the dev attrs) and `frame_installed` 45; left as-is (same parser as 2-R59's baseline record) and noted here.
7. **Order of the round, repeated from 2-R61b:** provision → capture → **verify** → retire. Gentoo's and nixos's container dev snapshots were trashed only after both verify records were written (the script now refuses to verify without the comparison snapshot, so a late re-run cannot overwrite a PASS).

---

## 6. Trim

| family | fstrim (guest) | instance dir (MiB) | disk file (MiB) | state |
|---|---|---|---|---|
| gentoo | `/boot` 424.9 MiB, `/` 3.9 GiB trimmed | 3,436 → 3,231 (−205) | 3,416 → 3,211 | Stopped |
| nixos-26.11 | `/` and `/boot` trimmed (fstrim log in `data/vm/trim-nixos-26.11.fstrim.txt`) | 5,327 → 5,057 (−270) | 5,307 → 5,036 | Stopped |
| alpine-3.24 | **not trimmed this round** — guest unreachable after restart (see §5.5); last fstrim 2-R57 | 697 (unchanged, stopped with `--force`) | — | Stopped |

`data/vm/trim-<family>.json` + `VM-trim.json` updated (`passes` appended for gentoo and nixos). Disk free 85 → 76 GiB after the three snapshots (≈1.9 GB on the host: alpine 192 MiB, gentoo, nixos), the rebuilt docs and cards.

---

## 7. Limits and blockers

- **Alpine VM trim skipped** (§5.5). The guest is stopped, present, with the dev frame installed; its snapshot is complete and verified. If the alpine VM must be usable again it needs the 2-R57 §7 root cause (the busybox multicall probe breaking the next boot) — an open item since 2-R57, not made worse here.
- **Gentoo `dev-vcs/git` is a `--nodeps` merge** (binhost USE skew). It runs and is captured; a future rebuild with a non-systemd binhost (or a local `USE=-keyring` build) would make it a clean merge.
- **`sys-apps/man-pages-posix` skew on gentoo** (VM 2013a, container 2017a-r1) is recorded, not fixed: the portage tree on the binhost serves 2013a.
- **`linux-headers` is `absent` in the alpine `dev_packages`** (the cloud image's `build-base` pulls `musl-dev` but not the linux-headers package) — recorded, same as any photo of the frame.
- **`data/graph/dev.db`** is still the 2-R48 container-era dev graph; regenerating it from the VM dev snapshots is a separate item (out of scope for 2-R61a/b/c).
- **macOS dev snapshot** (`macos-27.3-arm64-2026-12-25`, host-derived) untouched; it is the 9th family in the dev stores.
- The **system cards store** (`data/cards`, 12,877 cards) is unchanged by this round (verified by manifest hash) — the dev cards were built only with `--out data/cards-development`.
- The **host fseventsd** was still wedged at the end of the round; `limactl` works only through the sandbox wrapper. A host reboot (or root restarting `com.apple.fseventsd`) restores normal operation; nothing in the repo needs the wrapper.

---

## 8. Files

- **Snapshots** (git-ignored): `data/development/{alpine-3.24,gentoo,nixos-26.11}-arm64-2026-12-26/` (`programs/`, `os/man` + `os/{info,completions,docs,man-index,descriptions,package-db,licences}`, `programs.jsonl`, `subcommands/`, `raw/`, `devlog/`, `_snapshot.json` with `source: vm`, `vm`, `round: 2-R61c`, `frame`, `dev_packages`, `added_packages`, `docs_by_section`/`docs_files`, `frame_installed`, `doc_tooling`; `_image.txt` from the pin).
- **Retired** (moved to `~/.Trash`): `data/development/gentoo-arm64-2026-12-25`, `data/development/nixos-system-26.11-arm64-2026-12-25`, `data/cards-development/gentoo-arm64-2026-12-25`, `data/cards-development/nixos-system-26.11-arm64-2026-12-25`.
- **Stores** (git-ignored): `data/docs-development/{alpine,gentoo,nixos}` (VM records), `data/cards-development/{alpine-3.24,gentoo,nixos-26.11}-arm64-2026-12-26` (+ merged `_manifest.json`, `_build_stats.json`, `_gates.json`, `_cross_family_index.json` over 9 dev snapshots, 13,586 cards).
- **VM records**: `data/vm/{devprov,verify-dev}-{alpine-3.24,gentoo,nixos-26.11}.json`, `data/vm/trim-{gentoo,nixos-26.11}.json` + `.fstrim.txt`, `data/vm/devprov/{gentoo,nixos-26.11,alpine-3.24}/out/` (+ `devprov.log`), `data/vm/devprov/gentoo/predev/` (pre-crash pass 1 record + log + out).
- **Committed**: this report; `docs/2-research/data/program-surface/DEV-2R61c.json`, `DEV-verify-2R61c.json`, refreshed `DEV-inventory.json`, `DEV-frame.json`, `DEV-parse.json`, `DEV-cards.json`, `R-PROG-SUBCOMMANDS-{alpine,gentoo,nixos}.md`, `VM-trim.json`; `data/vm/devprov-*.json`, `data/vm/verify-dev-*.json`, `data/vm/trim-*`; `harvest/vm/{devframes.json,in_vm_provision_dev.sh,verify_dev.py}`.
- **Reproduce:** per canonical family: `ROUND=2-R61c sh harvest/vm/provision_dev.sh <canonical>` → `sh harvest/vm/capture_dev.sh <canonical>` → `ROUND=2-R61c python3 harvest/vm/verify_dev.py <canonical> [<snapshot> <comparison>]` (**before** retiring the container snapshot; nixos needs the comparison dir `data/development/nixos-system-26.11-arm64-2026-12-25` because its name carries `system`); then `python3 probes/docs/parse.py --dev --round 2-R61c`, `cards/build_cards.py --include-dev --out data/cards-development --index-only` + `--reuse-index`, `cards/check_cards.py --root data/cards-development --json docs/2-research/data/program-surface/DEV-cards.json`, `python3 harvest/dev_inventory.py --round 2-R61c`, `sh harvest/vm/trim.sh <canonical>`, and `parse.py --dev` once more so doc→card cross-links include the new cards. Note `--out data/cards-development` on the dev card build: without it `--include-dev` writes into the system store `data/cards`, where the dev snapshot names `gentoo-arm64-2026-12-26` / `nixos-26.11-arm64-2026-12-26` collide with the baseline VM snapshots.
