# 2-R51 — The capability matrix probe: capability classes, per-family satisfaction, gap installability

| Field | Value |
|---|---|
| **Item** | Phase 1.x — the probe protocol `31` §6 requires **before any normalization install**: the capability matrix (capabilities × 8 families × {satisfied as-shipped, satisfied by equivalent, gap→installable package, no_equivalent}) |
| **Status** | **complete, analysis only — 0 installs.** Name presence matrix 5,048 names × 8 families × {baseline, dev}; **5,048 derived name classes** + **89 curated capability classes** (170 member names, 156 present); coverage **552 as-shipped / 35 by equivalent / 125 gap** of 712 capability-family pairs; **97 gaps fillable, 13 no_equivalent, 15 unmeasured**; graph doc nodes rebuilt (46,548 → **63,216** corpus nodes) |
| **Basis** | protocol `31` v0.1 (commit e4a11ca: capability = function, §3 satisfaction rule, §5 class sources, §6 the probe); `2-R48` (dev frames, 8,721 programs), `2-R40`/`2-R41` (baseline cards, 9,503 programs), `2-R49` (doc erratum 63,216), `2-R50` (package universes per family + Debian Contents), `2-R45` (label map), graph `cards-full.db` equivalent_to + implementation classes |
| **Host** | macOS 27.3.1 arm64; no container was started, nothing was installed |
| **Artifacts** | `docs/2-research/data/program-surface/CAP-{matrix,classes,gaps}.json`; code `probes/capabilities/{matrix,classes,gaps,universe}.py` + the curated bridge list `probes/capabilities/curated_bridges.json` |

---

## 1. Verdict

**1. The name is not the capability: the 8 families share only 173 of 5,048 names (3.4 %), and a
name matrix therefore scores 17–39 % coverage where the capability matrix scores 73–96 % — with
nothing installed.** The union of baseline + dev cards over the 8 families is **5,048 names**;
**3,135 (62.1 %) exist on exactly one family**, **173 on all eight** (Jaccard 0.279, `2-R51`
matrix §2). Grouped into the **89 curated capability classes** (§2 of this report), **48 are
shipped on all 8 families and 52 satisfy all 8 with no install** (35 capability-family pairs are
satisfied *by an equivalent*: `vm_stat` for `free` on macOS, `ip`/`ss` for `ifconfig`/`netstat`,
`launchctl` for `systemctl`, `otool` for `readelf`/`ldd`, `gmake`, `rc-service`, `kmutil`,
`systemd-inhibit` for `caffeinate`…). Per family, **satisfied now: macOS 95.5 %, NixOS 85.4 %,
Arch 83.1 %, Gentoo 83.1 %, Fedora 82.0 %, Debian 80.9 %, Ubuntu 76.4 %, openSUSE 73.0 %.**

**2. There are 89 capability classes in the curated layer and 5,048 in the derived layer; both are
exported and counted.** Derived (§3a): one class per name, with the graph's implementation class
per family — **166 names carry more than one implementation class** across the 8 families (GNU vs
BSD vs busybox vs uutils vs gawk vs mawk), backed by **58,053 option-level `equivalent_to` edges**
(baseline; 93,676 in the dev graph) and **9,503 `in_class` edges**. The graph has **no
program-level `equivalent_to` edge** — cross-name equivalence exists only in the curated layer.
Curated (§3b): **89 classes, 170 member names, 156 present in some card, 165 names covered, 38
merging two or more names, 51 single-name, 59 full equivalence / 30 partial.**

**3. The gap set is 125 capability-family pairs (17.6 % of 712), and 97 of them (77.6 %) are
fillable from the family's own repository — one package each.** 13 are `no_equivalent` and 15 are
unmeasured (Gentoo). Filling everything installable takes the families to **97.8 % each (macOS
98.9 %)**; what remains is two capability classes with no Linux counterpart at all
(`desktop-script-bridge` = AppleScript/OSA, `code-sign-assessment` = Gatekeeper `spctl`) and, on
macOS, one (`mandatory-access-control-label` = SELinux/AppArmor labels). **The `no_equivalent`
residue is 13 of 712 pairs = 1.8 %.**

