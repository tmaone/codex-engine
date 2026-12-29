# 2-R62 — Package-manager landscape rebuilt from the 8 VM snapshots (VM-sourced; container layer retired)

| Field | Value |
|---|---|
| **Item** | Task 2-R62 — the last-but-one container-derived layer: re-capture the 2-R50 package-manager landscape inside the 8 Lima VMs, verify vs 2-R50, retire the container-era `data/packages/*-2026-12-25` |
| **Status** | **complete** — 8 VM snapshots `data/packages/<canonical>-arm64-2026-12-26` (`source: vm`) + macOS host snapshot kept as is (2026-12-25); **61 manager programs** (57 carded baseline, 0 uncarded; + `brew` host = 62), **107 config entries / 102 files / 3.04 MB** (real sha256, 3 restricted), **3,468 installed-package records** (2,838 with descriptions = 81.8 %; 100 % on the 7 non-Nix families), **8 repository universes = 376,861 packages** (+16,770 host), **0 verification errors**; 8 container-era snapshots trashed with `/usr/bin/trash -v` |
| **Basis** | protocol `25` §3 (T4 package manifests), `28` (`package` subject), `22` §6 (snapshot layout), `32` §4–§7 (VM capture / cutover); reports `2-R50` (container baseline to compare against), `2-R52`–`2-R59` (the VM captures), `2-R60` (cutover audit, `harvest/snapselect.py`) |
| **Host** | macOS 27.3.1 arm64; the 8 `codex-*` Lima (vz) VMs started one at a time for the read-only re-extract and stopped again; colima retired (2-R60) |
| **Artifacts** | `docs/2-research/data/program-surface/PKG-{inventory,managers,metadata}.json` (round `2-R62`), `PKG-verify-2R62.json`; snapshots `data/packages/<canonical>-arm64-2026-12-26/` (git-ignored) |
| **Code** | `harvest/vm/in_vm_packages.sh` (new), `harvest/vm/pull_packages.sh` (new), `harvest/packages_vm.py` (new), `harvest/packages_vm_check.py` (new); patched `harvest/organize_packages.py`, `harvest/pkg_inventory.py` |

---

## 1. Verdict

**1. The package-manager landscape is now VM-sourced for all 8 Linux families and the container layer is gone.** Every snapshot carries `source: vm`, `round: 2-R62`, `vm: codex-<family>` and `program_snapshot: <family>-arm64-2026-12-26`; a 9-snapshot `PKG-inventory.json` resolves one snapshot per canonical family through `snapselect` (8 VM + macOS host). Verification vs 2-R50: **0 errors**, every manager has a captured `--help`, every family has an installed set and a repo universe, config/manifest counts consistent.

**2. Same record shape as 2-R50; the VM replaces container truth with the real systems.** 61 manager programs (R50: 57 over 8 families + brew), **3,468 installed records** (R50: 995 over the 8 + 406 mac = 1,401), **107 config entries / 102 files / 3.04 MB** (R50: 71 / 67 / 1.6 MB over 8 + mac 46), **376,861 repository packages** over 8 families. Descriptions: **100 % on all 7 non-Nix families (2,751/2,751)**; **NixOS 87/717 = 12.1 %** (R50: 0 %, joined from nixpkgs `meta` for the frame/doc attrs).

**3. The repository universes reproduce 2-R50 exactly where the same measure is used.** Ubuntu **83,514** (identical set), Fedora **68,029 unique names** (identical set to R50's 83,451 NEVRA lines → 68,029 unique names), openSUSE **51,134 unique names** (identical set to R50's 51,161 rows → 51,134 unique), Arch **13,665** (identical set). Debian **69,395** = R50's 68,294 + **1,101 new names, 0 removed** (repo moved). Alpine 28,567 names vs 28,576 `apk search -v` lines; Gentoo **33,678 ebuilds** in 180 categories vs 33,683 in 185 (tree snapshot differs by 5); NixOS 28,879 top-level nixpkgs attrs — not the same measure as R50's 105,450 `nix-env -qaP` attribute paths (§5).

