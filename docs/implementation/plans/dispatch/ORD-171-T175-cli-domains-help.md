# ORD-171 — T175: The CLI domains and the help — seven domains, the registry, the renderer, the descriptions

status: queued · milestone: CLI & help restructure (owner design, 2026-12-31) · refs: owner decisions in `dispatch/INDEX.md` § "CLI & help restructure — owner-accepted (2026-12-31)"; §17.6 (CLI); deliverable `tests/CLI-HELP-EXIT.md`

## Goal
Restructure the CLI so every root entry is a **domain** (or a surface), replace clap's flat listing
with the designed help pages, and make every description a sentence a user can read. **No root
shortcut verbs** (the old top-level names stay callable as hidden aliases, §3).

### 1. The tree

**Surfaces** (from ORD-170: `eval`/`script` already exist; `tui`/`session`/`mcp` exist):

| name | short | verbs/usage |
|---|---|---|
| `tui` | `i` | `[loc]` — the terminal workspace |
| `eval` | `e` | `[expr \| -f script]` — evaluate; a REPL with no arguments |
| `script` | `s` | `<file> [args…]` — run a `.codex` script |
| `session` | `j` | `new append close list find show check reindex preamble export` |
| `mcp` | `m` | the stdio MCP bridge |

**Domains** (7): `graph`, `act`, `machine`, `config`, `net`, `daemon`, `trust`.

| domain | sub-verbs / sub-domains |
|---|---|
| `graph` | READ: `get tree plan type fn context recall index` · CHANGE: `set rollback` · CURSOR: `cd pushd popd import` · hidden TOOLING: `seed switches embed` |
| `act` | PLAN: `plan slot list` · ACT: `run verify report undo` · ENVELOPES: `contract run\|check\|dry-run\|status` |
| `machine` | `packages tools devenv containers providers` (each keeps its verbs) |
| `config` | PALETTE: `get set list defaults edit reset schema` · PLANES: `env …` · APPEARANCE: `theme list\|check`, `fonts list\|install` |
| `net` | IDENTITY: `init reauth leave status remotes alias` · JOIN & SERVE: `invite join serve peer` · GRANTS: `set get remove config caps grant audit` · SHARES & WORK: `share bundle job model dispatch` · HOME: `home sync` · MOUNTS: `mount unmount` |
| `daemon` | PRIMARY: `install uninstall status run` · ADVANCED: `start stop restart upgrade unit load unload check segment sessions journal` · SCHEDULES: `job list\|run\|status\|enable\|disable`, `cron list\|next\|run` |
| `trust` | `secret agents audit elevated` (each keeps its verbs) |

Moves that are deliberate (owner decisions): `plan` (the §14.2 skeleton) is **`graph plan`**; the
intent compiler verbs flatten into **`act`** (`act plan` = the frozen intent plan, `act slot <kind>
<query>`, `act contract …`); machine children are renamed **`packages`** (was `pkg`), **`tools`**
(was `toolchain`), **`devenv`** (was `dev`), **`containers`** (was `container`), **`providers`**
(was `provider`) — the **graph addresses stay unchanged** (`pkg.*`, `toolchain.*`, `dev.*`,
`container.*`, `provider.*`; the machine page shows the mapping); `mount`/`unmount`/`dispatch`
are `net` verbs; `service` verbs fold into `daemon` (same verb names: `daemon install`,
`daemon status`, `daemon unit`, …) and `job`/`cron` become `daemon job`, `daemon cron`;
`env`/`theme`/`fonts` become `config env|theme|fonts`; `secret`/`agents`/`audit`/`elevated` become
`trust …`; `seed`/`switches`/`embed` are hidden under `graph` (shown only in `codex help all`).

### 2. The help pages (owner approved Option A for the root)

**Root** (`codex help` and `codex --help`): names left; the verb column indented right, computed
width; tagline under the verbs in gray; the `CONFIGURATION` block at the end:

