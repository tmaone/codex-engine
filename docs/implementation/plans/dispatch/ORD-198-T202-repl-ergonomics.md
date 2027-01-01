# ORD-198 — T202: the REPL binary, pythonic/julia-shaped — flags, env, `startup.codex`, REPL commands, args, exit codes

status: queued · milestone: M9.5 (2-R101 §8.3; the `codex` front's default mode) · refs: 2-R101 §8.2–§8.3; D308 (the eval surface), D309 (the help registry); ORD-196 (the front on `codex-client`)

**Scope note:** the REPL *ergonomics*, not the language: the flags, env vars, the startup file,
the small REPL command set, script arguments and exit codes that `python`/`julia` give a user;
the language itself (`codex-lang`) is unchanged.

## Goal

1. **Invocation** (revised, 2-R101 §9.4) — `codex` (bare, TTY) → interactive REPL;
   `codex <file>` → evaluate the file (args after `--` land in `codex.args`); `codex -` → read
   the program from stdin; `codex -e/--eval '<expr>'` → evaluate the expression (no `-c`);
   `codex <file> --inspect` → stay in the REPL after the file (the python `-i` is renamed:
   `codex i` / `--interactive` is the workspace front); `codex --check [file]` → parse/compile
   only, exit 1 on a syntax error; `-q` quiet, `-V`/`--version`, `-h`/`--help`, `--no-startup`,
   `--workspace <dir>`, `--prompt <str>` (the prompt symbol; `--prompt ''` empties it — nice to
   have, not first class), `--no-color`. **Not in the REPL**: `-m`, `-l`, `--rc`, `--json`
   (machine output stays on the domain verbs).
2. **Environment** — `CODEX_PATH` (search path), `CODEX_STARTUP` (a startup file path),
   `CODEX_HISTORY` (history file), `CODEX_COLOR`, `CODEX_HOME` (the existing); documented in the
   help page and in `codex --help`.
3. **The startup file** — `~/.config/codex/startup.codex` (the owner's `default.codex` is the
   accepted alternative name; **not** `.rc`), evaluated silently before the REPL if present;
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
2. `--no-startup` / `CODEX_STARTUP` behave as documented; the startup file (`startup.codex`) is silent.
3. `:help`, `:type`, `:load`, `:quit` work; history is written and read back.
4. Exit codes: 0, 1 (program error), 2 (usage), 130 (SIGINT); the error report carries the line
   and position.
5. The help page and `codex --help` document the flags and env.
6. `cargo fmt --check`, `clippy --workspace --all-targets -- -D warnings`, `cargo test
   --workspace --no-fail-fast` green; exit doc; record D0345; `## ACK` / `## RESULT`; commit +
   push `main`.

Executor: **development** session (sequential, `main`); persona per `AGENTS.md`.

## ACK

## RESULT
