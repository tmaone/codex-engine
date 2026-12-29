# 2-R15 — The host program surface: standard directories, cryptexes, prefixes and counts (`R-PROG-1`)

| Field | Value |
|---|---|
| Item | `R-PROG-1` → `2-R15` |
| Roadmap § | `docs/3-implementation/21-codex-engine-program-surface-research.md` §3 row **R-PROG-1**, §4 protocol, §5 exit criteria |
| Feeds | round 17 (program-surface census, §32 and Annex P input); the sampling frame of `2-11`; `R-PROG-3` (documentation) and `R-PROG-8` (dataset size) |
| Date | 2026-12-23 |
| Status | complete on macOS 27.3.1, Ubuntu 26.04 and Alpine 3.24 (measured); Fedora and Arch counts unmeasured (documented only) — marked | 
| Evidence grade | strong: every count in §5.1–§5.3 and §5.5–§5.7 is a host measurement with an artifact under `data/program-surface/`; moderate: prefix and FHS semantics (vendor/FHS docs); thin: Fedora/Arch `/usr/bin` counts (no guest, no published primary count) |
| Fan-out | providers used: 8 (research-fused, brave, exa, parallel, keenable, tavily, firecrawl, donsetch) · queries: 10 angles · calls: 80 · results: 1,293 · unique URLs: 703 · pages fetched/read: 11/10 (1 anti-bot wall) |
| Host probes | 5 run, 0 blocked: `PROG-r1-macos-surface-probe.py`, `PROG-r1-linux-surface-probe.sh` (Ubuntu, Alpine), `PROG-r1-enumerate.py` (macOS, Ubuntu), plus `PROG-r2-macos-provenance-probe.py` shared with `2-R16` |

## 1. Verdict

The program surface is **a union of four measured parts, not one directory list**: the sealed macOS system directories (1,266 names in `/bin /usr/bin /sbin /usr/sbin`, 1,661 with `/usr/libexec`), the user-installed prefixes (Homebrew 886 names, 16 of them shadowing a system name), the cryptex-grafted and app-bundle executables that PATH and Finder hide (`/System/Cryptexes/App/usr/bin` is on PATH; 48 binaries in `/System/Applications/**/Contents/MacOS`), and — on Linux — a *usrmerged* layout where `/bin` is a symlink and the real count is `/usr/bin` alone (Ubuntu 26.04: 1,157 names; Alpine 3.24: 221 names, of which 280 across the four directories are BusyBox symlinks to one 919 KB binary). Candidate enumeration must therefore be **"resolved candidate directory set × (mode bit OR shebang) × (inode identity for hardlinks) × (arch/signature probes for kind)"**, never a fixed path list: `/usr/bin/ls` does not exist on this macOS host, `/bin/ls` does; on Alpine `/bin` is a real directory and 22 of its names are `busybox` symlinks. Scale per host, measured: macOS 1,266 system names (+886 Homebrew, union 2,136), Ubuntu 1,863 unique basenames, Alpine 515 names collapsing to ~236 distinct inodes. A per-host record needs 14 fields (§5.6); the four measured surfaces fill them from magic bytes and the directory, and **no measured macOS file in the four standard directories carries an installer receipt** (0/1,269) — the provenance half of the record is `2-R16`. Confidence: high on all measured counts; the record schema is a proposal, not yet validated by an extraction run.

## 2. The research question

### 2.1 As posed by the roadmap

> **R-PROG-1** — What is the host program surface, per OS and architecture? Standard directories and what lives in them on macOS 27 (arm64) and the three Linux families (Debian/Ubuntu, Fedora/RHEL, Arch or Alpine); counts; symlinks and shims; system-only locations (`/usr/libexec`, cryptexes, `/System/...`); how to enumerate executables reliably (mode, shebang, arch, signature, inode).

### 2.2 What the question involves

| Sub-question | What answers it | Decision it moves |
|---|---|---|
| `Q1.a` Which directories are candidates on macOS 27, and what is in each? | read-only census of `/bin /usr/bin /sbin /usr/sbin /usr/libexec`, cryptexes, `/System/Applications` | §32 "standard system directory"; the discovery rule |
| `Q1.b` What is system-only and invisible to a naive scan (cryptex grafts, dyld shared cache, sealed snapshot)? | `mount`, `ls /System/Cryptexes/*`, `/System/Volumes/Preboot/Cryptexes/OS/System/Library/dyld`; Apple/eclecticlight docs | whether `sys.programs` claims completeness; what it must declare as unenumerable |
| `Q1.c` How do the Linux families lay out the same surface (usrmerge, Alpine, `/usr/local`, `/usr/libexec`)? | guest probes (Ubuntu 26.04, Alpine 3.24); systemd/Fedora/Arch primary docs | the Linux cell of the sampling frame; Annex I fixture matrix |
| `Q1.d` Which package-manager and user prefixes add programs (Homebrew, Nix, `/usr/local/bin`)? | measured prefix scans; `docs.brew.sh/Installation`; Nix store probe | tier model: system surface vs user surface; refresh policy |
| `Q1.e` What counts as one program (symlink, hardlink, multi-call binary, universal binary, shim, shebang script)? | enumerator run over 1,266 + 1,817 records; `lipo`, magic bytes, inode table | the identity rule; "multi-call" expansion policy (`R-PROG-6`) |
| `Q1.f` What must an inventory record hold? | the fields the two probes needed, plus §32's cell list | record schema in §32 / Annex P |
| `Q1.g` How many programs does a typical host have? | measured totals + published counts (forum/2006 blog) | dataset size and budget inputs for `R-PROG-8`/`R-PROG-9` |
| `Q1.h` What is system-only and what is user-facing? | PATH membership + FHS class + measured per-directory counts | `dir_class` values; trust tier and probe policy (`R-PROG-10`) |

