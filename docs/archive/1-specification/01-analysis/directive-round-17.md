# Round 17 — the program surface (directive, v3.1)

**Date:** 2026-12-22 · **Source:** owner directive.

The specification now assumes, and accounts for, the host's **program surface**: every program
the host exposes (system-OS components, system-OS user-facing tools, user-installed programs),
where it comes from (origin, version, date), what documentation it carries — **all** help forms
(`--help`, `-h`, `-help`, `-?`, `--usage`, `-H`, `help`, `h`, `?`, `usage`, `help <subcommand>`,
`--manual`) and **all** other documentation (man pages, info, `/usr/share/doc`, `/usr/share/help`,
completions, package metadata, `whatis`/`apropos`, language-tool docs) — what it does, how it is
used, and what its arguments are (arity and kind). A local LLM extracts the prose fields from the
documentation, deterministically validated; the harvest is a one-off, resumable background job per
host; per-OS datasets (macOS arm64; Debian/Ubuntu; Fedora/RHEL; Arch or Alpine) are the baseline
that measures which local model (0.8B/2B/4B) is adequate.

Landed in spec v3.1 as **§32** and **Annex P**; ids D147–D152, R253–R263, NFR74–NFR78.
Research roadmap: `docs/3-implementation/21-codex-engine-program-surface-research.md`; reports
`docs/2-research/2-R15`…`2-R24`; pilot `docs/2-research/data/program-surface/PROG-pilot-macos27.md`.

## What the pilot already measured (macOS 27.3.1, arm64)

- Surface: `/bin` 37, `/usr/bin` 935, `/sbin` 72, `/usr/sbin` 221 (1,265 unique), plus 886
  Homebrew programs; `/usr/bin/ls` absent while `/bin/ls` exists — standard dirs are a default set
  resolved per host.
- Man pages: 2,985 files, **uncompressed** on macOS 27 (only 4 `.gz`), 957/1,265 programs have one
  (75.7 %); `man -k .` 16,108 entries; `mandoc -T tree` yields an AST.
- Help forms: `--help` 88/120, `-h` 81, `-help` 84, `-?` 84, `--usage` 82, `-H` 74, positional
  `help` 11, `h` 11, `?` 7, `usage` 8; **union 95/120** vs `--help ∪ -h` 93; 25/120 have no help
  form (BSD classics: man-only).
- Other documentation: `/usr/share/doc` 283 files, `/usr/share/zsh` 1,293 completion files, no
  info tree on macOS.
