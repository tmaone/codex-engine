# R-PROG-DATASET-ubuntu — program-surface baseline snapshot (ubuntu)

**Snapshot:** `data/programs/ubuntu-26.04-arm64-2026-12-23/` (git-ignored) · **Protocol:** `docs/3-implementation/22-program-surface-dataset-protocol.md`
**Harvest:** 2026-12-23T13:14:30Z → 2026-12-23T13:23:19Z UTC, driver `run_family.sh ubuntu ubuntu:26.04 dpkg data/programs/ubuntu-26.04-arm64-2026-12-23`, organizer `organize.py data/programs/ubuntu-26.04-arm64-2026-12-23`
**OS:** Ubuntu 26.04.1 LTS · arch aarch64 (native arm64 container, no emulation)

## Image identity

| | |
|---|---|
| image | `ubuntu:26.04` |
| image id | `sha256:a8417def3fc37c2d8cf513fe69ef871d415a45a27847779fae461c5047710edd` |
| repo digest | `ubuntu@sha256:a8417def3fc37c2d8cf513fe69ef871d415a45a27847779fae461c5047710edd` |
| image:tag + digest + id + prep commands | `data/programs/ubuntu-26.04-arm64-2026-12-23/_image.txt` |

## Harness

```
sh docs/3-implementation/dataset-harness/run_family.sh ubuntu ubuntu:26.04 <owner> data/programs/ubuntu-26.04-arm64-2026-12-23
python3 docs/3-implementation/dataset-harness/organize.py data/programs/ubuntu-26.04-arm64-2026-12-23
```

`prep-ubuntu.sh` (sourced by `in_container.sh` inside the container, after the pre-docs census and before
the post-docs census):

```sh
export DEBIAN_FRONTEND=noninteractive
# ubuntu:26.04 ships /etc/dpkg/dpkg.cfg.d/excludes, which drops /usr/share/man and
# /usr/share/doc from every package. The dataset needs that documentation, so drop the
# excludes, then reinstall the packages the base image already carried so their man
# pages, info and /usr/share/doc are restored.
rm -f /etc/dpkg/dpkg.cfg.d/excludes
apt-get update -qq
apt-get install -y -qq --no-install-recommends ubuntu-standard man-db manpages info bash-completion groff
BASE=$(dpkg-query -W -f='${Package}\t${Status}\n' | awk -F'\t' '$2=="install ok installed"{print $1}')
[ -n "$BASE" ] && apt-get install -y -qq --no-install-recommends --reinstall $BASE
```

- `ubuntu:26.04` ships `/etc/dpkg/dpkg.cfg.d/excludes`, which drops `/usr/share/man` and `/usr/share/doc`
  from every package: the raw image has **0** man files. Prep deletes that file, installs the frame
  (`ubuntu-standard`) + doc packages, then `apt-get install --reinstall` over the 195 already-installed
  packages so their man pages and `/usr/share/doc` land (without the reinstall the corpus would be only
  the man pages the doc packages bring themselves).

## Counts (from `_snapshot.json`)

| metric | value |
|---|---|
| programs_total | 695 |
| programs_added_for_docs | 204 |
| programs_system_internal | 1 |
| with_man | 488 |
| man_files (attached to a program) | 518 |
| with_help_capture | 657 |
| man corpus files in `os/man/` | 2109 |
| `/usr/share/doc` + `/usr/share/help` files in `os/docs/` | 902 |
| info files in `os/info/` | 18 |
| packages installed (`raw/meta/packages.tsv`) | 195 |
| size on disk | 459M |

## Failures and caveats

- The protocol's documentation packages (`man-db`, `manpages`/`man-pages`, `info`, `bash-completion`,
  `groff`) and the frame installed without error; no missing tool (`awk`, `tar`, `stat`, `timeout` all
  present) and no `tar failed` line in `raw/harvest.log`.
- 10 help captures (gnuyes, rgrep, find, ...) hit the 256 KiB `ulimit -f` cap and are truncated; this is
  the harness cap working as designed.
- `programs_added_for_docs` = 204 of 695: `ubuntu-standard` adds few new programs over the base image,
  groff's `gnu*` aliases are the bulk of the doc-tooling additions.
- **Harness bug fixed during this harvest (affects every family whose `/bin/sh` is dash):**
  `in_container.sh` used `while IFS=$'\t' read -r nm path`. `$'\t'` is a bashism; dash reads it as
  `IFS='$\t'`, so program names were split on the letter `t` and the `help/` directories were created
  under wrong names (`gnuprin`, `dh_bash-comple`, ...), leaving only 4 of the family's programs with a
  capture. Changed to `IFS="$(printf '\t')"` (POSIX, works in dash and busybox ash) and the family was
  re-harvested from scratch. Busybox-ash (Alpine) and bash-as-sh (Fedora) containers were unaffected.
- Help probing is the harness default: 10 forms per program (`--help -h -help -? --usage -H help h ? usage`),
  1 s timeout, closed stdin, output capped at 256 KiB by `ulimit -f 512`. Subcommand probing (protocol §4
  step 4) is not implemented in this harness version; captures are one level, 10 forms per program.
- Man pages are attached to programs by basename (`name.*`); pages for libraries/perl modules stay in
  `os/man/` only, which is why `man_files` < the `os/man/` corpus count.
- The Linux frame is the distro's standard/default non-GUI set, not a desktop install (protocol §9).