### 2.3 Scope

In scope: macOS 27.3.1 (26C91, arm64) measured; Ubuntu 26.04.1 LTS (aarch64, kernel 7.0.0) and Alpine 3.24.4 (aarch64, kernel 6.18.60) measured in the existing Lima guests; FHS, usrmerge, Homebrew/Nix prefixes, dyld shared cache and cryptexes from primary docs. Out of scope: Windows and BSD; documentation coverage and help forms (`2-R17`); origin attribution (`2-R16`); per-program spec extraction (`2-R21`). Fedora and Arch counts are documented (usrmerge facts) but not measured — no guest existed on this host and the protocol forbids container pulls.

## 3. Background

### 3.1 What the specification commits to

- **§32** assumes the surface is "every program the engine may drive … in a standard system directory (a binary, a script with a shebang, or a shim)", split into system-OS (`/sbin`, `/usr/sbin`, `/usr/libexec`), system-OS user-facing (`/bin`, `/usr/bin`) and package-manager/user-installed prefixes (`/opt/homebrew/bin`, `/usr/local/bin`, `/nix/store/…`). **Annex P** fixes the record fields.
- The pilot (`data/program-surface/PROG-pilot-macos27.md`, 2026-12-22) fixed the macOS baseline: 1,265 unique basenames in the four directories, 2,985 man-page files, 957/1,265 man coverage, 886 Homebrew names, and the finding that `/usr/bin/ls` does not exist. This report re-measures with an inode-aware enumerator and adds `/usr/libexec`, the cryptexes and two Linux guests.
- Standing decisions that constrain the answer: one schema with typed absence (a cell the host cannot fill is `unknown`, not guessed); no Python at runtime (probes here are research artifacts, not runtime code); Linux support baseline macOS + Ubuntu + Alpine (`2-R11`, Annex I.4).

### 3.2 State of the field

- **FHS 3.0** (freedesktop `specifications.freedesktop.org/fhs/latest/`, read 2026-12-23) defines `/usr/bin` with three requirements: no subdirectories, contents are "the primary executables", and specific files *must* be there if the subsystem is installed. The FHS does **not** define `/usr/libexec`; that path is a BSD/macOS-ism adopted by Linux package layouts by convention (`/usr/libexec` exists on Ubuntu: 11 executables).
- **Usrmerge** is complete on the measured guests: `/bin → usr/bin`, `/sbin → usr/sbin` on Ubuntu 26.04 (measured: `readlink -f /bin` = `/usr/bin`); Arch switched in 2013 (`archlinux.org/news/binaries-move-to-usrbin-requiring-update-intervention/`, read 2026-12-23); Fedora's UsrMove feature page documents the same four symlinks and the rpm check that refuses to install into a non-merged root (read 2026-12-23); systemd's position paper states the compatibility argument (both `/bin/foo` and `/usr/bin/foo` resolve to one file, read 2026-12-23). **Alpine 3.24 is not merged**: `/bin` and `/sbin` are real directories (measured).
- **macOS**: root is an APFS snapshot mounted read-only and sealed (`mount` measured: `/dev/disk3s3s1 on / (apfs, sealed, local, read-only, journaled)`; SIP enabled). Two mechanisms add executables outside that snapshot: **cryptexes** — "cryptographically-sealed archive which encapsulates a well-defined filesystem hierarchy … extends itself with the content of that hierarchy" (`man cryptex` quoted by eclecticlight, 2022-11-16, read 2026-12-23) — and the **dyld shared cache**, which on macOS 27 lives only in the Preboot cryptex (theapplewiki `Dev:Dyld_shared_cache`: "previously `/System/Library/dyld/`", read 2026-12-23).
- **Homebrew** (docs.brew.sh/Installation, read 2026-12-23): default prefix `/opt/homebrew` for Apple Silicon, `/home/linuxbrew/.linuxbrew` for Linux, Intel macOS now a **Tier 3** configuration; the `.pkg` installer only supports Apple Silicon. Installation is per-prefix and needs no sudo.
- **Published counts are ad hoc.** The strongest published numbers found are a 2006 blog ("1,509 commands in `/usr/bin`, 102 in `/bin`", bluebones.net, read 2026-12-23) and a forum thread reporting 2,435 for `ls -1 /bin /sbin /usr/bin | nl` (linux.org thread 27978, read 2026-12-23). No distro or vendor publishes a count for a release; there is no primary source to cite, which is why every number in §5.7 is measured here.

