# 2-R48 — The development landscape: per-family dev frames, harvest, cards, docs, graph

| Field | Value |
|---|---|
| **Item** | Phase 1.x — the first deferred landscape: the **development dataset** (dev → os-services → package-manager). Spec §32.8 excluded development programmes from the baseline ("consider them in another dataset"); this round builds that dataset |
| **Status** | complete (7 frames fully harvested; **gentoo** frame partial: `dev-vcs/git`/`dev-build/cmake` blocked by the stage3 openrc/systemd conflict — §8). **8 dev snapshots, 8,721 programs, 8,721 cards (0 invalid), 180,604 options, 78,898 doc records (0 errors), 60,004 development-level pages, 1,198 probed git subcommands, dev graph 396,073 nodes / 923,484 edges, battery 26/29 (baseline battery unchanged)** |
| **Basis** | spec §32.8 (baseline frame), §12.3 (the OS dev-baseline table and the measured finding that Fedora `@Development Tools` ships no compiler); protocols `22` (dataset), `23` (cards), `24` (graph), `27` (documentation levels); `2-R40` (builder), `2-R41` (operational surface), `2-R45` (doc corpus: 46,548 pages, levels) |
| **Host** | macOS 27.3.1 arm64 (native, Xcode 27.3 at `/Applications/Xcode.app` + CLT at `/Library/Developer/CommandLineTools`); colima/docker images `ubuntu:26.04`, `debian:13`, `fedora:45`, `menci/archlinuxarm:latest`, `opensuse/tumbleweed:latest`, `gentoo/stage3:latest`, `nixos/nix:latest` (8 GiB container) |
| **Artifacts** | `docs/2-research/data/program-surface/DEV-{inventory,frame,parse,cards,graph,battery}.json`; snapshots `data/development/<family>-arm64-2026-12-25/` (git-ignored); cards `data/cards-development/`, docs `data/docs-development/`, graph `data/graph/dev.db` (git-ignored); code `harvest/prep-dev-*.sh`, `harvest/run_dev_family.sh`, `harvest/run_dev_family_nixos.sh`, `harvest/run_dev_subcommands.sh`, `harvest/harvest_macos_dev.py`, `harvest/organize_dev.py`, `harvest/dev_inventory.py`, `harvest/dev_git_seed.py`, `cards/merge_store_summary.py`, `cards/build_cards.py --include-dev`, `probes/docs/parse.py --dev`; amendment 22 §14 |

---

## 1. Verdict

**1. The development landscape is a second baseline, defined as "the baseline frame + the distro's
own development baseline + the dev documentation level", and it is where the `man2`/`man3` corpus
actually lives.** Eight families, **8,721 programs** (baseline: 9,174 in the same eight families),
**3,329 of them installed by the dev frame** and 120 doc-tooling programs; **78,898 manual pages**
(46,548 in the baseline corpus) of which **60,004 are development-level** (baseline 30,952) —
`man2` 3,843, `man3` 22,604, `man3ssl` 6,184, `man3ossl` 6,157, `man3pm` 5,968, `man3x` 3,603,
`man3p` 3,528, `man3posix` 882, `man2const` 2,216, `man3perl` 889, `man3tcl` 850, `man3ncurses` 702,
`mann` 445. Every Linux family now has the man2/man3 pages the baseline only got for three of them by
a fetch, and the pages come from the **dev packages** (build-essential/libc6-dev → manpages-dev,
man-pages) rather than a doc fetch.

**2. The frames are the spec's own dev baselines and nothing more** (§12.3 / R150): macOS = the Xcode
toolchain already present (CLT + XcodeDefault toolchain + Xcode `Developer/usr/bin` + the
`/usr/bin` `xcode_select` shims) with its man trees; Ubuntu/Debian = `standard`/`ubuntu-standard` +
`build-essential` + git + cmake + pkg-config + python3-dev + python3-pip + gdb + strace; Fedora =
`standard` + Development Tools + Development Libraries + **@c-development** (the group that carries
the compiler — the group set alone left gcc absent, exactly the finding §12.3 recorded) + git + cmake
+ python3-devel; Arch = `base-devel` + git + cmake + python + pkgconf + gdb + strace; openSUSE =
`base` + `enhanced_base` + `devel_basis` + git + cmake + gawk; Gentoo = stage3 toolchain + git +
cmake + pkgconf + gdb (blocked, §8); NixOS = one `nix-env -iA` call: the baseline profile plus gcc,
gnumake, cmake, pkg-config, python3, gdb and the doc packages (git is the image's `git-minimal`;
`nixpkgs.git` and `nixpkgs.binutils` cannot enter that profile — §8). Exact commands, resolved
versions and notes: `DEV-frame.json` / each snapshot's `_snapshot.json.frame`.

