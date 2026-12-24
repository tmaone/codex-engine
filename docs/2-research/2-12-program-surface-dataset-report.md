# 2-12 — Program-surface baseline dataset: the data report

**Date** 2026-12-23 · **Protocol** `docs/3-implementation/22-program-surface-dataset-protocol.md` ·
**Harness** `harvest/` · **Data** `data/programs/` (git-ignored; index
`data/programs/_index.json`) · **Per-family notes** `2-research/data/program-surface/R-PROG-DATASET-<family>.md`.

> **Erratum (round 21, D187; renumbered from D172 — the language round uses D172–D186):** Alpine is no longer a baseline family — it is reclassified as a
> **container-extension** target (BusyBox applets, 329 programs, no per-applet man pages). The
> baseline is the eight host families; the Alpine snapshot is kept under
> `data/container-extension/alpine-3.24-arm64-2026-12-23/`. All Alpine numbers below are kept for
> the record.

## 1. Verdict

1. The baseline is built for **nine families on aarch64**: macOS 27.3 (host), Ubuntu 26.04, Debian 13,
   Fedora 45, openSUSE Tumbleweed, Arch Linux ARM, Gentoo stage3, NixOS 26.11, Alpine 3.24 —
   **9,146 programs**, **5,553 with a man page**, **8,769 with captured help**, **~2.2 GB** on disk.
2. Every program has a `meta.json` (paths, inode, kind, class, owner, version where the platform
   knows it, hashes, doc links); every family carries its man corpus, its `/usr/share/doc`, the
   package database, and the 10 help-form captures per program (plus the subcommand pass, §6).
3. The frame is the **full OS installation minus the GUI** where the distro allows it
   (`ubuntu-standard`, Debian `standard` task, Fedora `group standard`, SUSE patterns
   base+enhanced_base, Arch `base`, Gentoo `@system`, NixOS `environment.corePackages` +
   `defaultPackages`), and the plain image where it does not (Alpine).
4. **Documentation was installed where missing** — and in three families that meant un-setting the
   distro's own suppression (`dpkg path-exclude` on Ubuntu, `tsflags=nodocs` on Fedora,
   `rpm.install.excludedocs` on openSUSE) and reinstalling the base packages.
5. The doc tooling (`man`, `groff`, `mandoc`, `info`) is **in the dataset surface and counted**
   (`added_for_docs: true`), as decided.
6. **Dev-oriented programs are out** (macOS: 95 Xcode/CLT shims identified by their
   `com.apple.dt.xcode_select.*` code-signing identifier, *not* by realpath — they are hardlinks);
   user-installed prefixes (Homebrew, `/usr/local`) and GUI `.app` bundles are out.

## 2. Snapshots

| Family | Snapshot | Programs | +docs | with man | man attached | with help | `os/man` corpus | Size |
|---|---|---|---|---|---|---|---|---|
| macOS 27.3 | `macos-27.3-arm64-2026-12-23` | 1,566 | 0 | 1,280 | 1,324 | 1,459 | 3,012 | 433 M |
| Ubuntu 26.04 | `ubuntu-26.04-arm64-2026-12-23` | 695 | 204 | 488 | 518 | 657 | 2,109 | 459 M |
| Debian 13 | `debian-13-arm64-2026-12-23` | 733 | 398 | 604 | 644 | 692 | 2,517 | 590 M |
| Fedora 45 | `fedora-45-arm64-2026-12-23` | 1,437 | 790 | 712 | 814 | 1,397 | 3,241 | 522 M |
| openSUSE TW | `opensuse-tumbleweed-arm64-2026-12-23` | 829 | 235 | 392 | 436 | 798 | 3,145 | 250 M |
| Arch (ALARM) | `arch-arm64-2026-12-23` | 1,600 | 65 | 807 | 990 | 1,562 | 13,495 | 746 M |
| Gentoo stage3 | `gentoo-arm64-2026-12-23` | 1,476 | 20 | 784 | 851 | 1,438 | 7,800 | 510 M |
| NixOS 26.11 | `nixos-26.11-arm64-2026-12-23` | 481 | 13 | 430 | 498 | 464 | 5,389 | 206 M |
| Alpine 3.24 | `alpine-3.24-arm64-2026-12-23` | 329 | 11 | 56 | 60 | 302 | 60 | 73 M |
| **Total** | 9 snapshots | **9,146** | **1,736** | **5,553** | **6,135** | **8,769** | | **~2.2 GB** |

