---
id: "D309"
type: "dec"
title: "T175 (ORD-171) CLI domains and help — seven domains (graph act machine config net daemon trust) + five surfaces, a static registry with the designed root/domain/all/leaf pages, old top-level names as undocumented clap aliases, one-sentence descriptions screened for §/milestone tags/trailing periods, 96-column line screen, accent+bold+gray colour with NO_COLOR/--color"
status: "agreed"
defined_in: "17.6 CLI"
reason: "ORD-171 (T175) delivered; tests/CLI-HELP-EXIT.md"
refs: ["17.6", "17.7", "21"]
---

ORD-171 delivered; `tests/CLI-HELP-EXIT.md`.

- Registry `crates/codex-cli/src/help.rs`: `CMDS` (198 entries: path, flat clap old path, args,
  one-sentence about, caption, hidden, on-page, reference), `SURFACES` (5), `DOMAINS` (7),
  `SHARED_FLAGS`, `ROOT_CONFIG`; renderers for the root page, domain pages (`help x` == `x
  --help`), `help all` (203 lines, hidden tooling included) and leaf help (clap table, rewritten
  usage, registry about, Reference footer, CONFIGURATION only for mapped shared options).
- `main::prepare` resolves the help pages, domain/surface paths (longest registry prefix → flat
  clap argv), T174 path-as-command before clap; old names stay clap commands (hidden from help);
  `disable_help_subcommand`.
- Colour `#e8b16a` accent (truecolor / 256), bold+`#e9eef4` command names, gray captions/taglines/
  notes/config keys/env names; NO_COLOR or non-TTY plain, `--color auto|always|never`.
- Drift test: registry ↔ clap tree; every registry path answers `--help` exit 0.
- Screen: no §/M#/T#/ORD- in abouts, no trailing period, no line > 96 columns (the order's own
  CONFIGURATION sketch lines were 102 columns; tightened).
- Gaps recorded: §17.6 `codex exec` and `plan`-as-`--dry-run` have no CLI counterpart; `jobs logs`
  absent (`daemon job status`).
- Spec §17.6 rewritten to the domain forms; README "CLI structure"; site surfaces blurb.
