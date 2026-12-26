# 2-R66c — T7 phase 3 adapters: package ownership, AppStream descriptions, system schema DBs

| Field | Value |
|---|---|
| **Item** | Task 2-R66c — add the phase-3 T7 adapters on the 2-R66a framework: Debian/Ubuntu Contents indexes, Arch `.files`, AppStream DEP-11, sysctl.guide/sysctl-list, kconfiglib Kconfig dump, udev hwdb + modules.alias + modinfo; validate (0 errors, anchors sha, idempotent), record conflicts vs T1/T4, licence-ledger entries, report |
| **Status** | **complete** — 7 new T7 sources, **257,743 claims** (debian-contents 71,970 · ubuntu-contents 87,211 · kconfig-db 68,297 · arch-files 16,311 · udev-modules 7,131 · appstream-dep11 4,284 · sysctl-db 2,539); ledger **2,001,133 → 2,258,876 claims** on **222,928 → 341,279 subjects**; T7 now **541,586** (24.0 % of the ledger); per-source validation **0 errors** (all anchors sha ok, pointers resolved), **re-run adds 0** for all seven; **721 conflicts recorded vs T1/T4, nothing overwritten**; licence ledger +7 entries; `ADAPT-t7-*.json` written; global validation 0 errors |
| **Basis** | protocol `28` §3 (T7 alternate/seed/example), §6 (anchored, mapped never merged, licence ledger, no silent overwrite), §7 (ingestion contract), §8 (subject ids: `package:<manager>:<name>`, `knob:<domain>:<key>`, `program:<family>:<name>`, `system:<family>:<rest>`); 2-R66a (`adapters/` framework, `validate_source`, licence ledger); 2-R66b (`pre_exists` another-tier rule); 2-R46 `LEVERAGE-ingest-plan.json` phase 3, `LEVERAGE-sources.json` D13/D12/D17/E03/F03/F05/F07 |
| **Host** | macOS 27.3.1 arm64, network on (deb.debian.org, archive.ubuntu.com, mirror.archlinuxarm.org, cdn.kernel.org, GitHub API); `limactl` used once on the existing `codex-debian-13` VM for the udev capture |
| **Artifacts** | `docs/2-research/data/program-surface/ADAPT-t7-{debian-contents,ubuntu-contents,arch-files,appstream-dep11,sysctl-db,kconfig-db,udev-modules}.json`, refreshed `ADAPT-t7-{summary,licences}.json`, `data/sources/LICENCES.json`; refreshed `docs/2-research/data/claims/CLAIMS-{stats,validation}.json`; raw + derived cache `data/sources/<sid>/2026-12-26/` (git-ignored) |
| **Code** | `adapters/contents_index.py` (shared Debian/Ubuntu mapper), `adapters/{debian_contents,ubuntu_contents,arch_files,appstream_dep11,sysctl_db,kconfig_db,udev_modules}.py`, `adapters/common.py` (+7 `LICENCES` entries), `adapters/run.py` (registers seven, `TASKS` map), `adapters/README.md`, `claims/README.md` |

---

## 1. Verdict

**Ownership, long descriptions and the system schemas are in the ledger: 257,743 claims from seven external sources, valid, idempotent, licence-ledgered, 721 disagreements recorded against T1/T4 and none overwritten.**

