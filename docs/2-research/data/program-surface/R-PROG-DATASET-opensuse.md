# R-PROG-DATASET-opensuse — program-surface baseline snapshot (openSUSE Tumbleweed)

**Snapshot:** `data/programs/opensuse-tumbleweed-arm64-2026-12-23/` (git-ignored) · **Protocol:** `docs/3-implementation/22-program-surface-dataset-protocol.md`
**Harvest:** 2026-12-23T13:21:12Z → 2026-12-23T13:26:30Z UTC (driver wall-clock 5m29s), driver `run_family.sh opensuse opensuse/tumbleweed:latest rpm data/programs/opensuse-tumbleweed-arm64-2026-12-23`, organizer `organize.py data/programs/opensuse-tumbleweed-arm64-2026-12-23`
**OS:** openSUSE Tumbleweed 20261221 · arch aarch64 (native arm64 container, no emulation)

## Image identity

| | |
|---|---|
| image | `opensuse/tumbleweed:latest` |
| image id | `sha256:9cdb4eee08cefedac105795d49f7f274fe75cb93b67fa95652571640469ed283` |
| repo digest | `opensuse/tumbleweed@sha256:9cdb4eee08cefedac105795d49f7f274fe75cb93b67fa95652571640469ed283` |
| image:tag + digest + id + prep commands | `data/programs/opensuse-tumbleweed-arm64-2026-12-23/_image.txt` |

## Harness

```
sh docs/3-implementation/dataset-harness/run_family.sh opensuse opensuse/tumbleweed:latest rpm data/programs/opensuse-tumbleweed-arm64-2026-12-23
python3 docs/3-implementation/dataset-harness/organize.py data/programs/opensuse-tumbleweed-arm64-2026-12-23
```

`prep-opensuse.sh` (sourced by `in_container.sh` inside the container, after the pre-docs census and before
the post-docs census):

```sh
mkdir -p /etc/zypp/zypp.conf.d
printf '[main]\nrpm.install.excludedocs = no\n' > /etc/zypp/zypp.conf.d/99-docs.conf
zypper -n --gpg-auto-import-keys refresh
zypper -n install -y gawk
zypper -n install -y man man-pages bash-completion info
zypper -n install -y -t pattern base enhanced_base >/dev/null 2>&1 || true
PKGS=$(for p in $(rpm -qa --qf '%{NAME}\n'); do rpm -ql "$p" 2>/dev/null | grep -qE '^/usr/share/(man|doc|info|licenses|help)/' && echo "$p"; done)
[ -n "$PKGS" ] && zypper -n install -y -f --no-recommends $PKGS >/dev/null 2>&1
```

- The Tumbleweed image ships `/usr/etc/zypp/zypp.conf.d/50-excludedocs.conf` (`rpm.install.excludedocs = yes`):
  the raw image has **0** man files even after `man-pages` is installed (only empty `/usr/share/man/man*`
  directories; `rpm -ql` lists 3174 files, none on disk). Prep writes `/etc/zypp/zypp.conf.d/99-docs.conf`
  with `[main]` + `rpm.install.excludedocs = no` (without the `[main]` header the drop-in is ignored), then
  `zypper install -f` over the ~102 already-installed packages that own `/usr/share/{man,doc,info,licenses,help}`
  paths so their documentation lands.
- `gawk` is installed because the base image has **no `awk`** (and no `find`/`xargs`); the harness' dedupe
  step (`in_container.sh`, names_firstpath) fails with `awk: command not found` and captures **0** help
  programs without it. gawk is therefore counted in `programs_added_for_docs` (it is harness tooling, not
  documentation, but it is also part of a full openSUSE base install).
- Frame: `zypper -y -t pattern base enhanced_base` → `patterns-base-base` + `patterns-base-enhanced_base`
  20241218-37.1 installed (protocol §11 frame), alongside the doc packages.

## Counts (from `_snapshot.json`)

| metric | value |
|---|---|
| programs_total | 829 |
| programs_added_for_docs | 235 |
| programs_system_internal | 16 |
| with_man | 392 |
| man_files (attached to a program) | 436 |
| with_help_capture | 798 |
| man corpus files in `os/man/` | 3145 (C-locale 2908, localised 237) |
| `/usr/share/doc` files in `os/docs/` | 312 |
| info files in `os/info/` | 22 |
| packages installed (`raw/meta/packages.tsv`) | 191 |
| size on disk | 250M |
| help capture files (`raw/help/`) | 23940 (outputs ≥256 KiB cap: 24) |

## Failures and caveats

- **First run failed** (same-day re-harvest, snapshot recreated): `awk: command not found` →
  `names_firstpath.tsv` empty → 0 help captures. Fixed by installing `gawk` in `prep-opensuse.sh`.
- **Second run had 0 man files** for the reason above (`excludedocs` drop-in): prep fixed, snapshot
  recreated; final snapshot is the third run.
- `programs_added_for_docs` = 235 of 829 is large because the doc packages pull `groff`/`perl-base`/
  `man`/`info` and the `base`+`enhanced_base` patterns add ~100 programs plus tools the image lacked.
- openSUSE keeps package docs in `/usr/share/doc/packages/<pkg>` (not `/usr/share/doc/<pkg>`), so
  `organize.py` attaches **no** per-program `docs/` dir (`doc_dir: null` for all 829); the whole tree is in
  `os/docs/doc/packages/` (312 files). Licence files live under `/usr/share/licenses/` (not tared by the
  harness).
- 24 help outputs hit the 256 KiB `ulimit -f` cap and are truncated (harness cap working as designed).
- Help probing is the harness default: 10 forms per program, 1 s timeout, closed stdin; subcommand probing
  (protocol §4 step 4) is not implemented in this harness version.
- `os/completions/` is empty: `organize.py` attaches completions to programs (136 programs) but does not
  copy unattached completion files to `os/`; localised man pages are stored although protocol §11 says
  record-count-only.
- Man pages are attached to programs by basename; pages for libraries/perl modules stay in `os/man/` only.
- The Linux frame is the base image + `base`/`enhanced_base` patterns, not a desktop install (protocol §9).
