# 22 — Program-surface baseline dataset: protocol (v0.1, 2026-12-23)

**Status:** protocol for confirmation; the dataset itself lives in `data/programs/` (git-ignored).
**Feeds:** the model-capability evaluation (§7) and `2-12` (dataset report).

## 1. What the dataset is for

A frozen, per-OS **baseline** of the host program surface and **all** its documentation, against
which we measure parsers, extractors and local LLMs (0.8B / 2B / 4B): how many programs, how much
documentation, which extractor recovers which field, which model is adequate for the harvest job.
It is the reference the model ladder (spec §32.8) is decided on, so it must be **stable,
reproducible and complete** rather than convenient.

## 2. The scope rule (one sentence)

> Everything distributed by default with the OS — every program, wherever it lives — together
> with every piece of documentation that accompanies it, in its full version.

Corollaries, in order of precedence:

| Rule | In the dataset | Out of the dataset |
|---|---|---|
| **By origin** | programs and documentation that ship with the OS (system dirs, `/usr/libexec`, `/bin`, `/sbin`, `/usr/sbin`, `/usr/bin`, plus any OS-owned dir outside `$PATH` — recorded with `in_path: false`) | **user-installed** (Homebrew, `/usr/local`, `/nix/store` user profiles, `~/.local`, MacPorts) → separate layer, later; **GUI app bundles** (`.app` under `/Applications`, `/System/Applications`) → not this dataset |
| **By kind** | documentation in every form we can find: man pages (all sections, C locale), info, `/usr/share/doc`, `/usr/share/help`, completions, `whatis`/`apropos`, package metadata, licence/copyright files, `--help`/`-h`/`-help`/`-?`/`--usage`/`-H`/`help`/`h`/`?`/`usage`/`help <sub>` and per-subcommand help | auxiliary non-documentation files (magic files, locales, fonts, kernels, firmware) |
| **By development** | — | **development-oriented** tools and packages (macOS Xcode CLT shims: anything whose real path is under `/Library/Developer/CommandLineTools` or `/Applications/Xcode.app`; Linux `-dev`/`-devel` packages, compilers, build tools) → **second round**, not this dataset |
| **By visibility** | system-internal programs (`/usr/libexec`) included, tagged `class: system-internal`; a program not on `$PATH` is included and tagged `in_path: false` | — |

The **documentation** that accompanies the OS is fetched even when the image does not install it:
each family gets its documentation packages installed (full, not light: `man-pages` / `man-db` /
`man` / `groff` / `info` / `bash-completion` / `zsh` completions / `sharutils` where present), and
what those packages add is recorded as `added_for_docs: true` (see §4, step 2).

## 3. Families (9)

| Family | Image (latest tag, digest-pinned at harvest) | Notes |
|---|---|---|
| macOS 27.3 arm64 | the host (native) | Apple-signed platform binaries; CLT shims excluded |
| Ubuntu 26.04 | `ubuntu:26.04` | `man-db`, `manpages`, `manpages-dev` excluded (dev), `info` |
| Debian 13 | `debian:latest` | `man-db`, `manpages`, fix `dpkg path-exclude` |
| Fedora 45 | `fedora:latest` | `man-db`, `man-pages`, undo `tsflags=nodocs` |
| Arch Linux | `archlinux:latest` (x86_64, emulated if needed) | `man-db`, `man-pages` via `pacman -Syu` |
| Alpine 3.24 | `alpine:3.24` | `man-pages`, `mandoc`; busybox applets are programs |
| openSUSE Tumbleweed | `opensuse/tumbleweed:latest` | `man`, `man-pages` |
| Gentoo | `gentoo/stage3:latest` | docs via `emerge` binhost; portage tree from snapshot |
| NixOS | `nixos/nix:latest` plus baseline profile | no FHS: programs live in `/run/current-system/sw/bin` and `/nix/store`; strategy set after research (§5) |

A family entering the set is the **latest** published image at harvest time; the digest is
recorded. The Linux frames are the official **base** images (their default package set) — a
desktop install would be a superset and is not the frame (documented limitation, §9).