| source | claims | licence | mapped | unmapped / not emitted |
|---|---|---|---|---|
| `debian-contents` | **71,970** (active 69,705 · conflict 149 · proposed 2,116) | Contents index facts | **1,021 of 1,074** debian programs (1,103 (program, package) pairs) · **68,751** `package:dpkg:*` archive manifests | 44,287 commands of 47,369 exec basenames → `_unmapped.jsonl`; 2,061 proposed commands (of other families) |
| `ubuntu-contents` | **87,211** (active 85,221 · conflict 500 · proposed 1,490) | Contents index facts | **1,819 of 1,876** ubuntu programs (2,140 pairs) · **83,581** archive manifests | 46,991 of 50,233 basenames; 1,423 proposed |
| `arch-files` | **16,311** (active 14,831 · conflict 64 · proposed 1,416) | `.files` DB facts | **1,260 of 2,077** arch programs (1,314 pairs) · **13,581** `package:pacman:*` manifests | 18,157 of 20,814 basenames; 1,397 proposed |
| `appstream-dep11` | **4,284** (active 4,276 · conflict 8) | DEP-11 metadata, per-package | **4,284** (family, package) of 4,944 DEP-11 components: 4,068 long descriptions, 216 summary-only | 0 (some packages have several components: ids kept in qualifiers) |
| `sysctl-db` | **2,539** (all active) | GPL-2.0 kernel docs (repo Unlicense) | **1,284** `knob:sysctl:*`: 828 descriptions, 427 defaults, 1,284 provenance records | 456 knobs with no doc text (source-ref only); `has_type` 0 (no type field) |
| `kconfig-db` | **68,297** (all active) | GPL-2.0 kernel Kconfig (kconfiglib ISC) | **17,579** `knob:kconfig:*`: 17,579 type, 3,956 default, 14,409 help, 14,774 prompt | 3,170 symbols without help, 13,623 without default |
| `udev-modules` | **7,131** (all active) | LGPL-2.1 hwdb + GPL-2.0 module metadata | **1,319** `system:debian:module/*`, **2,724** `system:debian:hwdb/*` (29 files) | 5 vendor-name hwdb tables (121,391 patterns) excluded; 3 module names with no modinfo record |
| **total** | **257,743** | 7 entries | 91,975 package subjects · 18,863 knobs · 4,041 system subjects · 3,472 program subjects | — |

**What the ledger gains that it had none of before:** ownership for commands that are *not installed* — every archive program with its providing package(s) and every package with its file/executable manifest (`package:dpkg:*` 79,345 subjects, `package:pacman:*` 13,581); a second, independent ownership source per family (recorded against the T1 cards: 721 disagreements, 3,844 agreements); long descriptions for 4,284 packages (AppStream); two new knob domains — `knob:sysctl:*` (1,284, kernel runtime knobs) and `knob:kconfig:*` (17,579 kernel build symbols with type/default/help) — where the ledger had only `knob:nix:*`; and module/device metadata in the `system:` class (4,041 subjects).

No blockers. One source of the plan was **not ingested**: `nix-index-database` publishes only the binary `NIXI` index since 2023 (see §8.1).

## 2. Sources

| source | files (staged, sha256 in the manifest) | bytes (compressed) | rows / records |
|---|---|---|---|
| `debian-contents` | Debian trixie `main/Contents-arm64.gz` (12.6 MB) + `main/Contents-all.gz` (38.2 MB) + `contrib/Contents-{arm64,all}.gz` | 52 MB | 8,193,641 rows → 48,018 exec rows, 68,751 packages |
| `ubuntu-contents` | Ubuntu resolute `dists/resolute/Contents-arm64.gz` (all components in one index) | 57 MB | 9,349,205 rows → 51,429 exec rows, 83,581 packages |
| `arch-files` | ALARM aarch64 `core.files.tar.gz` (1.7 MB) + `extra.files.tar.gz` (45.5 MB) | 47 MB | 13,581 packages (314 core + 13,267 extra), 21,167 exec rows |
| `appstream-dep11` | Debian trixie `main/contrib/non-free` + Ubuntu resolute `main/universe/multiverse/restricted` → `Components-arm64.yml.gz` | 13.9 MB | 4,944 components (7 headers), 4,944−1 without package |
| `sysctl-db` | `leommxj/sysctl-list` @ commit `bda44e2…` (1,284 `params/*.json`, 1,554 `blobs/*.json`) | 46 MB (clone) | 1,284 parameters (kernel tags v2.6.11 … v6.19) |
| `kconfig-db` | `linux-6.12.123.tar.xz` (149 MB) → `kconfig-db.json` (18.1 MB, 17,579 symbols, 2,323 Kconfig files) | 149 MB + 18 MB | 17,579 symbols |
| `udev-modules` | Debian 13 VM capture `udev-capture.tar.gz`: `hwdb.d/*.hwdb` (34 files), `modules.alias` (2,634 lines), `modules.dep`, `module-names.txt` (1,322), `modinfo.txt` (24,200 lines) | 1.8 MB | 1,319 modules, 2,724 hwdb records |