**3. git is complete up to the deny list.** git's own help prints only the ~20 "most commonly used"
commands; the parser alone found **7** subcommands. `git --list-cmds=builtins,main,others` (git
enumerating itself, recorded as the evidence) yields 165–184 names per family, of which
**1,198 of 1,214 were probed** (4 forms each: `--help`, `-h`, `help <sub>`, `<sub> help`);
**16 are missing and all 16 are the R-PROG-10 deny list** (`init`, `rm` on six Linux families;
`fsck`, `fsck-objects`, `mv`, `rm` on macOS) — a security contract, not an extraction miss. Gentoo
has no git (§8).

**4. Cards and docs come out clean.** 8,721 cards built with the unchanged builder (`--include-dev`,
`data/cards-development`), **8,721 valid / 0 invalid**, **180,604 options** (3,803 env vars, 1,580 config
paths), G8 span 8,721, description band 2,388; 78,898 doc records in 125 s with **0 errors**,
400/400 mandoc cross-check; the dev graph is **396,073 nodes / 923,484 edges** with 60,004
`describes_syscall` edges; the 29-query battery answers 26/29 on the dev graph (the 3 misses are
macOS `sort`/`tar`/`/etc/paths.d`, programs the Xcode frame does not contain). The baseline card
store, doc store, graph and battery are untouched (separate stores because the graph family key is
derived from the snapshot name and would collide: `ubuntu-26.04` vs `ubuntu-26.04`).

**5. Two harness bugs surfaced and were fixed** (they affect the baseline too, quantified in §7):
`harvest/organize.py` skipped **symlinked** man pages (tar SYMLINK members) — 2,232 pages on Ubuntu
alone, 17,532 across the six Linux baseline snapshots; `harvest/subcommands_report.py` wrote its
markdown into a non-existent path (`harvest/../../2-research/...`).

---

## 2. The frames, per family