## 4. Harvest procedure (per family, inside a container except macOS)

0. `docker pull <image>@<digest>`, record digest, os-release, `uname -r`, arch, package-manager
   versions, UTC timestamp.
1. **Census before docs**: enumerate programs in `/bin /usr/bin /sbin /usr/sbin /usr/libexec`
   (+ family-specific dirs: `/run/current-system/sw/bin`, `/usr/lib64/...`), dedupe by
   `(dev, ino)`, record path, real path, symlink chain, kind (ELF, Mach-O, script, shim,
   multicall), mode, size, sha256, `in_path`, owner package/version (via the family DB).
2. **Install documentation packages** (full versions). Census again → the programs newly added
   are the doc tooling itself; they are marked `added_for_docs: true` and **not** counted as
   baseline programs; their documentation is still collected.
3. **Static documentation**: man pages (all sections, C locale, compressed or not; unpacked),
   info, `/usr/share/doc/<pkg>` (README, changelog, copyright/licence, examples), completions
   (`bash-completion`, `zsh` `_`-functions, `fish`), `whatis`/`apropos` database, package
   descriptions (name, version, description, licence, homepage, installed files list), licence
   files.
4. **Help capture** (all programs, all forms): for each program, probe `--help`, `-h`, `-help`,
   `-?`, `--usage`, `-H`, `help`, `h`, `?`, `usage` (and `--manual`/`-m` where present) under a
   500 ms timeout, closed stdin, `LC_ALL=C`, scratch cwd, allow-listed env, process-group kill;
   classify by **shape and stream** (not exit code); record argv, exit code, streams, bytes,
   sha256, text. Then **subcommands**: parse the candidate subcommand lists from the help output
   (and the `help` form), probe each subcommand's help to **depth 2** (program → subcommand →
   sub-subcommand), with a per-program cap; record `depth`, `subcommand_argv`.
   On macOS, the host probe runs with the deny list of R-PROG-10, the same timeouts and a scratch
   cwd; nothing in the deny list is executed in that unsandboxed sweep. A separate canary-gated
   sandbox pass (macOS seatbelt read-only / no-network) is the only place deny-listed names may be
   invoked, and its captures are kept apart (`help/` ids 11–20, `help_denied.json`;
   `R-PROG-SANDBOX-macos.md`, spec D163).
   **Failed captures are not help text** (2-R76): a probe that dies from a core-dumping signal
   (coreutils `timeout` prints `timeout: the monitored command dumped core` on stderr; the shell
   adds `Segmentation fault` / `Aborted` / `Killed`) or that times out itself (rc 124) is recorded
   as a failed capture: its `.out` and `.err` are stored empty and `<i>.failed` names the reason.
   The test is the failure text and rc 124 only — a program may legitimately print usage to stderr
   and exit 255 (iproute2), so rc ≥ 125 is not a failure. The same rule applies to the sub-command
   probe (harvest/probe_subcommands.sh) and the macOS host probes (harvest/harvest_macos.py,
   harvest/subcommands_macos.py). The harness message must never reach a downstream parser (2-R75
   §6 finding 1: 4,381 card synopses were the message).
5. **Orphan documentation** (docs not tied to one program) → `os/`: man index, info tree,
   `/usr/share/doc` entries without an owning binary, completions without a binary, package DB
   dumps, descriptions.
6. **Pack** per family: `tar.zst` of the documentation corpus plus the JSONL manifests, checksum,
   counts; write `<family>/_snapshot.json`.

## 5. NixOS strategy (to be fixed after a short research)

NixOS has no FHS: `/usr/bin` does not exist; programs live in `/run/current-system/sw/bin` or
`/nix/store/<hash>-<pkg>/bin`. Candidate routes: (a) `nixos/nix` image plus a pinned
`environment.systemPackages` list materialised through a `nixos-rebuild`-free `nix profile install`
set; (b) a community full NixOS OCI image; (c) a minimal NixOS VM (slow). Whichever is chosen,
the harvest records `nix-store` paths and `nix profile list`, and the "program = store path with a
`bin/` entry" rule. A short deep-research pass fixes the route before the NixOS row is built.

