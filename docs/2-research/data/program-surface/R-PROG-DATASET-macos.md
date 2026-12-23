# R-PROG-DATASET-macos — program-surface baseline snapshot (macOS)

**Snapshot:** `data/programs/macos-27.3-arm64-2026-12-23/` (git-ignored) · **Protocol:** `docs/3-implementation/22-program-surface-dataset-protocol.md`
**Harvest:** 2026-12-23T13:10:16Z → 2026-12-23T13:26:50Z UTC on the host, driver
`python3 docs/3-implementation/dataset-harness/harvest_macos.py data/programs/macos-27.3-arm64-2026-12-23 --resume`,
organizer `python3 docs/3-implementation/dataset-harness/organize.py data/programs/macos-27.3-arm64-2026-12-23`
**OS:** macOS 27.3.1 (build 26C91) · Darwin 27.3.0 arm64 · native host, no container, no emulation
**Companion notes:** `data/programs/macos-27.3-arm64-2026-12-23/_notes.md` (same content, next to the data)

## Host identity

| | |
|---|---|
| `sw_vers` | ProductName macOS · ProductVersion 27.3.1 · BuildVersion 26C91 |
| `uname -a` | `Darwin <host> 27.3.0 Darwin Kernel Version 27.3.0 … RELEASE_ARM64_T8103 arm64` |
| identity files | `raw/meta/os-release` (synthetic: `ID=macos`, `VERSION_ID=27.3.1`, `BUILD_ID=26C91`), `osver.txt`, `sw_vers.txt`, `uname`, `pkgmgr` |
| package manager | none — Apple platform image (sealed system volume); `pkgmgr` records `sw_vers`, `xcode-select -p`, `codesign --version`, CLT/Xcode presence |
| CLT / Xcode present | yes, both — all their programs excluded as dev |

## Harness

```
python3 docs/3-implementation/dataset-harness/harvest_macos.py data/programs/macos-27.3-arm64-2026-12-23 --resume
python3 docs/3-implementation/dataset-harness/organize.py data/programs/macos-27.3-arm64-2026-12-23
```

`harvest_macos.py` is the macOS counterpart of `in_container.sh` and writes the **same raw layout**
(`meta/`, `programs_before.tsv`, `programs_after.tsv`, `owners.tsv`, `tar/`, `help/<name>/<i>.{out,err,rc}`)
so `organize.py` consumes it unchanged, plus `meta/mac_meta.json` (per-program codesign/signature record,
`in_path`, `class`, dev tags, help summary, inode aliases, exclusions). Flags: `--resume`, `--workers N`,
`--no-sandbox`, `--timeout S`, `--only a,b`, `--limit N`, `--skip-help`.

Help sweep: 1,459 programs × 10 forms with 4 worker threads, **434.6 s** first pass (7 min 15 s), 10.9 s
resumed retry for 2 programs, **445.5 s** total. Protocol §7 modelled 8–13 h for macOS; measured is ~7 min.

## Counts (from `_snapshot.json` and `raw/meta/mac_meta.json`)

| metric | value |
|---|---|
| census rows (`/bin /sbin /usr/bin /usr/sbin /usr/libexec /System/Cryptexes/App/usr/bin`) | 1,665 |
| programs_total (dev excluded) | **1,570 rows / 1,566 unique names** |
| excluded as dev | **95** (`/usr/bin` xcode_select shims) |
| denied names (never invoked) | **107** |
| programs probed (10 forms each) | **1,459** (14,590 probes) |
| with_help_capture | **1,459** (93.2 % of 1,566) |
| programs with any output on stdout or stderr | 1,110 (76.1 %) · stdout only: 416 · nothing: 349 |
| help text captured (after 256 KiB/stream cap) | 19.6 MB |
| with_man / man_files attached to a program | **1,280** (81.7 %) / 1,324 |
| man corpus files in `os/man/` | 3,012 (all of `/usr/share/man`, uncompressed) |
| completions attached | 199 programs (zsh `_functions`, 966 `_*` files) |
| `os/docs` (`/usr/share/doc`: bash, cups, postfix) | 283 files |
| `os/man-index/whatis` | 2,602 entries |
| programs_added_for_docs | 0 (nothing installed: before == after) |
| programs_system_internal (`/usr/libexec`) | 398 |
| in_path: false | 395 |
| size on disk | 433 MB (`raw` 239, `programs` 142, `os` 51) |

