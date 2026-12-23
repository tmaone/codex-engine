# Pilot — macOS 27.3.1 (arm64) program-surface census

**Date** 2026-12-22. **Host** M1, macOS 27.3.1. **Method** `PROG-pilot-macos27-census.py` (read-only;
`--help`/`-h` run on a 120-name random sample of `/usr/bin` with a 2 s timeout, stdin closed,
`LC_ALL=C`, 24 dangerous names excluded). Raw: `PROG-pilot-macos27-census.json`.

| Measurement | Value |
|---|---|
| `/bin` executables | 37 |
| `/usr/bin` executables | **935** |
| `/sbin` executables | 72 |
| `/usr/sbin` executables | 221 |
| unique basenames across the four | **1,265** |
| man pages under `/usr/share/man` (files) | 2,985 (only **4** are `.gz` — macOS 27 ships them **uncompressed**) |
| unique man-page names | 2,875 (man1 1,180; man8 853; mann 659 (Tcl); man5 197; man7 46; man4 49; man9 27; man6 1) |
| binaries with a man page by basename | **957 / 1,265 = 75.7 %** |
| `man -k .` (apropos) entries | 16,108 |
| `--help` or `-h` gives >80 chars | **99 / 120 = 82.5 %** |
| of those, text contains "usage" | 98 / 120 |
| median help length | 406 chars |
| no help in the sample (21) | `pcap-config keychain-access wait bg printf lesskey crc32 demandoc rs dyld_info pathchk ul uptime iconutil par5.34.pl readlink zcmp power_report.sh unvis wc which` |

Tooling present: `/usr/bin/mandoc` (renders `-T tree` AST: title/name/sec/vol/os/date), `/usr/bin/man`
(renders with overstrike — needs `col -b` or `mandoc -T utf8`), `man -w` resolves, apropos database
present. `/usr/bin/ls` does not exist on this host (`/bin/ls` does): the standard-directory
assumption must be "a set of candidate dirs, resolved per host", not a fixed list. `pkgutil
--file-info /usr/bin/ls` returned only volume/path (no receipt) — attribution needs the receipts
database, not the per-file query alone.

**What it says about scale.** A macOS host carries ~1.3k candidate programs in the four standard
directories; ~76 % have a man page and ~82 % answer `--help`. At the P7 decode rate (0.8B, Metal,
19–36 ms/token) a help text of 406 chars ≈ 110 tokens costs ~2–4 s to read, so a full-surface
extraction is a few hours of one-off background work — the per-host one-off budget the directive
allows. Linux counts must come from container harvests (P4 already ran Ubuntu 26.04, Ubuntu 24.04
and Alpine 3.24 guests on this host).

## Pilot 2 — the help-form space (same 120-name sample; `PROG-pilot-macos27-helpforms.json`)

Ten candidate help invocations were probed per program (`--help`, `-h`, `-help`, `-?`, `--usage`,
`-H`, `help`, `h`, `?`, `usage`), 1.5 s timeout, `LC_ALL=C`, stdin closed. "Yields help" for a
flag = text > 80 chars with a usage/option vocabulary or exit 0; for a positional form, exit 0 and
> 80 chars (otherwise a usage **error** on stderr is a false positive).

| Form | Programs yielding help (n = 120) |
|---|---|
| `--help` | 88 |
| `-h` | 81 |
| `-help` | 84 |
| `-?` | 84 |
| `--usage` | 82 |
| `-H` | 74 |
| `help` (positional) | 11 |
| `h` | 11 |
| `?` | 7 |
| `usage` | 8 |
| **union of all forms** | **95** (79.2 %) |
| `--help` ∪ `-h` only | 93 |

Two programs in the sample (`erb`, `iconutil`) answer an extended form and not `--help`/`-h`. The
25 programs with no help form in the sample are the BSD-style classics (`wc`, `printf`, `which`,
`readlink`, `uptime`, `pathchk`, `unvis`, `demandoc`, `crc32`, …) that document themselves only in
man pages — the man-only class the directive names. Positional probes also produce usage *errors*
(rc ≠ 0) in ~35 % of programs, so the detection rule must be exit-status-aware.

## Pilot 3 — the other documentation the host carries

| Location | Files on this host |
|---|---|
| `/usr/share/man` (man1 1,165; man8 847; mann 659; all sections 2,985) | man pages, uncompressed |
| `/usr/share/doc` | 283 |
| `/usr/share/zsh` (completion functions) | 1,293 |
| `/usr/share/info`, `/usr/share/help`, `/usr/share/bash-completion` | absent on macOS 27 |
| `/usr/bin/perldoc`, `/usr/bin/ri` | present (language-tool docs) |
| `/opt/homebrew/bin` (user-installed surface) | **886** |
| `/usr/local/bin` | 3 |

So the surface on this host is the 1,265 system names **plus** 886 Homebrew names; the
documentation corpus is man pages + `/usr/share/doc` + zsh completions + package metadata, with no
info tree. Linux guests carry the other forms (`/usr/share/info`, `bash-completion`, compressed
man, `man-db`) and are harvested in the containers.
