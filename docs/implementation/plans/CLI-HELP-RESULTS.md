# T175 — The CLI domains and the help: sign-off (2026-12-31)

**Status:** closed · **Order:** ORD-171 (T175) · **Tests:** 1177 passing · **Exit:**
`tests/CLI-HELP-EXIT.md` · **Decisions:** D0309 · commit `10af75a`

## What landed
- `crates/codex-cli/src/help.rs` (2812 lines): the registry — 198 commands (new path, flat clap
  path, args, one-sentence about, caption, hidden, on-page, reference), 5 surfaces, 7 domains
  (`graph act machine config net daemon trust`) with taglines and root verb columns.
- Four page kinds: root page (`codex help` / `codex --help` — USAGE, SURFACES, DOMAINS with verb
  columns wrapped at 96 cols, CONFIGURATION, the two footer pointers); domain pages (`codex help
  <domain>` == `codex <domain> --help`, byte-identical, captioned verb sections + EXAMPLES +
  CONFIGURATION); `codex help all` (flat 203-line index, hidden tooling included); leaf help
  (clap argument table with the usage rewritten to the domain path, registry one-liner, Reference
  footer).
- `main::prepare` resolves the new paths before clap; old top-level names stay clap commands and
  stay callable; `disable_help_subcommand`; aliases `i e s j m` kept visible.
- Colour: accent `#e8b16a` (truecolor or nearest 256), bold command names, gray captions; `NO_COLOR`
  and non-TTY plain; `--color auto|always|never`.
- Descriptions: every `about` rewritten verb-first, ≤ 78 chars, no milestone tags; domain taglines
  identical on the root page.
- Drift test walks `Cli::command()` recursively: every clap path must be a registry `old` (or a
  documented exception `ALT_OLDS`).
- Spec §17.6 rewritten to the domain forms; README "CLI structure"; `site/index.html` surfaces blurb.

## Verification
fmt clean, clippy `-D warnings` clean, **1177 passed / 0 failed** (1166 + 8 `cli_help.rs` + unit
tests in `help.rs`); exit doc rows 1–10 PASS. The dev session ended at its iteration budget while
the final suite ran; the researcher ran the suite (1177/0), pushed `10af75a` and closed it.
Four failures were found and fixed inside the session (net unmount mapping, drift ALT_OLDS, two
alias assertions against the designed root page).

## Gaps recorded (in the exit doc)
- §17.6 `codex exec <bin> -- <argv…>` and `plan` as a `--dry-run` alias have no CLI counterpart;
- `jobs logs` does not exist (`daemon job status` is the path).

## Carried
- (done 2026-12-31, brand pass) the CLI help accent moved from amber `#e8b16a` to the brand
  lavender `#b3a6ff` (truecolor `38;2;179;166;255`, 256 fallback `147`) — `help.rs` + `cli_help.rs`.

## Next
ORD-172 (T176): the daemon domain — unit naming, the simple four, `--system` with the installing
user, `daemon.mode`.