```
Codex Engine — the addressable machine graph

USAGE
  codex                       the eval REPL
  codex <domain> <verb> …     a domain and one of its verbs
  codex help [<domain> | all]

SURFACES                                what you come here for
  i, tui [loc]                the terminal workspace: panes, bars, find
  e, eval [expr]              evaluate an expression; no argument opens the REPL   (default)
  s, script <file> [args…]    run a .codex script — or `codex path/to/file[.codex]` directly
  j, session <verb>           the journal of what you did
  m, mcp                      the stdio MCP bridge for agents

DOMAINS                                 what the system knows and does
  graph      get tree plan type fn context index recall set rollback cd pushd popd import
             the addressable machine graph
  act        plan run verify report undo list slot contract
             a sentence into a checked plan and its execution
  machine    packages tools devenv containers providers
             the host and its tools
  config     get set list defaults edit reset schema env theme fonts
             the configuration palette
  net        init invite join serve alias peer remotes caps grant audit config set get
             remove reauth leave home sync status dispatch model share bundle job mount unmount
             the network: nodes, peering, grants, shares, mounts
  daemon     install uninstall status run                    (advanced: codex help daemon)
             the background runtime: the daemon, its jobs, cron, sessions, journal
  trust      secret agents audit elevated
             who may act, and what happened

CONFIGURATION                           set here, or in the config / the environment
  CODEX_CLI_MODE    repl | tui | help      the default when `codex` is run bare   (config: cli.mode)
  CODEX_STATE_DIR   <path>                 the state root                            (flag: --root)
  NO_COLOR          anything               no colour (also off when stdout is not a TTY)

  codex help <domain>      one domain in full
  codex help all           every command, including tooling and advanced verbs
```

**Domain pages** — `codex <domain> --help` and `codex help <domain>` are identical: a one-line
tagline, `USAGE`, the captioned sections above (`READ`/`CHANGE`/`CURSOR`, `PLAN`/`ACT`/`ENVELOPES`,
`IDENTITY`… etc.), an `EXAMPLES` block of 2–3 lines, and a `Reference: §…` footer. Example
(`codex graph --help`):

```
codex graph — the addressable machine graph

USAGE
  codex graph <verb> [args]

READ
  get <path> [@facet …]        Resolve a cell and print its value, or the facets you asked for
  tree <path> [--depth n]      List the children of a cell
  plan "<sentence>"            Resolve a sentence into a chain skeleton with typed slots (no effects)
  type <spec>                  Look up a file type by extension, MIME type or path
  fn list                      List the functions mounted under the config home
  context                      Print the session context: cwd, loc, prev, stack, aliases, history
  recall <query> [--limit n]   Search the discovery index — fuzzy and lexical
  index rebuild | status       Build, or inspect, the discovery index

CHANGE
  set <path> = <value>         Set a cell in a config file (through the write gate)
  set <path> += <value>        Append an item; -= removes it
  rollback <path> [-n k]       Roll a cell back to a previous value, or a file to a snapshot

CURSOR
  cd <loc>                     Move the session location (fs paths also set cwd)
  pushd <loc> · popd           Push the current location and move, or return to it
  import <alias> <path>        Bind a session alias to a cell path and record the import

EXAMPLES
  codex graph get env.PATH
  codex graph get env.PATH@type,@desc --json
  codex graph tree dev.files --depth 2

Reference: §7–§10 cells and domains · §19.6 audit.
```

**`codex help all`** — a flat, grep-able index of every command: `codex <path> — <one-liner>`, one
per line, including the hidden tooling (`graph seed`, `graph switches`, `graph embed`), the daemon
ADVANCED verbs, and the surfaces; nothing is hidden from it.

**Leaves** — `codex <domain> <verb> --help` keeps clap's own help (arguments table), with an
`after_help` appended from the registry: the `Reference: §…` line and (when shared options apply)
the `CONFIGURATION` block. `codex <domain>` with no verb prints the domain page on stdout, exit 2.
`codex help`, `codex help <domain>`, `codex help all`, `codex --help` exit 0.

### 3. The registry and old names

