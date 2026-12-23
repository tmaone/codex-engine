# R-PROG-DATASET-debian — program-surface baseline snapshot (debian)

**Snapshot:** `data/programs/debian-13-arm64-2026-12-23/` (git-ignored) · **Protocol:** `docs/3-implementation/22-program-surface-dataset-protocol.md`
**Harvest:** 2026-12-23T13:14:30Z → 2026-12-23T13:20:48Z UTC, driver `run_family.sh debian debian:latest dpkg data/programs/debian-13-arm64-2026-12-23`, organizer `organize.py data/programs/debian-13-arm64-2026-12-23`
**OS:** Debian GNU/Linux 13 (trixie) · arch aarch64 (native arm64 container, no emulation)

## Image identity

| | |
|---|---|
| image | `debian:latest` |
| image id | `sha256:db311a288aef4e4e0a3c2c1de9a948150774c7a16ac449fc117c899faff8902c` |
| repo digest | `debian@sha256:db311a288aef4e4e0a3c2c1de9a948150774c7a16ac449fc117c899faff8902c` |
| image:tag + digest + id + prep commands | `data/programs/debian-13-arm64-2026-12-23/_image.txt` |

## Harness

```
sh docs/3-implementation/dataset-harness/run_family.sh debian debian:latest <owner> data/programs/debian-13-arm64-2026-12-23
python3 docs/3-implementation/dataset-harness/organize.py data/programs/debian-13-arm64-2026-12-23
```

`prep-debian.sh` (sourced by `in_container.sh` inside the container, after the pre-docs census and before
the post-docs census):

```sh
export DEBIAN_FRONTEND=noninteractive
apt-get update -qq
apt-get install -y -qq --no-install-recommends man-db manpages info bash-completion groff
apt-get install -y -qq --no-install-recommends tasksel >/dev/null 2>&1 || true
tasksel --task-packages standard 2>/dev/null | xargs -r apt-get install -y -qq --no-install-recommends || true
```

- `debian:latest` (13, trixie) carries no `dpkg` `path-exclude` file (the protocol's "fix dpkg
  path-exclude" is a no-op here): the raw image already has 828 man files.
- The frame is Debian's `standard` task, installed with `tasksel --task-packages standard | xargs apt-get
  install`. `tasksel --task-packages standard` works non-interactively in the container (no tty needed);
  it resolved to the standard task's package list and 176 packages configured successfully
  (cron, logrotate, wget, procps, ... all present in `raw/harvest.log`).

## Counts (from `_snapshot.json`)

| metric | value |
|---|---|
| programs_total | 733 |
| programs_added_for_docs | 398 |
| programs_system_internal | 1 |
| with_man | 604 |
| man_files (attached to a program) | 644 |
| with_help_capture | 692 |
| man corpus files in `os/man/` | 2517 |
| `/usr/share/doc` + `/usr/share/help` files in `os/docs/` | 1461 |
| info files in `os/info/` | 17 |
| packages installed (`raw/meta/packages.tsv`) | 257 |
| size on disk | 590M |

## Failures and caveats

- The protocol's documentation packages (`man-db`, `manpages`/`man-pages`, `info`, `bash-completion`,
  `groff`) and the frame installed without error; no missing tool (`awk`, `tar`, `stat`, `timeout` all
  present) and no `tar failed` line in `raw/harvest.log`.
- 17 help captures hit the 256 KiB cap (perl's instmodsh, ...).
- `tasksel ... || true` in the prep script hides a tasksel failure by design; the harvest log was checked
  and the task installed cleanly.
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
