# ORD-198 — T202: the REPL binary, pythonic/julia-shaped — flags, env, `startup.codex`, REPL commands, args, exit codes

status: queued · milestone: M9.5 (2-R101 §8.3; the `codex` front's default mode) · refs: 2-R101 §8.2–§8.3; D308 (the eval surface), D309 (the help registry); ORD-196 (the front on `codex-client`)

**Scope note:** the REPL *ergonomics*, not the language: the flags, env vars, the startup file,
the small REPL command set, script arguments and exit codes that `python`/`julia` give a user;
the language itself (`codex-lang`) is unchanged.

## Goal

1. **Invocation** (revised, 2-R101 §9.4) — `codex` (bare, TTY) → interactive REPL;
   `codex <file>` → evaluate the file (args after `--` land in `codex.args`); `codex -` → read
   the program from stdin; `codex -e/--eval '<expr>'` → evaluate the expression (no `-c`);
   `codex --check [file]` → parse/compile
   only, exit 1 on a syntax error; `-q` quiet, `-V`/`--version`, `-h`/`--help`, `--no-startup`,
   `--workspace <dir>`, `--prompt <str>` (the prompt symbol; `--prompt ''` empties it — nice to
   have, not first class), `--no-color`, **`--json`** (kept). **Not in the REPL**: `-m`, `-l`,
   `--rc`; no python-style `-i` (only `i` / `--interactive` = the workspace front).
2. **Environment** — `CODEX_PATH` (search path), `CODEX_STARTUP` (a startup file path),
   `CODEX_HISTORY` (history file), `CODEX_COLOR`, `CODEX_HOME` (the existing); documented in the
   help page and in `codex --help`.
3. **The startup file** — `~/.config/codex/init.codex` (preferred; `startup.codex` the supported
   fallback; one of the two is read, init first; **not** `.rc`), evaluated silently before the REPL if present;
   `--no-startup` skips it; a broken startup file reports a typed error, never a panic.
4. **The REPL command set** — `:help`, `:type <expr>`, `:load <file>`, `:quit` (with `help`/
   `exit`/`quit` as language aliases); history persisted to the history file; the prompt from
   `--prompt`.
5. **Exit codes and errors** — 0 success; 1 the program failed (a language error); 2 usage
   (bad flag); 130 on SIGINT; the error report shows the source line and position (the existing
   language diagnostics).
6. **Help** — the `eval`/`repl` surface page in the help registry updated (the flags, env, the
   startup file, the commands); `codex --help` is the python/julia-shaped root help for the
   bare mode, the seven domains still listed below it.
7. **Docs**: `docs/implementation/plans/REPL-ERGONOMICS-RESULTS.md`, record `D0345`,
   `tests/REPL-ERGONOMICS-EXIT.md`, `NEXT-STEPS.md`.

## Scope (allowed paths)

`crates/codex-cli/src/{cli.rs, main.rs, run.rs, eval_cmd.rs, help.rs, …}`, `crates/codex-cli/tests/**`,
`crates/codex-lang/**` (only if a diagnostic needs it), `docs/implementation/plans/REPL-ERGONOMICS-RESULTS.md`,
record `D0345`, `tests/REPL-ERGONOMICS-EXIT.md`, `docs/implementation/plans/NEXT-STEPS.md`.

## Acceptance

1. `codex` bare opens the REPL on a TTY; `codex file` runs a file; `codex -c '…'` evaluates;
   `echo '…' | codex -` reads stdin; `codex -i file` stays interactive; `--check` returns 1 on a
   syntax error.
2. `--no-startup` / `CODEX_STARTUP` behave as documented; `init.codex` wins over `startup.codex`; only one is read; the startup file is silent.
3. `:help`, `:type`, `:load`, `:quit` work; history is written and read back.
4. Exit codes: 0, 1 (program error), 2 (usage), 130 (SIGINT); the error report carries the line
   and position.
5. The help page and `codex --help` document the flags and env.
6. `cargo fmt --check`, `clippy --workspace --all-targets -- -D warnings`, `cargo test
   --workspace --no-fail-fast` green; exit doc; record D0345; `## ACK` / `## RESULT`; commit +
   push `main`.

Executor: **development** session (sequential, `main`); persona per `AGENTS.md`.

## ACK

Executor: development session (sprint 3), 2027-01-01. Goal: the python/julia-shaped ergonomics of
the `codex` front — the root invocation forms (`-e/--eval`, `<file>`, `-`, `--check`, `--inspect`,
`-q`, `--prompt`, `--workspace`, `--no-startup`, `--no-color`, `--json`), the environment
(`CODEX_PATH`, `CODEX_STARTUP`, `CODEX_HISTORY`, `CODEX_COLOR`, `CODEX_HOME`), the startup file
(`init.codex` over `startup.codex`), the REPL commands (`:help`, `:type`, `:load`, `:quit`),
history, the exit codes 0/1/2/130, and the help pages. Out of scope: the language
(`codex-lang` untouched), line editing, a caught SIGINT, a type pass for `--check`, the verb move /
libexec layout (ORD-200), `data/`, the GPU job.

## RESULT

Delivered; rows 1–6 pass. One reconciliation recorded in D345 §2: the order's Goal cites 2-R101
§9.4 ("no `-c`", "no python-style `-i`"), so the canonical spellings are `-e/--eval` and
`--inspect`; `-c` is rejected (exit 2), and `-i` is accepted only as `--inspect`'s hidden alias so
`codex -i file` still stays interactive (bare `-i` is a usage error).

1. **Invocation** (`crates/codex-cli/src/repl_cmd.rs`, routed from `main.rs::prepare`): bare `codex`
   on a TTY → the REPL (a pipe still prints the root help, exit 0); `codex <file> [args…]`; `codex -`;
   `codex -e/--eval '<expr>'`; `codex --check [file|-e|-]` → 0, or 1 with `E_PARSE` and `at line:col`.
   Args after `--` (and after the file) bind `codex.args` and `args`. `--inspect` runs the program
   in the REPL session and keeps that session interactive; `--workspace` chdir's; `--prompt`
   verbatim (`''` empties); `--no-color`, `--json` (kept), `-q`, `-V`, `-h`.
2. **Environment**: `CODEX_PATH` (search path for a bare program name and `:load`), `CODEX_STARTUP`,
   `CODEX_HISTORY`, `CODEX_COLOR` (`auto|always|never`), `CODEX_HOME` (new: the history home) —
   documented on the root page and on the `eval` surface page.
3. **Startup**: `~/.config/codex/init.codex` else `startup.codex` — one only, silent, REPL-only;
   `--no-startup` skips (and ignores `CODEX_STARTUP`); broken/missing → typed error, REPL does not
   start, exit 1.
4. **REPL**: `Session` on one persistent `Ctx`; `:help`, `:type <expr>`, `:load <file>`, `:quit`
   (aliases `help`, `exit`, `quit`); history write-through with consecutive-duplicate collapse, cap
   1000, read back at the next start; banner (`-q` hides).
5. **Exit codes**: 0 ok; 1 program/startup/read error; 2 usage; 130 SIGINT (default disposition:
   dies by SIGINT → `signal 2`, 128+2 in a shell). The error report carries `at line:col`.
6. **Help**: the root page (USAGE forms, OPTIONS, REPL COMMANDS, SURFACES, DOMAINS, CONFIGURATION
   with the five new variables) and `codex e --help` (forms, the four new flags, env, startup, exit
   codes).
7. **Gates**: `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -- -D
   warnings` clean; `cargo test --workspace --no-fail-fast` 1402 passed / 0 failed / 3 ignored
   (+17: `repl_ergonomics.rs` 14 + `repl_cmd.rs` unit tests 3); `python3 tools/docs/build.py`
   records 922. D345 written; exit `tests/REPL-ERGONOMICS-EXIT.md`; results
   `docs/implementation/plans/REPL-ERGONOMICS-RESULTS.md`; NEXT-STEPS § T202. Commit on `main`
   (not pushed — the researcher pushes).

**Sign-off (researcher, 2027-01-01).** Verified after the run: fmt clean, clippy `-D warnings`
clean, the REPL ergonomics test file 13/13, `codex --help` documents `-e`, `--check`, `--json`,
`--prompt`, `--workspace`, `--no-startup`, the commands and the env; `-c` rejected (exit 2).
**One deviation corrected by the researcher**: the run implemented `--inspect` (alias `-i`) from a
stale acceptance row; the owner's settled direction (2-R101 §10.5) has **no Python `-i`** and
`i`/`--interactive` is only the workspace front — the flag and its alias were removed (code, help,
tests, docs), `-i` now exits 2 as an unknown option. The `codex --interactive` form already execs
`codex-workspace` (T200). Full suite re-run: 1401 passed / 0 failed (fmt and clippy clean).