- New module (e.g. `crates/codex-cli/src/help.rs`): static `DOMAINS`/`VERBS` data — for each entry:
  path, args, about (one line), caption, hidden flag, references, and the shared-flag set it
  takes; plus the shared-flag table (`--json`, `--root`, `--dry-run`, `--yes`, `--limit`,
  `--since`, `--pretty`, `--manager`, `--system`, …) with the config key / env name each maps to.
  A test asserts the registry and clap's tree agree exactly (every leaf reachable, no drift).
- **Old names stay callable**: a compat rewrite before `Cli::parse_from` (table of old argv → new:
  `get|tree|set|rollback|plan|type|fn|index|recall|context|cd|pushd|popd|import` → `graph …`;
  `intent …` → `act …`; `slot resolve …` → `act slot …`; `contract …` → `act contract …`;
  `pkg …` → `machine packages …`; `toolchain …` → `machine tools …`; `dev …` →
  `machine devenv …`; `container …` → `machine containers …`; `provider …` →
  `machine providers …`; `env|theme|fonts …` → `config …`; `mount|unmount|dispatch` →
  `net …`; `service <verb>` → `daemon <verb>`; `job …`/`cron …` → `daemon job|…`;
  `secret|agents|audit|elevated …` → `trust …`; `seed|switches|embed` → `graph …`; `run <f>` →
  `script <f>`). Old names must not appear in the standard help; `codex help all` lists the new
  paths only (aliases stay undocumented but tested).
- `codex help` is intercepted before clap (`disable_help_subcommand(true)`); the root `about` is
  replaced by the design.

### 4. Descriptions and colour

- Every `about` in the registry: one sentence, ≤ ~70 chars, verb-first, sentence case, no trailing
  period, **no milestone tags, no order ids, no `§` references** (those go to the `Reference:`
  footer). Rewrite every existing verb's one-liner that way (the six examples:
  `secret` "The encrypted vault at `.codex/.secrets`" · `theme` "The 25 themes, and the contrast
  check" · `daemon run` "Run the daemon loop in the foreground (`--detach` to background it)" ·
  `net grant` "Give a peer a capability" · `toolchain cards` "The grounded tool cards" ·
  `embed` "Embed text with the model runtime (probe, CPU only)").
- Domain taglines exactly as in the root page above.
- Colour spec: accent `#e8b16a` (truecolor → nearest 256) for domain names and short aliases;
  command names bold + `#e9eef4`; captions, taglines, notes, config keys and env names gray
  `#8b97a5`; nothing else coloured. `NO_COLOR` (any value) or stdout not a TTY → plain text, no
  ESC bytes at all. Optional `--color auto|always|never` handled by the renderer.

### 5. `CONFIGURATION` blocks

Per page, only the shared options that **apply to that command**, each once: flags in text
colour, config keys in gray, env names in gray with an `ENV`/`env` marker; max ~6 lines; omitted
when nothing shared applies (e.g. `codex graph get`). The root page's block is the one in §2; the
daemon's (ORD-172 may extend it) lists `--system`, `--print`, `daemon.mode`, `daemon.autostart`,
`daemon.idle_stop_s`, `daemon.socket`.

## Scope (allowed paths)
`crates/codex-cli/src/{main.rs,cli.rs}` + a new `help.rs` (registry + renderer + colour), any
`crates/codex-cli/src/*_cmd.rs` whose `about`/docs change, `crates/codex-cli/tests/*` (new
`help.rs` / `cli_help.rs`; existing tests stay green through the aliases), spec
`17.6-17-6-cli.md` (rewrite to the domain forms: `codex graph get …`, `codex act run …`,
`codex machine packages …`, `codex net …`, `codex daemon …`, `codex trust …`, `codex graph seed …`
etc.; record any §17.6 verb with no CLI counterpart — e.g. `codex exec` — as a gap in RESULT
rather than inventing it), `site/index.html` (surface list), `README.md` if it lists verbs, new
record D0309, `tests/CLI-HELP-EXIT.md`, this order, `plans/NEXT-STEPS.md`.

## Acceptance
1. `codex --help` / `codex help` print the root page above (snapshot test, `NO_COLOR=1`): the
   SURFACES block, the DOMAINS block with all seven domains and their verb columns, the
   CONFIGURATION block, the two `codex help …` footer lines; no old top-level names.
