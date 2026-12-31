# CLI SURFACES — T174 / ORD-170 — exit

The interactive family made first-class, the bare binary becomes the eval loop, the short aliases.

## What was built

| # | Surface | Behaviour | Where |
|---|---|---|---|
| 1 | `codex eval` / `e` | `codex e '<expr>'` evaluates one codex-lang expression (the same parser/evaluator and `CliHost` `codex run` uses) and prints the value in the CLI text form; `--json` prints the JSON value; errors print `CODE: message` (+ `at line:col`, hint) on stderr, exit 1. `codex e` with stdin **and** stdout a TTY starts the **eval REPL** (plain stdio loop, prompt `codex> `, no TUI/line editor; `null` prints nothing, an empty line is a no-op, an error prints its line and the loop continues, `:quit` or EOF exits 0). `codex e` with stdin not a TTY reads the program from stdin. `codex e -f <file> [args…]` runs a script (`args` bound). | `crates/codex-cli/src/eval_cmd.rs`, `cli.rs` (`Command::Eval`), `main.rs` |
| 2 | `codex script` / `s` | `codex s <file> [args…]` = `run::run_script` (same output contract as `codex run`, `--json` accepted; `--json` written after the trailing args is honoured). `codex run <file.codex>` stays as a **hidden** alias (`#[command(hide = true)]`), unchanged behaviour incl. `--dry-run`. | `cli.rs` (`Command::Script`), `eval_cmd::run_script_cmd` |
| 3 | Path-as-command | Before clap parses, a first positional that is not a registered command (or alias) and **is a file** runs it: `.codex` extension or a `#!…` first line → script semantics (shebang stripped, `args` bound); extensionless without a shebang → evaluated as a program, non-interactively. An unknown first argument that is not a file keeps clap's `unrecognized subcommand` error, exit 2. `#!/usr/bin/env codex` works when the file is executable and `codex` is on PATH. | `main.rs` (`is_known_command`, `eval_cmd::run_path_command`) |
| 4 | Default mode | Bare `codex` (no arguments): stdout a TTY → eval REPL; stdout not a TTY → root help on stdout, exit 0 (never blocks a pipe/CI). Overrides, highest first: env `CODEX_CLI_MODE` > config `cli.mode` > default `repl`; values `repl \| tui \| help`; `tui` hands over to `tui_cmd::run` defaults; `help` prints the root help (clap's rendered help). Unknown value → next source → `repl`. | `eval_cmd::{bare_default, current_cli_mode, resolve_cli_mode}`, `main.rs` |
| 5 | `cli` palette section | `config_cmd::SECTIONS` gains `[cli] mode` (`repl \| tui \| help`, default `"repl"`, desc "the default when `codex` is run bare") in `config.toml`; the palette's env convention gives `CODEX_CLI_MODE` for free; `config_cmd::palette_string` reads it the same way `config get` resolves (env → file → default). | `crates/codex-cli/src/config_cmd.rs` |
| 6 | Short aliases | visible: `i` = `tui`, `e` = `eval`, `s` = `script`, `j` = `session`, `m` = `mcp` (all appear as `[alias: …]` in the root help). | `cli.rs` |
| 7 | Env reads in the language | `env.NAME` (and the bare ALL_CAPS form `HOME`, SR-06) resolve from the process environment in `evaluate_source`: each var bound as `env.<NAME>` (flat, for `EnvRead`) and the `env` map is bound for member access; `PATH` is the list split on `:` (§10), everything else a `Str`. | `crates/codex-cli/src/run.rs` |

`docs/implementation/spec/sections/17.6-17-6-cli.md` gained the surface forms, the short aliases and
the default-mode sentence. Record **D308**.

## Acceptance

| # | Acceptance | Verdict | Evidence |
|---|---|---|---|
| 1 | `codex e '1 + 1'` → `2` (exit 0); `codex e 'env.HOME'` evaluates the env read; `--json` → JSON; bad expression exits 1 with the `CODE:` line | **PASS** | `surfaces.rs::eval_expression_prints_the_value_text_and_json_and_errors_exit_1` (`1 + 1` → `2`; `env.HOME` and `HOME` → the temp HOME; `--json` → `2` and `"/tmp/…"`; `1 +` → exit 1, stderr starts `E_PARSE:`, has `at `) |
| 2 | `codex e` on a TTY is the REPL — each line evaluates and prints, an error does not end the loop, empty line no-op, EOF/`:quit` exits 0 (exercised through a pty, not only a seam) | **PASS** | `surfaces.rs::eval_repl_on_a_tty_evaluates_lines_continues_after_errors_and_quits` — macOS `/usr/bin/script -q /dev/null codex e` gives the child a real pty; feeds `1 + 1`, blank, `bad_expr(`, `2 * 21`, `:quit`; asserts prompt `codex> `, `2`, `E_PARSE:` in the loop, then `42`, exit 0 |
| 3 | `printf '1 + 1\n' \| codex e` (stdin not a TTY) prints `2` | **PASS** | `surfaces.rs::eval_reads_a_program_from_stdin_when_it_is_not_a_tty` (also `--json` with `"a" + "b"` → `"ab"`) |
| 4 | `codex script f.codex a b` binds `args`; `codex s`; `codex e -f`; `codex run` all work and print the same result | **PASS** | `surfaces.rs::script_s_e_f_and_run_bind_args_and_agree` — all four → `a:b`; `s … --json` and `e -f … --json` → `"a:b"`; `run` absent from the root help, `[alias: e]`/`[alias: s]` present |
| 5 | `./prog` with `#!/usr/bin/env codex` runs via its shebang; `codex ./prog`; `codex ./notes.codex`; `codex ./plain` evaluates the file; `codex ./nope` exit 2 | **PASS** | `surfaces.rs::path_as_command_runs_scripts_shebangs_and_plain_programs` (executable shebang script → `world!`; `codex ./prog world` → `world!`; `./notes.codex hello` → `hello`; `./plain` (`1 + 2`) → `3`; `./nope` → exit 2 `unrecognized subcommand`; a bare unknown word → exit 2) |
| 6 | bare `codex` with stdout a pipe prints the root help, exit 0; `CODEX_CLI_MODE=help codex` prints help; mode resolver unit-tested for `repl\|tui\|help` + env > config > default | **PASS** | `surfaces.rs::bare_codex_on_a_pipe_prints_the_root_help_and_the_env_overrides` (pipe → help, exit 0; env `help` → help; unknown env → help; env `help` beats config `cli.mode = tui`); unit test `eval_cmd::tests::mode_resolution_is_env_over_config_over_default` (all values, precedence, unknown fallbacks, whitespace trim) |
| 7 | `codex i`, `e`, `s`, `j`, `m` resolve to the right commands (each `--help` exit 0, names the surface) | **PASS** | `surfaces.rs::short_aliases_resolve_to_their_surfaces` (each `--help` exit 0 and names the surface; `[alias: i/j/m/e/s]` in the root help) |
| 8 | `codex config list --all` shows `cli.mode = "repl"`; `config set cli.mode tui` round-trips | **PASS** | `surfaces.rs::cli_mode_is_a_config_palette_key_and_round_trips` (default row, set tui → get tui, `nope` → `E_VALIDATION` exit 1 and the file unchanged, set back repl) |
| 9 | `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace --no-fail-fast` green (prior suite unchanged); exit doc; record D308; ACK/RESULT; commit + push | **PASS** | `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -- -D warnings` clean; `cargo test --workspace --no-fail-fast` **1166 passed, 0 failed** (prior 1157 + 8 `surfaces.rs` + 1 `eval_cmd` mode unit test); this doc; D308; `## RESULT`; commit `main`, push blocked by the approval guard |

## Notes

- `env.NAME` in `codex run` scripts was not bound before (only `args` was); `evaluate_source` now
  binds the process environment (flat `env.NAME` for the ALL_CAPS `EnvRead` and an `env` map for
  member access), so both `codex run` and `codex eval` read the environment.
- `trailing_var_arg` swallows `--json` when it is written after script arguments; both `script` and
  `eval -f` lift a `--json` out of `args` before binding `args`.
- The REPL is stdio-only (no TUI, no line editor — V26). The TTY path is the real one: the test
  drives it through `script(1)`'s pty; a non-macOS host would need an equivalent pty helper.
- `codex run` is hidden from the root help but unchanged in behaviour (incl. `--dry-run`).
- Pre-parse rules live in `main.rs` before `Cli::parse()`: empty argv → default mode; a first
  positional that is a file and not a known command/alias → path-as-command; everything else goes
  through clap untouched (so usage errors keep exit 2).