**4. What normalization buys, in installs: 19 packages on Ubuntu instead of 4,153.**
Ubuntu ships 895 of the 5,048 names (17.7 %); to reach *name* parity it would need 5,048 − 895 =
**4,153 installs**. The capability probe finds **21 gaps on Ubuntu, 19 of them one package each**
(`xclip`, `xdg-utils`, `lsb-release`, `libglib2.0-bin`, `attr`, `espeak-ng`, `libsecret-tools`,
`recoll`, `grim`, `jq`, `zstd`, `unzip`, `iproute2`, `iputils-ping`, `openssh-client`, `gpg`,
`time`) — **19 installs for 97.8 % capability coverage**. The installs are *not* done here;
`data/normalized/` is built only from this gap list.

**5. The biggest gaps are the desktop/Apple-only capabilities, and they are the same seven
everywhere.** `clipboard-copy`, `clipboard-paste`, `text-to-speech`, `desktop-script-bridge`,
`spotlight-content-search`, `code-sign-assessment`, `screen-capture` each miss on **7 of 8
families** — because the capability was defined from a macOS tool (`pbcopy`, `say`, `osascript`,
`mdfind`, `spctl`, `screencapture`). Five of the seven are fillable on every Linux family with one
package (`xclip`, `espeak-ng`, `recoll`, `grim`); the two Apple-only ones are the residue. Of the
Linux-native capabilities, the gaps are mundane and thin: `zstd`/`unzip`/`time`/`hostname`/`ping`
missing from one or more images, `kernel-parameter` on Fedora (`procps-ng`), `memory-usage` and
`list-processes` on Fedora (`procps-ng`), `shared-lib-deps` on NixOS (`glibc`).

**6. The satisfaction rule works as written and only needs one clarification: "as-shipped" is per
canonical name, "by equivalent" is when only a bridged name is present.** 552 pairs as-shipped, 35
by equivalent, 125 gap. 46 of the 552 as-shipped pairs (8.3 %; 6.5 % of all 712) are present only
in the **dev** frame (macOS `otool`, `make`, `cc`; Ubuntu `patch`, `diff`…): the protocol §3.1
clause "or the dev frame for development capabilities" is load-bearing.

**7. Every 8-family gap that is fillable is matched by exact package name in the 8 repository
universes; the Debian Contents index was the fallback and ended up needed for none of the 97.**
**318,326** names across the 8 universes were loaded (Ubuntu 83,514, Debian 68,294, Fedora 68,029
distinct names of 83,451 entries, openSUSE 51,134, Arch 13,665, NixOS 24,887 top-level attrs of
105,450 paths, macOS Homebrew 8,803, Gentoo **0 — the tree was not archived**). The probe recorded
one package per installable gap; the Contents lookup (`usr/bin/<cmd>` → package) is in the harness
and informed the hints (it is how `ifconfig` → `net-tools` was found before the hint was added),
but the final run matched all 97 by name.

**8. The graph now carries the corrected doc corpus.** Rebuilt from `data/docs` (63,216 manifests):
**doc corpus nodes 46,548 → 63,216**, doc nodes (incl. card-sourced) 60,440 → 77,108, nodes
249,992 → 272,726, edges 627,368 → 675,725; programs 9,503 and `equivalent_to` 58,053 unchanged,
so every number in §1–§3 still refers to the same graph. 44.4 s + 23.1 s (TF-IDF) build.

---

## 2. Name presence matrix (`CAP-matrix.json`)

Read from the card directories themselves: `data/cards/<family>-arm64-2026-12-23/<name>/` and
`data/cards-development/<family>-arm64-2026-12-25/<name>/`. 8 families (macOS, Ubuntu, Debian, Fedora,
Arch, openSUSE, Gentoo, NixOS; Alpine is the 9th family, baseline only, no dev frame).

| family | baseline cards | dev cards | union (name has ≥1 card in either frame) | dev-only | baseline-only |
|---|---|---|---|---|---|
| macOS 27.3 | 1,566 | 234 | 1,791 | 225 | 1,557 |
| Ubuntu 26.04 | 695 | 895 | 895 | 200 | 0 |
| Debian 13 | 733 | 874 | 874 | 141 | 0 |
| Fedora 45 | 1,437 | 1,669 | 1,674 | 237 | 5 |
| Arch (arm) | 1,600 | 1,932 | 1,950 | 350 | 18 |
| openSUSE TW | 829 | 1,115 | 1,119 | 290 | 4 |
| Gentoo | 1,476 | 1,476 | 1,476 | 0 | 0 |
| NixOS 26.11 | 838 | 526 | 883 | 45 | 357 |
| **8 families** | **9,174** | **8,721** | **5,048 names** | | |