`+docs` = programs that exist only because the documentation packages were installed (counted, as
decided). `man attached` = man pages attached to their program folder; the `os/man` corpus is the
whole tree (all sections, C + translated locales as shipped).

## 3. What each program folder holds

`programs/<name>/meta.json` (identity, paths, inode, class, owner package/version, `in_path`,
`added_for_docs`, hashes, doc links, help counters) · `man/<sec>/<name>.<sec>` · `help/<i>.{out,err,rc}`
(ten forms in `raw/meta/forms.txt` order) · `completions/<shell>/<file>` · `docs/<pkg>/…` ·
`sub/…` (phase-2 subcommand captures, §6).

`os/`: `man/` (whole corpus), `info/`, `docs/` (`/usr/share/doc`, `/usr/share/help`), `man-index/`
(whatis/apropos databases), `package-db/` (`packages.tsv`, `descriptions.tsv`, `licenses.tsv`,
dpkg status, nix profile, portage world), `descriptions/`. `raw/` keeps the unorganized evidence
(programs tsv, owners tsv, tars, help/ logs), `_snapshot.json` the counts, `_image.txt` the image
digest, and `_index.json` the family index.

## 4. Per-family particulars (all recorded in the per-family notes)

| Family | Frame and doc install | Particulars |
|---|---|---|
| macOS | host; Apple platform binaries only | 1,670 enumerated → 1,570 programs, **95 dev excluded by codesign identifier** (hardlinks!), 107 deny-listed, 1,459 probed (14,590 probes, 435 s); 416/1,110 outputs only on stdout (BSD tools print usage to stderr); 302 `/usr/libexec` daemons SIGKILL at exec (launchd services); man pages hardlinked; `MANPATH=/usr/share/man` pinned (else 11,057 entries include Homebrew/Xcode) |
| Ubuntu 26.04 | `ubuntu-standard` + `man-db manpages info bash-completion groff`; removed `/etc/dpkg/dpkg.cfg.d/excludes` and `--reinstall`ed 195 packages (raw image had **0** man files) | dash `IFS` bug in the harness fixed (below) |
| Debian 13 | `man-db manpages info bash-completion groff` + `tasksel --task-packages standard` (176 packages) | no path-exclude; the cleanest apt family |
| Fedora 45 | cleared `tsflags=nodocs`, `group standard` + doc packages, `dnf reinstall` loop | 13 packages whose installed version is no longer in the repos could not be reinstalled → their man pages missing (curl, sudo, glibc, …) |
| openSUSE TW | `man man-pages bash-completion info`, `patterns base enhanced_base`, `gawk` (image ships no awk) | `rpm.install.excludedocs=yes` in image config had to be switched off in a zypp.conf.d file before `zypper install -f` |
| Arch | `man-db man-pages bash-completion`; image is **Arch Linux ARM** (`ID=archarm`, community image `menci/archlinuxarm`) — no official arch64 image | pacman 7 sandbox fails in Docker → `--disable-sandbox`; no `info` package (texinfo is dev) |
| Gentoo stage3 | `emerge-webrsync` + binary merges from the official binhost (nothing compiled) | the stage3 **already shipped** man-db, man-pages, texinfo, qfile and 976 man1 pages; only `/var/db/repos` was missing; man pages are bzip2-compressed |
| NixOS 26.11 | `nixos/nix` + `nix-env -iA` of `environment.corePackages` + `defaultPackages` + doc packages; no `/run/current-system`, **no `/etc/os-release`** in the image | no `/usr/bin`; `nix profile` unavailable (nix 2.36 without flakes); programs are profile symlinks into `/nix/store`; 1,675 store paths; a real ISO adds systemd/nixos-* (+80–120 names, recorded) |
| Alpine 3.24 | image base + `man-pages mandoc` | man-pages carries only man2/3/5/7 (kernel/user pages); busybox applets have **no** per-applet man pages — 56 of 329 covered |

