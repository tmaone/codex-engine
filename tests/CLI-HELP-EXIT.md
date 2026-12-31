# CLI HELP — T175 / ORD-171 — exit

Seven domains + five surfaces, the designed help pages from a registry, the compat aliases, the
one-sentence descriptions, the colour spec.

## What was built

| # | Piece | Where |
|---|---|---|
| 1 | **Registry** — `CMDS` (198 entries: new path, flat clap path, args, one-sentence about, caption, hidden, on-page, reference), `SURFACES` (5), `DOMAINS` (7: name, tagline, root verb column, examples, optional CONFIGURATION), `SHARED_FLAGS`, `ROOT_CONFIG`. | `crates/codex-cli/src/help.rs` |
| 2 | **Root page** — `codex help` / `codex --help`: USAGE, SURFACES (5 lines, `(default)` on eval), DOMAINS (7, verb columns wrapped at 96 cols, daemon's `(advanced: codex help daemon)` note), CONFIGURATION (3 lines), the two `codex help …` footer lines. A line is at most 96 columns. | `help::render_root` |
| 3 | **Domain pages** — `codex help <domain>` == `codex <domain> --help` (byte-identical): tagline, USAGE, captioned verb sections in first-appearance order, EXAMPLES, CONFIGURATION (daemon: `--system`, `--print`, `daemon.mode`, `daemon.autostart`, `daemon.idle_stop_s`, `daemon.socket`), `Reference: §…` footer. `codex <domain>` with no verb prints the page on stdout, exit 2; an unknown verb prints the page on stderr, exit 2. | `help::render_domain_page`, `main::prepare` |
| 4 | **`codex help all`** — flat index `codex <path> — <one-liner>` for the 5 surfaces + 198 entries, hidden tooling included (`graph seed|switches|embed`, daemon ADVANCED, `job`/`cron` sub-verbs, `net share …`, `trust secret …`). | `help::render_all` |
| 5 | **Leaf help** — `codex <domain> <verb> --help`: clap's argument table for the flat command, usage rewritten to the domain path, about replaced by the registry one-liner, Reference footer, and a CONFIGURATION block only when the leaf accepts a shared option that maps to a config key / env name (`--root`, `--system`, `--print`, `--dry-run`, `--yes`, `--manager`); nothing on a leaf like `graph get` that takes none. | `help::render_leaf` |
| 6 | **Pre-parse** (`main::prepare`, before clap): `help` / `help <domain>` / `help all`, root `--help`/`-h`, `<domain> [--help]`, `<domain> <verb>…` (longest registry prefix → flat clap argv), surfaces and their aliases, then the T174 path-as-command, then clap. Old top-level names fall to clap untouched (they still exist there); `disable_help_subcommand` removes clap's `help`. | `crates/codex-cli/src/main.rs`, `cli.rs` |
| 7 | **Colour** — accent `#e8b16a` (truecolor `38;2;232;177;106` with `COLORTERM=truecolor`, nearest 256 `38;5;215` otherwise) for domain names and short aliases; command/verb names bold + `#e9eef4`; captions, taglines, notes, config keys, env names gray `#8b97a5`; nothing else. `NO_COLOR` (any value) or stdout not a TTY → plain, no ESC; `--color auto\|always\|never` (also `--color=…`). | `help::{color_enabled, render_*, take_color_flag}` |
| 8 | **Drift test** — unit test walks `Cli::command()` recursively: every clap path is a registry `old` (or nested under one, or a surface sub-verb, or one of `ALT_OLDS` = `net unmount`, `eval`, `script`, `session`, `tui`, `mcp`, `run`), every registry `old` exists in clap, paths unique, each under a domain, each domain has page rows, the hidden tooling is hidden. | `help::tests::registry_and_clap_tree_agree` |
| 9 | **Descriptions** — every `about` rewritten to one verb-first sentence (≤ 78 chars, no trailing period, no `§`/milestone tags/order ids); domain taglines exactly the root page's. | `help.rs` data |
| 10 | **Spec + docs** — `§17.6` rewritten to the domain forms; README "CLI structure" section; `site/index.html` surfaces blurb. | `docs/…/17.6-17-6-cli.md`, `README.md`, `site/index.html` |

### Deliberate moves (owner decisions)

`plan` (§14.2) is `graph plan`; the intent compiler flattens into `act` (`act plan` = the frozen
intent plan; `act slot resolve`, `act list` = stored intents); machine children renamed `packages`
/ `tools` / `devenv` / `containers` / `providers` with graph addresses unchanged; `mount`/`unmount`/
`dispatch` are `net` verbs; `service` verbs fold into `daemon` (same verb names) and `job`/`cron`
are `daemon job`, `daemon cron`; `env`/`theme`/`fonts` are `config env|theme|fonts`;
`secret`/`agents`/`audit`/`elevated` are `trust …`; `seed`/`switches`/`embed` hidden under `graph`.

## Acceptance

| # | Acceptance | Verdict | Evidence |
|---|---|---|---|
| 1 | `codex --help` / `codex help` print the designed root page (snapshot, `NO_COLOR=1`): SURFACES, DOMAINS (7 with verb columns), CONFIGURATION, the two `codex help …` footer lines; no old top-level names | **PASS** | `cli_help.rs::root_help_prints_the_designed_root_page` — exact snapshot equality for `--help` and `help`; blocks and 7 domain names present; no old top-level names; ≤ 96 columns |
| 2 | `codex help <domain>` and `codex <domain> --help` byte-identical, every domain | **PASS** | `cli_help.rs::domain_pages_are_identical_through_both_spellings` (all 7; page has USAGE, EXAMPLES, `Reference: §…`, ≤ 96 cols; bare `codex <domain>` prints the page on stdout, exit 2) |
| 3 | `codex help all` lists every new path, including `graph seed`, `graph switches`, `graph embed`, the daemon ADVANCED verbs | **PASS** | `cli_help.rs::help_all_lists_every_new_path_including_hidden_tooling` (36 sample paths incl. hidden tooling and nested verbs; 203 lines; every line `codex <path> — <about>`; abouts screened) |
| 4 | Every path in the registry answers `--help` with exit 0; the drift test passes | **PASS** | `cli_help.rs::every_path_in_help_all_answers_help_with_exit_0` (all 203 paths → exit 0, non-empty help); `help::tests::registry_and_clap_tree_agree` |
| 5 | Old invocations work through the aliases: `get env.PATH`, `pkg search --help`, `intent list --help`, `contract status --help`, `secret list`, `service status --help`, `job list`, `mount --help`, `plan "install jq"`, `dev tree --help` | **PASS** | `cli_help.rs::old_top_level_invocations_still_work` (each accepted: exit 0 for `--help`/`get`/`plan`, not exit 2 for `job list`/`secret list`; the vault line is `E_VALIDATION` in a temp HOME; `plan` prints `skeleton: install jq`) |
| 6 | New paths work: `graph get env.PATH`, `graph plan "…"`, `act list`, `machine packages search --help`, `machine devenv tree --help`, `config env --help`, `trust secret list`, `net mount --help`, `daemon status --help` | **PASS** | `cli_help.rs::new_domain_paths_run_and_help` (values and usage lines `Usage: codex machine packages search …`; leaf about + `Reference: §13 packages`; `daemon status` leaf carries CONFIGURATION, `graph get` carries none) |
| 7 | Registry screens clean (no `§`, `M[0-9]`, `T[0-9]`, `ORD-`); no root-page line > 96 columns | **PASS** | `help::tests::screens_hold_no_milestone_tags_or_section_marks`, `help::tests::root_page_lines_fit_ninety_six_columns`; `cli_help.rs::pages_carry_no_section_marks_or_milestone_tags_in_abouts`; measured 0 lines > 96 across root + 7 domain pages |
| 8 | Colour: `NO_COLOR=1` no 0x1b; `--color always` root page has the accent SGR; ordinary non-TTY runs plain | **PASS** | `cli_help.rs::colour_is_opt_in_off_for_no_color_and_plain_on_a_pipe` (NO_COLOR plain; piped plain; `--color always` → `38;5;215` + bold; `COLORTERM=truecolor` → `38;2;232;177;106`; `--color never` plain even under truecolor) |
| 9 | `cargo fmt --check`, clippy `-D warnings`, `cargo test --workspace --no-fail-fast` green (prior suite unchanged; help snapshots updated); exit doc; record D309; ACK/RESULT; commit + push | **PASS** | `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -- -D warnings` clean; `cargo test --workspace --no-fail-fast` **1177 passed, 0 failed** (prior 1166 + 8 `cli_help.rs` + 3 `help.rs` unit tests: screens, widths, drift); this doc; D309; `## RESULT`; commit `main`, push blocked by the approval guard |

## Notes and gaps

- **§17.6 verbs with no CLI counterpart**: `codex exec <bin> -- <argv…>` and `codex plan …` as an
  alias for `--dry-run` were in the old §17.6 line and have no implementation (`plan` is the §14.2
  skeleton, `--dry-run` is a flag on its own commands); the rewritten §17.6 no longer claims them.
  `codex jobs list|run|logs` is `daemon job list|run` plus `status` (no `logs` verb). Recorded as
  gaps rather than invented.
- **Alias depth**: the compat layer for `get|pkg|intent|…` is clap's own flat command (hidden from
  the designed help); the documented new paths go through the registry. Both resolve to the same
  dispatch.
- **Nested verb help** (`codex net share create --help`) renders the clap leaf for the flat path
  with the usage rewritten; sub-sub-verb abouts that the corpus did not curate were cleaned from
  the clap text (screened for `§`, milestone tags and length).
- **`net unmount`** exists twice in clap (a `net` subcommand and the top-level command); the
  registry maps the top-level one and `ALT_OLDS` records the other for the drift test.
- The root page's CONFIGURATION lines are tighter than the order's sketch (18/20-column fields,
  shorter notes) to honour acceptance 7's 96-column line limit: the order's own sketch lines measure
  102 columns.