**4. The VM snapshot adds what the container could not have: a full system package DB, real `/etc` config surfaces, shipped man pages, and a populated store.** Installed sets grew 3.5–13× (Ubuntu 87 → 685, Fedora 149 → 575, Alpine 16 → 213); the package-manager `/etc` trees are the real ones (Gentoo 3 → 17 entries incl. the `getuto` gnupg keyring, Fedora 4 → 11, Ubuntu 18 → 26); manager man pages are now present on 6 of 8 families as shipped (Ubuntu 10/10, Debian 11/11, Fedora 8/9, Arch 5/5, openSUSE 5/6, Gentoo 6/8; NixOS 11/11 from `/run/current-system/sw/share/man`; Alpine `apk` 0/1 — not shipped); NixOS `/nix/store` is **223,605 files / 3.49 GB** (R50: 61,512 / 883.5 MB), Gentoo's `/var/db/repos/gentoo` is **133,738 files / 755 MB** (R50: 0), and the VM adds 4 manager tools (Debian `apt-sortpkgs`, Gentoo `eclean` + `equery`, NixOS `nixos-rebuild`) — all already carded in the VM baseline.

**5. Three fixes/limits are worth knowing.** (a) 2-R50's organizer stored the config file **mtime** in the `sha256` field (column 3, not 5); fixed here — the 102 VM config hashes are real sha256. (b) Arch and Gentoo carry their locally generated pacman/portage signing key in `gnupg/private-keys-v1.d/`; those 3 files are flagged `restricted: true` and their content is not copied. (c) NixOS descriptions and the `nix-env -qaP`-sized universe remain partial/different (§5, §9); macOS is the untouched 2-R50 host capture.

---

## 2. VM vs container (2-R50), per family

VM snapshots are `<canonical>-arm64-2026-12-26`; the 2-R50 numbers come from the container snapshots that were trashed at the end of this round (recomputable from git history + `PKG-verify-2R62.json`).

| family | managers VM (R50) | config ent/files: VM (R50) | installed VM (R50) | desc % VM (R50) | repo universe VM | R50 universe (same measure) | primary tree: VM files / MB (R50) |
|---|---|---|---|---|---|---|---|
| ubuntu 26.04 | 10 (10) | 26 / 25 (18 / 17) | **685** (87) | 100.0 (100.0) | 83,514 | 83,514 (identical set) | dpkg-lib 2,999 / 39.2 (417 / 4.2) |
| debian 13 | 11 (10) | 22 / 21 (20 / 19) | **371** (78) | 100.0 (100.0) | 69,395 | 68,294 (+1,101 new, 0 removed) | dpkg-lib 1,709 / 13.4 (385 / 4.1) |
| fedora 45 | 9 (9) | 11 / 11 (4 / 4) | **575** (149) | 100.0 (100.0) | 68,029 | 83,451 lines = 68,029 unique (identical set) | rpm-sysimage 5 / 54.8 (5 / 8.3) |
| arch | 5 (5) | 12 / 12 (9 / 9) | **217** (128) | 100.0 (100.0) | 13,665 | 13,665 (identical set) | pacman-local 666 / 8.7 (396 / 4.3) |
| opensuse TW | 6 (6) | 12 / 12 (11 / 11) | **388** (123) | 100.0 (100.0) | 51,134 | 51,161 rows = 51,134 unique (identical set) | rpm-sysimage 3 / 37.7 (3 / 14.6) |
| alpine 3.24 | 1 (1) | 5 / 5 (5 / 5) | **213** (16) | 100.0 (100.0) | 28,567 | 28,576 `apk search -v` lines | apk-db 4 / 0.6 (3 / 0.03) |
| gentoo | 8 (6) | 17 / 16 (3 / 2) | **302** (292) | 100.0 (100.0) | 33,678 ebuilds (19,469 cp) | 33,683 ebuilds, 185 cat. | gentoo-vdb 10,143 / 52.5 (9,800 / 50.3) |
| nixos 26.11 | 11 (10) | 2 / 0 (1 / 0) | **717** (122) | **12.1** (0.0) | 28,879 attrs | 105,450 `nix-env -qaP` paths (other measure) | nix-store 223,605 / 3,490.8 (61,512 / 883.5) |
| macos 27.3 (host, kept) | 1 (1) | 46 / 14 (46 / 14) | 406 (406) | 100.0 (100.0) | 16,770 | 16,770 | homebrew-prefix 242,611 / 17,317.7 |
| **total VM 8** | **61** (57) | **107 / 102 / 3.04 MB** (71 / 67 / 1.6 MB) | **3,468** (995) | **81.8** (87.9) | **376,861** | 467,794 (different row/name measures) | |