## 4. Fan-out method and yield

| Provider | Calls | Results | Unique URLs (all providers, deduped) | Failures | Median latency |
|---|---|---|---|---|---|
| research-fused (`mode=research`, fused ≤5) | 10 | 200 | (shared pool) | 0 | 2,029 ms |
| brave | 10 | 193 | | 0 | 926 ms |
| exa | 10 | 200 | | 0 | 744 ms |
| parallel | 10 | 200 | | 0 | 760 ms |
| keenable (cap 10/call) | 10 | 100 | | 0 | 743 ms |
| tavily | 10 | 200 | | 0 | 374 ms |
| firecrawl | 10 | 80 | | **5** (HTTP 429 rate limit ×3, HTTP 402 out of credits ×2) | 559 ms |
| donsetch (`intent=auto/code`) | 10 | 120 | | 0 | 1,074 ms |
| **total** | **80** | **1,293** | **703** | 5 | — |

Queries (angles): A1 macOS sealed volume/cryptex/dyld cache · A2 Linux usrmerge/`/usr/local` · A3 distro executable counts · A4 Homebrew/Nix prefixes · A5 enumerate executables (mode, shebang, Mach-O, ELF, symlink, hardlink) · A6 app bundles and CLI tools · A7 FHS specification · A8 Fedora/Arch counts · A9 dyld shared cache location/size · A10 published counts. Evidence: `data/program-surface/R-PROG-1-fanout.jsonl` (80 records), roll-up `R-PROG-1-fanout-summary.json`.

Fallbacks and failures: **firecrawl** degraded after 5 calls (cooldown 60 s then 3600 s; one call ran 27.8 s before returning 20 results) — recorded, not substituted. `wiki.debian.org/UsrMerge` returned an anti-bot challenge (`/.internal/challenge.html`), so the usrmerge claim cites systemd/Fedora/Arch instead. `support.apple.com/guide/security/signed-system-volume-…` redirected to the Platform Security index (client-side navigation), so the SSV statement cites the measured `mount` line and eclecticlight. `wiki.archlinux.org/title/Directory_structure` returned 2 of 24 passages on the focus term — the Arch row is filled from the Arch news item and the usrmerge pages instead. No field thinness: the macOS and Linux surface is densely documented; the *counts* were thin (§3.2), and the gap was closed by measurement.

## 5. Findings

### 5.1 `Q1.a` — macOS 27.3.1: the four standard directories and `/usr/libexec`

Measured 2026-12-23 10:51–11:05 CET, host load 1.6–3.9, `PROG-r1-macos-surface-probe.py` → `PROG-r1-macos-surface-probe.json`; kind counts from `PROG-r1-enumerate-macos.jsonl` (1,266 records).

| Directory | Names | Mach-O (incl. via symlink) | Shebang scripts | Symlinks | Distinct inodes | Notes |
|---|---|---|---|---|---|---|
| `/bin` | 37 | 37 | 0 | 0 | 31 | all universal, 6 hardlinked |
| `/usr/bin` | 935 | 673 | 261 | 42 | — | 334 files with `nlink>1`; 1 unreadable |
| `/sbin` | 72 | 71 | 1 | 22 | 60 | |
| `/usr/sbin` | 222 (221 exec + 1 broken link) | 197 | 23 | 28 | 216 | 2 subdirs, 2 non-exec files |
| **std-4 total** | **1,266** | **978 fat** (+3 unreadable) | **285** | — | **948** | 318 names are hardlink aliases |
| `/usr/libexec` | 398 exec + 39 dirs | 383 fat, 2 thin | 12 | 1 | 395 | 236 of 398 have a man8 page |
| `/opt/homebrew/bin` | 886 | 611 thin arm64 | 269 | 884 | — | 2 plain files, 6 fat |
| `/usr/local/bin` | 3 | 3 | 0 | 3 | — | symlinks |
| `/nix/store` | 26,482 store entries | — | — | — | — | only 22 dirs have `bin/`; profile `bin` has 12 names |

- **The four directories are disjoint in basenames** (1,266 names = 1,266 unique) — macOS resolves cross-directory duplicates by *not creating them*; on Ubuntu the same measurement yields 1,863 unique out of 1,861 listed entries because `/bin` and `/usr/bin` are the same directory (measured).
- Each directory of the four contains **1,266 − 318 = 948 distinct executable objects**: hardlink farms are real (`/usr/bin/clang`, `git`, `ld`, `python3` are one 200,560-byte file with `nlink=78`; the largest inode group has 78 names, measured).
- `/usr/libexec` is **not** counted by the pilot and is a third of the surface: adding it lifts unique names 1,266 → 1,661 (+31 %). 59 % of its names have a man8 page (lower than the 75.7 % of the four directories) — system-only by documentation as well as by directory.

