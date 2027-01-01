---
id: "D345"
type: "dec"
title: "T202 (ORD-198) the REPL ergonomics, python/julia-shaped — the root invocation forms (`-e`, `<file>`, `-`, `--check`, `--inspect`, `-q`, `--prompt`, `--workspace`, `--no-startup`, `--no-color`, `--json`), the environment (`CODEX_PATH`, `CODEX_STARTUP`, `CODEX_HISTORY`, `CODEX_COLOR`, `CODEX_HOME`), `init.codex`/`startup.codex`, the REPL commands (`:help`, `:type`, `:load`, `:quit`), history, exit codes 0/1/2/130, `codex.args`"
status: "agreed"
defined_in: "2-R101 §9.4 (the REPL surface, revised); §8.3 (the REPL binary, pythonic/julia-shaped)"
reason: "ORD-198 (T202) delivered; tests/REPL-ERGONOMICS-EXIT.md; results docs/implementation/plans/REPL-ERGONOMICS-RESULTS.md"
refs: ["2-R101", "D308", "D309", "D343", "D344"]
---

ORD-198 delivered; `tests/REPL-ERGONOMICS-EXIT.md` is the acceptance record and
`docs/implementation/plans/REPL-ERGONOMICS-RESULTS.md` the account.

1. **The root invocation** (`crates/codex-cli/src/repl_cmd.rs`, wired in `main.rs::prepare` before
   clap): bare `codex` on a TTY → the REPL (on a pipe still the root help, exit 0); `codex <file>
   [args…]` (a `.codex` file or a `#!` file runs as a script, any other file is evaluated as a
   program); `codex -` reads the program from stdin; `codex -e/--eval '<expr>'`; `codex --check
   [file]` parses only (0 / 1 on a syntax error, nothing on stdout). Options: `-q/--quiet`
   (no banner), `--no-startup`, `--workspace <dir>` (the process chdir's before resolving the
   program), `--prompt <str>` (verbatim; one trailing space added when absent; `''` empties it),
   `--no-color`, `--json` (kept on the REPL surface), `-V/--version`, `-h/--help`.
   Arguments reach the program as `codex.args` **and** `args` (the same list): after the file
   (`codex f.codex a b`), after `--` (`codex -e '…' -- a b`, `codex f.codex -- a b`, `codex - -- a`).
   `codex.args` is a binding on a new `codex` map (`ctx.bind("codex", Map{args})`), so it reads
   `codex.args[0]`; the flat `args` is unchanged.
2. **No `-c`, no Python `-i`; `--inspect` instead.** Per 2-R101 §9.4 the Python spellings were
   dropped from the documented surface: `-e/--eval` is the expression flag; staying interactive
   after a program is `--inspect` (`codex <file> --inspect`, `codex -e '…' --inspect`), which runs
   the program *in the REPL session* and keeps that session's bindings alive. **Reconciliation of
   the order's acceptance row 1** (which still names `-c '…'` and `-i file` from the pre-revision
   table): `-c` is not accepted at all; `-i` is accepted **only** as a hidden alias of `--inspect`
   (`codex -i file` stays interactive; bare `-i` is a usage error, never a REPL flag), and the
   workspace front keeps `i` / `--interactive`. `--json` was dropped in §9.4 but the order's Goal
   lists it as "(kept)", so it is kept here.
3. **The environment.** `CODEX_PATH` (`:`-separated script search path: a bare name given as the
   program, and `:load`, are resolved there when not a local path); `CODEX_STARTUP` (the startup
   file; a missing named file is `E_NOT_FOUND`, a typed error); `CODEX_HISTORY` (the history
   file); `CODEX_COLOR` (`auto|always|never`, read in `help::color_enabled` for `Auto`);
   `CODEX_HOME` (the codex home: the history file lands at `<CODEX_HOME>/history.codex` when
   `CODEX_HISTORY` is unset; else `<state root>/history.codex` — `CODEX_STATE_DIR` →
   `XDG_STATE_HOME/codex` → `~/.local/state/codex`). `CODEX_HOME` did not previously exist in the
   tree; it is defined here as the REPL's home for the history file and documented as such on the
   root page (rather than inventing a second config root beside `CODEX_CONFIG_HOME`).
4. **The startup file.** `~/.config/codex/init.codex` (preferred) else `~/.config/codex/startup.codex`
   — one of the two, init first, never `.rc`; evaluated silently before the REPL; `--no-startup`
   skips it (and `CODEX_STARTUP` with it: the variable is not consulted). A broken startup file is
   a typed error (`<code phase>: the startup file '<path>' failed: …`), reported on stderr with
   its line and position, the REPL does **not** start, exit 1 — never a panic. Startup is a REPL
   thing only: `codex -e`, `codex <file>` and `codex -` do not read it.
5. **The REPL commands.** `:help` (the command list, the startup note, the env), `:type <expr>`
   (evaluates the expression and prints its type name — `Int`, `Str`, `List`, … — without printing
   the value), `:load <file>` (evaluates a file in the session; resolved on `CODEX_PATH`), `:quit`
   (also `:q`, `:exit`), with the language aliases `help`, `exit`, `quit` as whole lines. An
   unknown `:command` is a one-line stderr message and the loop continues. The session holds one
   `Ctx` across lines, so `let x = 41` then `x + 1` works; errors print (`E_…` + `at line:col`)
   and the loop continues; EOF (Ctrl-D) exits 0.
6. **History.** One line per entered line, appended write-through on entry (a crash keeps the
   history), consecutive duplicates collapsed, capped at 1000 lines, read back at the next start
   and rewritten with the new lines. `codex e` on a TTY and `--inspect` share the same file.
7. **Exit codes.** 0 success; 1 a language error (the program failed, a broken startup file, a
   file that cannot be read); 2 usage (an unknown option, `-e` without a value or together with a
   file/`-`, `-` with a file, `--inspect` without an evaluand, a missing program file); 130 SIGINT
   by **default disposition** — the process dies by the signal, which is 128+2=130 for a shell
   (observed `signal = Some(2)` in the test), because the evaluator is not interruptible without
   the language layer changing (out of scope: "the REPL ergonomics, not the language") and the
   workspace forbids `unsafe` (no in-process handler without a new dependency). The error report
   shows the source line and position (`at 3:1`), from the existing language diagnostics.
8. **Help.** `render_root` is the python/julia-shaped page: USAGE (the seven forms), OPTIONS (the
   root flags), REPL COMMANDS, then SURFACES and DOMAINS unchanged, and CONFIGURATION extended
   with the five new variables. The `eval` surface page (`codex e --help`) carries the forms, the
   flags (`--prompt`, `--no-startup`, `-q/--quiet`, `--workspace` are accepted on `e` too), the
   env, the startup file and the exit codes. `codex e`'s REPL is the same loop (`repl_cmd`), so
   the commands, history, startup and prompt behave identically; `--check` and `--inspect` are
   root forms.
9. **Carried.** Not in this order: the pty behaviour of the REPL (no readline editing — plain
   stdin lines; the terminal is not put in raw mode), a SIGINT handler that clears the line and
   keeps the session (needs an interruptible evaluator), `codex-lang` changes (none made), and the
   verb move / libexec layout (ORD-200).