| family | frame (matched_with) | doc packages | what the harvest ran | result |
|---|---|---|---|---|
| **macos** 27.3 | Xcode toolchain already present: `CommandLineTools/usr/bin` + `XcodeDefault.xctoolchain/usr/bin` + `Xcode.app/.../Developer/usr/bin` + the `/usr/bin` shims whose codesign id is `com.apple.dt.xcode_select.*` (clang, ld, make, git, swift, xcodebuild …) | none installed; man = CLT + Xcode + toolchain + **MacOSX SDK** `usr/share/man` (merged, first source wins) | `harvest/harvest_macos_dev.py` (native, R-PROG-10 contract, seatbelt profile) + `subcommands_macos.py` | 234 names (456 files), 15,140 pages |
| **ubuntu** 26.04 | `ubuntu-standard` (baseline parity), `build-essential`, `git`, `cmake`, `pkg-config`, `python3-dev`, `python3-pip`, `gdb`, `strace` | `man-db manpages manpages-dev manpages-posix manpages-posix-dev info bash-completion groff` | `prep-dev-ubuntu.sh` in `in_container.sh`; dpkg excludes removed; pre-frame packages reinstalled | 895 programs (+364 frame), 6,279 pages (man2 514, man3 1,730 incl. 882 `.3posix`) |
| **debian** 13 | `standard` task (baseline), `build-essential`, git, cmake, pkg-config, python3-dev, python3-pip, gdb, strace | `man-db manpages manpages-dev info bash-completion groff` | `prep-dev-debian.sh` | 874 programs (+498), 4,940 pages; `manpages-posix` absent from trixie (recorded) |
| **fedora** 45 | `standard` + **Development Tools** + **Development Libraries** + **@c-development** + git + cmake + python3-devel + gdb + strace | `man-db man-pages info bash-completion` | `prep-dev-fedora.sh`; `tsflags=nodocs` cleared, base packages reinstalled | 1,669 programs (+1,010), 5,275 pages; gcc 16.2.1 (a frame with only the two named groups had **no compiler**); no `man-pages-posix` in Fedora 45 |
| **arch** (linuxarm) | `base-devel`, git, cmake, python, pkgconf, gdb, strace | `man-db man-pages bash-completion` (+ `man-pages-posix`, supplied by the repo's `man-pages`) | `prep-dev-arch.sh`; `pacman -Syu --disable-sandbox`; doc packages in two calls (a missing `man-pages-posix` target aborts the whole transaction) | 1,932 programs (+407), 19,944 pages (as shipped 8,056) |
| **opensuse** TW | patterns `base` + `enhanced_base` (baseline) + `devel_basis`, git, cmake, gawk | `man man-pages man-pages-posix info bash-completion` | `prep-dev-opensuse.sh`; `rpm.install.excludedocs=no` | 1,115 programs (+506), 6,477 pages, man3p 882 |
| **gentoo** | stage3 toolchain (gcc 16.2.1, binutils, make, python) + `dev-vcs/git`, `dev-build/cmake`, `dev-util/pkgconf`, `dev-debug/gdb` | `sys-apps/man-pages`, `man-pages-posix`, `man-db`, `texinfo`, `bash-completion`, `gentoolkit` | `prep-dev-gentoo.sh`; `emerge-webrsync`, binhost, `ACCEPT_LICENSE=*` (man-pages-posix is freedist-masked) | **partial**: 1,476 programs (+20), 14,619 pages, **no git/cmake** (blocker §8) |
| **nixos** (26.11) | ONE `nix-env -iA`: baseline profile (core+default+network corePackages) + `gcc gnumake cmake pkg-config python3 gdb` | `man-pages man-pages-posix texinfoInteractive bash-completion zsh fish` | `prep-dev-nixos.sh` (`--memory 8g`); profile farm materialised into `/usr/share` | 526 programs (+524), 6,224 pages; git = image `git-minimal` 2.56.1 |

---

## 3. Inventory: programs, documentation, git

| Family | baseline programs | dev programs | frame-installed | doc tooling | docs files (as shipped → dev frame) | program | system | development | git sub nodes |
|---|---|---|---|---|---|---|---|---|---|
| macos | 1,566 | 234 | 0 | 0 | 0 → 15,140 | 1,449 | 1,196 | 12,495 | 172 |
| ubuntu | 695 | 895 | 364 | 40 | 0 → 6,279 | 1,280 | 1,318 | 3,681 | 167 |
| debian | 733 | 874 | 498 | 41 | 828 → 4,940 | 895 | 1,403 | 2,642 | 163 |
| fedora | 1,437 | 1,669 | 1,010 | 15 | 0 → 5,275 | 952 | 1,518 | 2,804 | 169 |
| arch | 1,600 | 1,932 | 407 | 9 | 8,056 → 19,944 | 1,411 | 1,889 | 16,644 | 182 |
| opensuse | 829 | 1,115 | 506 | 15 | 0 → 6,477 | 855 | 1,001 | 4,621 | 167 |
| gentoo | 1,476 | 1,476 | 20 | 0 | 7,788 → 14,619 | 1,163 | 1,111 | 12,345 | **0** (no git) |
| nixos | 838 | 526 | 524 | 0 | 0 → 6,224 | 810 | 642 | 4,772 | 178 |
| **total** | **9,174** | **8,721** | **3,329** | **120** | 16,672 → **78,898** | **8,815** | **10,078** | **60,004** | **1,198** |

- **macOS is small by construction**: the dev frame is the Xcode toolchain, not the OS (the baseline
  macOS frame, 1,566 programs, is the OS surface); its documentation is the largest single
  contribution because the **MacOSX SDK** man tree carries Apple's man2/man3.
- **The Linux dev frames are supersets of the baseline frame** (base + standard + dev); `arch` and
  `fedora` are the biggest because `base-devel`/`Development Tools` pull in perl, texinfo, boost,
  guile …; nixos is smaller than its baseline (526 vs 838) because the profile is minimal by design.
- `frame-installed` = not in the image's pre-prep census and not doc tooling. macOS reports 0 by
  construction (no package DB; all 234 are the frame) and NixOS 524/526 frame + 0 doc tooling (the
  store-derived package names do not match the doc-package list, so `added_for_docs` is 0 there);
  gentoo reports 0 doc tooling because `qfile` returned no owner (gentoolkit landed late in prep).
- Documentation files are counted from the stored `os/man` tree by the section in the **file name**
  (`foo.3pm` → 3pm, Tcl `*.ntcl` → development, perl pods → 3pm), not by directory.

### Documentation by level (protocol 27 classification, `DEV-parse.json`)

| level | baseline corpus (2-R45) | development landscape | what the dev frame adds |
|---|---|---|---|
| program (1, 1m, 1p, 6) | 6,387 | **8,815** | dev-tool man1 pages (git, gcc, cmake, gdb, make, …) |
| system (4, 5, 7, 8, 8p, 9) | 9,209 | **10,079** | 5/7/8 pages of the dev packages (git-config, gcc specs, cmake-*, curses) |
| development (2, 3, 3p, 3pm, 3const, 3type, 3ssl, n, ntcl, 9) | 30,952 | **60,004** | **every family now has man2/man3**: man2 — ubuntu 514, debian 502, fedora 502, arch 513, opensuse 515, gentoo 514, nixos 513, **macOS 270**; man3 — ubuntu 1,730 (+882 `.3posix`), debian 1,725, fedora 1,726, arch 6,725 (+882 `3p`), opensuse 1,743 (+882 `3p`), gentoo 3,304 (+882 `3p`), nixos 1,879 (+882 `3p`), **macOS 3,772** (+5,712 `3pm`, 850 `3tcl`, 852 `3x`, 445 `n`, 214 `ntcl`); arch adds 6,184 `3ssl` |
| **total** | **46,548** | **78,898** | +32,350 |

**macOS man2/3 exists — only inside Xcode.app.** The system `/usr/share/man` has none (baseline: 0/0,
"by design"). Under `Xcode.app/Contents/Developer/Platforms/MacOSX.platform/Developer/SDKs/MacOSX.sdk/usr/share/man`
there are **man2 270** and **man3 11,533** (plus mann 659, man3pm 5,712 perl pods, man3tcl 850,
man3G 230, man3x 852, man1 1,184, man8 854, man9 27). Merged with CLT (290 pages), Xcode Developer
(251) and toolchain (80) man trees the macOS snapshot carries **15,140 pages**; the merge keeps the
first source on a name collision (CLT > Xcode > toolchain > SDK) and `raw/meta/docs_sources.tsv`
records the four tree sizes (CLT 290 / xcode 251 / toolchain 80 / sdk 14,821).

---

## 4. git — the subcommand stress case

| family | git version | `--list-cmds` candidates | probed nodes | missing (deny list) | forms per sub |
|---|---|---|---|---|---|
| arch | 2.98.0 | 184 | **182** | init, rm | 4 |
| nixos | 2.56.1 (image git-minimal) | 180 | **178** | init, rm | 4 |
| macos | 2.54.0 (Apple Git-157) | 176 | **172** | fsck, fsck-objects, mv, rm | 3 (`--help`, `-h`, `help <sub>`) |
| fedora | 2.98.0 | 171 | **169** | init, rm | 4 |
| ubuntu | 2.53.0 | 169 | **167** | init, rm | 4 |
| opensuse | 2.98.0 | 169 | **167** | init, rm | 4 |
| debian | 2.47.3 | 165 | **163** | init, rm | 4 |
| gentoo | — | — | **0** | frame blocked (§8) | — |
| **total** | | **1,214** | **1,198** | 16 (all deny-listed) | |

- `git --help` / `git -h` list only the common commands: the tolerant parser found **7** git
  subcommands (`am gc hook mv push show …`). The fix is enumeration by the program itself
  (`harvest/dev_git_seed.py`, evidence `{"strategy": "list-cmds", "argv": "git --list-cmds=builtins,main,others"}`).
- Depth-1 only: git's subcommand help prints usage, not a sub-subcommand table, so no depth-2 nodes
  (the deny list is also checked on the subcommand token).
- Each subcommand stores 4 forms (`<sub> --help`, `<sub> -h`, `help <sub>`, `<sub> help`); `-h` is
  the form that carries the option table (`git commit -h` = 3.5 KB usage with 30+ options);
  `--help` and `help <sub>` open the man page (rc 0, man output where the pager can render it,
  timeouts where it cannot).

**Subcommand surface of the whole dev dataset**: 220 programs have a `sub/` tree, **2,822 depth-1
nodes** and 174 depth-2 nodes; top contributors ubuntu `busybox` 242, arch git 182, nixos git 178,
macos git 172, fedora git 169, opensuse 167, debian 163, `coreutils` 97, `loginctl` 23, `pip` 17,
`xcodebuild` 12, `scalar` 9, and the Xcode `swift-*`/`xcresulttool` families (2–33 each).

---

## 5. Cards

`cards/build_cards.py --include-dev` (discovery extended to `data/development/*`; two passes — 7
families, then NixOS with `--reuse-index` — merged by `cards/merge_store_summary.py`), store
`data/cards-development/`:

| snapshot | cards | valid | options | G8 span | G8 desc | short of 400 | provenance records |
|---|---|---|---|---|---|---|---|
| arch | 1,932 | 1,932 | 24,354 | 1,932 | 385 | 1,545 | 29,095 |
| debian | 874 | 874 | 20,455 | 874 | 378 | 495 | 13,239 |
| fedora | 1,669 | 1,669 | 27,631 | 1,669 | 411 | 1,256 | 25,105 |
| gentoo | 1,476 | 1,476 | 21,386 | 1,476 | 320 | 1,154 | 22,279 |
| macos | 234 | 234 | 11,555 | 234 | 73 | 161 | 3,636 |
| nixos | 526 | 526 | 14,135 | 526 | 169 | 356 | 7,971 |
| opensuse | 1,115 | 1,115 | 23,006 | 1,115 | 289 | 825 | 16,777 |
| ubuntu | 895 | 895 | 38,082 | 895 | 363 | 532 | 13,516 |
| **total** | **8,721** | **8,721** | **180,604** | **8,721** | **2,388** | **6,324** | **131,618** |

- `cards/check_cards.py --root data/cards-development`: **8,721 valid, 0 invalid**, every required field
  record present, `_build_stats` 8,721 rows, `_gates` 8 snapshots; 3,803 env-var records and 1,580
  config-path records (the 2-R41 operational surface reproduces on dev tooling: gcc/git/cmake/gdb
  man pages are ENVIRONMENT/FILES-rich).
- The card's option list is the **program-level** surface: git's card carries 25 options (the
  `git(1)` page) and **1,336 `subhelp` files** in `coverage` — subcommand option tables are stored in
  `programs/git/sub/` and counted, but not converted into options (a card per subcommand is the
  open extension; §8).
- 6,324 cards are below the 400-word description band (2,388 in band = the synth-eligible set); the
  same distribution as the baseline (median 144 words, p90 981).

---

## 6. Docs parse and graph

- `probes/docs/parse.py --dev` (family list of snapshots under `data/development`, output
  `data/docs-development/<family>/`): **78,898 records, 0 errors, 125 s wall (7 workers), 9.65 ms/page**;
  184,639 options on 8,094 command pages; `see_also` 109,159 resolved / 93,012 stubs; cross-links:
  6,347 pages attached to a card, 271 config paths, 62 knobs; `mandoc -T tree` 400/400.
- Levels: program 8,815 / system 10,079 / development 60,004 (per-family in §3).
- Graph `GRAPH_DOCS=data/docs-development GRAPH_CARDS=data/cards-development GRAPH_DB=data/graph/dev.db`:
  **396,073 nodes / 923,484 edges** in 314 s + 63 s semantic (TF-IDF), db 4.19 GB. Node types: option
  180,604, doc 90,565 (78,898 corpus pages + card-level doc sources), value 53,807, positional 3,517,
  operation 31,326, program 8,721, api 25,201, config 492, envvar 463, knob 49, level 3. Edges:
  has_option 180,604, documented_by 144,331, resolves_to 125,002, see_also 109,159, equivalent_to
  93,676, belongs_to_level 78,898, describes_syscall 60,004, documents 6,347, describes_format 271,
  describes_knob 62, reads_env 3,803, reads_config 1,580.
- **Battery**: 29 queries, **26 answered** on the dev graph vs 28 on the baseline
  (`data/graph/battery.json`, untouched). The 3 misses are macOS-only questions (Q6 `sort` see-also,
  Q9 `tar --zstd` on macOS, Q13 `/etc/paths.d`) — `sort`/`tar` are OS programs, not in the Xcode frame.
  The dev graph is a separate db: graph node ids are `bin:<name>@<family-key>` and the family key is
  derived from the snapshot name, so a combined graph would merge `dev` and `baseline` cards of the
  same family.
- **Combined view**: baseline + dev = 18,224 cards (9,503 + 8,721), 287,105 options, 125,446 doc
  pages, 90,956 development-level pages.

---

## 7. Harness: what was reused, what changed

**Reused unchanged**: `harvest/in_container.sh` (census, owner lookup, doc tarballs, 10 help forms),
`harvest/probe_subcommands.sh` + `extract_subcommands.py` + `organize_subcommands.py` (4 subcommand
forms, depth 2), `harvest/subcommands_macos.py`, `harvest/organize.py`,
`harvest/organize-nixos.py`, `harvest/organize_subcommands.py`.

**New** (`2-R48`):
- `harvest/prep-dev-{ubuntu,debian,fedora,arch,opensuse,gentoo,nixos}.sh` — the eight frames. Each
  writes `raw/meta/dev_frame.txt` (family, image, matched_with, docs_packages, notes),
  `dev_packages.tsv` (resolved versions, `absent` recorded), `docs_before.tsv` (pre-frame section
  counts) and the image identity.
- `harvest/run_dev_family.sh` — phase 1 harvest + phase 2 subcommand pass **in one container**
  (the frame is installed once, `git --list-cmds` seeding between them), then host organize.
  `harvest/run_dev_family_nixos.sh` is the same for NixOS (`organize-nixos.py`).
  `harvest/run_dev_subcommands.sh` re-runs only the subcommand pass for a finished snapshot.
- `harvest/harvest_macos_dev.py` — the macOS dev frame (Xcode toolchain dirs + `/usr/bin`
  `xcode_select` shims, codesign identity as owner, four man trees merged, same R-PROG-10 contract
  and seatbelt profile as `harvest_macos.py`).
- `harvest/organize_dev.py` — writes `frame`, `dev_packages`, `docs_by_section{as_shipped,after}`,
  `frame_installed`, `doc_tooling`; **redefines `added_for_docs`** (in a dev snapshot it means
  "owned by a documentation package", because the frame itself is installed by prep).
- `harvest/dev_inventory.py` — `DEV-inventory.json` / `DEV-frame.json` (tables in §3–§4).
- `harvest/dev_git_seed.py` — merges `git --list-cmds` into the candidates (both layouts).
- `cards/build_cards.py --include-dev` (dev root, `--snapshots` accepts the 2026-12-25 snapshots),
  `cards/merge_store_summary.py`; `probes/docs/parse.py --dev` (`data/docs-development`, `DEV-parse.json`);
  `probes/graph/graph.py` `GRAPH_DOCS` env override.

**Bugs fixed (affect the baseline harness too)**:
1. `organize.py` skipped tar **SYMLINK/LNKTYPE** members. Debian/Ubuntu/Fedora/Arch re-export man
   pages as symlinks (`rust-*-`, `*-gnu-*`, POSIX `.2const`), so a dev ubuntu snapshot lost 2,089
   pages (man2 860→498). Fixed: links are dereferenced against the extracted target (chains up to 8,
   `SameFileError` tolerated for case-insensitive hosts). Impact on the **existing baseline** tars:
   arch 7,067, gentoo 6,874, fedora 1,305 (incl. 1,171 hardlinks), opensuse 1,224, debian 579,
   ubuntu 483, nixos 0, macos 0 = **17,532 man pages** (plus ~2,400 bash-completion symlinks) were
   not stored. The dev snapshots have them; the baseline was **not** re-organized here (it would move
   the R45 numbers) — a re-run of `organize.py` + `parse.py` + graph on the 8 baseline snapshots is
   the follow-up.
2. `harvest/subcommands_report.py` computed its markdown path as `harvest/../../2-research/...`.

---

## 8. Limits and blockers

- **gentoo (partial frame)**: `dev-vcs/git` and `dev-build/cmake` could not be installed — the
  binhost packages pull `sys-apps/systemd`, soft-blocked by the stage3's `sysvinit`/`openrc`
  (`emerge` error "packages which cannot be installed at the same time", log in the snapshot's
  `raw/harvest.log`). What landed: stage3 toolchain (gcc 16.2.1, make, binutils, python 3.13),
  `dev-util/pkgconf`, and the doc packages (man-pages 6.17, man-pages-posix 2017a, man-db, texinfo,
  bash-completion, gentoolkit) — so the **development doc level is complete** (12,345 pages) but the
  program surface has no git/cmake/gdb and **no git subcommand coverage**. A `USE=-systemd` source
  build is the retry, timeboxed out.
- **nixos**: `nixpkgs.git` conflicts with the image's `git-minimal` (share/bash-completion/
  completions/git-prompt.sh) and `nixpkgs.binutils` conflicts with gcc-wrapper's binutils-wrapper
  (`bin/gprof`); both are dropped from the frame (git is present as git-minimal 2.56.1, so its 178
  subcommands were probed). The nixos card pass reused the 7-family cross-family index
  (`--reuse-index`) — consensus annotation for nixos cards sees those 7 families.