### 5.2 `Q1.b` — system-only locations: cryptexes, the dyld shared cache, the sealed volume, app bundles

| Location (measured) | Content | Program relevance |
|---|---|---|
| `/System/Cryptexes/` | `App`, `ExclaveOS`, `Incoming`, `OS`, `Rosetta` (5 entries) | grafted content; `App/usr/bin` holds `safaridriver` (1 binary) |
| `/System/Cryptexes/App/usr/bin` | 1 executable | **is on this host's PATH** (measured: `echo $PATH` contains it) |
| `/System/Cryptexes/OS` | `System`, `usr` (only `usr/lib` visible) | no `/usr/bin` exists there on this host |
| `/System/Volumes/Preboot/Cryptexes/OS/System/Library/dyld/` | 84 files, **2.4 GB**: `dyld_shared_cache_arm64e`, `.01`–`.81`, `.dylddata`, `.dyldreadonly`, `.dyldlinkedit`, `.atlas`, `.map` | shared libraries/cache, **not** programs; no PATH entry |
| `/System/Library/dyld/` | absent/empty (measured: `ls` empty) | the pre-Big Sur location, now empty |
| `/System/Applications` | 48 `.app` bundles; 48 executables in `Contents/MacOS`; `Utilities` adds 18 | GUI programs; 0 in PATH |
| `/Applications` | 35 bundles, **431** files under `Contents/MacOS` | user-visible GUI, CLI tools inside bundles |
| `/System/Library/{Frameworks,PrivateFrameworks}` | 342 / 2,513 | not programs (llibraries) |
| `/` mount | `apfs, sealed, local, read-only, journaled`; SIP enabled | nothing in `/usr/bin` is writable or attributable to a receipt (§`2-R16`) |

Consequence for §32: a surface claim must name **what it excludes** — the dyld cache (2.4 GB of shared code), 2,855 frameworks, and the 48+35 app-bundle binaries. Two of the four cryptexes (`App`, `Rosetta`) can graft executables into the program surface; the engine should read `/System/Cryptexes/*/usr/bin` as candidate directories, and record a grafted path as `origin: cryptex` rather than "system".

### 5.3 `Q1.c` — Linux: Ubuntu 26.04.1 and Alpine 3.24.4 (measured), Fedora/Arch (documented)

| Measurement | Ubuntu 26.04.1 LTS (aarch64, 7.0.0-44) | Alpine 3.24.4 (aarch64, 6.18.60) |
|---|---|---|
| `/bin` | symlink → `/usr/bin` | real dir, 86 exec (21 script, 196 ELF in `/usr/bin`) |
| `/usr/bin` | **1,157** names; 938 ELF; 219 shebang; 280 symlinks; 5 hardlinked | **221** names; 196 ELF; 21 shebang; 141 symlinks |
| `/sbin`, `/usr/sbin` | symlink → `/usr/sbin`; 660 | 97 / 104 |
| `/usr/local/bin` | 44 (buildkit binaries, symlinks to `../libexec/cni/*`) | 1 |
| `/usr/libexec` | 11 | 0 |
| unique basenames | **1,863** | **515** |
| `/usr/share/man` files | 5,188 (all `.gz`; man1 1,319, man3 2,057, man8 1,243) | **0** (`man`, `mandoc`, `whatis`, `apropos` absent; `file` absent) |
| man1 coverage of `/usr/bin` | 850 / 1,157 = **73.5 %** | 0 % |
| `/usr/share/doc` files | 3,758 | 0 |
| `/usr/share/info` | 33 | 0 |
| completions (bash/fish/zsh) | 1,352 / 111 / 2 | 0 / 0 / 0 |
| packages installed | 699 (dpkg) | 222 (apk) |
| package DB size | `/var/lib/dpkg/info` 2,997 files | `/lib/apk/db/installed` 460 KB |
| busybox | — | 1.37.0-r31, **304 applets**, 281 symlinks → `/bin/busybox` |
| distinct inodes (enumerator) | 1,393 of 1,817 records | ≈236 (515 names − 280 busybox aliases) |

- **Ubuntu 26.04 is usrmerged** (`readlink -f /bin` = `/usr/bin`, `sbin` = `/usr/sbin`); a scanner that lists all four directories double-counts and must dedupe by realpath/inode. 1,157 names is 62 % of the 1,863 unique — i.e. `/usr/sbin` (660) is 35 % of the Ubuntu surface, a much larger system-only share than macOS's 23 %.
- **Alpine is not merged and is BusyBox-shaped**: 281 of 515 names (55 %) are symlinks to one 919,304-byte binary; the other ~234 are the real programs. Counting names overstates the Alpine surface by ~2.2×; counting *inodes* (or applet expansions) is the only comparable figure. Alpine's `apk` also resolves ownership through the symlink (`/bin/ls symlink target is owned by busybox-1.37.0-r31`, measured) where `dpkg -S` does not (§`2-R16`).
- Alpine ships **no documentation tree by default** (0 man pages, 0 doc files, no `man`): its `-doc` subpackages are separate, so help-text probing is the only documentation channel there — a direct input to `2-R17` and `2-R18`.
- **Fedora/RHEL and Arch** (documented, not measured): usrmerged since Fedora 17/Arch 2013 with the same four symlinks (Fedora UsrMove, Arch news); both use rpm/pacman file lists (see `2-R16`). Their `/usr/bin` counts are **UNVERIFIED** — no guest and no published count. The expected range is bracketed by the two measured guests (221–1,157) and is not a substitute for a measurement.