**Arch source vs snapshot.** The `arch` family snapshot is Arch Linux **ARM** aarch64; the `.files` DBs are ALARM's `core`/`extra` (aarch64) — the same repository the snapshot installed from. Arch Linux x86_64 `.files` (pkgbuild.com) were the plan's namesake; not fetched (family mismatch).

**AppStream per component.** One licence-ledger entry (`appstream-dep11`) covers the seven component catalogs; the per-claim `qualifiers.component` and `qualifiers.catalog` carry the component so a per-component view is a `GROUP BY`. Per-package metadata licence is upstream's (FSFAP / CC0 / MIT …), recorded in the ledger entry's `licence` text.

## 3. Anchors: derived indexes (the gz / tar / binary sources are not line-anchorable)

A Contents row lives inside a gz stream, an AppStream component inside a YAML multi-doc stream, a
modinfo record inside a 24k-line capture. `validate_source` needs an anchor that *resolves*, so each
adapter writes a deterministic derived staging file next to the raw source and anchors there
(`sha256` of the derived file, recorded in the manifest `inputs.derived`), with the original
coordinate in `qualifiers`:

| source | derived file | anchor | original coordinate kept in |
|---|---|---|---|
| contents (deb/ubuntu) | `exec-index.tsv` (one line per executable row) | **line** anchor (`line_checked` 1 file, 0 bad) + `pointer: contents-row:<n>` | `qualifiers.source_file`, `contents_row` |
| contents (deb/ubuntu) | `package-index.json` (68,751 / 83,581 package records) | **JSON pointer** `/packages/<i>` | `qualifiers.component`, `section` |
| arch-files | `arch-files-index.json` | JSON pointer `/packages/<i>` and `/packages/<i>/bins/<j>` | `qualifiers.source_db`, `repo`, `files` |
| appstream-dep11 | `appstream-index.json` | JSON pointer `/docs/<i>/description` (or `/summary`) | `qualifiers.catalog`, `catalog_doc` |
| sysctl-db | `sysctl-db-index.json` | JSON pointer `/knobs/<i>/{description,default}` | `qualifiers.doc_path`, `kernel_version`, `heading` |
| kconfig-db | `kconfig-db.json` (the dump itself) | JSON pointer `/symbols/<i>/{type,default,help,prompt}` | `qualifiers.defined_at` |
| udev-modules | `udev-modules-index.json` | JSON pointer `/modules/<i>/{description,license,alias_count}`, `/hwdb/<j>` | `qualifiers.file`, `line` |

The derived files are regenerated identically on every run (scan order / sorted packages) and their
shas are stable across re-runs, which is what makes the idempotence check meaningful.

## 4. Mapping per source

### 4.1 `debian-contents`, `ubuntu-contents` — file → package for the whole archive (`contents_index.py`)

The gz is **streamed line by line** (Python gzip text iterator; only executable-path rows are held in
memory: 48k / 51k rows). Row format `path  [component/]section/package[,section/package…]`; a file
can be listed by several packages (`kernel/linux-image-…,kernel/linux-image-…-unsigned`).