2. `codex help graph` and `codex graph --help` are byte-identical; same for every domain.
3. `codex help all` lists every new path (surfaces + all ids), including `graph seed`,
   `graph switches`, `graph embed`, and the daemon ADVANCED verbs.
4. Every path in the registry answers `--help` with exit 0; the drift test (registry ↔ clap tree)
   passes.
5. Old invocations work through the aliases: `codex get env.PATH`, `codex pkg search --help`,
   `codex intent list --help`, `codex contract status --help`, `codex secret list`,
   `codex service status --help` (→ daemon), `codex job list`, `codex mount --help`,
   `codex plan "install jq"` (→ graph plan), `codex dev tree --help` (→ machine devenv).
6. New paths work: `codex graph get env.PATH`, `codex graph plan "…"`, `codex act list`,
   `codex machine packages search --help`, `codex machine devenv tree --help`,
   `codex config env --help`, `codex trust secret list`, `codex net mount --help`,
   `codex daemon status --help`.
7. Registry screens clean: no `about` contains `§`, `M[0-9]`, `T[0-9]`, `ORD-`; no line of the
   root page exceeds 96 columns.
8. Colour: `NO_COLOR=1` output has no 0x1b bytes; `--color always` root page contains the accent
   SGR; ordinary runs on a non-TTY are plain.
9. `codex fmt`/`clippy -D warnings`/`cargo test --workspace --no-fail-fast` green (prior suite
   unchanged; CLI help snapshots updated where they captured the old root page); exit doc;
   record D0309; `## ACK` / `## RESULT`; commit + push `main`.

Executor: **development** session (sequential, `main`); persona per `AGENTS.md`.

## ACK

ACK — ORD-171 (T175) taken; scope as listed (codex-cli sources + new help.rs, tests,
spec §17.6, site/README, record, exit doc, NEXT-STEPS).

## RESULT

Delivered on `main`; `tests/CLI-HELP-EXIT.md`; record D309; spec §17.6 rewritten; README and site
updated.

- Registry `crates/codex-cli/src/help.rs` (198 commands, 5 surfaces, 7 domains) with the root
  page, domain pages (`codex help <domain>` == `codex <domain> --help`), `codex help all` (203
  lines, hidden tooling included) and leaf help (rewritten usage, registry about, Reference,
  CONFIGURATION when a mapped shared option applies). `main::prepare` resolves the new paths before
  clap; old top-level names stay clap commands and stay callable; `disable_help_subcommand`.
- Aliases `i e s j m` kept visible; domains `graph act machine config net daemon trust` with the
  owner-decided moves (`plan` → `graph plan`, intent → `act`, `pkg/toolchain/dev/container/provider`
  → `machine packages/tools/devenv/containers/providers`, `mount/unmount/dispatch` → `net`,
  `service` + `daemon` verbs → `daemon`, `job`/`cron` → `daemon job|cron`, `env/theme/fonts` →
  `config`, `secret/agents/audit/elevated` → `trust`, `seed/switches/embed` hidden under `graph`).
- Colour: accent `#e8b16a` (truecolor or 256), bold command names, gray captions/taglines/notes/
  config keys/env names; `NO_COLOR`/non-TTY plain; `--color auto|always|never`.
- Tests: `crates/codex-cli/tests/cli_help.rs` (8), `help.rs` unit tests (drift, screens, widths);
  existing help snapshot in `cli.rs` and the bare-codex assertions in `surfaces.rs` updated.
- Gaps recorded in the exit doc: §17.6 `codex exec <bin> -- <argv…>` and `plan` as a `--dry-run`
  alias have no CLI counterpart; `jobs logs` does not exist (`daemon job status`).
- `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -- -D warnings` clean; `cargo test --workspace --no-fail-fast` **1177 passed, 0 failed** (prior 1166 + 8 `cli_help.rs` + 3 `help.rs` unit tests).
- Commit on `main`; push blocked by the approval guard.
