# 2-R50 — The package-manager landscape: manager programs, config surfaces, databases, installed metadata, repository universes

| Field | Value |
|---|---|
| **Item** | Phase 1.x — the third deferred landscape after development (2-R48) and OS-services (2-R49): the **package-manager layer** per family (protocol 25 §3 evidence tier **T4 package manifests**, protocol 28 subject class `package`) |
| **Status** | **complete** — 9 snapshots (8 families + alpine) under `data/packages/<family>-arm64-2026-12-25/`, **58 manager programs** (57 carded in baseline, 0 uncarded except `brew`), **117 config entries** (81 files, 1.6 MB) hashed + content, **1,401 installed-package records** (1,279 with descriptions, 91.3 %), **9 repository universes** = **485,564** available packages, 3 JSON artifacts |
| **Basis** | protocol `22` §6 (snapshot layout), `25` §3 (system-configuration landscape: tiers T1–T6, volatility; T4 = package manifests), `28` (claims: `package` subject), `2-R46` (metadata sources: Homebrew API 8,803 / 7,967, Debian Contents, Arch `.files`, nix-index), `2-R48`/`2-R49` (snapshot conventions) |
| **Host** | macOS 27.3.1 arm64 (native, Homebrew **7.0.22** at `/opt/homebrew`, user-installed — not in the baseline) + colima/docker: `ubuntu:26.04`, `debian:13`, `fedora:45`, `opensuse/tumbleweed`, `menci/archlinuxarm`, `gentoo/stage3`, `nixos/nix` (8 GiB), `alpine:3.24` |
| **Artifacts** | `docs/2-research/data/program-surface/PKG-{inventory,managers,metadata}.json`; snapshots `data/packages/<family>-arm64-2026-12-25/` (git-ignored, `data/.gitignore` → `packages/`); code `harvest/packages_in_container.sh`, `harvest/run_packages_family.sh`, `harvest/run_packages_all.sh`, `harvest/run_packages_rerun.sh`, `harvest/run_packages_universe.sh`, `harvest/packages_macos.py`, `harvest/organize_packages.py`, `harvest/pkg_inventory.py` |

---

## 1. Verdict

**1. The manager toolchain is, per family, exactly the distro's own 5–10 programs, and 57 of the 58
are already carded — the package-manager layer adds metadata, not new cards.** Present per family:
Ubuntu/Debian **10** (`dpkg`, `dpkg-deb`, `dpkg-divert`, `dpkg-query`, `dpkg-split`, `apt`,
`apt-get`, `apt-cache`, `apt-config`, `apt-mark`; **no `apt-key`** — gone in apt 3.x, and no
`aptitude`), Fedora **9** (`rpm`, `rpm2cpio`, `rpmdb`, `rpmkeys`, `rpmquery`, `dnf`→dnf5 5.4.6,
`dnf5`, `yum`→dnf5, `microdnf`→dnf5), Arch **5** (`pacman` 7.1.0, `pacman-key`, `makepkg`,
`repo-add`, `vercmp`; no `expac`), openSUSE **6** (`rpm` 4.20.1 + `zypper` 1.14.103 + rpm\*
variants), Gentoo **6** (`emerge`, `ebuild`, `portageq` = Portage 3.0.83, `eselect` 1.4.32,
`qlist` portage-utils 0.97.1, `emerge-webrsync`; no `equery`), NixOS **10** (`nix` 2.36.1 +
`nix-*` wrappers; **no `nixos-rebuild`** — `nixos/nix` is a toolchain image), Alpine **1**
(`apk` apk-tools 3.0.9), macOS **1** (`brew` 7.0.22, the only **uncarded** tool: 0 baseline cards,
0 dev cards). Baseline card options over the 57 carded managers: **1,784** (openSUSE 388,
Fedora 358, Ubuntu 337, Debian 327, Gentoo 188, Arch 184) — but **NixOS 2 options across 10 tools
and Alpine `apk` 0**: those images ship no man pages and the cards were parsed from almost
nothing, so their option sets are the one real gap (their `--help` is now captured, §2).

