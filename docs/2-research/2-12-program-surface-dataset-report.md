# 2-12 — Program-surface baseline dataset: the data report

**Date** 2026-12-23 · **Protocol** `docs/3-implementation/22-program-surface-dataset-protocol.md` ·
**Harness** `docs/3-implementation/dataset-harness/` · **Data** `data/programs/` (git-ignored; index
`data/programs/_index.json`) · **Per-family notes** `2-research/data/program-surface/R-PROG-DATASET-<family>.md`.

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

## 6. Subcommands (phase 2)

Phase 1 captured the ten program-level forms only. The **uncapped subcommand pass** is running:
candidates are extracted from the captured help text (command-list blocks, `usage: X <command>`),
then each `<prog> <sub>` is probed with `<sub> --help`, `<sub> -h`, `help <sub>`, depth 2 where a
sub-sub list is visible, and stored under `programs/<name>/sub/<sub>/`, indexed in
`subcommands.jsonl` per snapshot. Counts are appended here when it lands (`R-PROG-SUBCOMMANDS-*.md`).

## 7. What the dataset is now for (next)

**Model evaluation on the extracted documentation** — the point of the dataset: run 0.8B / 2B / 4B
(+ any larger available) over a stratified sample (per family, by doc kind: man page / help /
completion; simple vs complex pages), measure schema-valid %, field completeness, factual accuracy
against the source (option names must occur in the text), invented names, latency, and decide the
per-host model floor (spec §32.8: 2B for option typing, 0.8B for summaries on the pilot).

## 8. Limits and exclusions (stated, not hidden)

- aarch64 only; x86_64 not measured (protocol §11).
- GUI apps (`.app`, `/Applications`) excluded; user-installed prefixes excluded.
- Dev-oriented excluded (macOS 95 CLT shims; Linux `-dev`/`-devel`/compilers not installed).
- Fedora 13 packages missing their docs (no longer in repo); Alpine busybox has no man pages;
  NixOS is a profile, not an ISO; Arch is Arch Linux ARM.
- Translated man locales are stored for Linux families (on disk), C/en is the capture locale;
  macOS is en_US.UTF-8 with C fallback.
- Help probing is capped (1 s, 256 KiB) and deny-listed — not a sandbox (container/`sandbox-exec`).