Reconciliation with the pilot census: the pilot's 1,266 programs are the four `$PATH` dirs
(`/bin` 37 + `/sbin` 72 + `/usr/bin` 935 + `/usr/sbin` 227 entries); minus the 95 dev shims = 1,171, plus
`/usr/libexec` 398 and the one cryptex program = **1,570**. Census skips: 41 non-regular entries
(`.mlmodelc`/`.momd` bundles), 2 non-executable files (`/usr/sbin/envvars`, `/usr/sbin/envvars-std`),
1 stat EPERM (`/usr/sbin/weakpass_edit`, symlink into root-only `authserver/tools/`).

## Scope and dev exclusion

- Walked: `/bin`, `/sbin`, `/usr/bin`, `/usr/sbin`, `/usr/libexec`, `/System/Cryptexes/App/usr/bin`.
  Never walked: `/Applications`, `/System/Applications` (GUI bundles), `/opt/homebrew`, `/usr/local`
  (user-installed) — the Homebrew tree on this host is large and entirely out of scope.
- `/usr/libexec` programs are `class: system-internal`; `/System/Cryptexes/App/usr/bin/safaridriver` is
  `in_path: false` (its name also exists in `/usr/bin`, so the two paths share one record).
- **Dev = the 95 xcode_select shims in `/usr/bin`**: 78 `com.apple.dt.xcode_select.tool-shim-public`
  (clang, git, make, python3, ld, lldb, pip3 …), 16 `…xtool-shim-public` (actool, ibtool, genstrings …),
  1 `…libdevtool-shim-public` (devicectl). Recorded in `raw/meta/excluded_dev.tsv` and
  `mac_meta.json.excluded_dev`.
- **Protocol finding:** the real-path rule (`realpath` under `/Library/Developer/CommandLineTools` or
  `/Applications/Xcode.app`) matches **zero** files on this host — the shims are *hardlinks* to the stub
  image inside `/usr/bin`, so `realpath('/usr/bin/clang') == '/usr/bin/clang'`. Classification therefore
  had to use the codesign identifier. Any future macOS census needs the same rule.

## Probe contract (R-PROG-10)

- absolute path, no shell, `argv[0]` = basename, one form per exec; forms (`meta/forms.txt`):
  `--help -h -help -? --usage -H help h ? usage`.
- 1.0 s wall-clock cap with process-group kill (`setsid` + `killpg(SIGKILL)`), `rc 124` on timeout;
  stdin `/dev/null`; fresh scratch cwd per probe, removed afterwards.
- env allow-list exactly `PATH=/usr/bin:/bin:/usr/sbin:/sbin`, `LC_ALL=en_US.UTF-8`, `LANG=en_US.UTF-8`,
  `MANPAGER=cat`, `TMPDIR=<scratch>` — **no `HOME`**, no `PAGER`/`LESSOPEN`/`DYLD_*`/`BASH_ENV`.
- 256 KiB cap per stream (`RLIMIT_FSIZE` + truncate); `RLIMIT_CORE 0`.
- seatbelt wrapper `sandbox-exec -p '(version 1)(allow default)(deny file-write*)(deny network*)
  (allow file-write* (subpath "<scratch>"))'` — best-effort defence in depth (2-R24), never the boundary;
  `--no-sandbox` turns it off. Recorded per probe run in `mac_meta.json.harvest.sandbox`.
- resumable: per-program `.done` marker, `--resume` skips finished dirs (`run_history.jsonl` logs each run).

