# REPL-ERGONOMICS-RESULTS — T202: the REPL binary, pythonic/julia-shaped (ORD-198)

Date: 2027-01-01 · Order: ORD-198 · Record: D345 · Exit doc: `tests/REPL-ERGONOMICS-EXIT.md`

## Verdict

The `codex` front now has the python/julia-shaped REPL surface: the seven root invocation forms,
the five environment variables, `init.codex`/`startup.codex`, the `:help`/`:type`/`:load`/`:quit`
command set with the `help`/`exit`/`quit` aliases, a persisted history file, `codex.args`, and the
exit codes 0 / 1 / 2 / 130. The language (`codex-lang`) is untouched. One recorded deviation from
the order's acceptance wording: §9.4 dropped `-c` and Python's `-i`; the canonical spellings are
`-e/--eval` and the other root forms (`--inspect`/`-i` were removed at sign-off per the
owner's direction — no Python `-i`; see the sign-off note); (
`codex -i file` still stays interactive).

## What landed

### 1. The root invocation (`crates/codex-cli/src/repl_cmd.rs`, `main.rs::prepare`)

`prepare` routes to `repl_cmd::run_root` when the first argument is a root flag (`-` included) or
a program file / a bare name found on `CODEX_PATH`; everything else stays on the clap tree.

| Form | Behaviour |
|---|---|
| `codex` (TTY) | the REPL (`cli.mode` still chooses repl/tui/help) |
| `codex` (pipe) | the root help, exit 0 |
| `codex <file> [args…]` | `.codex` or `#!` → script semantics; other files → evaluated; args bound |
| `codex -` | read the program from stdin and evaluate it once |
| `codex -e/--eval '<expr>'` | evaluate the expression |
| `codex --check [file \| -e <expr> \| -]` | parse only: 0, or 1 + `E_PARSE` with `at line:col` |
| ~~`codex --inspect …`~~ | removed at sign-off — the owner ruled out Python's `-i`; `i`/`--interactive` is only the workspace front |
| `-q/--quiet` | no banner |
| `--no-startup` | skip the startup file |
| `--workspace <dir>` | chdir before resolving/evaluating |
| `--prompt <str>` | the prompt symbol; `--prompt ''` empties it |
| `--no-color` | colour off (also `CODEX_COLOR=never`, `NO_COLOR`) |
| `--json` | values as JSON (kept) |
| `-V/--version`, `-h/--help` | version; the root page |

`-m`, `-l`, `--rc` and `-c` are not accepted (usage error, exit 2). Unknown options exit 2 with a
usage line. Arguments after `--` (and positional arguments after the file) land in `codex.args`
and in `args` — `codex.args` is a new binding on a `codex` map (`run::session_ctx`).

### 2. The REPL (`repl_cmd::run_repl`, `Session` on one persistent `Ctx`)

- one `Ctx` per session: `let x = 41` on one line, `x + 1` on the next (bindings survive);
- `:help` (commands, startup, env), `:type <expr>` (type name, value not printed), `:load <file>`
  (CODEX_PATH searched; evaluated in the session), `:quit` (`:q`, `:exit`), aliases `help`,
  `exit`, `quit`; an unknown `:command` prints a line and continues;
- errors print (`E_…` + `at line:col`) and the loop continues; EOF exits 0;
- a banner (`codex <version> — the REPL (:help for the commands, :quit to leave)`), suppressed
  by `-q`;
- `codex e` on a TTY uses the same loop and takes `--prompt`, `--no-startup`, `-q`, `--workspace`.

### 3. History

`CODEX_HISTORY` → `CODEX_HOME/history.codex` → `<state root>/history.codex`. Read at start,
appended write-through on every entered line, consecutive duplicates collapsed, capped at 1000
lines. Verified: session 1 writes `1 + 1`, `:type 2` (the repeat of `1 + 1` is not stored twice);
session 2 keeps them and appends `2 + 2`.

### 4. The startup file

`~/.config/codex/init.codex` (preferred) else `~/.config/codex/startup.codex` — one of the two,
init first; silent; REPL-only; `--no-startup` skips (and does not consult `CODEX_STARTUP`); a
missing `CODEX_STARTUP` target and a broken startup file are typed errors (`E_NOT_FOUND` /
`E_PARSE`, "the startup file `…` failed"), the REPL does not start, exit 1.

### 5. Exit codes

0 ok · 1 the program failed (a language error, an unreadable file, a broken startup) · 2 usage ·
130 SIGINT (default disposition: the process dies by SIGINT, `signal = Some(2)`, 128+2 for a
shell). The error report carries the source line and position (`at 3:1`).

### 6. Help

`render_root`: USAGE (seven forms), OPTIONS, REPL COMMANDS, SURFACES, DOMAINS, CONFIGURATION
(the five new variables); the `eval` surface page (`codex e --help`) also documents the flags,
the env, the startup file, the REPL commands and the exit codes. `README`/docs pages untouched.

## Numbers

- `cargo test --workspace --no-fail-fast` → see § Checks.
- New: `crates/codex-cli/tests/repl_ergonomics.rs` (14 tests) + 3 unit tests in `repl_cmd.rs`.
- `crates/codex-cli/src/repl_cmd.rs` is the new module (~700 lines incl. the unit tests).

## Checks

- `cargo fmt --all -- --check` → clean.
- `cargo clippy --workspace --all-targets -- -D warnings` → clean.
- `cargo test --workspace --no-fail-fast` → **1402 passed, 0 failed, 3 ignored** (236 rows;
  +17 over T201's 1385: `repl_ergonomics.rs` 14 + `repl_cmd.rs` unit tests 3; log
  `/tmp/t202-workspace-test.log`). After the last `cli.rs` help-text edit (the `or start` space),
  `cli_help`, `repl_ergonomics` and `surfaces` were rebuilt and re-run green.
- `python3 tools/docs/build.py` → `built: records 922 sections 507 edition 1177146 chars;
  unknown ids 1; dup []`; `check.py` → records 922, no duplicate ids, the only unresolved
  reference the pre-existing `Q01` (D345 indexed).

## Not done / carried

- No line editing (readline): the REPL reads plain lines; the terminal is not put in raw mode.
- SIGINT ends the REPL/script (130) instead of clearing the line and continuing — a caught SIGINT
  needs an interruptible evaluator (`codex-lang`, out of scope) or a dependency for the signal
  handler under `unsafe_code = "deny"`.
- `--check` checks syntax only (parse); no compile/type pass exists in the language layer.
- The verb move into `codex-daemon`, the libexec layout and the full dependency guard stay with
  ORD-200.