### 5.4 `Q1.d` — prefixes: Homebrew, Nix, `/usr/local`, app bundles

| Prefix | Measured on this host | Semantics (source) |
|---|---|---|
| `/opt/homebrew/bin` | 886 names (884 symlinks into `/opt/homebrew/Cellar/<formula>/<version>/bin`), 309 Cellar formulae, 97 casks | default Apple-Silicon prefix, no sudo (docs.brew.sh/Installation, 2026-12-23) |
| `/usr/local/bin` | 3 names (symlinks) | FHS "local" area; on macOS now mostly legacy/Intel-Homebrew territory |
| `/nix/store` | 26,482 entries, 22 with `bin/`, profile `bin` 12 names | Nix store paths are hash-named and immutable; a prefix of prefixes, enumerated via profiles not by walking the store |
| Overlap | 16 Homebrew names shadow a system name; system ∪ Homebrew = **2,136** unique names | shim resolution must be PATH-ordered, not name-unique |
| `.app` bundles | `/Applications` 431 `Contents/MacOS` files across 35 bundles; `/System/Applications` 48+18 | GUI bundles ship CLI tools that PATH never exposes |

So "the surface" on one macOS host is 1,266 system + 886 Homebrew names (2,136 unique) plus 479 bundle executables nobody has counted yet. Nix is **installed on this host** but contributes 12 names to PATH: the store must be treated as a cache, not a surface, or one host would carry 26k candidates that are mostly derivations and sources.

### 5.5 `Q1.e` — what counts as one program, and how to enumerate it

| Probe | Rule that worked (measured rates) | False positives / misses |
|---|---|---|
| mode bit | `(st_mode & 0o111)`, then resolve symlink to a regular file | 0 names fail this after resolving on macOS (1,266/1,266) and Ubuntu (1,817/1,817) |
| shebang | first 2 bytes `#!` — catches scripts that lack the exec bit later | 285/1,266 on macOS, 476/1,817 on Ubuntu; interpreters: perl 143, sh 91, dtrace 23, ruby 2.6 8 on macOS; python3 166, sh 133, perl 67, bash 64 on Ubuntu |
| Mach-O vs ELF | 4-byte magic: `cffaedfe`/`cefaedfe` (thin), `cafebabe`/`bebafeca` (fat), `7f454c46` (ELF) | `cafebabe` alone is ambiguous with Java `.class` — 978 "fat" on macOS was confirmed by `lipo -archs` on all 1,269 entries |
| architecture | `lipo -archs` over 1,268 classified paths: 819 × `x86_64 arm64e arm64e.x1`, 147 × `arm64e arm64e.x1` (no x86_64), 5 four-arch, 5 `x86_64 x86_64h arm64e arm64e.x1`, 290 not Mach-O → 978 multi-arch | plain `arm64` appears in only **6** files; 977 carry **arm64e** (+`arm64e.x1`), 831 carry x86_64 — a parser expecting `arm64` mis-keys 977 |
| signature | `codesign -dv`: 974 platform-embedded (`Platform identifier=27`, no `Authority=`, `TeamIdentifier=not set`), 287 unsigned scripts, 4 embedded-no-authority, 3 unknown | a rule that keys on `Authority=` finds **zero** signed files on macOS 27 |
| hardlinks | `(st_dev, st_ino)` — 318 aliases of 948 objects on macOS, 424 of 1,393 on Ubuntu | counting names alone inflates macOS by 33 % and Ubuntu by 30 %; `/usr/bin/clang` ×78 is one program |
| symlinks | keep, record target + resolved path | 42/935 on macOS, 280/1,157 on Ubuntu (`/usr/bin/awk → /etc/alternatives/awk → mawk`) |
| multi-call | `/bin/busybox --list` = 304 applets vs 281 symlinks on Alpine | a surface that expands applets (304) and one that counts links (281) differ; pick one and state it |
| shims | `codesign` identifier: 95 of 771 identifiers contain `shim`; **78 files are `com.apple.dt.xcode_select.tool-shim-public`** (one inode) and 16 are `…xtool-shim-public` | the shim execs the real tool from Xcode (`xcrun --find git` → `/Applications/Xcode.app/…/usr/bin/git`); a `--help` probe of `/usr/bin/git` reads the *shim's* output unless it is followed |
| coreutils identity | — | Ubuntu 26.04 carries **both** `gnu-coreutils` (110 files) and `rust-coreutils` (109 files) in `/usr/bin` (measured owner histogram) — behaviour probes cannot assume GNU text |

### 5.6 `Q1.f` — the inventory record the evidence requires

