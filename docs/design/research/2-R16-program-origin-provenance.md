# 2-R16 — Program origin, version and date attribution (`R-PROG-2`)

| Field | Value |
|---|---|
| Item | `R-PROG-2` → `2-R16` |
| Roadmap § | `docs/3-implementation/21-codex-engine-program-surface-research.md` §3 row **R-PROG-2**, §4 protocol |
| Feeds | round 17 (origin cells of the program record), `2-11`; spec v3.1 §32 and Annex P; the licence/manifest precedent of `2-R14` |
| Date | 2026-12-23 |
| Status | complete (measured on macOS 27.3.1 and Ubuntu 26.04.1; Alpine 3.24.4 measured via `apk`; rpm/pacman/Nix documented, not measured — no such guest on this host) |
| Evidence grade | strong: macOS receipt/signature/date coverage and the Ubuntu dpkg coverage are measurements over the whole surface (1,269 + 1,817 records); moderate: rpm/pacman/Nix semantics (primary docs, undated max-rpm page); thin: rpm/pacman coverage rates (unmeasured) |
| Fan-out | providers used: 8 · queries: 10 angles · calls: 80 · results: 1,187 · unique URLs: 730 · pages fetched/read: 11/10 |
| Host probes | 5 run, 0 blocked: `PROG-r2-macos-provenance-probe.py` (all 1,269 standard-dir entries), `PROG-r1-enumerate.py` (owner lookup, 2 hosts), `pkgutil`/`codesign`/`otool` spot probes, `apk`/`dpkg` queries in the guests |

## 1. Verdict