**2. The base images ship the manager programs with almost no documentation, and that is the
reason the card layer is thin exactly where the man pages are absent.** Man pages present *as
shipped*: Debian 10/10, Arch 5/5, Gentoo 4/6 (`ebuild`, `emerge`, `eselect`, `qlist`), macOS
`brew.1`; **0** on Ubuntu (dpkg `path-exclude=/usr/share/man/*`), Fedora (`tsflags=nodocs`),
openSUSE (`rpm.install.excludedocs`), NixOS, Alpine. The 57 carded managers got their docs from
the baseline prep (2-R45 reinstall), so **no new man page exists in this layer → no doc record was
added**; what this round adds for every manager is the live `--help` (58/58 captured, none
truncated, 36 B–14.5 KiB), a cleaned version string, `doc/` dir presence, and card-status facts.

**3. Config surfaces are small in a container image and complete for every path the task named:
117 entries / 81 files / 1.6 MB over 9 families, 0 restricted.** per family: Debian 20, Ubuntu 18,
openSUSE 11, Arch 9, Alpine 5, Fedora 4, Gentoo 3, NixOS 1, macOS 46 (names only). Arch's 1.44 MB
is the pacman GPG keyring (`/etc/pacman.d/gnupg/pubring.gpg` 1.4 MB; `secring.gpg` 0 B). Every
file has size + mode + sha256 and a content copy ≤ 64 KiB; NixOS `/etc/nix/nix.conf` is a symlink
into `/nix/store/…-base-system/etc/nix/nix.conf` (the whole config is a store path). Homebrew's
config is not a file tree: `brew config` + `brew --env` (export list) are captured, plus a
names-only listing of `/opt/homebrew/etc` (192 entries), `~/.config` and `~/.homebrew`.

**4. The databases are small on disk except where the package content tree is counted.** dpkg
`/var/lib/dpkg` 417 files / 4.2 MB (Ubuntu), `status` 80,959 B (Ubuntu) / 69,889 B (Debian);
rpmdb is **sqlite in `/usr/lib/sysimage/rpm`** (Fedora `rpmdb.sqlite` 8.3 MB, 5 files; openSUSE
`Packages.db` + `Index.db` 14.6 MB, 3 files) — `/var/lib/rpm` is a symlink on both; Arch
`/var/lib/pacman/local` 396 dirs / 4.3 MB; Gentoo `/var/db/pkg` **292 packages / 9,800 files /
50.3 MB**; Nix `/nix/store` **61,512 files / 883.5 MB** (122 store paths); Alpine `/lib/apk/db`
28 KB. `/var/lib/apt/lists` is empty on Ubuntu's clean image (0 files) and 3 files / 0.2 MB on
Debian. macOS `/opt/homebrew` **242,611 files / 16.85 GB** (du 17.3 GB; Cellar 203,153 files,
Caskroom 2,923, etc 192, `share/man` 13,441 pages), `~/Library/Caches/Homebrew` 1,053 files /
43 MB.

**5. Installed-package metadata is complete on every distro database and absent on Nix.**
**1,401 records** (`packages.jsonl` per snapshot, `pkg_id = <family>/<manager>/<name>`):
Ubuntu 87, Debian 78, Fedora 149, Arch 128, openSUSE 123, Gentoo 292, NixOS 122, Alpine 16,
macOS 406 (309 formulae + 97 casks). **Descriptions: 100 % on the 8 non-Nix families** (1,279 of
1,401 = 91.3 % overall) — `dpkg-query ${binary:Summary}`, `rpm -qa --qf %{SUMMARY}`, `pacman -Qi
Description`, Gentoo vdb `DESCRIPTION`, `/lib/apk/db/installed` `T:`, `brew info --json=v2`.
**NixOS 0 of 122**: `/nix/store` is content-addressed paths with no description database, so the
record is name + version parsed from the store path (`<hash>-name-version`); the descriptions
exist only in nixpkgs, which the universe step did evaluate (105,450 attrs) but did not join.
Size present on all non-Nix/non-brew records (bytes), homepage 100 % on rpm/brew/arch/apk,
67–100 % elsewhere.