## Deny list (never invoked)

Exact names: `rm dd mkfs shutdown reboot kill killall su sudo launchctl diskutil hdiutil nvram pmset
softwareupdate tmutil fdesetup security csrutil spctl sysadminctl mount umount chmod chown chpasswd
passwd dscl dscacheutil kvno login logout mv rmdir truncate unlink halt systemsetup asr bless fdisk fsck
ifconfig install ipconfig kextload kmutil ndp networksetup pfctl pkill purge route scutil sysctl zic
chflags chgrp defaults arp at batch crontab` — the task/2-R24 list unioned with the measured R-PROG-10
P9 name classes (2-R24 S4 asks for ≥ 88 names; the class list supplies them).
Patterns: `newfs* mkfs* fsck* reset-ssh-* *obliterat* *sysdiagnose* diskimages* corestoragehelper*`.
libexec/daemon extras: `rootless-init security-checksystem mount_url smb-migrate-preferences
smb-sync-preferences tftpd sshd-keygen-wrapper sshd-session sshd-auth ssh-keysign ssh-pkcs11-helper
ssh-sk-helper pboard getty java_home mdmclient installer-core pcapd watchdogd DumpPanic spindump_agent
ReportMemoryException security_authtrampoline`.
**Resolved on this surface: 107 names** (full list `raw/meta/denylist.txt`), 6.8 % of 1,566.
Those 107 are **not** part of the main sweep's help capture, but they are no longer undocumented by
construction: they are probed separately inside a read-only seatbelt sandbox (10 forms, ids
`help/{11..20}`, no writable path, no socket) — counts, per-program results and the documentation
audit of the denied and SIGKILLed programs are in `R-PROG-SANDBOX-macos.md`, driver
`docs/3-implementation/dataset-harness/denied_probe_macos.py`. `programs/<name>/help_denied.json` +
`meta.json.help_denied` hold the result (~30 s for all 107; re-run it after any `organize.py` run,
which rebuilds `meta.json` without the `help_denied` key).

## Locale

`en_US.UTF-8` (installed; `LANG` + `LC_ALL`), C fallback unused. Man pages stored as shipped
(English/C, **uncompressed** — macOS does not gzip `/usr/share/man`).

## Documentation corpora

- `/usr/share/man` — 3,012 pages in `man1 man4 man5 man6 man7 man8 man9 mann`; 2,985 regular + 27 relative
  symlinks; 163 of the pages exist only as hardlinks (`alias.1` → `builtins.1`) or symlinks
  (`lastlog.5` → `utmp.5`). Tar dereferences both → 3,012 files, 1,280 programs get their page (0 gap
  against the on-disk pages for every program name).
- `/usr/share/zsh` — 1,310 files; completions `5.9/functions/_*` (966). `/usr/share/zsh/site-functions` empty.
- `/usr/share/doc` — 283 files in `bash`, `cups`, `postfix` only.
- Absent on this host: `/usr/share/info`, bash-completion, fish, `/usr/share/help`.
- `whatis`: macOS ships no prebuilt whatis database; `man -k .` scans `/usr/share/man` (~6 s).
  `MANPATH=/usr/share/man` → 2,602 entries (`meta/whatis_lookup.txt`, `os/man-index/whatis`). The default
  manpath (even with `HOME` unset) also includes the Xcode/CLT SDK dirs and `/usr/local/share/man` →
  11,057 entries of mixed provenance, kept for reference as `meta/whatis_lookup_default_manpath.txt`.

## Failures and caveats

- **302 programs are SIGKILLed at exec (`rc 137`, "Killed: 9")** — 264 of 362 probed `/usr/libexec`
  daemons, 29 `/usr/sbin`, 7 `/usr/bin`, 2 `/sbin`; 3,020 of 14,590 probes. launchd/XPC services that will not run
  outside their job context; reproduced without seatbelt, so it is the OS, not the harness. Consequence:
  only 67 of 362 libexec programs yield any help text.