Fourteen fields, each filled from a measurement above; the pilot's 1,265-name list corresponds to the record's identity triple only.

| # | Field | Source | Example (measured) |
|---|---|---|---|
| 1 | `name` | basename | `awk` |
| 2 | `path` | candidate dir + name | `/usr/bin/awk` |
| 3 | `dir_class` | directory | `system-user` (`system-admin` for sbin, `system-internal` for libexec, `prefix` otherwise) |
| 4 | `kind` | magic + `lipo` | `macho-fat` / `elf` / `script` / `shim` |
| 5 | `archs` | `lipo -archs` or `readelf -h` | `x86_64 arm64e arm64e.x1` |
| 6 | `interpreter` | shebang | `/usr/bin/perl` (143 macOS scripts) |
| 7 | `symlink_to` / `resolved` | `readlink`, `realpath` | `awk → /etc/alternatives/awk → /usr/bin/mawk` |
| 8 | `inode` / `nlink` / `hardlink_of` | `stat` | `/usr/bin/clang`, `nlink=78` |
| 9 | `size`, `mode` | `stat` | `0o755`, `0o555` (209 files), `0o4755` (3 setuid) |
| 10 | `sha256` (+`hash_complete`) | read up to 1 MiB | 1,149/1,266 complete on macOS |
| 11 | `mtime`, `birthtime` | `stat` | all 1,266 in 2026-12-16 … 2026-12-19 (measured range) |
| 12 | `owner` / `owner_db` | `dpkg -S`, `apk info --who-owns`, `pkgutil --file-info` | Ubuntu: 1,817/1,817; macOS: 0/1,266 |
| 13 | `signature` / `identifier` | `codesign -dv` (macOS), `readelf -n` build-id (Linux) | `platform-embedded`, `com.apple.ls` |
| 14 | `doc_ref` | man page / help form | `man8` present; filled by `2-R17` |

Two fields are not optional in practice: **`resolved`** (without it, 37 Ubuntu names and 280 Alpine names are "unowned" or "distinct" when they are not) and **`inode`** (without it, the macOS count is 33 % too high). §32 should make both mandatory and add `dir_class`/`is_shim`.

### 5.7 `Q1.g` — scale per OS

| Host | System names (4 dirs) | Unique basenames | With `/usr/libexec` | User prefix | Unique union | Distinct objects |
|---|---|---|---|---|---|---|
| macOS 27.3.1 arm64 | 1,266 | 1,266 | 1,661 | Homebrew 886 | **2,136** | 948 system inodes |
| Ubuntu 26.04.1 arm64 | 1,157 + 660 + 44 | **1,863** | +11 | — | 1,863 | 1,393 inodes (/usr/bin+/usr/sbin) |
| Alpine 3.24.4 arm64 | 515 | 515 | +0 | 1 | 515 | ~236 inodes |
| Fedora / Arch | **UNVERIFIED** | — | — | — | — | usrmerged (documented) |
| Published (secondary) | linux.org thread: 2,435 for `ls -1 /bin /sbin /usr/bin`; 2006 blog: 1,509 `/usr/bin` + 102 `/bin` | — | — | — | — | undated, host-specific |

- The spread is **8×** between Alpine (236 objects) and Ubuntu (1,393 objects) — so §32's one-off budget cannot be a single number per OS family; it must be computed per host from the measured count (a formula: names × ~0.76 man coverage × ~0.82 help answer, `R-PROG-3`).
- **Modeled** (inputs: measured name counts above, pilot help rate 82.5 %, median help 406 chars ≈ 110 tokens, P7 decode 19–36 ms/token): macOS system surface ≈ 1,266 × 0.825 = 1,044 help texts ≈ 0.115 M tokens ≈ 0.6–1.1 h of 0.8B decode; Ubuntu ≈ 1,863 names → ≈1,537 help texts ≈ 0.17 M tokens ≈ 0.9–1.7 h; Alpine ≈ 515 names but no man pages at all and 304 BusyBox applets to expand. Man-page tokens are deliberately not modeled here — average man length is `R-PROG-4`/`R-PROG-9` work.
- Published counts exist only as anecdotes and disagree with measurement by 40 %+ (2,435 vs 1,873 for the three-directory count on Ubuntu); do not cite them as baselines.

### 5.8 `Q1.h` — system-only vs user-facing

| Class | macOS 27 (measured) | Ubuntu 26.04 | Alpine 3.24 | Rule |
|---|---|---|---|---|
| user-facing, system | `/bin` 37 + `/usr/bin` 935 | `/usr/bin` 1,157 | `/bin` 86 + `/usr/bin` 221 | `PATH`-visible, in FHS "most user commands" |
| admin, system | `/sbin` 72 + `/usr/sbin` 221 | `/usr/sbin` 660 | `/sbin` 97 + `/usr/sbin` 104 | FHS "system administration"; only root's PATH |
| internal, system | `/usr/libexec` 398 | `/usr/libexec` 11 | 0 | not on PATH; man coverage 59 % (macOS) |
| grafted | `/System/Cryptexes/App/usr/bin` 1 | — | — | PATH-visible, not in a receipt |
| bundle | `/Applications` 431 + `/System/Applications` 66 | — | — | not on PATH |
| user prefix | `/opt/homebrew/bin` 886, `/usr/local/bin` 3, Nix profile 12 | `/usr/local/bin` 44 | `/usr/local/bin` 1 | PATH-visible if the shell profile adds it |

