# REPL-ERGONOMICS-EXIT — T202: the REPL ergonomics, pythonic/julia-shaped (ORD-198)

Date: 2027-01-01 · Order: ORD-198 · Record: D345 ·
Results: `docs/implementation/plans/REPL-ERGONOMICS-RESULTS.md` ·
Host: Apple M1 (arm64), macOS 27.3.1, rustc 1.101.0.

**Verdict.** Rows 1–6 pass. Row 1's acceptance wording (`-c`, `-i file`) predates 2-R101 §9.4,
which the order's Goal cites: the canonical spellings are `-e/--eval <expr>` and `--inspect`, and
`-i` is accepted only as `--inspect`'s hidden alias (so `codex -i file` still stays interactive).
`-c` is not accepted. Recorded in D345 §2.

## Acceptance rows

| # | Criterion | Verdict | Evidence |
|---|---|---|---|
| 1 | `codex` bare opens the REPL on a TTY; `codex file` runs a file; `codex -c '…'` evaluates; `echo '…' \| codex -` reads stdin; `codex -i file` stays interactive; `--check` returns 1 on a syntax error | **PASS (spellings per §9.4)** | `repl_ergonomics.rs::root_forms_evaluate_an_expression_a_file_and_stdin` (`-e`/`--eval`, `<file>`, `-`, `--check` 0/1 + `E_PARSE` + `at 1:`), `::the_bare_repl_shows_the_banner_commands_types_loads_and_quits` (bare on a pty: banner, `codex> `, eval, `:type`, `:load`, `:help`, `quit`), `::inspect_stays_interactive_after_the_program` (`--inspect` keeps the script's bindings), `::args_after_double_dash_land_in_codex_args` (`codex.args`). `codex -c` is rejected as an unknown option (exit 2) — §9.4 dropped it (`::usage_errors_exit_two` covers the rejected forms). `-i file` = `--inspect` (hidden alias), covered by `inspect_stays_interactive_after_the_program` and the unit test `parse_root_reads_the_pythonic_forms`. |
| 2 | `--no-startup` / `CODEX_STARTUP` behave as documented; `init.codex` wins over `startup.codex`; only one is read; the startup file is silent | **PASS** | `repl_ergonomics.rs::startup_init_wins_over_startup_and_codex_startup_overrides`: both files present → `from` is `"init"` and `"startup"` is never bound; only `startup.codex` → `"startup"`; `--no-startup` → `E_NOT_FOUND: unbound identifier from`, the REPL stays up; `CODEX_STARTUP=<custom>` → `"custom"`. Silent: nothing on stdout between the prompt and the next prompt (`the_bare_repl_…`: `let x = 41` prints no value; the startup line is evaluated with the value not printed). `::a_broken_startup_file_is_a_typed_error_and_the_repl_does_not_start`: broken `init.codex` → `E_PARSE` + "the startup file `…/init.codex` failed", no prompt, exit 1; a missing `CODEX_STARTUP` target → `E_NOT_FOUND`, no prompt, exit 1; with `--no-startup` the variable is not consulted. |
| 3 | `:help`, `:type`, `:load`, `:quit` work; history is written and read back | **PASS** | `the_bare_repl_shows_the_banner_commands_types_loads_and_quits`: `:type "s"` → `Str`, `:type x + 1` → `Int`; `:load defs.codex` then `loaded * 6` → `42` (the binding persists); `:help` lists `:type <expr>`, `:load <file>`, `CODEX_STARTUP`; `help` alias; `quit`. `::exit_alias_and_colon_quit_both_leave_with_zero` (`:quit`, `quit`, `exit` → exit 0). `::history_is_written_and_read_back`: session 1 → `["1 + 1", ":type 2"]` (a consecutive repeat collapses); session 2 keeps both and appends `2 + 2`; without `CODEX_HISTORY` the file is `<state root>/history.codex`. |
| 4 | Exit codes: 0, 1 (program error), 2 (usage), 130 (SIGINT); the error report carries the line and position | **PASS** | 0: every ok case above; 1: `::the_error_report_shows_the_source_line_and_position` (`E_NOT_FOUND` + `at 3:1`), `::a_broken_startup_file_…` (exit 1); 2: `::usage_errors_exit_two` (`--nope`, `-e` alone, `-e` with a file, `-` with a file, `--inspect` alone, `--prompt` alone, a missing file); 130: `::sigint_dies_by_the_signal_so_the_shell_sees_130` — `codex -e 'bin.sleep("30")'`, `kill -INT` → `ExitStatus::signal() == Some(2)`, `code() == None` (128+2 in a shell; D345 §7 records that SIGINT is not caught). |
| 5 | The help page and `codex --help` document the flags and env | **PASS** | `::version_and_help_document_the_flags_and_the_environment`: `codex --help` contains `OPTIONS`, `REPL COMMANDS`, `CODEX_PATH`, `CODEX_STARTUP`, `CODEX_HISTORY`, `CODEX_COLOR`, `CODEX_HOME`, `-e, --eval <expr>`, `--no-startup`, `--check [file]`, `--workspace <dir>`, `--prompt <str>`, `--no-color`, `--json`, `-q, --quiet`, `--inspect`, `-V, --version`, `:type <expr>`, `:load <file>`, `:quit`; `codex e --help` contains `REPL commands`, `--prompt`, `--no-startup`, `--workspace`, `CODEX_PATH`/`CODEX_STARTUP`/`CODEX_HISTORY`, `init.codex`, `startup.codex`, `130 SIGINT`. `cli_help.rs::root_help_prints_the_designed_root_page` re-pins the full root page. |
| 6 | `cargo fmt --check`, `clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace --no-fail-fast` green; exit doc; record D0345; `## ACK` / `## RESULT`; commit + push `main` | **PASS (commit; push left to the researcher, as the sprint prompt says)** | § Checks. |

## Checks

- `cargo fmt --all -- --check` → clean (exit 0).
- `cargo clippy --workspace --all-targets -- -D warnings` → clean (exit 0).
- `cargo test --workspace --no-fail-fast` → **1402 passed, 0 failed, 3 ignored** (236 rows).
- `python3 tools/docs/build.py` → `built: records 922 sections 507 edition 1177146 chars;
  unknown ids 1; dup []`.

## Suite

- New: `crates/codex-cli/tests/repl_ergonomics.rs` — 14 tests (invocation forms, `codex.args`,
  usage/2, version/help, error position, `--workspace`/`CODEX_PATH`, SIGINT/130, the pty REPL
  commands, exit aliases, startup precedence + `CODEX_STARTUP` + `--no-startup`, broken startup,
  history, prompt, `--inspect`); `crates/codex-cli/src/repl_cmd.rs` — 3 unit tests (`parse_root`
  forms, usage errors, prompt text).
- Changed: `cli_help.rs` (the root page snapshot + needles), `surfaces.rs` unchanged and green.

## Notes

- `run.rs` gained `session_ctx` (host + env + `args` + `codex.args` + the `codex` map),
  `eval_value_on` and `eval_on`; `evaluate_source_grant` is now those three composed (behaviour
  unchanged — `codex.args` is additive).
- `eval_cmd::run_path_command` and the old `repl_loop` were removed; the file form and the REPL
  both run through `repl_cmd`.
- `codex e` keeps `-f/--file`, `expr`, `args`, `--json`, `--grant` and gains `--prompt`,
  `--no-startup`, `-q/--quiet`, `--workspace`.
- Carried: line editing, a caught SIGINT, a type pass for `--check`, ORD-200's verb move.
