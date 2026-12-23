# R-PROG-DATASET-fedora — program-surface baseline snapshot (fedora)

**Snapshot:** `data/programs/fedora-45-arm64-2026-12-23/` (git-ignored) · **Protocol:** `docs/3-implementation/22-program-surface-dataset-protocol.md`
**Harvest:** 2026-12-23T13:11:23Z → 2026-12-23T13:17:48Z UTC, driver `run_family.sh fedora fedora:latest rpm data/programs/fedora-45-arm64-2026-12-23`, organizer `organize.py data/programs/fedora-45-arm64-2026-12-23`
**OS:** Fedora Linux 45 (Container Image) · arch aarch64 (native arm64 container, no emulation)

## Image identity

| | |
|---|---|
| image | `fedora:latest` |
| image id | `sha256:a7d72ba2745b100a3351087472e5ee7b2450af7cf331e7673007e3817612839c` |
| repo digest | `fedora@sha256:a7d72ba2745b100a3351087472e5ee7b2450af7cf331e7673007e3817612839c` |
| image:tag + digest + id + prep commands | `data/programs/fedora-45-arm64-2026-12-23/_image.txt` |

## Harness

```
sh docs/3-implementation/dataset-harness/run_family.sh fedora fedora:latest <owner> data/programs/fedora-45-arm64-2026-12-23
python3 docs/3-implementation/dataset-harness/organize.py data/programs/fedora-45-arm64-2026-12-23
```

`prep-fedora.sh` (sourced by `in_container.sh` inside the container, after the pre-docs census and before
the post-docs census):

```sh
# fedora images set tsflags=nodocs in /etc/dnf/dnf.conf, which strips man pages, info and
# /usr/share/doc from every package. The dataset needs them: clear the flag, install the
# frame (group standard) + doc packages, then reinstall the packages that came with the
# image so their documentation lands too (--skip-unavailable leaves alone the few whose
# exact installed version is no longer in the repositories).
sed -i 's/^tsflags=nodocs/#tsflags=nodocs/' /etc/dnf/dnf.conf
dnf install -y -q man-db man-pages info bash-completion
dnf group install -y -q standard
BASE=$(rpm -qa --qf '%{NAME}\n' | grep -v '^gpg-pubkey$' | sort -u)
[ -n "$BASE" ] && dnf reinstall -y -q --skip-unavailable $BASE
```

- `fedora:latest` (45) sets `tsflags=nodocs` in `/etc/dnf/dnf.conf`, which strips man pages, info and
  `/usr/share/doc` from every package: the raw image has **0** man files and **0** `/usr/share/doc` dirs.
  Prep comments the flag out, installs the frame (`dnf group install standard` — the group exists and
  installed) + doc packages, then runs `dnf reinstall --skip-unavailable` over the 375 installed packages
  (728 packages/files reinstalled) so the image's own packages get their documentation.
  `--skip-unavailable` is required: a plain `dnf reinstall` aborts the whole transaction because a few
  installed versions are no longer in the repositories.

## Counts (from `_snapshot.json`)

| metric | value |
|---|---|
| programs_total | 1437 |
| programs_added_for_docs | 790 |
| programs_system_internal | 15 |
| with_man | 712 |
| man_files (attached to a program) | 814 |
| with_help_capture | 1397 |
| man corpus files in `os/man/` | 3240 |
| `/usr/share/doc` + `/usr/share/help` files in `os/docs/` | 793 |
| info files in `os/info/` | 37 |
| packages installed (`raw/meta/packages.tsv`) | 378 |
| size on disk | 522M |

## Failures and caveats

- The protocol's documentation packages (`man-db`, `manpages`/`man-pages`, `info`, `bash-completion`,
  `groff`) and the frame installed without error; no missing tool (`awk`, `tar`, `stat`, `timeout` all
  present) and no `tar failed` line in `raw/harvest.log`.
- 13 packages could not be reinstalled because their exact installed version is no longer published
  (curl, sudo, glibc, glibc-common, glibc-minimal-langpack, glib2, krb5-libs, libcurl, openldap,
  systemd-standalone-sysusers, tzdata, vim-data, vim-minimal) — their man pages/docs are missing from
  this snapshot (e.g. no `man1/sudo.1.gz`, `man1/curl.1.gz`).
- 20 help captures hit the 256 KiB cap (tree, du, bashbug, ...).
- `dnf group install standard` also pulls a few dev-ish packages (e.g. pkgconf); they are part of the
  distro's own `standard` group, so they are kept as the frame rather than pruned.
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