Per-family repository detail and the like-for-like set comparison are in `PKG-verify-2R62.json` (`r50.unique`, `same_names`, `only_r50`, `only_vm`).

---

## 3. Managers and their doc/card status

`managers.json` (same shape as 2-R50) carries tool, path, version, man pages as shipped, `/usr/share/doc` dirs, `--help` bytes (captured in-VM, all forms), card status from `data/cards` (VM) and `data/cards-development`, plus **`docs_in_store`** (a `data/docs/<family>/<section>/<tool>.json` record exists).

| family | managers | present | carded baseline / dev | man as shipped | docs record |
|---|---|---|---|---|---|
| ubuntu | 10 | `apt apt-cache apt-config apt-get apt-mark dpkg dpkg-deb dpkg-divert dpkg-query dpkg-split` | 10 / 10 | 10/10 | 10/10 |
| debian | 11 | + **`apt-sortpkgs`** | 11 / 11 | 11/11 | 11/11 |
| fedora | 9 | `rpm rpm2cpio rpmdb rpmkeys rpmquery dnf dnf5 yum microdnf` | 9 / 9 | 8/9 (`rpmquery`) | 8/9 |
| arch | 5 | `pacman pacman-key makepkg repo-add vercmp` | 5 / 5 | 5/5 | 5/5 |
| opensuse | 6 | `rpm rpm2cpio rpmdb rpmkeys rpmquery zypper` | 6 / 6 | 5/6 (`rpmquery`) | 5/6 |
| alpine | 1 | `apk` | 1 / – | **0/1** | 0/1 |
| gentoo | 8 | `emerge ebuild emerge-webrsync eselect portageq qlist` + **`eclean equery`** | 8 / 8 | 6/8 (`portageq emerge-webrsync`) | 6/8 |
| nixos | 11 | `nix nix-env nix-store nix-build nix-shell nix-collect-garbage nix-channel nix-instantiate nix-prefetch-url nix-copy-closure` + **`nixos-rebuild`** | 11 / 10 | 11/11 (system-path man) | 11/11 |
| macos (host) | 1 | `brew` | 0 / 0 | 1/1 | 0 |
| **total VM 8** | **61** | all carded baseline; uncarded `[]` | | **56/61** | **56/61** |