(9,503 baseline cards including Alpine's 329, which has no dev frame; 8,721 dev cards = 2-R48.)

Membership histogram (families in which the name has a card in either frame):

| families | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 |
|---|---|---|---|---|---|---|---|---|
| names | **3,135** | 723 | 274 | 318 | 99 | 174 | 152 | **173** |

Baseline-only histogram (for comparison with 2-R47): 2,829 names on one family, 144 on all eight,
592 in no baseline family. Baseline ∩ dev per family is large where the dev frame is a superset of
the baseline (Ubuntu 695 ⊂ 895, Debian 733 ⊂ 874, Arch 1,600 ⊂ 1,932) and small on macOS
(dev 234 of which 225 are new) — the dev frames are *additive*, as protocol 22 intended.

---

## 3. Capability classes (`CAP-classes.json`)

### 3a. Derived from the graph (name classes + implementation classes)

`data/graph/cards-full.db` (baseline, 9,503 program nodes) and `data/graph/dev.db` (dev, 8,721):
`in_class` 9,503 (every program in exactly one class), `equivalent_to` **58,053** baseline /
**93,676** dev — all `deduced`, option-level (`bin:<name>@<host>/option/<label>` stars per label,
"same-(name,label)-across-hosts"). Implementation classes over the baseline: `unknown` 6,030,
`gnu` 1,757, `bsd` 1,279, `busybox` 307, `uutils` 109, `gawk` 15, `mawk` 6.

Derived classes = one per name (5,048), each with the families it is on, its implementation class
per family, aliasing (`kind: alias`, `owner` = package that owns the real binary — e.g. Arch's
`awk` is an alias of `gawk`) and its option-level edge count:

- **166** name classes have **more than one implementation class** across families (the option
  delta the cards hold: `awk` = gawk/mawk/bsd/busybox; `grep`/`sed`/`find`/`tar`/`ls`/`ps` = gnu +
  bsd + busybox + uutils; `curl`, `iconv`, `plist` = bsd vs unknown);
- **998** names carry option-level `equivalent_to` edges (the supergraph's reach);
- 1,789 full (one known class), 166 partial (class differs), 3,093 unknown (class not identified).

There is **no program-level `equivalent_to` edge**, so the derived layer cannot merge two names:
it is the honest "names before normalization" reference.

### 3b. Curated bridges (T5) — `probes/capabilities/curated_bridges.json`

89 entries, each `capability:<kebab>` = a **function** (protocol 31 §1–2), with `name`,
`canonical` (the name the as-shipped test looks for; `*` = any member, for per-family-native
tools), `members[]` with `equivalence full|partial` + a note per member, `fill_hints` (package
names that differ from the command), and evidence generated from the data (families per member,
implementation classes, option-edge count).

- **170 member names, 156 present** in the cards; **165 distinct names** covered (3.3 % of the
  5,048, i.e. the core cross-OS surface, by intent a *starter* list per the task);
- **38 classes merge ≥2 names** (`awk/gawk/mawk/nawk`; `grep/egrep/fgrep`; `sed/gsed`;
  `find/gfind`; `tar/gtar/bsdtar`; `xz/unxz/xzcat`; `sha256sum/shasum/sha256`;
  `md5sum/md5`; `pbcopy/xclip/wl-copy`; `otool/readelf/objdump`; `launchctl/systemctl/service/rc-service`;
  `pkgutil/dpkg/rpm/pacman/qlist/nix`; `sw_vers/lsb_release`; `defaults/gsettings`…);
  **51 are single-name** (`sort`, `ls`, `cp`, `mv`, `ln`, `rm`, `chmod`, `chown`, `chgrp`, `date`,
  `diff`, `apply-patch`, `make`, `cc`, `df`, `du`, `ps`, `kill`, `man`, `less/more`…);
- **59 full / 30 partial.** Partial where a sub-function genuinely differs: `bsdtar` vs GNU
  incremental, `free` vs `vm_stat`, `ifconfig` vs `ip`, `netstat` vs `ss`, `less` vs `more`,
  `shasum`, `md5`, `time`, `readlink`, `stat -f/-c`, `otool`/`readelf`, `codesign`/`gpg`,
  `launchctl`/`systemctl`, `diskutil`/`lsblk`, `sw_vers`/`lsb_release`, `defaults`/`gsettings`,
  `xattr`/`getfattr`, `say`, `security`/`secret-tool`, `mdfind`, `plutil`/`jq`,
  `chcon/restorecon/getenforce/aa-status`, `kmutil`, `caffeinate`/`systemd-inhibit`,
  `spctl`, `screencapture`/`grim`/`scrot`;
- **6 members are absent from every card** (they are the Linux-side names that exist as packages
  only): `xclip`, `wl-copy`, `wl-paste`, `restorecon`, `getenforce`, `setenforce`, `aa-status`,
  `grim`, `scrot`, `import`; plus `apk` and `brew`, the two uncarded managers of 2-R50 §8.

---

## 4. Coverage per family (`CAP-gaps.json`)

Rule (protocol 31 §3): **as-shipped** = the canonical name has a card in the family's baseline or
dev frame (dev-only is flagged); **by equivalent** = the canonical name is absent but another
member of the capability has a card (the bridge did the work); **gap** = no member present.

| family | name classes present (of 5,048) | as-shipped | by equivalent | gap | gap: installable | gap: no equivalent | gap: unmeasured | satisfied now | after fills |
|---|---|---|---|---|---|---|---|---|---|
| macOS 27.3 | 1,791 (35.5 %) | 79 | 6 | 4 | 3 | 1 | 0 | 95.5 % | 98.9 % |
| Ubuntu 26.04 | 895 (17.7 %) | 65 | 3 | 21 | 19 | 2 | 0 | 76.4 % | 97.8 % |
| Debian 13 | 874 (17.3 %) | 68 | 4 | 17 | 15 | 2 | 0 | 80.9 % | 97.8 % |
| Fedora 45 | 1,674 (33.2 %) | 68 | 5 | 16 | 14 | 2 | 0 | 82.0 % | 97.8 % |
| Arch (arm) | 1,950 (38.6 %) | 67 | 7 | 15 | 13 | 2 | 0 | 83.1 % | 97.8 % |
| openSUSE TW | 1,119 (22.2 %) | 62 | 3 | 24 | 22 | 2 | 0 | 73.0 % | 97.8 % |
| Gentoo | 1,476 (29.2 %) | 71 | 3 | 15 | 0 | 0 | 15 | 83.1 % | 83.1 % |
| NixOS 26.11 | 883 (17.5 %) | 72 | 4 | 13 | 11 | 2 | 0 | 85.4 % | 97.8 % |
| **all 8 — 712 pairs** | 10,662 present pairs of 40,384 (26.4 %) | **552** | **35** | **125** | **97** | **13** | **15** | 82.4 % | 96.1 % |

- **as-shipped frame**: 552 pairs, of which **46 are satisfied only through the dev frame**
  (macOS `otool`, `make`, `cc`, `nm`, `strings`, `strip`; Ubuntu/Debian/Arch/openSUSE `diff`,
  `patch`, `time`; NixOS `gcc`, `make`, `systemctl`); the baseline-only count is 506.
- **partial inside satisfied**: 37 as-shipped pairs and 34 by-equivalent pairs are *partial*
  equivalences (the resolver must surface the option delta when the intent needs it).
- Capability-level: **52 of 89 have no gap anywhere**, 37 have at least one gap; no capability is
  unsatisfied on all 8. `as-shipped` on all 8 = 48; satisfied on all 8 = 52; satisfied+fillable on
  all 8 = 74.

The 35 **by-equivalent** pairs (the entire yield of the curated layer at family resolution):

| capability | family | asked | present instead | equivalence |
|---|---|---|---|---|
| `memory-usage` | macOS | `free` | `vm_stat` | partial |
| `net-interface-config` | Debian, Arch | `ifconfig` | `ip` | partial |
| `net-socket-list` | Debian, Arch | `netstat` | `ss` | partial |
| `http-fetch` | Ubuntu, Debian | `curl` | `wget` | partial |
| `pager` | Ubuntu | `less` | `more` | partial |
| `open-file-url` | Fedora | `open` | `xdg-open` | full |
| `inspect-object-file` | macOS | `readelf` | `otool` | partial |
| `shared-lib-deps` | macOS | `ldd` | `otool` | partial |
| `code-sign` | Fedora, Arch, openSUSE, Gentoo, NixOS | `codesign` | `gpg` | partial |
| `plist-edit` | NixOS | `plutil` | `jq` | partial |
| `service-control` | macOS / Gentoo | `systemctl` | `launchctl` / `rc-service` | partial |
| `block-device-list` | macOS | `lsblk` | `diskutil` | partial |
| `os-version` | openSUSE | `sw_vers` | `lsb_release` | partial |
| `settings-store-write` | Fedora, Arch | `defaults` | `gsettings` | partial |
| `extended-attrs` | Fedora, Arch, Gentoo, NixOS | `xattr` | `getfattr` | partial |
| `keychain-secret-store` | Arch | `security` | `secret-tool` | partial |
| `kernel-module-control` | macOS | `modprobe` | `kmutil` | partial |
| `prevent-sleep` | Ubuntu, Debian, Fedora, Arch, openSUSE, NixOS | `caffeinate` | `systemd-inhibit` | partial |

---

## 5. Gap installability (light probe, no install)

Method: candidate = the capability's `fill_hints` (family-specific first, then `*`) followed by its
member names; matched **exactly** against the family's own repository universe from `2-R50`
(names only), plus a Debian Contents (`usr/bin/<cmd>` → package) lookup for Ubuntu/Debian. First
hit is recorded as the package; nothing is executed.

| universe | names loaded | source |
|---|---|---|
| Ubuntu | 83,514 | `apt-pkgnames.txt` |
| Debian | 68,294 | `apt-pkgnames.txt` + `Contents-arm64.gz` (1,832,260 path lines) |
| Fedora | 68,029 distinct (83,451 entries) | `dnf-repoquery.txt` (name-epoch:version-release.arch) |
| openSUSE | 51,134 | `zypper-pa.txt` |
| Arch | 13,665 | `pacman-sl.txt` |
| NixOS | 24,887 top-level attrs (105,450 attr paths) | `nix-nixpkgs-qa.txt` |
| macOS | 8,803 formulae | Homebrew `formula_names.txt` (API cache, 2-R46) |
| Gentoo | **0** | tree not archived (count 33,683 only, 2-R50 §9) |

**97 installable gaps** — every one a single package (see `CAP-gaps.json` →
`gaps_by_family[family][].package`). Top gaps by number of families missing:

| capability | gap families | equivalence | fill path per family |
|---|---|---|---|
| `clipboard-copy`, `clipboard-paste` | 7 | full | `xclip` (all Linux) / `nixpkgs.xclip`; Gentoo unmeasured |
| `text-to-speech` | 7 | partial | `espeak-ng` (all Linux) / `nixpkgs.espeak` |
| `desktop-script-bridge` | 7 | partial | **no_equivalent** (6) — AppleScript has no Linux counterpart |
| `code-sign-assessment` | 7 | partial | **no_equivalent** (6) — no Linux Gatekeeper |
| `screen-capture` | 7 | partial | `grim` (5) / `nixpkgs.grim` |
| `spotlight-content-search` | 7 | partial | `recoll` (4), `plocate` (openSUSE), `nixpkgs.recoll` |
| `keychain-secret-store` | 6 | partial | `libsecret-tools` (deb/ubu), `libsecret` (fed), `secret-tool` (suse), `nixpkgs.libsecret` |
| `open-file-url` | 6 | full | `xdg-utils` (4) / `nixpkgs.xdg-utils` |
| `os-version` | 6 | partial | `lsb-release` / `lsb_release` (fedora) / `nixpkgs.lsb-release` |
| `plist-edit` | 6 | partial | `jq` (5) |
| `settings-store-write` | 5 | partial | `libglib2.0-bin`, `glib2-tools`, `nixpkgs.glib` |
| `archive-unzip` | 4 | full | `unzip` |
| `compress-zstd` | 4 | full | `zstd` (incl. macOS) |
| `time-command` | 4 | partial | `time` |
| `extended-attrs` | 3 | partial | `attr` |
| `host-name` | 3 | full | `hostname` (fed, suse), `inetutils` (arch) |
| `net-icmp-ping` | 3 | full | `iputils-ping` (ubu), `iputils` (fed, suse) |

Single-family gaps (the rest of the 125): macOS `shuffle-lines` → `coreutils`, `compress-xz` → `xz`,
`compress-zstd` → `zstd`, `mandatory-access-control-label` → **no_equivalent**; openSUSE
`compress-bzip2` → `bzip2`, `locate-command` → `which`, `identify-file-type` → `file`,
`block-device-list` → `util-linux`; Debian/Arch `time-command` → `time`; Fedora `apply-patch` →
`patch`, `kernel-parameter`/`memory-usage`/`list-processes` → `procps-ng`; NixOS `convert-charset`
and `shared-lib-deps` → `nixpkgs.glibc`; `mandatory-access-control-label` on Arch → `coreutils`.

**The `no_equivalent` residue (13 pairs):** `desktop-script-bridge` × 6 Linux families,
`code-sign-assessment` × 6 Linux families, `mandatory-access-control-label` × macOS. The resolver
(protocol 31 §7) must answer these as `no_equivalent` — never silently substitute.

**Unmeasured (15 pairs, Gentoo only):** Gentoo's gaps (`xclip`, `espeak-ng`, `xdg-utils`,
`lsb-release`, `glib`, `recoll`, `jq`, `time`, `libsecret`, `osascript`… ) cannot be classified
because the 33,683-ebuild universe was counted but the tree was not archived (2-R50 §9). They are
reported as `gap_unmeasured`, not as `no_equivalent`.

---

## 6. What normalization would add (the number the protocol asked for)

| measure | name parity (5,048 names) | capability layer (89 classes) |
|---|---|---|
| family-pairs satisfied with 0 installs | 10,662 / 40,384 = **26.4 %** | 587 / 712 = **82.4 %** |
| family-pairs after filling the gap list | impossible to state (4,153 installs on Ubuntu alone) | 684 / 712 = **96.1 %** (97 packages) |
| worst family | Debian 17.3 % of names | openSUSE 73.0 % now → 97.8 % after 22 installs |
| residue | — | 13 pairs (1.8 %) `no_equivalent` + 15 Gentoo unmeasured |

Three concrete wins, each a "do not install" decision the protocol's rule produces:

- **macOS needs no `gawk`, `llvm`, `coreutils`, `findutils`, `gnu-sed`**: `awk`, `cc`/`clang`, `ls`,
  `cp`, `find`, `sed`, `tar` are as-shipped members (the curated bridge says so, partial where the
  option delta matters: BSD `sed -i` suffix, GNU `find -printf`, `diff --color`).
- **Linux needs no `codesign`, `plutil`, `diskutil`, `launchctl`**: `gpg`, `jq`, `lsblk`,
  `systemctl` are present (5 of the 35 by-equivalent pairs), all partial.
- **The 46 dev-only pairs** (`otool`, `make`, `cc`, `nm`, `strings`, `strip`, `diff`, `patch`,
  `time`, `gcc`, `systemctl` on NixOS) mean a *baseline-only* comparison would have reported 46
  false gaps — the dev frame is a required input to the normalizer.

---

## 7. Graph doc-node rebuild (the 2-R49 erratum)

`python3 probes/graph/build_graph.py --cards data/cards --db data/graph/cards-full.rebuild.db
--embedder tfidf` (44.4 s + 23.1 s TF-IDF), verified, then swapped into `data/graph/cards-full.db`;
`data/graph/graph_build.json` keeps the dev build record, the new one is
`data/graph/graph_build.cards-full-2R51.json`.

| count | before | after |
|---|---|---|
| doc corpus nodes (`doc_id`) | 46,548 | **63,216** |
| doc nodes (all, incl. card-sourced) | 60,440 | 77,108 |
| `belongs_to_level` edges | 46,548 | 63,216 |
| `documents` edges | 6,300 | 6,845 |
| `see_also` (doc) edges | 95,735 | 111,831 |
| `describes_format` | 442 | 448 |
| nodes / edges total | 249,992 / 627,368 | **272,726 / 675,725** |
| programs / `equivalent_to` / `in_class` | 9,503 / 58,053 / 9,503 | 9,503 / 58,053 / 9,503 |
| units (TF-IDF) | 136,280 | 136,280 (docs are not units) |
| db bytes | 2,709,000,192 | 2,750,017,536 |

docs by level after: program 6,954, development 45,994, system 10,268 (= 63,216). Doc nodes now
match the corrected corpus; graph doc queries (`probes/docs/graph_docs.py`) see the same 63,216.

---

## 8. Harness

- `probes/capabilities/matrix.py` — reads the two card stores, writes `CAP-matrix.json`
  (union, per-family sets, per-name × family × frame booleans, histograms). 2.5 s.
- `probes/capabilities/classes.py` — exports the graph's program classes + option-edge counts from
  `cards-full.db` / `dev.db`, builds the 5,048 derived classes and resolves the curated list into
  `CAP-classes.json` (per-member families, classes, aliases/owner, option-edge count). 1.0 s.
- `probes/capabilities/curated_bridges.json` — the T5 curated list (89 capabilities, 170 members,
  fill hints). Hand-authored from the measured name sets; every member's presence and class is
  filled in by `classes.py`, not typed.
- `probes/capabilities/universe.py` — loads the 8 package universes of 2-R50 into name sets
  (Fedora `name-epoch:ver-rel.arch`, openSUSE pipe table, Arch `repo name ver`, apk `name-ver-r`,
  nixpkgs top-level attrs only) and streams Debian Contents once for `usr/bin` lookups.
- `probes/capabilities/gaps.py` — the satisfaction rule, the installability probe, per-family and
  per-capability tables, writes `CAP-gaps.json`. 1.1 s (+ Contents stream).
- Reproduce: `python3 probes/capabilities/matrix.py && python3 probes/capabilities/classes.py &&
  python3 probes/capabilities/gaps.py`.

**Pitfalls hit:** (a) the graph's `equivalent_to` is option-level only — a "program equivalence"
query returns 0 rows, so the derived layer must stop at name identity; (b) `nix-env -qaP` lists
sub-package attrs whose basenames collide with commands (`chickenEggs.iconv` → `iconv`,
`lua5_1.pkgs.say` → `say`) — restrict to top-level attrs, 24,887 of 105,450; (c) versioned names
(`xclip-0.13`) must not become lookup keys; (d) macOS `zcat` is BSD (needs `gzip -dc`);
(e) `awk`'s implementation class per family must come from `nodes.class`, not the `owner` field
(Arch's `awk` is `kind: alias`, owner `gawk`).

---

## 9. Limits and blockers

- **No installs, no normalized layer**: `data/normalized/<family>-arm64-<date>/` is not built
  (protocol 31 §4 – additive, gaps only; the gap list is now available for it).
- **The curated layer is a starter list of 89 capabilities** covering 165 names (3.3 % of the
  5,048). It is the *core* cross-OS surface the task named, not a claim of completeness; the
  derived layer (5,048 name classes) is what covers the rest, and it cannot merge names.
- **The installability probe is name-level**: it says a package with the right name exists in the
  family's universe; it does not check that the package ships that binary or that the option set
  matches. One known false-positive class is excluded by hand (`mandatory-access-control-label`
  uses no `coreutils` hint on macOS: Homebrew coreutils has no `chcon`). `plist-edit` → `jq` and
  `settings-store-write` → `libglib2.0-bin`/`glib2-tools` are *partial* functional fills, not
  drop-in replacements.
- **Gentoo's 15 gaps are unmeasured** (33,683 ebuilds counted, tree not archived, 2-R50 §9); they
  need the gentoo name list before the normalized layer can name a package.
- **Fedora universe is deduplicated**: 83,451 repoquery entries → 68,029 distinct names (multiple
  versions/arches per package).
- **NixOS universe is top-level attrs only** (24,887 of 105,450 paths): correct for "what a user
  installs" (`nixpkgs.xclip`), but a `python3Packages.*`-style capability would be missed.
- **Alpine is out of the 8-family matrix** (baseline cards only, no dev frame in 2-R48); its
  universe (28,576) is loaded but unused. The 5,048 union is the 8-family union.
- **Equivalence degrees are curated, not measured**: `full`/`partial` is a T5 judgement per member
  with the measured class/coverage as evidence; option-level verification of each partial (which
  options are missing) is in the cards, not in this probe.
- **`CAP-matrix.json` is 5,048 × 8 × 2 booleans** (about 2 MB compact); it is the leaf record, the
  summaries in `CAP-gaps.json`/`CAP-classes.json` are derived from it.

---

## 10. Files

- **Committed**: this report; `docs/2-research/data/program-surface/CAP-matrix.json` (name
  presence), `CAP-classes.json` (derived + curated classes), `CAP-gaps.json` (coverage, gap list,
  installability, per-capability table); `probes/capabilities/matrix.py`, `classes.py`, `gaps.py`,
  `universe.py`, `curated_bridges.json`.
- **Local only** (`data/` is git-ignored): `data/graph/cards-full.db` (rebuilt, 63,216 corpus doc
  nodes) + `data/graph/graph_build.cards-full-2R51.json`.
- **Not built** (next round): `data/normalized/<family>-arm64-<date>/` — only the 97 gap packages
  of §5, one per capability-family pair.