On this host **PATH carries the distinction, not the directory**: `/System/Cryptexes/App/usr/bin` is on PATH, `/usr/libexec` is not, and `$PATH` in the probe process also contained 14 Hermes tool directories (`~/.hermes/tools/*`) — user-prefix candidates a "standard directory" scan would miss and a PATH scan would over-collect.

## 6. Try-outs and evaluation

| # | Try-out | Method | Result | Verdict | Artifact |
|---|---|---|---|---|---|
| 1 | macOS surface census | `PROG-r1-macos-surface-probe.py` over 12 candidate dirs, magic+stat+`lipo` | 1,266 names, 948 inodes, 978 fat/285 script/3 unreadable, 0 receipts | pass — the 1,265 pilot figure reproduces (+1 from symlink accounting) | `PROG-r1-macos-surface-probe.json` |
| 2 | Linux surface census | `PROG-r1-linux-surface-probe.sh` in the two Lima guests | Ubuntu 1,863 unique; Alpine 515 names / 281 busybox links; Alpine 0 man pages | pass — guests start in ~40 s, read-only | `PROG-r1-ubuntu2604-probe.txt`, `PROG-r1-alpine324-probe.txt` |
| 3 | Portable enumerator | `PROG-r1-enumerate.py` (stdlib only) on macOS and Ubuntu | 1,266 records / 53 s (macOS); 1,817 records (Ubuntu) | pass — the §5.6 schema is fillable from stdlib + one probe per file | `PROG-r1-enumerate-macos.jsonl`, `PROG-r1-enumerate-ubuntu2604.jsonl` |
| 4 | Attribution coverage | same enumerator, `owner()` on resolved path | macOS 0/1,266 (pkgutil); Ubuntu 1,817/1,817 (dpkg) after realpath, 37/1,157 unowned before | pass — the resolution rule is worth 100 % on Ubuntu; see `2-R16` | §`2-R16` §6 |
| 5 | `lipo` over the whole surface | `lipo -archs` on 1,269 entries | 978 multi-arch (147 arm64e+arm64e.x1 only), 290 not Mach-O (incl. 3 unreadable) | pass — 34 s, no root | `PROG-r2-macos-provenance-probe.json` |

## 7. Observations

- **`/usr/libexec` was the largest omission in the pilot**: +395 names, and the weakest documented part of the surface (59 % vs 76 % man coverage). §32 names it; the pilot's count did not include it.
- **macOS 27 arch naming is `arm64e`/`arm64e.x1`, not `arm64`** (measured: 977 files carry arm64e, 6 carry plain arm64); 978 of 1,268 are multi-arch. Any spec text about "arm64" slices needs this footnote.
- **`Platform identifier=27` replaces the Authority chain** on platform binaries: the signature is present and verifiable, but `codesign -dv` prints no `Authority=` line. Signature-based provenance on macOS 27 must read `Platform identifier` + the volume seal, not the certificate chain (`2-R16`).
- **A cryptex directory is on the default PATH on macOS 27** (`/System/Cryptexes/App/usr/bin`, holding only `safaridriver`). Program discovery that reads PATH but filters to "standard directories" will drop it; discovery that reads `/System/Cryptexes/*` will find none of the others.
- **Alpine is the outlier**: no man pages, no `file`, no `perl`, 55 % of names are BusyBox links. A three-family dataset is really four shapes (macOS, usrmerged-glibc, BusyBox, Nix) — and this host is Nix-installed too.
- **`blint`/Go/Rust binaries** in `/usr/local/bin` on Ubuntu (buildkit, 33 MB) have no package owner and no `.comment` section — the "inferable" side of `2-R16` is what carries them.

## 8. Suggestions

1. **S1 — Replace the fixed directory list with a candidate-directory resolver** (days) — implies §32/Annex P: a `program.candidates` resolver returning the union of (FHS dirs present, `/usr/libexec`, `/System/Cryptexes/*/usr/bin`, `$PATH` entries that look like prefixes, `/opt/homebrew/bin`, `/nix/var/nix/profiles/*/bin`), with each directory tagged `dir_class`. Evidence: 4 of 6 classes were invisible to a fixed list on this host.
2. **S2 — Make `inode`+`resolved` mandatory in the record** (days) — implies Annex P field list and the §32 "program" definition: one object = one `(dev, ino)`; one name = one record with `hardlink_of`/`symlink_to`.
3. **S3 — Add `is_shim` and follow Xcode shims** (days) — implies §32: 95 shim-identified names on this host (78 one inode); a help probe must run the resolved tool (`xcrun --find`) not the shim.
4. **S4 — Budget per host, not per OS** (days) — implies `R-PROG-8`/`R-PROG-9`: compute cost from the measured name count and the man/help rates; Alpine needs no man-page budget but needs applet expansion for BusyBox (304 applets).
5. **S5 — Declare exclusions in the surface claim** (hours) — implies §32: state that the dyld shared cache (2.4 GB, 84 files), 2,855 frameworks and bundle binaries are not program candidates unless explicitly requested.
6. **S6 — Add Fedora and Arch guests to the fixture set** (hours) — implies Annex I.4: their counts stay UNVERIFIED until measured; usrmerge is documented, counts are not.

