# R-PROG-DATASET-arch — program-surface baseline snapshot (Arch Linux ARM)

**Snapshot:** `data/programs/arch-arm64-2026-12-23/` (git-ignored) · **Protocol:** `docs/3-implementation/22-program-surface-dataset-protocol.md`
**Harvest:** 2026-12-23T13:26:52Z → 2026-12-23T13:30:50Z UTC (driver wall-clock 4m17s), driver `run_family.sh arch menci/archlinuxarm:latest pacman data/programs/arch-arm64-2026-12-23`, organizer `organize.py data/programs/arch-arm64-2026-12-23`
**OS:** Arch Linux ARM (rolling; `/etc/os-release` `ID=archarm`, `ID_LIKE=arch`, `BUILD_ID=rolling`) · arch aarch64 (native)

## Image identity

| | |
|---|---|
| image | `menci/archlinuxarm:latest` (**community** image: Arch Linux ARM aarch64, **not** the official `archlinux:latest` x86_64 image — no official arm64 Arch image exists, protocol §11 records the provenance) |
| image id | `sha256:21a58da375d457fe8f3de78df34f3d95c03fa7e1ddaadb685c1cd43ce91e9236` |
| repo digest | `menci/archlinuxarm@sha256:21a58da375d457fe8f3de78df34f3d95c03fa7e1ddaadb685c1cd43ce91e9236` |
| image:tag + digest + id + prep commands | `data/programs/arch-arm64-2026-12-23/_image.txt` |

## Harness

```
sh docs/3-implementation/dataset-harness/run_family.sh arch menci/archlinuxarm:latest pacman data/programs/arch-arm64-2026-12-23
python3 docs/3-implementation/dataset-harness/organize.py data/programs/arch-arm64-2026-12-23
```

`prep-arch.sh` (sourced by `in_container.sh` inside the container, after the pre-docs census and before
the post-docs census):

```sh
pacman -Syu --noconfirm --needed --disable-sandbox man-db man-pages bash-completion
```

- The image ships **no pacman sync databases** (`core`/`extra`/`alarm`/`aur` missing) and 137 packages
  (pacman 7.1.0); `-Syu` syncs and upgrades the base set, then installs `man-db`, `man-pages`,
  `bash-completion` → 145 packages, `man`/`mandb` present.
- **`--disable-sandbox` is required**: without it `pacman -Syu` aborts with
  `error: restricting filesystem access failed because the Landlock ruleset could not be applied: Operation not permitted` /
  `error: switching to sandbox user 'alpm' failed!` / `failed to synchronize all databases`. (First run
  failed this way: census before = after = 4340, 0 packages installed.)
- The raw image already carries 642 man1 pages (from `coreutils`, `bash`, ... packages), but no `man`
  binary and no `man-pages`: `with_man`/`man_files` below are post-prep.
- Arch has no `info` package (GNU info comes with `texinfo`, which is dev-oriented per protocol §2 and
  was **not** installed).

## Counts (from `_snapshot.json`)

| metric | value |
|---|---|
| programs_total | 1600 |
| programs_added_for_docs | 65 |
| programs_system_internal | 611 |
| with_man | 807 |
| man_files (attached to a program) | 990 |
| with_help_capture | 1562 |
| man corpus files in `os/man/` | 13495 (C-locale 11663, localised 1832) |
| `/usr/share/doc` + `/usr/share/help` files in `os/docs/` | 567 |
| info files in `os/info/` | 107 |
| programs with an attached `docs/` dir | 503 |
| programs with an attached completion | 183 |
| packages installed (`raw/meta/packages.tsv`) | 145 |
| size on disk | 746M |
| help capture files (`raw/help/`) | 46860 (outputs ≥256 KiB cap: 13) |

## Failures and caveats

- **First run failed** as described above (pacman 7 Landlock sandbox in Docker); fixed in `prep-arch.sh`
  with `--disable-sandbox` and re-harvested from scratch.
- `programs_system_internal` = 611 of 1600: the harness classifies any program whose path is under
  `/usr/lib/` as `system-internal`, and this image ships many real binaries in `/usr/lib/*/` (e.g.
  `git-core`, `node_modules`, systemd helpers) — the count is a harness artefact, not 611 systemd units.
- `programs_added_for_docs` = 65 of 1600: `-Syu` upgraded existing packages (they keep their names, so
  they are not "added"); the 65 are the new doc-tooling programs (`man`, `mandb`, `groff`/`tbl`/`nroff`,
  `apropos`, `whatis`, `man-pages` adds none, `bash-completion` scripts).
- 13 help outputs hit the 256 KiB `ulimit -f` cap and are truncated (harness cap working as designed).
- Help probing is the harness default: 10 forms per program, 1 s timeout, closed stdin; subcommand probing
  (protocol §4 step 4) is not implemented in this harness version.
- `os/completions/` is empty (`organize.py` attaches completions to programs only); localised man pages are
  stored although protocol §11 says record-count-only.
- Man pages attach to programs by basename; library/perl pages stay in `os/man/` only.
- The Linux frame is Arch Linux ARM's base set (137→145 packages), not a desktop install (protocol §9).