**6. The availability universe is measured per family, 485,564 packages in total, and only
Homebrew publishes descriptions with it.** Ubuntu **83,514** (`apt-get update`; `apt-cache
pkgnames`), Debian **68,294**, Fedora **83,451** (`dnf makecache`; `dnf repoquery --available`),
openSUSE **51,161** (`zypper refresh`; `zypper pa`), Arch **13,665** (`pacman -Sy --disable-
sandbox`; `pacman -Slq`), Gentoo **33,683 ebuilds** in 185 categories (`emerge-webrsync` then
`find /var/db/repos/gentoo -name '*.ebuild'`), Nix **105,450 attribute paths** (`nix-channel
nixpkgs-unstable`; `nix-env -qaP`, rc 0), Alpine **28,576** (`apk update`; `apk search -v`),
Homebrew **16,770 = 8,803 formulae + 7,967 casks** from the cached API (2-R46) with **100 %
`desc`** both. Apt/dnf/zypper/pacman/apk counts are **names only** — they carry no summary in the
listing, so cross-family description coverage of the *universe* is brew-only (the 2-R46 sources
Debian `Contents`, Arch `.files`, nix-index are the way to close that, not this round).

**7. Homebrew on the host is a full second package-manager layer and the only one with no card.**
brew 7.0.22: 309 formulae + 97 casks installed, `brew info --json=v2 --installed` 2.2 MB, `brew
commands` **118 commands** in 5 sections, `brew help <sub>` for 18 subcommands, `brew.1`,
3 completions (zsh `_brew`, bash `brew`, fish `brew.fish`), and 13,441 man pages under
`/opt/homebrew/share/man` (installed packages' pages: man1 1,299, man3 11,634, man7 428, man5 43,
man8 31, 6 locales).

**8. No T4 verification ran and the manager-card gap needs a card pass, not a doc pass.** The
protocol 25 §6 checks (`dpkg --verify`, `rpm -V`, `pacman -Qkk`, `emerge -p`) are the next step;
the NixOS/Alpine manager option sets (§1.1) can only be rebuilt from the captured `--help`, and
`brew` needs a first card from its man page + `brew commands` (both captured here).

---

## 2. Managers as programs, per family

`harvest/organize_packages.py` writes `managers.json` per snapshot: tool, path, version,
man-pages-as-shipped, `/usr/share/doc` dirs, `--help` bytes (+ `--version`, `-h`, `help` forms),
and the card status looked up in `data/cards/<baseline-snap>/<tool>/` and
`data/cards-development/<dev-snap>/<tool>/`.

| family | managers (present) | version | carded baseline / dev | man as shipped | `--help` | uncarded |
|---|---|---|---|---|---|---|
| macos 27.3 | `brew` | Homebrew 7.0.22 | **0 / 0** | `brew.1` | 476 B + 118 commands | **`brew`** |
| ubuntu 26.04 | `dpkg dpkg-deb dpkg-divert dpkg-query dpkg-split apt apt-cache apt-config apt-get apt-mark` | dpkg 1.23.7, apt 3.2.1 | 10 / 10 | **0** (dpkg path-exclude) | 642–4,774 B | – |
| debian 13 | same 10 | dpkg 1.22.22, apt 3.0.4 | 10 / 10 | **10** | 642–4,845 B | – |
| fedora 45 | `rpm rpm2cpio rpmdb rpmkeys rpmquery dnf dnf5 yum microdnf` | rpm 6.1.0, dnf5 5.4.6.0 | 9 / 9 | **0** (tsflags=nodocs) | 266–10,006 B | – |
| arch (arm) | `pacman pacman-key makepkg repo-add vercmp` | pacman 7.1.0 | 5 / 5 | **5** | 219–2,708 B | – |
| opensuse TW | `rpm rpm2cpio rpmdb rpmkeys rpmquery zypper` | rpm 4.20.1, zypper 1.14.103 | 6 / 6 | **0** (excludedocs) | 266–12,441 B | – |
| gentoo | `emerge ebuild emerge-webrsync eselect portageq qlist` | Portage 3.0.83, eselect 1.4.32, qlist 0.97.1 | 6 / 6 | 4 (`ebuild emerge eselect qlist`) | 583–6,410 B | – |
| nixos 26.11 | `nix nix-env nix-store nix-build nix-shell nix-collect-garbage nix-channel nix-instantiate nix-prefetch-url nix-copy-closure` | Nix 2.36.1 | 10 / 10 | **0** | 36–14,496 B | – |
| alpine 3.24 | `apk` | apk-tools 3.0.9 | 1 / – | **0** | 1,853 B | – |
| **total** | **58** | | **57 / 56** | 21 | 58 | **1 (`brew`)** |