## 5. Harness issues found and fixed while building

- **dash `IFS=$'\t'`** (bashism) split names on the letter `t` under Ubuntu/Debian — fixed to
  `IFS="$(printf '\t')"`; those two families were re-harvested from scratch.
- **256 KiB output cap** (`ulimit -f 512`): the first Alpine run wrote **2.3 GB** of help output from
  verbosity bombs; capped per capture; 10–44 captures per family now truncated (recorded).
- **Compressed man suffixes** (`.bz2/.xz/.zst`) for Gentoo; macOS man sections `.n`/`.ntcl`;
  zsh completion globs; `emerge` package list from `/var/db/pkg`.
- **`organize.py`** no longer tries to extract tar symlinks (man `.so` loops).
- **Bind mounts do not share back** on this Colima setup (docker saw an empty dir) — the driver
  uses `docker cp` instead; no data is lost.
- Deny list applied to every non-probing family: 107 names on macOS, 27 on Alpine, etc.

## 6. Subcommands (phase 2) — complete

Candidates were parsed from the captured help text (heading blocks, usage enumeration, column
tables, brace/pipe lists), then every candidate not on the deny list was probed with
`<sub> --help`, `<sub> -h`, `help <sub>` and `<sub> help`; depth 2 where a sub-sub command list is
visible. All counts audited (0 unprobed candidates).

| Family | Programs with a command list | Candidates | d1 nodes | d1 probes | d2 nodes | d2 probes | help-like (d1/d2) |
|---|---|---|---|---|---|---|---|
| Ubuntu 26.04 | 21 | 480 | 447 | 1,788 | 2 | 8 | 439 / 0 |
| Debian 13 | 26 | 133 | 132 | 528 | 0 | 0 | 132 / 0 |
| Fedora 45 | 27 | 231 | 230 | 920 | 63 | 252 | 220 / 63 |
| openSUSE TW | 15 | 86 | 83 | 332 | 0 | 0 | 81 / 0 |
| Arch (ALARM) | 30 | 175 | 171 | 684 | 15 | 60 | 169 / 15 |
| Gentoo | 26 | 137 | 135 | 540 | 53 | 212 | 134 / 53 |
| Alpine 3.24 | 4 | 303 | 276 | 1,104 | 3 | 12 | 266 / 0 |
| **Linux total** | **149** | **1,545** | **1,474** | **5,896** | **136** | **544** | **1,441 / 131** |
| macOS 27.3 | 60 | 460 | 454 | 1,362 | 8 | 24 | 404 / 5 |
| NixOS 26.11 | 27 | 122 | 120 | 480 | 57 | 228 | 105 / 55 |
| **All** | **236** | **2,127** | **2,048** | **7,738** | **201** | **796** | **1,950 / 191** |

Total **8,534 subcommand probes**; 40 timeouts (Linux, mostly `gio monitor`, `udevadm monitor`),
17 (macOS, `sfltool`), 0 (NixOS). 668 of the Linux candidates are multi-call applet names
(`busybox`, `coreutils`) and are tagged `multicall`; 877 are real command-table entries.