Attribution is **two different problems on the two sides of the fence**, and the spec's "origin" cell conflates them. On Linux a package database answers for almost everything: **1,817/1,817** names in Ubuntu 26.04's `/usr/bin`+`/usr/sbin` resolve to an owning package once symlinks are resolved to their real target (37 of 1,157 were "unowned" before resolution, all `/etc/alternatives` links), and `dpkg-query` supplies an exact version; on macOS **0 of 1,269** files in `/bin /usr/bin /sbin /usr/sbin` is owned by any installer receipt (`pkgutil --file-info` returns volume + path only), because those files come from the sealed system snapshot, not from a package — the 36 receipts on this host describe Xcode/CLT, Microsoft Office and XProtect, and even the CLT receipt's 5,425 paths contain **none** under `usr/`. What macOS gives instead is identity without version: `codesign -dv` yields a `com.apple.*` identifier for 974/1,269 files (771 distinct; 95 are Xcode tool-shims), `Platform identifier=27` for all of them, and a `Signed Time` (2026-11-15, matching `kern.version`'s build stamp) — enough to say *who built it and roughly when*, not *which version*. Dates are therefore the weakest cell everywhere: Linux package databases carry **no install date** (Ubuntu's `/var/lib/dpkg/info/git.list` mtime, 2026-11-29, is the only clue; `rpm -qi` and `pacman -Qi` do record one, documented), macOS records an install-time only for receipted packages and a build-time for signed binaries. **Decision:** the record needs a per-attribute confidence plus a `basis` tag (receipt | package-db | signature | build-metadata | path-heuristic | unknown), and "origin" must be split into `origin.publisher` (who), `origin.package` (which artefact), `origin.install_date` and `origin.version`, each independently rated; filling them with a single "probably from Xcode" string is exactly the assumption the evidence forbids. Confidence: high for the macOS and Ubuntu coverage numbers; moderate for rpm/pacman date fields; the rpm/pacman coverage rates are UNVERIFIED.

## 2. The research question

### 2.1 As posed by the roadmap

> **R-PROG-2** — How is a program attributed to its origin, version and date? Per platform: receipts (`pkgutil`), package databases (`dpkg -S`, `rpm -qf`, `pacman -Qo`, `apk info`), brew (`brew list --versions`), language managers, manual installs; what is inferable when no database knows the file; SIP/cryptex/signed-binary evidence; hashes; confidence levels.

### 2.2 What the question involves

| Sub-question | What answers it | Decision it moves |
|---|---|---|
| `Q2.a` What do macOS installer receipts actually cover? | `pkgutil --pkgs/--pkg-info/--files/--file-info` on this host; pkgutil(1) | whether "receipt" is a usable origin source; the macOS origin cell |
| `Q2.b` What do Homebrew and other prefixes record? | `brew list --versions`, `brew info --json=v2 --installed`, `Cellar/*/INSTALL_RECEIPT.json`, `sbom.spdx.json`; docs.brew.sh | prefix origin, version, install time, licence |
| `Q2.c` What do the Linux package managers answer, and at what coverage? | `dpkg -S`/`dpkg-query`, `apk info --who-owns` (measured); `rpm -qf`, `pacman -Qo` (documented) | the Linux origin cell; the resolution rule |
| `Q2.d` What is inferable when no database knows the file? | `codesign -dv`, `otool -l`, `readelf -n` build-id, `.comment`, strings, mtimes, path | fallback ladder and its confidence ceiling |
| `Q2.e` Which version and which date can be had, per source? | each manager's fields + `--version` + `Signed Time` + `time` epoch | the date cell; refresh/incremental logic |
| `Q2.f` What confidence do the sources deserve, and where does assumption start? | measured coverage + stale-database failure modes (`dpkg --verify`, `pacman -Qkk`) | confidence levels in the record; trust tiers |
| `Q2.g` What do the earlier rounds' findings change? | `2-R14` (manifest fields, signature policy, unreliable metadata), `2-R11` (platform divergence, "parse libc not text") | link between program records and the signed manifest model |

### 2.3 Scope

In scope: the mechanisms named above, on macOS 27.3.1 (measured), Ubuntu 26.04.1 and Alpine 3.24.4 (measured for `dpkg`/`apk`), Fedora/RHEL and Arch (documented), Nix and language package managers (documented), content/signature metadata (measured). Out of scope: network attestation services (Sigstore/SLSA as a *supply channel*), licence obligations (`2-R14`), the extraction of the spec cells (`2-R21`).

## 3. Background

### 3.1 What the specification commits to

- **§32 / Annex P**: each program record carries an origin (OS component, OS user-facing tool, package manager, language manager, manual) plus version and date; the roadmap asks for **confidence levels** and the "gap between knowable and assumed".
- **§30.2/§30.4, D134–D140** (`2-R14`): the project's existing provenance discipline for model assets — `revision` (commit hash, never a branch), per-file `sha256`, `licence`, signed manifest (minisign Ed25519), sha verified at fetch and at every load, mismatch = `E_MODEL_VERIFY` + quarantine. That is the pattern an "origin with confidence" must be consistent with.
- **`2-R14`'s finding**: metadata upstream is unreliable (59.0 % of derivative links drop the parent licence; the card tool hard-codes a licence). **`2-R11`'s**: platform semantics differ more than the spec text assumed (`stat` is uutils on Ubuntu 26.04, busybox on Alpine; parse libraries, not command text).

### 3.2 State of the field

- **pkgutil(1)** (Apple, read 2026-12-23): receipt database commands `--pkgs`, `--pkg-info`, `--forget`, `--file-info`; file commands `--bom`, `--payload-files`; and the warning — "the files and directories where receipts are stored are subject to change. Always use pkgutil to query or modify them." Receipt layout is therefore an implementation detail; `pkgutil --file-info` is the only supported per-file query and it answers from the receipt index, not from the file.
- **Homebrew**: `brew info --json=v2 --installed` exposes `formulae[].installed[]` with `version`, `time`, `poured_from_bottle`, `sbom`; `docs.brew.sh/Homebrew-Inventory-and-SBOM` (read 2026-12-23) documents `sbom.spdx.json` inside each keg and a CSV inventory for "software approval or redistribution reviews"; `docs.brew.sh/Querying-Brew` documents `--verbose` showing "installed version paths and receipt details". Installation is per-prefix; kegs are `<prefix>/Cellar/<formula>/<version>/`.
- **Linux**: `dpkg -S`/`dpkg-query -S` maps path → package; `rpm -qf <file>` (max-rpm "Query Commands, Part Two: `-f`", read 2026-12-23) has a documented quirk with symlinked paths ("change your directory to the one holding the file you want to query"); `pacman -Qo /path` (ArchWiki Pacman §Querying package databases, read 2026-12-23) plus `pacman -Qkk` to verify installed files against the database; `apk info --who-owns` (`apk-info.8.scd`, read 2026-12-23) — and Alpine's `apk` answers for a **symlink's target** (measured). Arch's usrmerge news item uses `find /bin /sbin /usr/sbin -exec pacman -Qo -- {} +` as the canonical "find what no package owns" probe (read 2026-12-23).
- **Binary identity**: GNU build-id is an ELF note (`SHT_NOTE`, name `"GNU"`, type 3 `NT_GNU_BUILD_ID`, typically 16 or 20 bytes) created by `ld` into `.note.gnu.build-id` (Fedora BuildID page, read 2026-12-23) — an identifier for debuginfo lookup that also serves as a content fingerprint; **SLSA provenance v1.0** (read 2026-12-23) defines a *build* attestation (`buildDefinition.buildType`, `resolvedDependencies`, `runDetails.builder.id`, `subject` digests) that says nothing about which prefix the artifact was later installed into — supply-chain provenance and local attribution are different planes.
- **Nix** (`nix.dev` `nix-store --query`, read 2026-12-23): `--deriver`/`-d` returns `unknown-deriver` when "the deriver is not known (e.g. in the case of a binary-only deployment)"; `--references`, `--referrers`, `--hash`, `--tree` query the store graph. The store path hash is a content identity, not a publisher.

## 4. Fan-out method and yield

| Provider | Calls | Results | Failures | Median latency |
|---|---|---|---|---|
| research-fused (`mode=research`) | 10 | 200 | 0 | 2,494 ms |
| brave | 10 | 195 | 0 | 914 ms |
| exa | 10 | 200 | 0 | 671 ms |
| parallel | 10 | 200 | 0 | 791 ms |
| keenable (cap 10/call) | 10 | 100 | 0 | 707 ms |
| tavily | 10 | 200 | 0 | 380 ms |
| firecrawl | 10 | **0** | **10** (HTTP 402 "out of credits" / 429 on the cooldown path) | 562 ms |
| donsetch (`intent=auto/code/paper`) | 10 | 92 | 0 | 1,049 ms |
| **total** | **80** | **1,187** | 10 | — |

Unique URLs across all providers: **730** (`data/program-surface/R-PROG-2-fanout.jsonl`, `R-PROG-2-fanout-summary.json`).

Queries (angles): B1 pkgutil receipts · B2 Homebrew receipts/`INSTALL_RECEIPT.json` · B3 dpkg/rpm/pacman/apk ownership · B4 infer without a database (codesign, otool, build-id, `.comment`, strings) · B5 binary provenance identity (build-id, SLSA) · B6 language package managers · B7 Nix store provenance · B8 macOS code-signature identity · B9 rpm/pacman query forms · B10 `apk --who-owns`.

Fallbacks: firecrawl exhausted (10/10 failures) — the fan-out is effectively 7 providers; recorded in the JSONL, not substituted. `support.apple.com` SSV page redirected (content is client-rendered) — cites the measured `mount` line instead. `rpm` documentation came from the undated max-rpm book and man.archlinux.org `rpm.8`; no rpm-side measurement was possible. `developer.apple.com` TN3127 was read only through its "Requirements" focus (identifier/designated-requirement grammar), which is what the `codesign -dv` identifier claim needed. Field thinness: the *mechanics* are well documented; **published coverage rates** for rpm/pacman/receipt databases do not exist in any source found (searches returned only how-to pages), so the only coverage numbers in this report are the ones measured here.

## 5. Findings

### 5.1 `Q2.a` — macOS receipts: 36 records, 0 of 1,269 standard-directory files

| Measurement (`pkgutil`, measured 2026-12-23) | Value |
|---|---|
| `pkgutil --pkgs` | **36** package ids |
| receipts present in `/var/db/receipts` | 12 packages (24 files: `.bom` + `.plist`); largest `com.apple.pkg.Xcode.bom` 41.2 MB |
| `pkgutil --files` per package | 36/36 answer; Xcode 167,553 paths, CLT SDK NMOS 52,931, Microsoft Office Frameworks 45,409, CLT `Executables` 5,425 |
| CLT `Executables` paths under `usr/` | **0** (all under `Library/Developer/CommandLineTools`) |
| `pkgutil --file-info` over `/bin /usr/bin /sbin /usr/sbin` | **0 / 1,269** return a `pkg:` line (volume + path only) |
| `pkgutil --pkg-info com.apple.pkg.CLTools_Executables` | `version: 27.3.0.0.1796019205`, `install-time: 1797369315` (2026-12-15T22:15:15), volume `/`, location `/` |

- The receipt database on a normal Mac describes **what was installed by a `.pkg`** — Xcode/CLT, Microsoft Office, XProtect/MRT/… payload updates, Rosetta — not the OS image. The OS's own 1,269 executables arrive on the sealed snapshot (`/dev/disk3s3s1 … apfs, sealed, read-only`, measured) and have no receipt, so `pkgutil --file-info` is structurally the wrong tool for 100 % of the standard surface here.
- `/usr/bin/git`, `/usr/bin/python3`, `/usr/bin/clang` are **shims**: one 200,560-byte hardlinked file (`nlink=78`) whose `codesign` identifier is `com.apple.dt.xcode_select.tool-shim-public`; `xcrun --find git` resolves the real tool to `/Applications/Xcode.app/Contents/Developer/usr/bin/git`. A receipt lookup on the shim path therefore also tells you nothing about the tool a user actually runs.
- The pkgutil(1) warning that receipt locations "are subject to change" holds in practice: 36 ids resolve, but only 12 have files under `/var/db/receipts`.

### 5.2 `Q2.b` — Homebrew: the best-documented attribution of the three platforms

| Source | Answers | Measured |
|---|---|---|
| `brew list --versions` | name + version, one per line | **406** lines = 309 formulae + 97 casks |
| `brew list --cask` | cask names | 97 |
| `brew info --json=v2 --installed` | `name`, `versions`, `desc`, `license`, `installed[].version`, `.time`, `.poured_from_bottle`, `.sbom` | 309 formulae, 97 casks; e.g. `abseil` → `versions.stable 20260817.0`, `license Apache-2.0`, `installed[0].time 1794671470` (2026-11-14T16:51:10), `sbom /opt/homebrew/Cellar/abseil/20260817.0/sbom.spdx.json` |
| `/opt/homebrew/Cellar/<f>/<v>/INSTALL_RECEIPT.json` | `homebrew_version` (6.0.22-269-ge103b39), `poured_from_bottle: true`, `installed_on_request`, `time`, `source.tap homebrew/core`, `source.versions.stable`, `arch`, `built_on` | present for all 309 Cellar entries |
| `brew --cellar` | 309 entries | matches the formula count |

- Homebrew is the only source on this host that gives **publisher + version + install date + licence + SPDX SBOM** in one query, and it is per-prefix (path `<prefix>/Cellar/<formula>/<version>/bin/<name>`), so prefix attribution needs no database at all — the path is the record. Only 16 of 886 Homebrew names shadow a system name (measured, `2-R15` §5.4), so precedence questions are rare but real.
- `installed_on_request: false` for `abseil` is the dependency-vs-explicit distinction the Linux databases also carry (`pacman -Qi` "install reason", apt's manual/auto flag) — useful for "why is this here", not for "where from".

### 5.3 `Q2.c` — Linux: the package database answers, if you resolve the path first

| Measurement | Ubuntu 26.04.1 | Alpine 3.24.4 |
|---|---|---|
| installed packages | 699 (`dpkg-query -W`) | 222 (`apk info`) |
| `dpkg -S` on `/usr/bin/*` | 1,120 owned, **37 unowned** | — |
| after resolving symlinks (`realpath`) | **1,817 / 1,817 owned** (100 %) | `apk info --who-owns` answers for the **symlink target**: `/bin/ls` → `busybox-1.37.0-r31` |
| unowned before resolution | all 37 are `/etc/alternatives` links (`awk`, `cc`, `c++`, `vim`, `vi`, `editor`, `pager`, `nc`, `ftp`, `jsondiff`, …) — `dpkg -S /etc/alternatives/awk` also fails; the real file `/usr/bin/mawk` is owned | 281 BusyBox symlinks resolve to one package |
| version | `dpkg-query -W -f '${Package} ${Version} ${Status}'` → `git 1:2.53.0-1ubuntu1.1 install ok installed`, `coreutils-from-uutils 0.0.0~ubuntu25` | `apk info -a busybox` → `busybox-1.37.0-r31`, description, webpage |
| install date | **not recorded**; nearest signals `/var/lib/dpkg/info/<pkg>.list` mtime (git.list: 2026-11-29 17:32:50), `/var/log/dpkg.log`, `/var/log/apt/history.log` | not recorded in `installed` db; file mtime only |
| database size | `/var/lib/dpkg/info` 2,997 files, `/var/lib/dpkg/status` 15,929 lines | `/lib/apk/db/installed` 460 KB |
| version mix | **both** `gnu-coreutils` (110 files) and `rust-coreutils` (109 files) installed | BusyBox 1.37.0-r31 (304 applets) |

- The **path-resolution rule is worth 100 % coverage**: 37/1,157 (3.2 %) of `/usr/bin` names are unowned to a naive `dpkg -S` and all 37 are alternatives symlinks. `2-R11`'s lesson ("parse libraries, not command text") generalises to "resolve filesystem objects, not names".
- Ownership is not integrity: `dpkg -S` answers from the file list, not the bytes. A file replaced after install stays "owned"; verification is a separate command (`dpkg --verify`, `rpm -V`, `pacman -Qkk` — documented; not measured here). The record's confidence must say *owned* (database) vs *verified* (hash match).
- The distros disagree on symlink semantics (Ubuntu answers for the target only after resolution; Alpine answers for the target directly), so the resolver must normalise both to "query the realpath" — one rule, two behaviours.
- **rpm and pacman** (documented, unmeasured): `rpm -qf <file>` → package; `rpm -qi <pkg>` → `Version`, `Release`, `Build Date`, **`Install date`**, `Vendor`, `Build Host` (max-rpm example), so rpm carries the install date that dpkg lacks; `rpm -V`, `rpm -qc`, `rpm -ql`, `--dbpath`. `pacman -Qo <path>` → owner; `pacman -Qi` → version, install date, install reason; `pacman -Qkk $(pacman -Qq)` → verify. Coverage on Fedora/Arch is **UNVERIFIED** — expected ≥ dpkg's (rpm/pacman also own every file they install) but not measured.

### 5.4 `Q2.d` — when no database knows the file: the fallback ladder

Measured on the macOS surface (1,269 entries) and the Ubuntu `/usr/local/bin` binaries (44 names).

| Rung | Signal | What it yields (measured) | Confidence |
|---|---|---|---|
| 1 | `pkgutil --file-info` | 0/1,269 | (absent) |
| 2 | `dpkg -S` (resolved) | 1,817/1,817 Ubuntu | high |
| 3 | `brew` path / `info --json` | 886 names, 309 formulae + 97 casks with version/date/SBOM | high |
| 4 | `codesign -dv` identifier | **974/1,269** `com.apple.*` identifiers (771 distinct: shim 78, jstack 36, xtool-shim 16, slapd 9, sha224sum 8, vim 7), 290 scripts have none, 2 non-Apple `com.tcltk.tclsh` | medium: publisher proven, **version not** |
| 5 | `codesign -dv` `Platform identifier` / `Signed Time` | 974 entries `Platform identifier=27`; `Signed Time=15 Nov 2026 at 01:16:22` (Homebrew `rg` too); 37/47 sampled `/usr/bin` carry `Signed Time` | medium: a **build** date, ≈ `kern.version` stamp `Sat Nov 14 16:55:23 PST 2026` |
| 6 | `otool -l LC_BUILD_VERSION` | sample of 92: `minos 27.3` ×85, `minos 11.0` ×7, none ×24 (scripts); `sdk 27.3` system vs `sdk 27.2` Homebrew | low: deployment target, not version |
| 7 | ELF build-id (`readelf -n`) | `/usr/local/bin/buildctl` → `Build ID: f970328615ac17c0a1967b18a5ec82b3a2300384` | identity only: matchable, not nameable |
| 8 | `.comment` / strings | `buildctl` (Go, 33 MB): **no** `.comment`, only `v0.0.0+unknown` in strings (`go version -m` would be the right tool) | low |
| 9 | mtime / birthtime | all 1,266 macOS names fall in **2026-12-16 … 2026-12-19** (the OS update, not the build); Node/Go installs on Ubuntu keep build-time mtimes | low: install/update time |
| 10 | path heuristic | `/opt/homebrew/Cellar/<f>/<v>/` ⇒ formula+version; `/usr/local/bin` ⇒ manual/unowned; `/nix/store/<hash>-<name>-<ver>/` ⇒ name+version from the store path substring | medium for prefix layouts, none for `/usr/local/bin` |

- The macOS surface does **not** get a rung-2-style answer, and the ladder shows why: 974/1,269 files can be proven Apple's, 0 can be proven a *version*. The version on macOS must come from executing `--version` (or from the OS version: 27.3.1 / Xcode 27.3.0.0.1796019205 for CLT), which is `R-PROG-3`'s probe and a `R-PROG-10` safety question.
- Unsigned scripts (287/1,269 on macOS) have no identifier, no build metadata and no receipt: their only origin evidence is the interpreter line (perl 143, sh 91, dtrace 23) and the mtime. They are the structural `unknown` class.
- Go/Rust binaries (Ubuntu's `/usr/local/bin/buildctl`, 33 MB) are the mirror image: a content hash and no publisher. `readelf -n` build-id is a strong identity key for matching against build systems (SLSA/binary caches) but cannot be inverted.

### 5.5 `Q2.e` — versions and dates, per source

| Source | Version | Install date | Build date | Licence |
|---|---|---|---|---|
| `pkgutil --pkg-info` | ✅ `version` (e.g. `27.3.0.0.1796019205`) | ✅ `install-time` (epoch) | — | — |
| `dpkg-query -W` | ✅ `${Version}` | ❌ (log/`info` mtime only) | — | ✅ (`${License}` in `status` for recent dpkg) |
| `apk info -a` | ✅ | ❌ | — | ✅ (`license` field) |
| `rpm -qi` | ✅ | ✅ `Install date` | ✅ `Build Date` | ✅ |
| `pacman -Qi` | ✅ | ✅ `Install Date` | ✅ `Build Date` | ✅ (depends on package) |
| `brew info --json=v2` / receipt | ✅ | ✅ `time` (epoch) | — (`built_on`, `homebrew_version`) | ✅ `license` + SPDX SBOM |
| `codesign -dv` | ❌ | — | ✅ `Signed Time` (platform binaries) | — |
| `otool -l` | ❌ | — | ⚠ `minos` only | — |
| `readelf -n` | ❌ | — | — (build-id) | — |
| `--version` (executed) | ✅ (program-defined, 0.76 → 0.82 answer rate per pilot) | — | — | — |

"Date" is three different attributes: **install** (per-package, only rpm/pacman/brew/pkgutil record it), **build** (macOS `Signed Time`, rpm/pacman `Build Date`), and **release** (only the program's own `--version`/man date says it). §32's single "date" cell should become three, filled independently.

### 5.6 `Q2.f` — confidence levels

| Level | Definition | Evidence that qualifies | Measured share of macOS std-4 | Ubuntu `/usr/bin+sbin` |
|---|---|---|---|---|
| **A — recorded** | package database / receipt names the artefact, version and (where the DB has it) date | `dpkg -S`+`dpkg-query`, `brew info`, `pkgutil --pkg-info` for a receipted file | 0 % (receipts) + 886 prefix names | **100 %** (1,817/1,817) |
| **B — attributed by signature** | publisher proven cryptographically, version absent | `codesign` identifier + `Platform identifier` + seal | 77 % (974/1,269) | n/a (no equivalent; build-id is not a publisher) |
| **C — attributed by path** | prefix layout names formula/version; no database consulted | Cellar path, `/nix/store/<hash>-<name>-<ver>`, `/usr/local/bin` = manual | 884/886 Homebrew names resolve into `Cellar/<formula>/<version>/` (measured) | 44 names `/usr/local/bin` |
| **D — inferred** | build metadata, strings, mtime, minos: a hint with a plausible range | `Signed Time`, `minos`, build-id, `go version -m` | — | `/usr/local/bin` binaries |
| **E — unknown** | nothing but the path and the mode | unsigned scripts, unreceipted binaries | 23 % (287 scripts + 4 unreadable/unknown) | — |

The gap the roadmap asks about: on macOS **only 0 % of the system surface is A**, 77 % is B (publisher, no version), and 23 % is E. On Ubuntu 100 % is A for the package-owned directories and 100 % is C/D/E in `/usr/local/bin` (44 names, 0 owned). Any claim of the form "origin = Xcode CLT, version 27.3" for `/usr/bin/git` is **B + OS version, i.e. an assumption**, because the tool runs from `/Applications/Xcode.app` while the shim's receipt is absent.

### 5.7 `Q2.g` — how `2-R14` and `2-R11` bear on provenance

- **`2-R14` (licence/manifest)**: the model-asset manifest is the correct template — identity by `sha256`, `revision` never a branch, licence recorded with an inherited-from chain, and *signed* (minisign) with verification on every load. Program provenance needs the same split: a **`basis` tag per attribute** and a **hash the engine computed itself** (`sha256` of the binary, as this probe does for 1,149/1,266 files within the 1 MiB cap), because the databases on both platforms are secondary evidence that can be stale or absent. `2-R14`'s "metadata is unreliable upstream" finding has a local analogue measured here: `dpkg -S` answers "owned" for files that may no longer match the package (`dpkg --verify` exists for that reason), and Homebrew's `INSTALL_RECEIPT.json` carries `changed_files` — evidence that installs get mutated after the record is written.
- **`2-R11` (platform divergence)**: attribution must not be parsed from command text (`2-R11` §"parse libc instead"). The attribution corollary is measured here: `stat`/`dpkg`/`apk` differ in symlink handling, `/usr/bin` is a symlink on Ubuntu and a directory on macOS and Alpine, and Ubuntu 26.04 carries two coreutils packages at once (`gnu-coreutils` 110 files, `rust-coreutils` 109) so "the package for `ls`" is `coreutils-from-uutils` — a name that matches no upstream project. `2-R11` also recorded that no Linux host or container engine existed in that round; this round measured Ubuntu 26.04 and Alpine 3.24 in the existing Lima guests, which closes that gap for the attribution claim.
- **SLSA / build-id (B5)** say nothing about local install attribution: they attest a *build*, not the file's presence on this host. They are the right bridge only if the engine later wants to verify "this build-id was produced by builder Z" — a supply-chain claim above the origin cell, not part of it.

## 6. Try-outs and evaluation

| # | Try-out | Method | Result | Verdict | Artifact |
|---|---|---|---|---|---|
| 1 | Receipt coverage over the whole surface | 1,269 `pkgutil --file-info` calls | 0 attributed; 36 ids, 12 on disk | pass — the negative result is the finding | `PROG-r2-macos-provenance-probe.json` |
| 2 | Signature identity over the whole surface | 1,269 `codesign -dv` calls parsed for Identifier/Platform/flags/Team | 974 platform-embedded, 771 identifiers, 95 shims, 0 `Authority=` | pass — 34 s, no root; classification must not key on `Authority=` | same |
| 3 | Package-db coverage, naive vs resolved | `dpkg -S` on 1,157 names, then `PROG-r1-enumerate.py` with `realpath` | 37 unowned → 0 unowned (1,817/1,817) | pass — resolution is mandatory | `PROG-r1-enumerate-ubuntu2604.jsonl` |
| 4 | Alpine package ownership | `apk info --who-owns /bin/ls`, `apk info -a busybox` | answers for the symlink target; 281 links → 1 package | pass | `PROG-r1-alpine324-probe.txt` (§`2-R15`) |
| 5 | Homebrew record | `brew info --json=v2 --installed`, `INSTALL_RECEIPT.json` | 309 formulae + 97 casks with version/time/licence/SBOM path | pass | measured in §5.2 |
| 6 | Build metadata | `otool -l` (92 sampled), `readelf -n`/`.comment` (Ubuntu `/usr/local/bin/buildctl`) | minos/sdk only; build-id present, no `.comment` for Go | pass — rung 6–8 of the ladder are identity, not version | §5.4 |

## 7. Observations

- **`codesign` on macOS 27 prints no `Authority=` line** for 974 platform binaries, and `TeamIdentifier=not set`; the certificate-chain heuristic of every macOS provenance script written before 2026 returns "unsigned" on this host. The replacement marker is `Platform identifier=27` plus `Signed Time`.
- **`Signed Time` is a real date attribute** and it is not in any of the attribution APIs the roadmap lists (`otool`, `pkgutil`): 2026-11-15, matching the kernel's `Sat Nov 14 16:55:23 PST 2026`. Homebrew bottles carry it too.
- **All 1,266 system binaries share an mtime of 2026-12-16 … 2026-12-19**: on a sealed volume mtime is the *update* time (and the same for all files), so it cannot order or date individual programs.
- **Homebrew's `sbom.spdx.json` per keg** (measured path, 309 formulae) is the only per-program bill of materials available on this host — a direct input to the licence question of `2-R14`-style audits.
- **`/nix/store` on this host** holds 26,482 entries but the profile exposes 12 names: Nix provenance (deriver, references) would need `nix-store -q --deriver`, which `nix.dev` says returns `unknown-deriver` for binary-only deployments — i.e. even the store does not always know why a path exists.
- **`installed_on_request`/`install reason`** is available on all three package managers and says nothing about origin; it answers "is this a leaf", a different cell.

## 8. Suggestions

1. **S1 — Split `origin` into four attributes with per-attribute `basis` and confidence** (days) — implies §32/Annex P: `origin.publisher`, `origin.package`, `origin.version`, `origin.date {install, build, release}`, each with `basis ∈ {receipt, package_db, signature, build_metadata, path, unknown}` and level A–E.
2. **S2 — Query ownership through `realpath` and store the hash the engine computed** (days) — implies §32: 100 % vs 96.8 % on Ubuntu; `sha256` is the only evidence that survives a mutated install (`2-R14`'s lesson).
3. **S3 — On macOS use `codesign -dv` Identifier + `Platform identifier` + `Signed Time`, not `Authority=`** (hours) — implies the platform adapter and `codex doctor`-style self-check: 0 files carry an Authority line on 27.3.
4. **S4 — Model shims explicitly** (days) — implies §32: 78 Xcode tool shims (one inode) must resolve to `xcrun --find` before any version or help probe; the shim's own identifier (`…tool-shim-public`) is a shim marker.
5. **S5 — Treat the three dates separately, and record "unknown" when no database has one** (hours) — implies Annex P: `dpkg`/`apk` have no install date; do not back-fill from mtime without the D/E level.
6. **S6 — Add `dpkg --verify`/`pacman -Qkk`/`rpm -V` as the "verified" upgrade of an owned record** (days) — implies §32: distinguish `owned` from `verified`; on this host only the 1 MiB hash is verified.
7. **S7 — Measure rpm and pacman coverage in a Fedora and an Arch guest** (hours) — implies Annex I.4: the current rates are UNVERIFIED; expected ≥ dpkg but the date fields (`Install date`) make the measured answer worth having.

## 9. Summary

- macOS: 36 receipts, 12 on disk; **0/1,269** standard-directory files receipted; CLT receipt holds 5,425 paths with 0 under `usr/`. Install-time is available only for receipted packages (CLT: 2026-12-15T22:15:15).
- macOS identity: 974/1,269 carry `com.apple.*` identifiers (771 distinct, 95 shims, 2 non-Apple), `Platform identifier=27`, 0 Authority chains, `Signed Time` 2026-11-15.
- Ubuntu 26.04: `dpkg -S` 37/1,157 unowned before resolution, **0/1,817** after → owner + exact version for the whole surface; no install date. Alpine: `apk info --who-owns` answers for symlink targets (281 BusyBox links → 1 package).
- Homebrew: 309 formulae + 97 casks with version, `time`, licence and per-keg SPDX SBOM; path is self-describing.
- Fallback ladder for unfiled binaries: signature identifier → Signed Time/minos/build-id → strings → mtime → path; rungs 4–8 prove identity, never version.
- Confidence A–E: macOS system surface is 0 % A / 77 % B / 23 % E; Ubuntu owned directories are 100 % A; `/usr/local/bin` (44) is C/D/E.

## 10. Conclusion

Position: adopt S1–S6; keep S7 as the remaining measurement. "Origin" is not one cell: publisher, package, version and three dates are separately knowable and separately confident, and the only source that answers all of them at once is a per-prefix manifest like Homebrew's or a signed manifest like `2-R14`'s. Confidence: high on macOS and Ubuntu coverage, moderate on Homebrew field semantics, low on rpm/pacman (documented only). Evidence that would change it: a Fedora/Arch guest showing `rpm -qf` coverage below dpkg's, or a macOS release that reintroduces an Authority chain on platform binaries (would restore rung 4 as a stronger signal).

## 11. Sources

**Primary (measured 2026-12-23)**: `PROG-r2-macos-provenance-probe.json` (1,269 records: Identifier, Platform, flags, nlink, receipts) · `PROG-r1-enumerate-ubuntu2604.jsonl` (1,817 owner lookups) · `PROG-r1-enumerate-macos.jsonl` · `pkgutil --pkgs/--pkg-info/--files/--file-info` · `codesign -dv` · `otool -l` · `brew info --json=v2 --installed` · `INSTALL_RECEIPT.json` · `dpkg-query -W` · `dpkg -S` · `apk info --who-owns/-a` · `readelf -n/-p .comment`.

**Primary (documents, read 2026-12-23)**: pkgutil(1) (keith.github.io/xcode-man-pages/pkgutil.1.html) · docs.brew.sh/Querying-Brew · docs.brew.sh/Homebrew-Inventory-and-SBOM · ArchWiki Pacman (§Querying package databases, §"Check for missing/corrupted files") · apk-tools `apk-info.8.scd` (alpinelinux/apk-tools) · rpm "The Parts of an RPM Query" (ftp.rpm.org/max-rpm) · Fedora "BuildID" (fedoraproject.org/wiki/RolandMcGrath/BuildID) · SLSA v1.0 Provenance (slsa.dev/spec/v1.0/provenance) · nix-store --query (nix.dev/manual/nix/2.35) · Apple TN3127 (identifier / designated requirement grammar) · Arch news "Binaries move to /usr/bin".

**Secondary**: man.archlinux.org `rpm.8` · linux-audit.com package-manager ownership page · support.apple.com Platform Security guide index (redirect; not read).

## 12. Proposed change list

| Target | Change |
|---|---|
| spec `§32` (origin) | replace the single origin cell with `publisher` / `package` / `version` / `date{install,build,release}`, each with `basis` and confidence A–E |
| Annex P (record) | add `owner`, `owner_db`, `sha256`, `signature.identifier`, `platform_id`, `signed_time`, `hb_receipt` (installed_on_request, sbom), per-attribute confidence |
| Annex P / platform adapters | macOS: `codesign -dv` Identifier + `Platform identifier` + `Signed Time` (not `Authority=`); Linux: ownership via `realpath`; Alpine `who-owns` semantics documented |
| roadmap R-PROG-2 | mark rpm/pacman coverage UNVERIFIED pending a Fedora/Arch guest; add `dpkg --verify`/`pacman -Qkk` to the "verified vs owned" distinction |
| `2-R14` register row | note that the signed-manifest pattern (hash + revision + signature, verify at load) applies to program records too; sbom.spdx.json per keg is the only local SBOM source found |