Card depth of the manager programs (baseline cards, `PKG-managers.json` → `tools[]`):

| family | manager cards | options | env vars | config files |
|---|---|---|---|---|
| opensuse | 6 | 388 | 2 | 0 |
| fedora | 9 | 358 | 5 | 0 |
| ubuntu | 10 | 337 | 1 | 0 |
| debian | 10 | 327 | 1 | 0 |
| gentoo | 6 | 188 | 1 | 17 |
| arch | 5 | 184 | 0 | 0 |
| nixos | 10 | **2** | 0 | 0 |
| alpine | 1 | **0** | 0 | 0 |
| macos | 0 | 0 | 0 | 0 |

- **Ubuntu/Debian/Fedora/openSUSE/Arch/Gentoo manager cards are healthy** (24–109 options per
  tool: `pacman` 109, `apt` 84, `dpkg` 80, `apt-get` 56, `makepkg` 40, `dpkg-deb` 24→37 in dev).
- **NixOS and Alpine cards are empty shells**: `nix` 2 options, the 9 `nix-*` wrappers 0 (their
  `--help` is 36–48 B: one usage line, the real CLI is the multi-call `nix` binary); Alpine `apk`
  0 options with the card's own review note "no option forms parsed from the snapshot documents;
  empty option set". Both families ship no man pages, so only the captured `--help` (14,496 B for
  `nix`, 1,853 B for `apk`) can feed them now — a card-builder job, recorded in §8.
- **`brew` has no card at all** (baseline or dev). Captured here for the card builder: `brew.1`
  (1,175 B of help text plus the man page), `brew help <sub>` for 18 subcommands (formula, cask,
  services, bundle, doctor, config, env, info, list, install, uninstall, update, search, tap,
  link, unlink, cleanup, deps), `brew commands` (118 commands), `brew config`, `brew --env`, and
  the three completion files.
- Man page *sections* in the baseline are the only doc source for these tools; this round adds no
  man page (the base images ship none beyond Debian/Arch/Gentoo/macOS, whose pages the baseline
  already has).

## 3. Config surfaces