- **Docs:** the 2-R60 VM docs store already holds the manager man pages — nothing had to be added to `data/docs`. The 5 tools without a doc record (`apk`, `rpmquery` on Fedora+openSUSE, `portageq`, `emerge-webrsync`) ship **no man page** in the VM image (they are aliases/scripts without one; Alpine's `apk-tools 3.0.9` image ships none), so there is no record to parse. `apk --help` (1,853 B) remains the only doc source for Alpine's manager card, unchanged from 2-R50.
- **What the VM changes:** 4 tools the container image did not have are now present and already carded (`apt-sortpkgs`, `eclean`, `equery`, `nixos-rebuild`); man pages are now *as shipped* on Ubuntu (10/10, R50: 0 — the container image suppressed them; the VM docs reinstall restored them), Debian, Arch, Gentoo, Fedora/openSUSE partially, NixOS via the system path. All 61 `--help` outputs were captured in-VM (the program sweep's deny-list skips apt/dnf/zypper/pacman/apk/emerge/nix, so the package sweep captures them).
- Versions moved with the VM images: apt 3.2.2 / dpkg 1.23.7 (Ubuntu), dpkg 1.22.22 (Debian), rpm 6.1.0 + dnf5 5.4.6 (Fedora), pacman 7.1.0 (Arch), rpm 4.20.1 + zypper 1.14.103 (openSUSE), portage 3.0.83 (Gentoo), Nix 2.35.6 + NixOS 26.11.2320 (NixOS), apk-tools 3.0.9 (Alpine).

---

## 4. Installed-package metadata

`packages.jsonl` record shape unchanged: `{pkg_id, family, manager, name, version, summary, size_bytes, maintainer, homepage, license, arch, source_db, extra}`.

| family | manager | records | with desc | desc % | with size | homepage | maintainer | source |
|---|---|---|---|---|---|---|---|---|
| ubuntu | dpkg | 685 | 685 | 100.0 | 685 | 575 | 685 | `dpkg-query -W` (in-VM) |
| debian | dpkg | 371 | 371 | 100.0 | 371 | 305 | 371 | same |
| fedora | rpm | 575 | 575 | 100.0 | 575 | 575 | 575 | `rpm -qa --qf` |
| opensuse | rpm | 388 | 388 | 100.0 | 388 | 388 | 388 | same |
| arch | pacman | 217 | 217 | 100.0 | 217 | 217 | 217 | `pacman -Qi` |
| alpine | apk | 213 | 213 | 100.0 | 213 | 213 | 205 | `/lib/apk/db/installed` |
| gentoo | portage | 302 | 302 | 100.0 | 302 | 234 | 0 | `/var/db/pkg/*/*` vdb |
| nixos | nix | 717 | **87** | **12.1** | 0 | 0 | 0 | `/run/current-system` closure paths + nixpkgs `meta.description` join |
| **total VM 8** | | **3,468** | **2,838** | **81.8** | 2,751 | 2,507 | 2,441 | |

Installed sizes (sum of `size_bytes`): Ubuntu 2.63 GB, Debian 0.68 GB, Fedora 1.52 GB, openSUSE 0.72 GB, Arch 2.46 GB, Gentoo 1.63 GB, Alpine 0.08 GB, NixOS none (store paths carry no size).

- **Non-Nix descriptions are complete** from each manager's own DB: `dpkg-query ${binary:Summary}`, `rpm -qa %{SUMMARY}`, `pacman -Qi Description`, Gentoo vdb `DESCRIPTION`, `/lib/apk/db/installed` `T:`.
- **NixOS:** the installed set is the runtime closure of `/run/current-system` (729 store paths → 717 unique `name-version`, normalised by the same rule as `harvest/vm/vm_common.sh nix_sys_pkgs`). 87 records get a description from the nixpkgs attribute metadata the provisioner evaluated for the frame/doc attrs (`data/vm/prov/nixos-26.11/out/meta/descriptions.tsv`, 96 attrs); the remaining ~630 base-system default packages have no description in the store or in that join (recorded, not a capture miss). R50 had 0/122.
- **Gentoo:** 302 records = the 302 vdb package dirs; `category`, `slot`, `repository`, `homepage`, `license`, `size` from the vdb (2-R50: 292). Maintainer is absent for Gentoo (vdb has no maintainer field, same as 2-R50).
- **Alpine:** 213 records (R50: 16) with 100 % descriptions now present in `/lib/apk/db/installed` `T:`; `origin`, `depends`, `provides` kept in `extra`.

---

## 5. Repository universe

The VM package sweep (`harvest/vm/in_vm_system.sh`) captured the repository name universe per family into `os/system/packages/`; the VM way is **names only, no refresh at capture time** (provisioning had already refreshed the indices; the repo lists were read from the live cache). `repo.json` records manager, universe, method and detail; the raw name list is in `raw/pkgs/repo/repo-names.txt`.

| family | method (VM) | universe | vs 2-R50 (like-for-like) |
|---|---|---|---|
| ubuntu | `apt-cache pkgnames` from the VM's apt lists | **83,514** | 83,514 — **identical set** |
| debian | same | **69,395** | 68,294 — +1,101 added, 0 removed |
| fedora | `dnf -q repoquery --available --qf %{name}` \| sort -u | **68,029** | R50 83,451 was NEVRA lines → 68,029 distinct names — **identical set** |
| opensuse | `zypper --no-refresh -n packages` \| name \| sort -u | **51,134** | R50 51,161 rows → 51,134 distinct names — **identical set** |
| arch | `pacman -Slq` \| sort -u | **13,665** | 13,665 — **identical set** |
| alpine | `APKINDEX` `P:` names from `/var/cache/apk` (fallback `apk search -q`) | **28,567** | 28,576 `apk search -v` lines (lines vs names: 9 more rows) |
| gentoo | `find /var/db/repos/gentoo -name '*.ebuild'` \| wc -l | **33,678 ebuilds** (180 cat.) | 33,683 ebuilds (185 cat.) — 5 fewer in the VM tree snapshot; **19,469 distinct `<cat>/<pkg>`** in `detail.distinct_packages` |
| nixos | nixpkgs **top-level** attrNames (`builtins.attrNames (import <nixpkgs> {})`, provisioner record) | **28,879** | R50 105,450 was `nix-env -qaP` **attribute paths** (nested attrs included) — different measure; `nix-env -qaP` was not re-run in the 4 GiB VM |
| macos (host, kept) | Homebrew formula.json + cask.json (2-R46 API cache) | **16,770** | unchanged (8,803 formulae + 7,967 casks, 100 % desc) |

Only Homebrew carries descriptions in the universe; apt/dnf/zypper/pacman/apk/portage/nix lists are names only (same as 2-R50).

---

## 6. Config surfaces

`config.json` + `raw/config/` are filtered from the VM `/etc` capture (`os/etc/etc-tree.tsv`, which has `path type size mtime mode sha256 restricted link-target` for every `/etc` entry of the VM snapshot) to the same package-manager dirs as 2-R50 (`/etc/apt /etc/dpkg /etc/dnf /etc/yum.repos.d /etc/yum.conf /etc/pacman.conf /etc/pacman.d /etc/zypp /etc/portage /etc/nix /etc/apk /etc/rpm /etc/dpkg.cfg.d /etc/apt.conf.d`); content copies ≤ 64 KiB and non-restricted are in `raw/config/files/`.

| family | entries | files | bytes | restricted | what the VM shows |
|---|---|---|---|---|---|
| ubuntu | 26 | 25 | 20,526 | 0 | `apt.conf.d` 13 + `preferences.d` 2 + `sources.list` + `ubuntu.sources` + 2 keyrings; `dpkg.cfg.d/excludes` still drops man pages but the VM docs were reinstalled |
| debian | 22 | 21 | 85,982 | 0 | `debian.sources`, apt.conf.d, 10 trusted.gpg.d, dpkg.cfg.d |
| fedora | 11 | 11 | 444 | 0 | `dnf.conf`, `protected.d/*`, `rpm/macros.*` (R50: 4) |
| arch | 12 | 12 | 2,823,975 | **1** | `pacman.conf`, mirrorlist, `gnupg/` incl. `pubring.gpg` 1.38 MB + backup and `private-keys-v1.d/*.key` (**restricted**, content not copied) |
| opensuse | 12 | 12 | 10,894 | 0 | 6 `.repo` files, `zypper.conf`, `vendors.d`, `systemCheck`, `needreboot`, `zypp.conf` |
| alpine | 5 | 5 | 1,634 | 0 | `repositories`, `world`, `arch`, 2 keys |
| gentoo | 17 | 16 | 94,694 | **2** | `make.conf`, `binrepos.conf/gentoo.conf`, `make.profile` symlink, **`gnupg/`** (getuto keyring; 2 private keys restricted) |
| nixos | 2 | 0 | 0 | 0 | `/etc/nix/nix.conf` → `/etc/static/nix/nix.conf`, `/etc/nix/registry.json` → static (the whole config is a store path); `nixos-configuration.nix` is in the VM capture `os/system/packages` |
| **total VM 8** | **107** | **102** | **3,038,149** | **3** | (R50: 71 / 67 / 1.6 MB / 0) |
| macos (host, kept) | 46 | 14 | 56,607 | 0 | unchanged |

**Correction carried by this round:** the 2-R50 organizer read column 3 (`mtime`) as the `sha256` of a config file. The VM config records now carry the real sha256 (column 5); the 102 file hashes are genuine. The 3 restricted entries are the VM-local pacman/portage signing keys generated by `pacman-key --init` / Gentoo `getuto` — public key material is ordinary config; the private key files are flagged and their content is not in the snapshot.

---

## 7. Data trees / databases

Tree inventories were re-extracted in-VM (`harvest/vm/in_vm_packages.sh`, same `tree_of` as 2-R50: `find` counts + `du -sk`; POSIX walker fallback) because the VM snapshots hold package DBs but no tree sizes. `trees.tsv` columns are unchanged; samples in `raw/trees/sample-*.txt`; `raw/trees/db-special.txt` holds the raw counts.

| family | primary database | files | size | other trees |
|---|---|---|---|---|
| ubuntu | `/var/lib/dpkg` | 2,999 | 39.2 MB | `apt/lists` 63 files / 179.9 MB; `/var/cache/apt` 688 files / 1.17 GB (provisioning archives); `dpkg/info` 2,941 |
| debian | `/var/lib/dpkg` | 1,709 | 13.4 MB | `apt/lists` 17 / 171.3 MB; `/var/cache/apt` 375 / 263.6 MB |
| fedora | `/usr/lib/sysimage/rpm` | 5 | 54.8 MB | `libdnf5-cache` 18 / 96.6 MB; `rpmdb.sqlite` 54 MB; `/var/lib/rpm` symlink |
| opensuse | `/usr/lib/sysimage/rpm` | 3 | 37.7 MB | `zypp/cache` 45 / 71.3 MB; `Packages.db` + `Index.db` |
| arch | `/var/lib/pacman/local` | 666 | 8.7 MB | `sync/` 4 files / 11.2 MB (synced DBs); `pacman/pkg` 300 / 502 MB; `pacman` 670 |
| alpine | `/lib/apk/db` | 4 | 0.6 MB | `apk/cache` 2 / 3.0 MB |
| gentoo | `/var/db/pkg` | 10,143 | 52.5 MB | **`/var/db/repos/gentoo` 133,738 files / 755.3 MB** (full synced tree); `binhost` 18 / 25 MB; `distfiles` 0 |
| nixos | `/nix/store` | 223,605 | 3,490.8 MB | `/nix/var/nix/db` 6 files / 3.8 MB; `nix-var` 11; `profiles` 0; `current-system` 1 symlink |
| macos (host, kept) | `/opt/homebrew` | 242,611 | 16,852.6 MB | unchanged |

`nix-store` 223,605 files / 3.49 GB (R50: 61,512 / 883.5 MB) and Gentoo's 755 MB synced tree are the two big additions the container run could not keep; the caches (`apt-cache` 1.17 GB, `pacman-pkg` 502 MB) are provisioning residue from the VM captures.

---

## 8. What the VM adds over the container landscape

- **Complete system package DBs** instead of the 16–292-package image frames (Ubuntu 685, Debian 371, Fedora 575, Arch 217, openSUSE 388, Gentoo 302, Alpine 213, NixOS 717 closure records) — the same DBs the 2-R52–R59 snapshots verify 13/13.
- **Real `/etc` package-manager config**: Gentoo's `getuto` gnupg keyring + 14 extra entries, Fedora's dnf5 config set, NixOS `/etc/nix` → `/etc/static` → store symlinks, Arch's real keyring (with restricted private key), Ubuntu's restored doc-package config.
- **Manager man pages as shipped** on Ubuntu/Debian/Fedora/openSUSE/Arch/Gentoo/NixOS (56/61 tools) where the container images had 0–partial; `--help` for all 61 managers including the deny-listed ones.
- **4 extra manager tools** already present and carded in the VM baselines: `apt-sortpkgs` (Debian), `eclean` + `equery` (Gentoo), `nixos-rebuild` (NixOS).
- **Nix store paths**: 4,559 store entries / 223,605 files / 3.49 GB and the 717-record closure with a 87-record nixpkgs description join (R50: 0 %).
- **Nixpkgs universe as a top-level attr list** (28,879) recorded by the provisioner instead of a channel-only count; a container-independent record of the nixpkgs revision (`26.11.2320.ff8c1669a92f`).
- **Gentoo's synced ebuild tree** is on disk (133,738 files) instead of deferred; 33,678 ebuilds / 180 categories measured.

---

## 9. Harness and how it was produced

- **`harvest/vm/in_vm_packages.sh`** — read-only in-VM re-extract, root, no network, no refresh: (1) the 48-candidate manager probe (path, version, man pages as shipped, doc dirs, `--help` capped at 256 KiB + `-h`/`help` forms; NixOS `MANROOT=/run/current-system/sw/share/man`); (2) the 2-R50 tree inventory list (`find` counts + `du -sk`, POSIX walker fallback, 2-R50 TSV columns) + `db-special.txt` (Gentoo ebuild/category counts); (3) full installed-package dumps: `dpkg-query -W -f '${Package}\t${Version}\t${binary:Summary}\t${Installed-Size}\t${Maintainer}\t${Homepage}\t${Status}'`, `rpm -qa --qf NAME/VERSION-RELEASE/SUMMARY/SIZE/PACKAGER/URL/ARCH/LICENSE` (256 MiB `ulimit -f` for openSUSE's SIGXFSZ), `pacman -Qi`, `/var/db/pkg/*/*` vdb TSV, `/lib/apk/db/installed`, Nix closure (`nix-store -qR /run/current-system` store-path list + normalised names).
- **`harvest/vm/pull_packages.sh <canonical>`** — starts `codex-<canonical>` if stopped, copies the script in via `limactl copy`, runs it as root, tar-pulls `/var/tmp/codex-pkgs` to `data/packages/<snapshot>/vmraw/`, stops the VM again if it started it.
- **`harvest/packages_vm.py <canonical>…`** — assembles the 2-R50 `raw/` layout from the VM program snapshot (`os/etc/etc-tree.tsv` → config surface filter + files; `os/system/packages/*` → repo name list + `vm-repo.json`; `_snapshot.json`/capture json for os-release, timestamp, pin image, vm name; `data/vm/prov/<canon>/out/meta/descriptions.tsv` → `nix-descriptions.tsv`) plus `vmraw/` (managers, pkgs, trees, meta), writes `_image.txt`, then runs `harvest/organize_packages.py`.
- **`harvest/organize_packages.py`** (patched): `vm-repo.json` branch in `repo()`; optional `nix-descriptions.tsv` join in `parse_nix`; `docs_in_store` per manager (looks up `data/docs/<family>/*/<tool>.json`); **config sha256 column fix** (p[5], not p[3]); summary carries `source`, `vm`, `program_snapshot` and `round: 2-R62 (package-manager landscape, VM)`.
- **`harvest/pkg_inventory.py`** (patched): selects one snapshot per family through `harvest/snapselect.py` (VM/host over container), `round: 2-R62`, `source`, `docs_in_store`, `sources` map in `PKG-metadata.json`.
- **`harvest/packages_vm_check.py [--write]`** — verification table + `PKG-verify-2R62.json`.
- **Reproduce:** `sh harvest/vm/pull_packages.sh <canonical>` × 8 → `python3 harvest/packages_vm.py <canonical>…` → `python3 harvest/pkg_inventory.py --write` → `python3 harvest/packages_vm_check.py --write`.
- **Pitfalls hit:** (a) `limactl start` for `codex-gentoo` takes ~6 min on a cold boot and `codex-nixos-26.11` reports `degraded` (guest agent not yet up) while already Running — the driver tolerates `limactl start`'s exit status and re-checks `limactl list` before running; (b) NixOS has no `/usr/share/man` — the manager probe must use `/run/current-system/sw/share/man` or all 11 Nix managers look man-less; (c) the in-VM probe historically `DENY`s apt/dnf/zypper/pacman/apk/emerge/nix in the program sweep, so the manager `--help` must come from this package pass; (d) the VM `/etc` capture's `etc-tree.tsv` already holds the real sha256 at column 5, exposing the 2-R50 organizer column bug; (e) `/var/lib/rpm` is a symlink on Fedora/openSUSE — the symlinked tree line is recorded but the real DB is `/usr/lib/sysimage/rpm`.

---

## 10. Verification and retirement

- **`PKG-verify-2R62.json` — 0 errors** across the 9 snapshots: every manager has `help_captured`; every family has a non-empty installed set, a repo universe, config entries matching `entries_list`, and a manifest; `installed.total` matches `packages.jsonl`.
- **Like-for-like repo checks:** Ubuntu, Fedora (names), openSUSE (names) and Arch sets are **identical** to 2-R50; Debian adds 1,101 names and removes 0; Gentoo ebuilds 33,678 vs 33,683; Alpine 28,567 vs 28,576 lines; NixOS is a different measure (§5).
- **`data/packages` disposition:** the 8 container snapshots (`*-2026-12-25`, alpine/arch/debian/fedora/gentoo/nixos-system/opensuse/ubuntu) were moved to `~/.Trash` with `/usr/bin/trash -v`; `macos-27.3-arm64-2026-12-25` (host) is **kept as is**. `data/packages` went 89 MB → ~15 MB for the 8 VM snapshots (metadata only, `vmraw` included; 69 MB with the kept macOS host snapshot).
- **Disk:** started at 14 GiB free (62 GB in `~/.Trash` from 2-R60); the owner emptied the Trash during this round, so the round ends at **98 GiB free** — the 8 GiB stop-line was never approached and no large directory was moved to Trash (only the 8 small container package snapshots).

---

## 11. Limits

- **NixOS descriptions 87/717 (12.1 %)**: only the frame/doc attrs were evaluated in nixpkgs; the base-system closure paths have no metadata and `/nix/store` has no description DB. Better than R50 (0 %), still partial.
- **NixOS universe is top-level attrNames (28,879)**, not `nix-env -qaP` attribute paths (R50: 105,450). Re-running the full attribute-path evaluation in the 4 GiB VM was not attempted; the measure is recorded in `repo.json.detail.method_note`.
- **Gentoo tree differs slightly**: 33,678 ebuilds / 180 categories vs R50's 33,683 / 185 (different tree snapshot date); distinct `<cat>/<pkg>` 19,469 is also in `repo.json.detail`.
- **Alpine `apk` has no man page** in the VM image (`apk-tools 3.0.9`) → no doc record, 0 options in the card; `--help` (1,853 B) is captured for a card rebuild.
- **`rpmquery` (Fedora, openSUSE), `portageq`, `emerge-webrsync` (Gentoo) have no man page** as shipped → no doc record.
- **Restricted config:** the 3 VM-generated pacman/portage signing private keys are listed with hash + size but content is not copied; the arch keyring includes a 1.38 MB `pubring.gpg` and its `~` backup, which dominate the 3.04 MB config total.
- **Repository universes are names only** (except Homebrew); closing description coverage needs the 2-R46 metadata sources (Debian Contents, Arch .files, nix-index), out of scope.
- **Config surfaces are the 2-R50 directory list**, not all of `/etc` (the full 1,455-entry Ubuntu `/etc` lives in the program snapshot; the package-manager subset is what this store records). NixOS `/etc/nixos/configuration.nix` stays in the VM capture, not duplicated here.
- **No T4 verification** (`dpkg --verify`, `rpm -V`, `pacman -Qkk`, `emerge -p`, `nix-store --verify`) — unchanged from 2-R50.
- **macOS is the unchanged 2-R50 host capture** (2026-12-25): still 100 % desc, `brew` still uncarded, no sizes.

---

## 12. Files

- **Committed:** this report; `docs/2-research/data/program-surface/PKG-{inventory,managers,metadata}.json` + `PKG-verify-2R62.json`; new `harvest/vm/in_vm_packages.sh`, `harvest/vm/pull_packages.sh`, `harvest/packages_vm.py`, `harvest/packages_vm_check.py`; patched `harvest/organize_packages.py`, `harvest/pkg_inventory.py`.
- **Git-ignored** (`data/.gitignore` → `packages/`): `data/packages/<canonical>-arm64-2026-12-26/` × 8 (raw capture, `vmraw/` in-VM extract, `packages.jsonl`, `managers.json`, `repo.json`, `trees.json`, `config.json`, `_snapshot.json`, `manifest.json`), plus the kept macOS host snapshot.
- **Trashed:** `data/packages/{alpine-3.24,arch,debian-13,fedora-45,gentoo,nixos-system-26.11,opensuse-tumbleweed,ubuntu-26.04}-arm64-2026-12-25` (the 2-R50 container landscape).
- **Still container-derived:** `data/development` + `cards-development` + `docs-development` (2-R61, the last deferred landscape).