## 9. Summary

- macOS 27.3.1: 1,266 names in the four standard directories (948 inodes), 1,661 with `/usr/libexec`, +886 Homebrew → 2,136 unique; 978 Mach-O fat, 285 shebang, 0 with an installer receipt.
- Native slice is `arm64e` (+`arm64e.x1`), 147 names have no x86_64 slice, 0 show an Authority chain, 974 show `Platform identifier=27`.
- System-only surface is bigger than the pilot said: `/usr/libexec` +395, `/System/Applications` 66 bundle binaries, `/Applications` 431, one cryptex dir on PATH, a 2.4 GB dyld cache that is not a program.
- Ubuntu 26.04: usrmerged, 1,863 unique basenames, 73.5 % man1 coverage, 5,188 man files, 699 packages, 1,393 inodes in `/usr/bin+/usr/sbin`, gnu- and rust-coreutils coexisting.
- Alpine 3.24: 515 names → ~236 objects, 281 BusyBox links, 304 applets, 0 man pages, 0 doc files, 222 packages.
- Enumeration rule: candidate dirs × (exec bit or shebang) × inode identity × (magic + `lipo`/`readelf`) × signature id; 14-field record in §5.6.

## 10. Conclusion

Position: adopt S1–S6 and the 14-field record. The surface is **not** "the standard directories"; it is a resolved, per-host set of directories with explicit classes (system-user, system-admin, system-internal, cryptex, bundle, prefix), counted by inode and keyed by arch and signature. Confidence: high for every number in §5.1–§5.3, §5.5 and §5.7 (measured, artifacts kept); moderate for the prefix semantics (docs, one host); low for Fedora/Arch counts (not measured). Evidence that would change it: a Fedora or Arch guest showing a `/usr/libexec` population comparable to macOS (would raise the internal class to a cross-OS one), or a macOS host where `/System/Cryptexes/OS/usr/bin` is populated (would add a second cryptex candidate directory).

## 11. Sources

**Primary (measured, this host, 2026-12-23)**: `PROG-r1-macos-surface-probe.json` · `PROG-r1-ubuntu2604-probe.txt` · `PROG-r1-alpine324-probe.txt` · `PROG-r1-enumerate-macos.jsonl` · `PROG-r1-enumerate-ubuntu2604.jsonl` · `PROG-r2-macos-provenance-probe.json` (shared) · `mount`, `sw_vers`, `csrutil`, `lipo -archs`, `codesign -dv`, `pkgutil --pkgs`.

**Primary (documents, read 2026-12-23)**: FHS 3.0 §4.4 `/usr/bin` (specifications.freedesktop.org/fhs/latest/usrBin.html) · systemd, "The Case for the /usr Merge" (systemd.io) · Fedora, Features/UsrMove (fedoraproject.org/wiki/Features/UsrMove) · Arch Linux news, "Binaries move to /usr/bin" (archlinux.org/news/…) · Homebrew Installation (docs.brew.sh/Installation) · eclecticlight.co, "Cryptex: how a custom iPhone is changing macOS updates" (2022-11-16) · theapplewiki `Dev:Dyld_shared_cache` · `man cryptex` quoted therein.

**Secondary**: wiki.debian.org/UsrMerge (anti-bot wall; claim corroborated by systemd/Fedora) · wiki.archlinux.org/title/Directory_structure (thin read) · bluebones.net "Every command in /bin and /usr/bin" (2006-09) · linux.org thread 27978 (2,435 count).

## 12. Proposed change list

| Target | Change |
|---|---|
| spec `§32` (program surface) | replace the fixed directory list with the candidate-directory resolver of S1 and the six `dir_class` values; declare the dyld cache, frameworks and bundles as out of scope unless requested |
| Annex P (record) | adopt the 14 fields of §5.6; make `inode`/`resolved` mandatory, add `dir_class`, `is_shim`, `signature`/`identifier`, `hash_complete` |
| `§32` / Annex P arch cell | record that macOS 27 system binaries are `x86_64 arm64e arm64e.x1` (978/1,269 multi-arch; 147 without x86_64; 6 with plain arm64) |
| roadmap §4 protocol | add Fedora and Arch guests to the Linux measurement set; fix the guest image versions (Ubuntu 26.04.1, Alpine 3.24.4) in Annex I.4 |
| register / roadmap R-PROG-8 | base the dataset estimate on measured per-host counts (§5.7), not on a single OS-family figure |