## 6. Dataset layout (`data/programs/`, git-ignored)

```
data/programs/
  _index.json                       # families, snapshots, counts, sizes, digests
  <family>-<rel>-<arch>-<date>/     # one snapshot
    _snapshot.json                  # image digest, os-release, package list, counts, sizes
    programs/<name>/
      meta.json                     # record: paths, inode, kind, class, origin, package, version, in_path, hashes
      man/                          # <name>.<sec>[.<locale>]  (C locale; all sections)
      help.jsonl                    # one line per probed argv (form, subcommand path, rc, stream, sha256, text)
      completions/<shell>.<file>    # zsh/fish/bash completion files for this program
      docs/                         # /usr/share/doc/<pkg> and READMEs belonging to this program
    os/                             # documentation that belongs to no single program
      man-index/                    # whatis/apropos database
      info/                         # GNU info tree
      completions/                  # unattached completion files
      docs/                         # unattached /usr/share/doc trees
      descriptions.ndjson           # package descriptions
      package-db/                   # dpkg-query, rpm -qa, pacman -Q, apk info, zypper, nix profile
      licences/                     # OS-level licence texts
```

**Rule:** everything tied to a binary lives under that binary's folder; everything else that
documents the OS goes under `os/`, in a sub-folder per kind of documentation. Both are in one
tar per family with a per-file sha256 manifest.

## 7. Size, time, storage

Measured inputs (R-PROG-8, R-PROG-9): man corpus ≈ 84 MB text ≈ 21 M tokens across macOS +
Ubuntu + Debian + Fedora + Alpine; add openSUSE/Gentoo/NixOS/Arch and the help text, estimate
150–300 MB packed, a few GB unpacked. Disk: 217 GiB free. Harvest wall-clock: hours, dominated by
help probing (8–13 h modelled for macOS alone) — the harvest may run in fragments and resumes.
**Not committed**: `data/.gitignore` contains `programs/`; an LFS/DVC route is a later decision.

## 8. Determinism, naming, refresh

Snapshot name `<family>-<rel>-<arch>-<date>` (e.g. `ubuntu-26.04-arm64-2026-12-23`). The image
digest and the package list are the identity; a re-harvest is a new snapshot, never an overwrite;
`_index.json` points at each family's current snapshot. Man/help text hashes make a diff between
snapshots cheap.

## 9. Known limitations (recorded with the dataset)

- The Linux frame is the base image's default set, not a desktop install; the difference is the
  distro's "standard" task (documented, not harvested this round).
- Apple man pages and help text are proprietary: stored locally, `redistribute: false`.
- Help probing executes programs: a 500 ms timeout and a deny list are not a sandbox; the
  container is. The macOS probe is the host's own binaries only, deny-listed.
- NixOS/Arch/Gentoo may need emulation or store-path handling; recorded per snapshot.
- Subcommand probing is capped (depth 2, per-program budget), so deep trees (git) are sampled.

## 10. Acceptance checks

Every snapshot must pass: (a) program count ≥ the pilot census; (b) every program has a
`meta.json`; (c) every binary with a man page in the container has its page stored; (d) doc
coverage % reported per family (man, help, completion, info); (e) all files hashed; (f) the
manifest states what was excluded and why; (g) no user data, no home directories.

## 11. Confirmed decisions (owner, 2026-12-23)