- **arch**: `man-pages-posix` is not a package in the Arch Linux ARM repo; the POSIX pages present
  (man0p 82 / man1p 175 / man3p 882) come with `man-pages`. A missing pacman target aborting the
  whole transaction cost one run (fixed by installing doc packages separately).
- **fedora**: `man-pages-posix` does not exist (R45 finding holds); a frame with only Development
  Tools + Development Libraries has **no compiler** on Fedora 45 — `@c-development` (or `gcc`) must
  be named explicitly.
- **debian 13**: `manpages-posix(-dev)` absent from trixie (recorded in `dev_packages.tsv`).
- **macOS**: the SDK man tree is a duplicate of many baseline man1/man4/man5/man7/man8 pages plus
  the unique man2/man3/perl/Tcl pages; the four trees were merged with first-source-wins, so a
  collision keeps the CLT/Xcode page. Apple's man pages are proprietary (`redistribute: false`).
- **Deny list** (R-PROG-10) removes `init`/`rm`/`mv`/`fsck*` from git's subcommands (16 of 1,214)
  and the package-manager subcommands (`apt`, `dnf`, `pacman`, `zypper`, `emerge`) by design.
- **Case-insensitive host fs**: two man pages whose names differ only in case (`PAM.7.gz` /
  `pam.7.gz`) cannot both be stored on APFS; the second is skipped (the baseline has the same
  property).