| situation | claim | debian | ubuntu |
|---|---|---|---|
| executable path whose basename is a program of the family (pre-ingest `program:<family>:<name>`) | `owned_by_package` `{"family": …, "owner": <package>}` (the T1 cards' value shape), per (program, package) pair, `list` of paths in `qualifiers.files` | **1,103 pairs → 1,021 programs** (954 active, **149 conflict**) | **2,140 pairs → 1,819 programs** (1,640 active, **500 conflict**) |
| basename is a program of another family | `proposed` `program:<family>:<name>` with `candidate_match` | 2,116 claims / 2,061 subjects | 1,490 / 1,423 |
| basename is no program of any family | no claim; `_unmapped.jsonl` (command, packages, path) + listed in the package `executables` | 44,287 commands | 46,991 commands |
| every package of the index (the non-program files, aggregated) | `package:dpkg:<pkg>` `has_field` record `{field: "archive_contents", files per index, file_count, executables_count, executables (cap 300), truncated, component, section}` | 68,751 packages (15,215 with executables) | 83,581 (16,265) |

Coverage: **95 % of the debian snapshot's programs** (1,021 / 1,074) and **97 % of ubuntu's** (1,819 / 1,876) have an archive owner claim — the remainder are programs the snapshot lists without an executable in `bin`/`sbin` dirs (shell builtins, aliases, path-qualified names). New subjects: 67,878 (debian) + 73,783 (ubuntu) per-adapter `package:dpkg:*` counts (both adapters write the one `package:dpkg:` namespace, so distinct new dpkg subjects = 78,611) and 3,484 proposed `program:debian|ubuntu:*` subjects.

### 4.2 `arch-files` — `.files` database → `owned_by_package` + `package:pacman:*`

tar.gz streamed member by member (`r|gz`); a package is emitted when both its `desc` (%NAME%,
%VERSION%, %DESC%, %LICENSE%, %URL%, %ARCH%, %BASE%) and `files` (%FILES% list) have been read — the
files member precedes desc in the database (a fixed off-by-one: see §7.2). Executable dirs: same six
as Contents. Result: **1,314 (program, package) pairs on 1,260 of 2,077 arch programs** (1,250 active,
**64 conflict**), 1,416 proposed claims / 1,397 subjects (other-family commands), 18,157 unmapped
basenames, and **13,581 `package:pacman:*` `archive_contents` records** (desc, licence, url, version,
file_count, top_dirs, executables).

### 4.3 `appstream-dep11` — DEP-11 → `pkg_desc` long description

DEP-11 is a multi-doc YAML stream (PyYAML `CSafeLoader` when libyaml is present): doc 0 is the
header (`File: DEP-11`, `Origin: debian-trixie-main`), each following doc one component (`Type`,
`ID`, `Package`, localized `Name`/`Summary`/`Description` maps). The C locale is taken (en fallback);
HTML is stripped (`<p>`, `<li>` → newline, tags removed, entities unescaped, whitespace collapsed).

* 4,944 components → **4,284 distinct (family, package)** (debian 2,094 · ubuntu 2,190); when a
  package has several components (desktop app + addon + firmware) the longest description wins and
  `qualifiers.appstream_ids` lists them all.
* **4,068** claims carry a Description (`field: description`), **216** fall back to the Summary
  (`field: summary`, no Description in any component of that package).
* Value shape: `pkg_desc` text on `package:dpkg:<pkg>` — the same predicate T4 uses for the dpkg
  Status **short** description. **8 conflicts vs T4** (ethtool, fwupd, packagekit, vim-common, …):
  long vs short description, recorded as `conflict` with `conflict_with` = the T4 claim, T4 untouched.

### 4.4 `sysctl-db` — sysctl.guide / sysctl-list → `knob:sysctl:*`

`leommxj/sysctl-list` (Unlicense, the data behind sysctl.guide, pushed 2026-03-22) is a static
extraction of the kernel `Documentation/` sysctl sections (`blobs/<hash>.json` = the doc text under
one heading) and of the kernel's sysctl registration sites (`sourceRefs`: api, source_path, table).

| claim | n | notes |
|---|---|---|
| `has_description` | **828** | latest kernel version that still documents the knob (72 knobs only documented in an older tag: v2.6.12 … v6.x); `qualifiers.kernel_version`, `doc_path`, `heading` |
| `has_default` | **427** | conservative regex on the kernel prose: `Default: <v>` 313 · `… (default)` line value 47 · `default value is <v>` 67; `qualifiers.default_from`, `evidence` (the matched line), confidence 0.6, method `extracted` |
| `has_field` `sysctl_record` | **1,284** | provenance for every parameter: namespace, documented, doc_path, kernel_version, source_path, api, table, first/last tag, n_versions |
| `has_type` | **0** | the database carries no type field and the prose does not state it structurally. The 9 stray `name - INTEGER` lines found in blob texts name *other* parameters → deliberately not emitted (a type guess would be wrong for the subject) |

456 of 1,284 parameters have no doc text (source registration only) → `has_description` absent, the
`sysctl_record` still present (968 carry a sourceRef site).

### 4.5 `kconfig-db` — Linux 6.12.123 Kconfig → `knob:kconfig:<SYMBOL>`

`fetch()` stages `linux-6.12.123.tar.xz` (longterm; the 6.12 series is what the Debian 13 snapshot
runs), extracts only `*/Kconfig*` + `scripts/` into a scratch tree, parses `Kconfig` with kconfiglib
(14.1.0, auto-installed into the scratch dir if absent) for **ARCH=arm64** and writes the dump
`kconfig-db.json` (18.1 MB, 2,323 files, 17,579 unique defined symbols).

| claim | n | value |
|---|---|---|
| `has_type` | **17,579** | `bool` / `tristate` / `int` / `hex` / `string` |
| `has_default` | **3,956** | first default expression as written (`y`, `n`, `0x1000`, `"str"`); all defaults + conditions flag in the record |
| `has_description` | **14,409** | Kconfig `help` text |
| `has_summary` | **14,774** | prompt text |
| `has_field` `kconfig_record` | **17,579** | name, type, prompt, defaults[], depends_on, select, choice, defined_at, help_len |

Two parser-compatibility shims are recorded in the dump (`keyword_shim`): kconfiglib 14.1.0 predates
the `modules` keyword (Linux 6.12) — 2 lines in 2 files are dropped before parsing; `transitional`
(6.17) 0. Also required for the kernel's `scripts/Kconfig.include` tool probes on macOS:
`CLANG_FLAGS=-fintegrated-as`, `LD=$(which ld.lld)`, `SRCARCH=arm64` (see §7.2). No symbol schema
field is affected by the keyword shim.

### 4.6 `udev-modules` — hwdb + modules.alias + modinfo (Debian 13 VM)

Captured inside `codex-debian-13` (kernel 6.12.122+deb13-cloud-arm64): `/usr/lib/udev/hwdb.d/*.hwdb`,
`/lib/modules/<k>/modules.alias`, and `modinfo -k <k>` for all 1,322 module names (loadable + builtin,
in batches) → `modinfo.txt`.

* `system:debian:module/<name>` — 1,319 modules: `has_description` 1,176, `has_licence` 1,181 (the
  module's own licence: GPL, GPL v2, Dual BSD/GPL …), `has_alias` 731 (list: modinfo aliases +
  `modules.alias` patterns, 5,340 patterns total, 2,633 alias lines), `has_field` `module_record`
  1,319 (filename, builtin, author, depends, vermagic, parms[{name,description,type}], modinfo_aliases).
  98 builtin modules; 3 module names of `module-names.txt` produced no modinfo record.
* `system:debian:hwdb/<pattern>` — **2,724** records from 29 hwdb files (`evdev` 587, `usb` 821,
  `ieee1394` 366, `sensor` 300, `pci` 287, `mouse` 186, `sdio` 79, `dmi` 53, `vmbus` 18, `id-input`
  14, `camera` 5, `fb` 4, `joystick` 3, `touchpad` 1; whitespace in 601 patterns replaced by `_` in
  the subject key, original kept in the record). The five vendor-name
  lookup tables (20-OUI 51,805, 20-pci-vendor-model 40,669, 20-usb-vendor-model 23,962,
  20-acpi-vendor 2,731, 20-bluetooth-vendor-product 2,224 = 121,391 patterns) are excluded on
  purpose: vendor id → display name is not device behaviour. Counted in `ADAPT-t7-udev-modules.json`.

## 5. Conflicts (recorded, never overwritten)

| source | predicate | conflict | agreement (same value) | what it is |
|---|---|---|---|---|
| `debian-contents` | `owned_by_package` | **149** | 954 | T1 = package installed in the debian-13 snapshot; Contents = every package in trixie that ships the path. Typical: `aarch64-linux-gnu-*` (T1 `gcc-…`/`binutils-aarch64-linux-gnu` vs multiarch `binutils-multiarch`), `vi`/`ex` alternatives, `perl`-split packages |
| `ubuntu-contents` | `owned_by_package` | **500** | 1,640 | the same, heavier because Ubuntu ships alternative providers: `program:ubuntu:[` is shipped by `coreutils-from-{busybox,gnu,toybox,uutils}` (4 claims, each differing from T1); `aarch64-linux-gnu-*` |
| `arch-files` | `owned_by_package` | **64** | 1,250 | multiple providers in the ALARM archive: `arptables-nft`/`ebtables-nft` ship in both `iptables` and `iptables-legacy` (core); `arptables-nft` T1 names one, T7 records both (2 claims per program) |
| `appstream-dep11` | `pkg_desc` | **8** | — | T4 short summary vs AppStream long description (ethtool, fwupd, packagekit, vim-common, …); both stay active, T7 marked `conflict` |
| `sysctl-db`, `kconfig-db`, `udev-modules` | — | 0 | — | new subject domains/classes: nothing to disagree with |

Reading, same as 2-R66a §4: for ownership the "conflict" is almost always **alternative provider**
(the archive lists all, T1 the one installed); T1 keeps authority, a provider-set view over the T7
rows is the later consumer. The 8 AppStream conflicts are a **granularity** difference (short vs long
description under one predicate) — see §8.4.

Each conflict claim: `status: conflict`, `qualifiers.conflict_with` (other claim ids),
`conflict_tiers`, `conflict_sources`.

## 6. Validation, idempotence, ledger

| source | claims | schema err | anchors (sha ok) | line anchors | JSON pointers | invented subjects | idempotence |
|---|---|---|---|---|---|---|---|
| debian-contents | 71,970 | 0 | 2 derived (2) | 1 file / 48,018 rows, 0 bad | 68,751 / 68,751 (+3,219 label-only on the tsv) | 0 | 0 added |
| ubuntu-contents | 87,211 | 0 | 2 (2) | 1 / 51,429, 0 bad | 83,581 / 83,581 | 0 | 0 |
| arch-files | 16,311 | 0 | 1 (1) | — | 16,311 / 16,311 | 0 | 0 |
| appstream-dep11 | 4,284 | 0 | 1 (1) | — | 4,284 / 4,284 | 0 | 0 |
| sysctl-db | 2,539 | 0 | 1 (1) | — | 2,539 / 2,539 | 0 | 0 |
| kconfig-db | 68,297 | 0 | 1 (1) | — | 68,297 / 68,297 | 0 | 0 |
| udev-modules | 7,131 | 0 | 1 (1) | — | 7,131 / 7,131 | 0 | 0 |

Global ledger (`claims/cli.py validate`): **2,258,876 claims validated**, **0 schema errors**, claim_id
recomputed 2,258,876, anchors resolve (sha ok), 0 option orphans, bad subject classes 0, licence
missing 0 (0 missing, 0 bad, 0 pointer bad; per-source anchor/pointer counts in the table above).
Parity unchanged (no existing source touched). T7 = 541,586 claims in 13 sources.

Ledger deltas: claims **2,001,133 → 2,258,876** (+257,743); subjects **222,928 → 341,279**
(+118,351 = 91,975 `package:` + 18,863 `knob:` + 4,041 `system:` + 3,472 `program:`); status active
1,957,041 → 2,209,041, conflict 3,737 → **4,458** (+721), proposed 40,355 → **45,377** (+5,022); T7
283,843 → **541,586** (24.0 %); ledger files +295 MB (ubuntu-contents 99.0, debian-contents 81.3,
kconfig-db 78.1, arch-files 19.4, udev-modules 7.8, appstream-dep11 6.8, sysctl-db 3.0); SQLite index
1.56 GB. No new predicate: the records use `has_field` with a `field` name (`archive_contents`,
`sysctl_record`, `kconfig_record`, `module_record`, `hwdb_record`); `owned_by_package`, `pkg_desc`,
`has_description`, `has_default`, `has_type`, `has_summary`, `has_alias`, `has_licence` are existing
protocol 28 §4.1 predicates.

Licence ledger (`data/sources/LICENCES.json` = `ADAPT-t7-licences.json`, 13 sources now): +
`debian-contents`, `ubuntu-contents` (index rows are facts), `arch-files`, `appstream-dep11`
(per-component DEP-11 metadata; text field `pkg_desc`), `sysctl-db` (GPL-2.0 kernel docs via
Unlicense repo), `kconfig-db` (GPL-2.0 kernel Kconfig, kconfiglib ISC), `udev-modules` (LGPL-2.1
hwdb + GPL-2.0 module metadata). Every claim of a source carries that source's `claim_licence`
string (validator-enforced).

## 7. Reproduce

```bash
python3 adapters/run.py debian-contents            # fetch (4 gz, 52 MB) → ingest → validate → idempotence (~2 min first, ~18 s re-run)
python3 adapters/run.py ubuntu-contents            # 57 MB gz, ~23 s
python3 adapters/run.py arch-files                 # 47 MB tar.gz, ~8 s
python3 adapters/run.py appstream-dep11            # 7 yml.gz, ~5 s
python3 adapters/run.py sysctl-db                  # git clone --depth 1 (46 MB), ~1 s
python3 adapters/run.py kconfig-db                 # 149 MB tarball → Kconfig extract + kconfiglib parse, ~20 s first
python3 adapters/run.py udev-modules               # needs the staged udev-capture.tar.gz (VM capture), ~2 s
python3 adapters/run.py sysctl-db --ledger-docs    # + CLAIMS-{stats,validation}.json (~2 min full validation)
python3 claims/cli.py query --subject program:debian:ls --predicate owned_by_package --source debian-contents
python3 claims/cli.py query --subject package:dpkg:coreutils --predicate pkg_desc --source appstream-dep11
python3 claims/cli.py query --subject knob:kconfig:CONFIG_USER_NS --limit 5
python3 claims/cli.py query --source debian-contents --status conflict --limit 5
```

`udev-modules` capture (VM, ~40 s): copy `hwdb.d/*.hwdb`, `modules.alias`, `modules.dep`,
`module-names.txt` (from `find ... -name '*.ko*'` + `modules.builtin`) and
`modinfo -k $(uname -r) <name>` for every name into `/tmp/r66c_udev/`, tar it, `limactl copy` to
`data/sources/udev-modules/2026-12-26/udev-capture.tar.gz`.

### 7.2 Traps met (fixed in the adapters)

1. **Debian `Contents-arm64.gz` is under `main/`** (`dists/trixie/main/Contents-arm64.gz`); the
   suite-root path 404s. Ubuntu's `Contents-arm64.gz` IS at the suite root and has no `Contents-all`.
2. **Arch `.files` tar member order** is `files` before `desc`; pairing by "current package dir" must
   wait for both or the previous package's name is used (was caught by the conflict sample:
   `program:arch:setfattr` → `archlinux-keyring`).