- **Usage goes to stderr** for BSD tools — 416 programs wrote stdout, 1,110 wrote something on either
  stream, 349 nothing. A stdout-only classifier would score 1,043 programs as empty.
- **Timeouts:** 313 probes hit the cap across 54 programs; 17 time out on all 10 forms
  (`applessdstatistics`, `bubbled`, `corecaptured`, `datastored`, `microstackshot`, `misagent`,
  `networkserviceproxy`, `osaapplet`, `remotesoftwareupdated`, `rtcreportingd`, `setregion`,
  `signpost_reporter`, `spotlightknowledged.graph`, `taskgated`, `testmanagerd`, `tzd`, `wait4path`).
- **44 streams truncated** at 256 KiB (`codecctl` 7–10, `instmodsh`, `instmodsh5.34`, `yes`, `ioreg`).
- `postsuper` (setuid postfix helper) makes `killpg` return EPERM on timeout; harness records the
  timeout and continues.
- **Hardlinks everywhere**: 123 inode-alias groups (`/bin/{rm,unlink}`, `/bin/{ln,link}`,
  `/bin/{csh,tcsh}`, `/usr/bin/{apropos,man,manpath,whatis}`, `/usr/bin/{atq,atrm,batch}`, `aa`/`yaa`,
  the 78-name clang shim, …) and 94 symlinks (`auval`→`auvaltool`, `ex`→`vim`, the `cv*` tools that
  point into `/System/Library/Filesystems/acfs.fs/...`). All names kept as rows; aliases in `mac_meta.json.inode_aliases`.
  4 names live in two dirs (`appleh13camerad`, `appleh16camerad`, `snmpd` in `/usr/sbin` + `/usr/libexec`;
  `safaridriver` in `/usr/bin` + cryptex) — the `/usr/bin` / `/usr/sbin` path is probed.
- **owners.tsv**: `codesign -dv` identifier (`com.apple.ls`, `com.apple.perl`, …) for 1,265 signed
  programs; `unsigned` for 301 shell/perl scripts with no code signature. All signed programs are Apple
  platform-signed: `Platform identifier=27`, `TeamIdentifier=not set`, **no `Authority=` lines anywhere**
  on this host. No `clt` or `homebrew` owners exist because those programs are out of scope.
- `/usr/bin/ls`, `/bin/ls` present (no busybox-style multicall binary on macOS; the multicall-ish case is
  the single 78-hardlink xcode_select shim, excluded as dev).
- Man pages for libraries/Tcl (`*.3`, `*.n`, `*.ntcl`) stay in `os/man/` only; `man_files` < corpus.
- Subcommand probing (protocol §4 step 4) is not implemented in this harness version: 10 forms, depth 1.
  Helper text is stored raw per program (`programs/<name>/help/<i>.{out,err,rc}`), `rc` file format
  `<rc> <form>`; `124` = timeout, `137` = SIGKILL at exec.

## Harness changes made during this harvest

- **New:** `docs/3-implementation/dataset-harness/harvest_macos.py` (macOS host driver, resumable).
- **`organize.py`** (shared, backward compatible, needed for macOS):
  1. zsh completions: also globs `usr/share/zsh/*/functions` (macOS/Homebrew keep a versioned dir; the
     old fixed path matched nothing → 0 completions).
  2. man index: accepts `.n` / `.ntcl` sections (macOS Tcl) and keys pages by the full dotted basename
     (`binhex.pl.1`, `colorsync.displayservices.8`) with a short-name fallback; the old
     `base.split('.')[0]` + `^…\.[0-9]` regex dropped 163 + 71 pages (0 gap now).
  Neither affects the Linux families (no `.n`/`.ntcl` pages, no versioned zsh dir).
- Corpus tars are written by `harvest_macos.py` in Python (not `/usr/bin/tar`) so hardlinked and symlinked
  alias pages become regular members — `organize.py` extracts only regular members.