**Notable.** The deepest Linux trees are `eselect` (Gentoo, 54 depth-2 module actions),
`dnf5`/`microdnf` (Fedora, 44+24 each), `udevadm`, `nix` (26 + 57 depth-2). On macOS the largest
is `openssl` (108 commands), then `lsappinfo` 26, `skywalkctl` 24, `xsanctl` 23, `drutil` 18.
**`git` is in no baseline image** — the seven Linux base frames do not ship it (it is a dev tool:
macOS's `git` is a CLT shim and excluded, Homebrew excluded), so the 173-subcommand case belongs to
the dev-oriented dataset (round 2), not the baseline; `nix`'s `store` tree (22) and `eselect`
(54) are the baseline's largest.

Deny-listed programs (as designed) also hide their subcommands: `apt`, `apt-get`, `apk`, `pacman`,
`zypper`, `dnf`, `emerge`, `systemctl`, `launchctl`, `diskutil`, `networksetup`, `mount` — the
largest missing subcommand surfaces. Harness: `extract_subcommands.py`, `organize_subcommands.py`,
`probe_subcommands.sh`, `run_subcommands.sh`, `subcommands_macos.py`, `subcmd_parse.py`.

## 7. What the dataset is now for (next) — evaluations done (`2-R25`, `2-R26`, `2-R27`)

**Model evaluation on the extracted documentation** — the point of the dataset. First pass
(`2-R25`) on the 60-doc stratified set (`EVAL-set.jsonl`; 20 man / 20 help / 20 subcommand help,
9 families), grammar-constrained JSON, greedy, one model at a time:

| Model | Docs | valid JSON % | truncated % | option recall (long) % | dash retention % | invented % | median s/doc |
|---|---|---|---|---|---|---|---|
| 0.8B | 60 | 61.7 | 38.3 | 41.4 | 78.0 | 3.8 | 7.5 |
| 2B | 60 | 98.3 | 1.7 | 81.2 | 100.0 | 3.9 | 6.5 |
| 4B | 30 (matched) | 96.7 | 3.3 | 96.6 | 100.0 | 26.4 | 13.5 |

Verdict: **2B is the floor for option extraction; 0.8B is not usable for option lists** (it
fills `options` to `maxItems` with duplicates and hits the cap on 23/60 docs — no malformed JSON
anywhere, the grammar holds; termination does not). **4B is fluent but fabricates** (26.4 % of
returned names absent from the text, 78 of them in `flock(2)` alone) and needs a closed-world
gate. The model adds little over a deterministic regex extractor (bundled shorts, non-letter
shorts, `--[no-]…`); the floor question is settled, the gate is not optional.

### 7.1 The 150-document round (`2-R26`) and the 2B characterisation (`2-R27`)

The owner's follow-up — 150 programs, a schema whose caps come from the grammar's worst case
(100 options, 3,500-token cap, 12,000-char window), a four-level preamble ablation, and the
grammar/schema experiments — is written up in **`2-R26-program-surface-150-eval.md`** with the
host measurements behind it in **`2-R27-llm-2b-characterisation.md`**. Set:
`EVAL-set-150.jsonl` (50 man / 50 help / 50 sub, 9 families, seed 20261224; decompressed, man
rendered, non-docs dropped; 2,523 candidates, 16 option-less docs). Headline, 2B at the
recommended preamble (P2 = role + task description): **100 % valid, 0 % truncated, 78.3 % recall
(84.9 % long), 99.4 % dash retention, 10.2 % invented**; the task description is worth +31.8
points of recall over the bare instruction, a role alone is worse than bare (−8.7 valid), and the
"program distributed by default with Linux/macOS" sentence costs +6.7 points of invented names.
A **post-filter gate `name ∈ document text` removes every invented name at −0.1 recall and no
cost** — the decisive improvement. 0.8B still unusable (51.8 % recall, 75.6 % dash); 4B at P2 is
clean (5.2 % invented on the matched 50) but only +2.6 recall for 1.8× latency and 4× memory,
which on this host is ~31 generated tok/s and 2,758 prompt tokens per 12k-char document. Preamble
texts and all per-run artifacts sit beside the set (`EVAL150-preambles.json`,
`EVAL150-summary.json`, `EVAL150-scored-*.jsonl`); the 2B extractor needs 1.7 GB RSS at
`-c 8192 -t 4 -np 1` and does not benefit from batching.

## 8. Limits and exclusions (stated, not hidden)

- aarch64 only; x86_64 not measured (protocol §11).
- GUI apps (`.app`, `/Applications`) excluded; user-installed prefixes excluded.
- Dev-oriented excluded (macOS 95 CLT shims; Linux `-dev`/`-devel`/compilers not installed).
- Fedora 13 packages missing their docs (no longer in repo); Alpine busybox has no man pages;
  NixOS is a profile, not an ISO; Arch is Arch Linux ARM.
- Translated man locales are stored for Linux families (on disk), C/en is the capture locale;
  macOS is en_US.UTF-8 with C fallback.
- Help probing is capped (1 s, 256 KiB) and deny-listed — not a sandbox (container/`sandbox-exec`).