3. **kconfiglib 14.1.0 vs 6.12 Kconfig**: `modules` keyword unsupported (shim §4.5); the kernel's
   `scripts/Kconfig.include` probes `cc-version.sh`, `as-version.sh`, `ld-version.sh` — they need
   `scripts/` extracted with the exec bit, `CLANG_FLAGS=-fintegrated-as` and an LLD linker on macOS;
   `SRCARCH` must be set (kconfiglib does not derive it from `ARCH`).
4. **sysctl-list `docRefs` empty in the latest tag** for 72 knobs → search backwards for the last
   documented tag and record it (`doc_version_not_latest`).
5. **modinfo output for builtin modules is multi-module per block** (several `name:`/`description:`
   records under one `filename: (builtin)`) → the parser splits on `name:` changes.

## 8. Open questions

1. **`nix-index-database` not ingested.** The weekly release assets (`index-*-small`, 1.7–105 MB) are
   the binary `NIXI` v1 index (zstd-compressed, ID-referenced store/path records with inline package
   JSON), not the gzip text `files` DB the plan assumed; the last text `files` release is 2022-10-23
   (37 MB, nixpkgs 2022). Decoding the binary format needs the nix-index reader (Rust) — a later
   task or a `nix-locate --db` dump on a NixOS VM. `nixos` still has no `owned_by_package` at all
   (T1, T7), so file→package for nixpkgs stays the one ownership gap.