`raw/config/config-tree.tsv` = `path \t type \t size \t mtime \t mode \t sha256 \t restricted \t
link-target`; content copies under `raw/config/files/` (≤ 64 KiB, non-restricted; 0 restricted
this round — no credential material exists in these directories in the base images; `/etc/zypp/
credentials.d` is empty, Arch's `secring.gpg` is 0 B, keyrings are public). Covered:
`/etc/apt`, `/etc/dpkg`, `/etc/dnf`, `/etc/yum.repos.d`, `/etc/pacman.conf`, `/etc/pacman.d`,
`/etc/zypp`, `/etc/portage`, `/etc/nix`, `/etc/apk`, `/etc/rpm`.

| family | entries | files | bytes | what it contains |
|---|---|---|---|---|
| debian 13 | 20 | 19 | 80,940 | `sources.list.d/debian.sources` (437 B), 6 `apt.conf.d` (`01autoremove`, `70debconf`, `docker-*`), **10 `trusted.gpg.d/*.asc` keyrings** (bookworm/bullseye/trixie), `dpkg.cfg`, `dpkg.cfg.d/docker-apt-speedup`, `origins/*` |
| ubuntu 26.04 | 18 | 17 | 7,348 | `sources.list` (270 B) + `sources.list.d/ubuntu.sources` (2.5 KB deb822), 8 `apt.conf.d/docker-*` + vendor, `trusted.gpg.d` ×2, `dpkg.cfg.d/excludes` (the man-page `path-exclude`) |
| opensuse TW | 11 | 11 | 10,858 | `zypp/repos.d/repo-{oss,non-oss,debug,source,update,openh264}.repo`, `zypper.conf` 7.8 KB, `zypp/vendors.d`, `systemCheck`, `needreboot` |
| arch | 9 | 9 | 1,442,512 | `pacman.conf` 2.7 KB, `pacman.d/mirrorlist`, `pacman.d/gnupg/{pubring.gpg 1.4 MB, trustdb, tofu.db, gpg.conf}` |
| alpine 3.24 | 5 | 5 | 1,436 | `apk/repositories`, `apk/world` (74 B: the installed set is declared here), `apk/arch`, `apk/keys/*.pub` ×2 |
| fedora 45 | 4 | 4 | 111 | `dnf/dnf.conf`, `dnf/protected.d/{setup,sudo}.conf`, `rpm/macros.image-language-conf` |
| gentoo | 3 | 2 | 1,006 | `portage/make.conf` (710 B), `portage/binrepos.conf/gentoo.conf`, `portage/make.profile` → `../../var/db/repos/gentoo/profiles/default/linux/arm64/23.0` (symlink) |
| nixos | 1 | 0 | 0 | `/etc/nix/nix.conf` → `/nix/store/…-base-system/etc/nix/nix.conf` (1 symlink; nothing in `/etc`) |
| macos (brew) | 46 | 14 | 56,607 | `/opt/homebrew/etc` (192 entries, names only), `~/.config`, `~/.homebrew`; plus `config/brew-config.txt` and `config/brew--env.txt` |

`brew config` (captured) carries `HOMEBREW_VERSION 7.0.22`, `ORIGIN https://github.com/Homebrew/brew`,
HEAD `32a8866f…`, `HOMEBREW_PREFIX /opt/homebrew`, `Core tap JSON`/`Core cask tap JSON` timestamps;
`brew --env` the `CC/CXX/OBJC…` export list. No Brewfile in `~`.

## 4. Databases and data trees

`raw/trees/trees.tsv` = `name \t path \t exists \t files \t dirs \t symlinks \t bytes \t depth \t
capped \t top`; byte totals are `du -sk` on the Linux snapshots (find counts) and walk-sum + `du`
on macOS.

| family | primary database | files | size | other trees |
|---|---|---|---|---|
| ubuntu | `/var/lib/dpkg` | 417 | 4.2 MB | `status` 80,959 B; `info/` 402 files 4.0 MB; `apt/lists` **0**; `/var/cache/apt` 1 file |
| debian | `/var/lib/dpkg` | 385 | 4.1 MB | `status` 69,889 B; `info/` 367; `apt/lists` 3 files 0.24 MB |
| fedora | `/usr/lib/sysimage/rpm` | 5 | 8.3 MB | `rpmdb.sqlite` 8.3 MB (+ -shm/-wal); `/var/lib/rpm` symlink; `/var/cache/dnf` absent |
| opensuse | `/usr/lib/sysimage/rpm` | 3 | 14.6 MB | `Packages.db` + `Index.db`; `/var/lib/zypp` 2 files; `/var/cache/zypp` 0 |
| arch | `/var/lib/pacman/local` | 396 | 4.3 MB | `sync/` 0 (before `-Sy`), `/var/cache/pacman/pkg` 0 |
| gentoo | `/var/db/pkg` | 9,800 | 50.3 MB | 292 package dirs; `/var/db/repos` 0 before webrsync; `distfiles`, `binpkgs` 0 |
| nixos | `/nix/store` | 61,512 | 883.5 MB | 122 paths; `/nix/var/nix/db` 4 files 8.5 MB; `profiles` 0 files |
| alpine | `/lib/apk/db` | 3 | 28 KB | `installed` (670 lines), `scripts.tar`, `triggers`; `/var/cache/apk` 0 |
| macos | `/opt/homebrew` | 242,611 | 16.85 GB (du 17.3) | Cellar 203,153 files 15.8 GB; Caskroom 2,923 files 252 MB; etc 192 files 0.5 MB; var 37 files 28.5 MB; share/man 13,441; Caches/Homebrew 1,053 files 43 MB (api 11 files 34.8 MB) |

Depth samples live in `raw/trees/sample-<name>.txt`. Note `/var/lib/rpm` is **not** the rpm
database on Fedora 45 / openSUSE Tumbleweed: it is a symlink to `/usr/lib/sysimage/rpm` (sqlite on
Fedora, the db-index pair on openSUSE) — a tree inventory that stopped at `/var/lib/rpm` would
report 26 bytes.

## 5. Installed package metadata

`packages.jsonl` (per snapshot): `{pkg_id, family, manager, name, version, summary, size_bytes,
maintainer, homepage, license, arch, source_db, extra}` where `extra` keeps the manager-specific
fields (dpkg `status`; pacman install reason/required-by/depends; gentoo `category`, `slot`,
`repository`; apk `origin`, `provides`; nix `store_path`, `in_profile`; brew `tap`, installed
version, dependency count, caveats, outdated).

| family | manager | records | with description | desc % | with size | with homepage | maintainer | source |
|---|---|---|---|---|---|---|---|---|
| ubuntu | dpkg | 87 | 87 | 100.0 | 87 | 73 | 87 | `dpkg-query -W -f …` |
| debian | dpkg | 78 | 78 | 100.0 | 78 | 67 | 78 | same |
| fedora | rpm | 149 | 149 | 100.0 | 149 | 149 | 149 | `rpm -qa --qf` |
| opensuse | rpm | 123 | 123 | 100.0 | 123 | 123 | 123 | same |
| arch | pacman | 128 | 128 | 100.0 | 128 | 128 | 128 | `pacman -Qi` |
| gentoo | portage | 292 | 292 | 100.0 | 292 | 224 | 0 | `/var/db/pkg/*/*/{DESCRIPTION,HOMEPAGE,SIZE,SLOT}` |
| nixos | nix | 122 | **0** | **0.0** | 0 | 0 | 0 | `/nix/store` path names (`nix-env -q` = 3) |
| alpine | apk | 16 | 16 | 100.0 | 16 | 16 | 16 | `/lib/apk/db/installed` |
| macos | brew (309) + cask (97) | 406 | 406 | 100.0 | 0 | 406 | 0 | `brew info --json=v2 --installed` |
| **total** | | **1,401** | **1,279** | **91.3** | 873 | 1,186 | 581 | |

Installed bytes (sum of the metadata field): Ubuntu 132.7 MB, Debian 144.9 MB, Fedora 203.5 MB,
openSUSE 125.9 MB, Arch 622.9 MB, Gentoo 1,479.9 MB, Alpine 4.0 MB (Mac brew JSON has no installed
size, NixOS none).

## 6. Repository universe

`repo.json` per snapshot: manager, universe (count), method, detail; raw listings kept where the
count was derived from one (`apt-pkgnames.txt`, `dnf-repoquery.txt`, `zypper-pa.txt`,
`pacman-sl.txt`, `apk-search.txt`, `nix-nixpkgs-qa.txt`, `gentoo-tree.txt`).

| family | method (all run once, in a throwaway container) | universe | descriptions |
|---|---|---|---|
| ubuntu | `apt-get update -qq`; `apt-cache pkgnames \| wc -l` | **83,514** | no (names only) |
| debian | same | **68,294** | no |
| fedora | `dnf -q makecache`; `dnf -q repoquery --available \| wc -l` (dnf5) | **83,451** | no |
| opensuse | `zypper refresh`; `zypper pa \| wc -l` (−4 header lines) | **51,161** | no |
| arch | `pacman -Sy --disable-sandbox`; `pacman -Slq \| wc -l` | **13,665** | no |
| gentoo | `emerge-webrsync`; `find /var/db/repos/gentoo -name '*.ebuild'` | **33,683** (185 cat.) | no |
| nixos | `nix-channel --list` (nixpkgs-unstable); `nix-env -qaP \| wc -l` (rc 0) | **105,450** | no |
| alpine | `apk update`; `apk search -v \| wc -l` | **28,576** | no |
| macos | Homebrew `formula.json` 8,803 + `cask.json` 7,967 (API, cached 2-R46) | **16,770** | **100 %** (8,803/8,803, 7,967/7,967) |

Gentoo and Nix were done as a separate attempt (`harvest/run_packages_universe.sh`) after the
main capture: the portage tree is ~1 GB and `nix-env -qaP` needs an 8 GiB container; both
succeeded (rc 0, 33,683 ebuilds; 105,450 attr paths). The Nix evaluation was not kept in the
snapshot (only `nix-nixpkgs-qa.rc` + the count); the gentoo tree is measured but not archived.

## 7. Homebrew host state (macOS snapshot)

| fact | value |
|---|---|
| brew | 7.0.22 at `/opt/homebrew/bin/brew`; 309 formulae, 97 casks installed |
| CLI surface | `brew commands` **118** entries (5 sections); `brew help <sub>` × 18; `brew --help` 476 B; `brew.1` |
| completions | zsh `_brew`, bash `brew`, fish `brew.fish` (3 files) |
| man pages | `/opt/homebrew/share/man` **13,441** files (man1 1,299, man3 11,634, man7 428, man5 43, man8 31, 6 locale copies) — inventory only, `brew.1` copied |
| config | `brew config` (`HOMEBREW_PREFIX /opt/homebrew`, HEAD `32a8866f…`, Core tap JSON timestamps), `brew --env`; `/opt/homebrew/etc` 192 entries (names only), `~/.config`, `~/.homebrew` |
| metadata | `brew info --json=v2 --installed` 2.2 MB (309 + 97 records, 100 % desc, 100 % homepage) |
| trees | prefix 242,611 files / 16.85 GB (du 17.3 GB); Cellar 203,153 files 15.8 GB; Caskroom 2,923 files 252 MB; etc 192 files; var 37 files 28.5 MB; `share/zsh/site-functions` 53 files; `~/Library/Caches/Homebrew` 1,053 files 43 MB (api 11 files 34.8 MB, downloads 0) |
| API cache | `formula.json` 32.9 MB (8,803), `cask.json` 20.0 MB (7,967), both 100 % desc |

## 8. Harness

- `harvest/packages_in_container.sh` — one POSIX sh capture: manager candidate probe (48 tools:
  path, version, man pages, doc dirs, `--help` capped at 256 KiB + `-h`/`help` forms), config
  walk (sha256 + content ≤ 64 KiB, restricted = credentials only), tree inventory (find + `du` on
  Linux, POSIX shell walker where `find` is absent → openSUSE), installed dumps per database,
  repo-universe step (`REPO=1`, can be switched off).
- `harvest/run_packages_family.sh <family> <image> <snap>` — same docker-cp contract as
  `run_os_services_family.sh` (bind mounts are empty on colima); `run_packages_all.sh` runs the
  seven remaining families sequentially; `run_packages_rerun.sh` re-captures fedora+opensuse after
  a tree-list change; `run_packages_universe.sh` does the gentoo tree + nixpkgs evaluation.
- `harvest/packages_macos.py <snap>` — native host capture into the same raw layout (brew help/
  config/env/commands/completions/man, trees with du, `brew info` JSON, API JSON copy).
- `harvest/organize_packages.py <snap>` — parses the dumps into `packages.jsonl`, writes
  `managers.json` (with card lookup by family→snapshot), `repo.json`, `trees.json`, `config.json`,
  `_snapshot.json`, `manifest.json` (every file, bytes + sha256; 498 files / 91.7 MB total).
- `harvest/pkg_inventory.py --write` → `PKG-{inventory,managers,metadata}.json` + the tables above.
- **Pitfalls hit (all fixed in the harness):**
  - `ulimit -f 512` (256 KiB) killed **apt's http method** (`Method http has died unexpectedly!
    signal 25` = SIGXFSZ) → `apt-get update` needs a large cap; `pacman -Sy`/`apk update` too.
  - **openSUSE's `rpm` and `zypper` die with SIGXFSZ under a 4 MiB `ulimit -f` while writing 4 KB**
    (reproduced: `ulimit -f 8192; rpm -qa` → rc 153, 0 bytes; `ulimit -f 524288` works) — the cap
    must be 256 MiB there, or the dump comes back empty with an empty stderr.
  - **dnf5** (Fedora 45): `repoquery --all` no longer exists, and `--queryformat` does **not**
    interpret `\t`/`\n` (one giant line) → count lines of the default `full_nevra` listing.
  - `--version` under a 32 KiB cap made **`dnf --version` dump core** (linux dumps plugins) and
    `pacman --version` print an ASCII banner first → cap 1 MiB and a version cleaner in the
    organizer (pacman → `Pacman v7.1.0`; `vercmp`/`emerge-webrsync` have no `--version`;
    `emerge --version` warns about the missing repos tree before the version).
  - `dpkg-query -W -f '${binary:Summary}'` (not `${Summary}`) is the one-line description.
  - The container scripts write **no header row** in the TSVs while the macOS capture does: the
    organizer skips line 1 only when it is `name`/`path` — otherwise the first tree/config row is
    silently lost.
  - JSON captures must not get an `exit=0` suffix (the macOS `run()` helper appended it → invalid
    JSON; `packages_macos.py` now skips it for `.json` and the parser strips it defensively).
  - apt 3.x has **no `apt-key`** (Ubuntu 26.04, Debian 13) and no image has `aptitude`, `expac`,
    or `equery`; `nixos/nix` has no `nixos-rebuild`, no `/etc/os-release`.
  - A `set -u` shell driver with an optional 5th argument dies on `$5`; use `${5:-}`.

## 9. Limits and blockers

- **NixOS descriptions are 0 %** — the store has no metadata; the join target is nixpkgs meta
  (`nix-env -qaP` was evaluated but not parsed into descriptions). Recorded as a gap, not a
  capture miss.
- **NixOS is not a booted system**: no `/etc/os-release`, `/etc` is one symlink into the store,
  122 store paths / 3 profile entries. A `nixos-system` image or a `nix flake` closure would give
  the real installed set.
- **Man pages as shipped are absent on 5 of 9 families** (Ubuntu, Fedora, openSUSE, NixOS,
  Alpine) — the managers' docs are those of the baseline snapshots; no doc record was added and
  no new man page exists. The NixOS (`nix*` 2 options) and Alpine (`apk` 0 options) manager cards
  can only be rebuilt from the captured `--help`.
- **`brew` is uncarded** — the capture holds what a card needs (man page, 118 commands, 18
  subcommand helps, completions, `brew config`/`--env`), the card itself is not built here.
- **Repository universes are counts**, and only brew carries descriptions (API). Closing the
  description coverage for apt/dnf/zypper/pacman/apk needs the external metadata sources of 2-R46
  (Debian `Contents`, Arch `.files`, nix-index) or per-repo primary dumps — deliberately out of
  scope ("counts only unless cheap").
- **Gentoo's 33,683 ebuilds / 185 categories were measured in the universe run and the tree was
  not archived**; the snapshot's `/var/db/repos` is 0 files. Nix's 105,450 attr paths likewise only
  the count is kept.
- **No T4 verification** (`dpkg --verify`, `rpm -V`, `pacman -Qkk`, `emerge -p`, `nix-store
  --verify`) — protocol 25 §6's change-detection tier is the next round.
- **Homebrew sizes**: `brew info --json=v2` carries no installed size (0 of 406 records); the
  16.85 GB prefix / 15.8 GB Cellar figures are file-walk sums (du differs by block overhead and
  hardlinks: 17.3 GB). macOS `/opt/homebrew/etc` and `~/.config` are **names only** by design —
  those files belong to individual packages, not to brew.
- No sudo needed or used; `~/Library/Caches/Homebrew` and `/opt/homebrew` are the user's own.

## 10. Files

- **Committed**: this report; `PKG-{inventory,managers,metadata}.json`; the harness of §8.
- **Git-ignored** (`data/.gitignore` → `packages/`): `data/packages/<family>-arm64-2026-12-25/` × 9
  (`raw/` capture, `packages.jsonl`, `managers.json`, `repo.json`, `trees.json`, `config.json`,
  `_snapshot.json`, `manifest.json`; 498 files / 91.7 MB in manifests).
- **Reproduce** per family: `sh harvest/run_packages_family.sh <family> <image>
  data/packages/<snap>` (all: `sh harvest/run_packages_all.sh`); gentoo/nix universe:
  `sh harvest/run_packages_universe.sh`; macOS: `python3 harvest/packages_macos.py
  data/packages/macos-27.3-arm64-2026-12-25`; then `python3 harvest/organize_packages.py <snap>`
  per snapshot and `python3 harvest/pkg_inventory.py --write`.