| Question | Decision |
|---|---|
| **Linux frame** | Match a **full desktop install minus the GUI**: base image + each distro's standard/base metapackage (`ubuntu-standard`, Debian `standard` task, Fedora's default non-GUI set, openSUSE `patterns-base-basesystem` + `patterns-base-enhanced_base`, Arch `base`, Alpine `base`, Gentoo `@system`, NixOS profile). What was installed to match, and what it pulled, is recorded in `_snapshot.json` (`frame.matched_with`, `frame.packages`, `frame.notes`). |
| **Doc packages** | Installed where missing (full versions, never "light") and **included in the dataset surface** — `man`, `groff`, `mandoc`, `info` are programs of the landscape like any other, tagged `added_for_docs: true` and counted. Nothing is excluded for being doc tooling. |
| **Subcommands** | Not capped. Probe **every** subcommand discovered (git's 173 included), to depth 2 where a sub-subcommand list is visible, and record counts; truncated only by the per-program time budget, and that is recorded. |
| **Architecture** | **aarch64 is the mainline** across the board. Arch Linux ARM (no official `archlinux` arm64 image) is the Arch row; the provenance (official vs Arch Linux ARM) is recorded. No x86_64 emulation unless a family has no arm64 image at all — then it is recorded. |
| **Locale** | The **default installed US-English locale** (`en_US.UTF-8` where installed, else `C.UTF-8` / `C`), one capture; UTF-8 kept where the tool emits it; if a tool needs `LC_ALL=C` for a parseable output, both are captured and recorded. Translated man locales are recorded (count) but not stored. |
| **Every help form** | All forms captured in every family **including macOS** (host probe under the R-PROG-10 contract); for every program and every subcommand discovered. |
| **User-installed layer** | Excluded from the baseline (separate layer later). GUI bundles excluded. Dev-oriented excluded (second dataset). |
| **NixOS** | Normal-sized image (not slim); route fixed by a short research pass (no FHS: `/run/current-system/sw/bin`, `/nix/store`). |

## 12. Card expression (protocol 23)

The dataset is the frozen **input** to the ProgramCard pipeline. Protocol
`23-program-card-expression-protocol.md` defines the card (the owner's field list, per-field
provenance, the field-record derivation DAG) and stages 0–6 that fill it; its schema is
`schemas/program-card.schema.json`, with one worked example from this dataset at
`schemas/examples/macos-27.3-sort.card.json` (macOS 27.3 snapshot, `sort`). Cards are written to
`data/cards/<family-snapshot>/<name>/` and are **git-ignored like the dataset** (`data/.gitignore`
carries `cards/`); only the schema, the example and the builder are committed. Nothing in protocol
22's layout changes: `programs/<name>/` stays the single per-program doc bundle; the cards are a
derived layer.

## 13. Amendment — the documentation corpus (2-R45, protocol 27)

The scope rule of §2 ("OS-default programs") is **widened for documentation**: every manual page
and documentation file present on a family is a subject in its own right, whether or not a program
card owns it. Sections **2, 3, 3p, 4, 7, 8** — system calls, library functions, file formats, device
and admin pages — are in the dataset surface even with no card, classified by level (`program` /
`system` / `development`, protocol 27 §2). The card stays the unit for *commands*; the doc page is
the unit for *documented behaviour* (`launchd.plist(5)`, `systemd.unit(5)`, `ssh_config(5)`,
`sysctl(2)`, …).

- Doc packages installed to complete a family image (protocol 22 §11 "Doc packages", protocol 27 §3)
  are recorded in `_snapshot.json` as `added_for_docs` (packages, files per section, as-shipped and
  completed counts); the as-shipped numbers stay in `docs_as_shipped` so both pictures survive.
- The doc corpus is stored beside the cards: `data/docs/<family>/<section>/<name>.json` + manifest
  (git-ignored like `data/programs` and `data/cards`), per protocol 27 §4.
- Translation locales are counted, not stored (§11 Locale unchanged).
- §6 layout note: `osm`/`man` stays `os/man/`; the parsed corpus is `data/docs/`.

## 14. Amendment — the development landscape (2-R48)

The "second dataset" of §2 (By development: "development-oriented tools and packages … → second
round") now exists: `data/development/<family>-arm64-<date>/`. It is a **second baseline**, not a
superset of the first, harvested with the same harness (§4 steps) and the same layout (§6).

- **Frame rule**: the development frame = the family's own dev baseline as §12.3 / R150 names it
  (macOS: the Xcode/CLT toolchain already on the host; Debian/Ubuntu: `build-essential`; Fedora:
  `@c-development` + Development Tools/Libraries; Arch: `base-devel`; openSUSE: `pattern devel_basis`;
  Gentoo: the stage3 toolchain; NixOS: the baseline profile + gcc/gnumake/cmake/pkg-config/python3/gdb
  in one `nix-env -iA`) **plus** git, cmake, python headers, gdb/strace where the distro has them, on
  top of the baseline's desktop-minus-GUI frame (macOS excepted: its dev frame is the toolchain, not
  the OS). The exact packages, per-family `matched_with`, resolved versions and notes are recorded in
  `_snapshot.json` → `frame`, `dev_packages`; `notes` states every package that was absent or skipped
  and why. A frame that cannot be installed in full is recorded as a blocker, not hidden.
- **`added_for_docs` changes meaning in a dev snapshot**: the frame itself is installed by prep, so
  `added_for_docs` = "owned by a documentation package" (man-db, manpages(-dev|-posix), man-pages,
  info/texinfo, groff, bash-completion, gentoolkit); the new `frame_installed` flag marks programs
  the frame added. `docs_by_section{as_shipped, after}` records the documentation level before and
  after the frame.
- **Documentation**: the development level (man2, man3, 3p, 3pm, 3const/3type, n, ntcl) is part of
  the dev dataset by construction — it comes from the dev packages, not from a doc fetch. On macOS
  Apple ships no man2/3 in `/usr/share/man`; they exist only inside `Xcode.app` (MacOSX SDK), which
  the dev frame harvests and merges with the CLT/Xcode/toolchain man trees (first source wins).
- **Subcommands**: the dev frame is where the stress cases are. git cannot be enumerated from its
  help text; `git --list-cmds=builtins,main,others` is run in the container and the result seeded
  into the candidate list (`harvest/dev_git_seed.py`), evidence `{"strategy": "list-cmds"}`. The
  deny list (R-PROG-10) still removes `init`, `rm`, `mv`, `fsck*` from the probe.
- **Stores** (git-ignored): snapshots `data/development/`, cards `data/cards-development/` (builder flag
  `--include-dev`; a separate store because a graph family key is derived from the snapshot name and
  would collide with the baseline), doc records `data/docs-development/` (`parse.py --dev`), graph
  `data/graph/dev.db` (`GRAPH_DOCS`/`GRAPH_CARDS`/`GRAPH_DB`).
- **Harness fixes forced by this round**: `organize.py` now dereferences tar SYMLINK/LNKTYPE members
  inside the doc trees (the baseline lost 17,532 man pages to the old skip — a re-organize of the
  baseline snapshots is the follow-up); `subcommands_report.py` writes to `docs/2-research/data/`.

## 15. Amendment — the language layer in the development landscape (2-R94/B6, owner 2026-12-29)

Every language row of §12.4 — core, preferred and optional (`c` `cpp` `rust` `python` `js` `ts`
`go` `java` `csharp` `ruby` `php` `swift` `kotlin` `dart` `shell` `r` `julia` `elixir` `erlang`
`haskell` `lua` `zig` `perl` `scala` `clojure` `ocaml` `fortran` `solidity`) — and every
package-manager family (`dev.pkg.<family>`) is **accounted for in the development landscape at
build**, whether or not a host has it:

- the VM **language frame** (`harvest/vm/devlangs.json`, `in_vm_provision_langs.sh`,
  `provision_langs.sh`) installs the toolchain + default manager per family and records
  `meta/dev_langs.tsv`: `language · tool · path · version · present|absent`;
- **required** = core + preferred must verify; **optional** rows may be absent (recorded, never
  omitted). A language the family has no package for is a fact (`absent`), not a census gap;
- **host discovery** (seed overlay, protocol 35 §13) adds any of these toolchains found outside
  the frame with the same row shape (language id, tool, path, version, present) — so a host that
  installs Rust/Go/Node outside the frame is accounted for the same way;
- the frame is installed on top of the 2-R48/2-R61 dev frame, after it, idempotent
  (`meta/langprov_finished`; `FORCE_LANG=1` re-runs), every command logged (`lang_commands.tsv`,
  `lang_rc.tsv`); the result is pulled to `data/vm/langprov/<canonical>/out/meta/dev_langs.tsv`.