2. **89,000+ archive commands are not program subjects.** debian 44,287 + ubuntu 46,991 + arch 18,157
   distinct basenames exist only in `_unmapped.jsonl` and in the package `executables` lists. They
   are real programs of the archive (not of the installed snapshots); turning them into `proposed`
   `program:<family>:<name>` subjects would be ~35k per family (the tldr rule) — a protocol decision,
   as in 2-R66a §7.7.
3. **`has_field` is carrying four record kinds.** `archive_contents`, `sysctl_record`,
   `kconfig_record`, `module_record`, `hwdb_record` all ride on `has_field` (as T4's
   `package_record` does). If views need to filter them structurally, a dedicated predicate
   (`package_contents`?) or a required `qualifiers.field` convention is the alternative.
4. **AppStream long description vs T4 short summary under one predicate** (8 conflicts). Either a
   qualifier convention (`field: description|summary` is already on both T7 and T4 rows: T4 sets
   `field: summary`) or a separate predicate (`pkg_long_desc`) would stop the 8 "conflicts" from
   reading as disagreements. Also AppStream is C-locale only here; the catalogs carry 30+ locales.
5. **`knob:sysctl:*` has no type and its defaults are regex-extracted** (427 of 828 documented knobs,
   confidence 0.6, evidence line in the qualifiers). The kernel's `sysctl` entries in
   `Documentation/admin-guide/sysctl/*.rst` give types (`name - BOOLEAN`) in the heading line that
   the sysctl-list blob strips; parsing the upstream RST heading would give `has_type` for ~800.
6. **Kconfig kernel version** is 6.12.123 arm64 (longterm): symbol set and defaults are for that
   tree/arch, not universal. A nixos/darwin-style "all archs" DB would be a second release.
   `kconfiglib` 14.1.0 is the newest PyPI release (2023); when it lags the kernel again the keyword
   shim list (`modules`, `transitional`) needs extending or a fork pinned.
7. **`udev-modules` is one distribution's view** (Debian 13 VM: 1,319 modules, 29 hwdb files). The
   hwdb vendor tables are excluded by file name; another distribution's file set would need the same
   rule re-checked. Module parameters (`parms`) are in the record, not yet claims (`has_knob`?) —
   `knob:module:<mod>.<parm>` is a natural phase-4 follow-up.
8. **Views.** No card/knob/graph builder reads T7 claims yet; the first consumers should be (a) the
   `owner` hop of a card for a program not installed (Contents/`.files`), (b) the package long
   description (AppStream as T7 alternate next to T4's one-liner), (c) a system-knob view over
   `knob:sysctl:*` and `knob:kconfig:*` next to `knob:nix:*` (protocol 25).