- **Subcommands are not cards**: subcommand help is stored and counted (`coverage.subhelp`), but a
  card per subcommand (`git commit` with its 30+ options) is not built — the options of git's 1,198
  subcommands are outside the 180,604 counted options.
- **Not in this round**: Alpine (a container-extension target, not a host family), package-manager
  and os-services landscapes (the next two deferred datasets).

---

## 9. Files

- **Snapshots** (git-ignored): `data/development/{macos-27.3,ubuntu-26.04,debian-13,fedora-45,arch,opensuse-tumbleweed,gentoo,nixos-system-26.11}-arm64-2026-12-25/`
  (`programs/`, `os/man`, `subcommands/`, `programs.jsonl`, `_snapshot.json` with `frame`,
  `dev_packages`, `docs_by_section`, `_image.txt`, `devlog/`).
- **Derived** (git-ignored): `data/cards-development/` (8,721 cards), `data/docs-development/` (78,898 records),
  `data/graph/dev.db` + `data/graph/dev/{battery,coverage}.json`.
- **Committed**: this report; `DEV-{inventory,frame,parse,cards,graph,battery}.json`; the scripts of
  §7; amendment 22 §14 (the dev dataset: what it is, its frame rule, `added_for_docs` meaning,
  store names); `harvest/organize.py` and `harvest/subcommands_report.py` fixes.
- **Reproduce**: `sh harvest/run_dev_family.sh <family> <image> <owner> <snapshot>` per family
  (macOS: `harvest/harvest_macos_dev.py`, organize, `subcommands_macos.py candidates|probe|jsonl`),
  then `cards/build_cards.py --include-dev --out data/cards-development`, `cards/check_cards.py --root data/cards-development`,
  `probes/docs/parse.py --dev`, `GRAPH_DOCS=... probes/graph/build_graph.py`, `run_battery.py`,
  `harvest/dev_inventory.py`.
