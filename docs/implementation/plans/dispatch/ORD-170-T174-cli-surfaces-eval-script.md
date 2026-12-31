# ORD-170 — T174: The CLI surfaces — `eval` and the REPL, `script` and path-as-command, the default mode, the short aliases

status: queued · milestone: CLI & help restructure (owner design, 2026-12-31) · refs: §17.6 (CLI), §17.7/§21 (the REPL is superseded by the workspace but the eval loop is a surface), §15 `codex-lang`, T115 (`codex run`); owner decisions in `dispatch/INDEX.md` § "CLI & help restructure — owner-accepted (2026-12-31)"; deliverable `tests/CLI-SURFACES-EXIT.md`

## Goal
The interactive family becomes first-class and the bare binary becomes the eval loop:

1. **`codex eval` (short `e`)** — a new top-level command.
   - `codex e '<expr>'` — parse and evaluate one codex-lang expression (the same parser/evaluator and
     `CliHost` `codex run` uses), print the value in the CLI's text form; `--json` prints the JSON
     value. Errors print the usual `CODE: message` line on stderr, exit 1.
   - `codex e` with no arguments, **stdout a TTY** — the **eval REPL loop**: a plain stdio loop (no
     TUI, no reedline, V26): prompt `codex> `, each line parsed and evaluated, the value printed
     (`null` prints nothing), an empty line is a no-op, an error prints its line and the loop
     continues, `:quit` or EOF (Ctrl-D) exits 0. `--json` makes every printed value one JSON line.
   - `codex e` with stdin **not** a TTY and no expression — read stdin and evaluate it as one
     program (this is the path "fed into the eval loop" for a file without a shebang).
   - `codex e -f <file> [args…]` — run a script file (permissible alternative to `script`).
2. **`codex script` (short `s`)** — `codex s <file> [args…]` runs a `.codex` script with `args`
   bound (delegates to `run_script`, same output contract as `codex run`, `--json` accepted);
   `codex run <file.codex>` keeps working as a hidden alias of it.
3. **Path-as-command** — in `main`, when the first positional argument is not a known command and
   names a file (it exists, or ends in `.codex`), run script mode directly:
   `codex path/to/file.codex [args…]`, `codex path/to/file [args…]`.
   - the file's first line is a `#!…` shebang → script semantics (shebang line stripped, `args`
     bound); `#!/usr/bin/env codex` works when the file is executable;
   - an extensionless file **without** a shebang → fed into the eval loop (evaluate the file as a
     program, non-interactively);
   - an unknown first argument that is not a file keeps clap's unknown-command error (exit 2).
4. **The default mode** — bare `codex` with no arguments:
   - stdout a TTY → the eval REPL;
   - stdout not a TTY → the root help on stdout, exit 0 (never blocks a pipe or CI);
   - overrides, highest first: env `CODEX_CLI_MODE` (the palette's automatic env name for
     `cli.mode`) > config key **`cli.mode`** > default `repl`. Values `repl`, `tui`, `help`;
     `tui` hands over to the workspace (`tui` path), `help` prints the root help.
   - add the **`cli` section** to the config palette (`crates/codex-cli/src/config_cmd.rs`
     `SECTIONS`): `cli.mode` (`repl|tui|help`, default `repl`, desc "the default when `codex` is
     run bare"); the palette's env convention then gives `CODEX_CLI_MODE` for free.
5. **Short aliases** — visible aliases on the surfaces: `i` = `tui`, `e` = `eval`, `s` = `script`,
   `j` = `session`, `m` = `mcp`.
6. `--json` on the new surfaces wherever they print a value.

## Scope (allowed paths)
`crates/codex-cli/src/{main.rs,cli.rs,run.rs}` (+ new `repl.rs` / `eval_cmd.rs` if you want them
separate), `crates/codex-cli/src/config_cmd.rs` (the `cli` section), `crates/codex-cli/tests/*`
(new `surfaces.rs`), `docs/implementation/spec/sections/17.6-17-6-cli.md` (the surface forms and
the default-mode sentence), new record `docs/implementation/records/dec/D0308-*.md`,
`tests/CLI-SURFACES-EXIT.md`, this order, `plans/NEXT-STEPS.md`. No `unsafe`; no `unwrap`/`expect`
in library code; temp fixtures only; never edit real rc files.

## Acceptance
1. `codex e '1 + 1'` prints `2` (exit 0); `codex e 'env.HOME'` evaluates the language's env read;
   `codex e '1 + 1' --json` prints `2` as JSON; a bad expression exits 1 with the `CODE:` line.
2. `codex e` on a TTY is the REPL: each line evaluates and prints, an error does not end the loop,
   empty line no-op, EOF/`:quit` exits 0 (exercise it through a pty in a test, or a documented
   stdin seam — the REPL must be a real TTY path, not only the seam).
3. `printf '1 + 1\n' | codex e` (stdin not a TTY) evaluates the piped program and prints `2`.
4. `codex script f.codex a b` binds `args`; `codex s f.codex`; `codex e -f f.codex`; `codex run
   f.codex` all work and print the same result.
5. `./prog` with `#!/usr/bin/env codex` and the exec bit runs via its shebang; `codex ./prog`
   runs as a script; `codex ./notes.codex` runs as a script; `codex ./plain` (no shebang, no
   extension) evaluates the file as a program; `codex ./nope` is a usage error, exit 2.
6. bare `codex` with stdout a pipe prints the root help, exit 0; `CODEX_CLI_MODE=help codex`
   prints help; the mode resolver is unit-tested for `repl|tui|help` and for the env > config >
   default precedence (the `tui` arm need not launch the TUI in tests).
7. `codex i`, `codex e`, `codex s`, `codex j`, `codex m` resolve to the right commands (each
   `--help` exits 0 and names the surface).
8. `codex config list --all` shows `cli.mode = "repl"`; `codex config set cli.mode tui` round-trips.
9. `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test
   --workspace --no-fail-fast` green (prior suite unchanged — existing clap help output tests may
   be updated where the root `about` text changes); exit doc `tests/CLI-SURFACES-EXIT.md`;
   record D0308; `## ACK` / `## RESULT`; commit + push `main`.

Executor: **development** session (sequential, `main`); persona per `AGENTS.md`.

## ACK

ACK — ORD-170 (T174) taken; scope as listed (codex-cli sources, config_cmd
`cli` section, tests, spec §17.6, record, exit doc, NEXT-STEPS).

## RESULT

Delivered on `main`; `tests/CLI-SURFACES-EXIT.md`; record D308; spec §17.6 updated.

- `codex eval` / `e` (expression, stdin program when not a TTY, plain-stdio REPL on a TTY, `-f file
  [args…]`), `codex script` / `s` (hidden `run` alias unchanged), path-as-command (file +
  `.codex`/shebang = script, extensionless = evaluated program, unknown non-file = clap exit 2),
  bare `codex` default mode (env `CODEX_CLI_MODE` > `cli.mode` > `repl`; non-TTY prints root help
  exit 0), palette section `[cli] mode`, visible aliases `i e s j m`.
- `evaluate_source` binds the process environment (`env.NAME`, `env` map, `PATH` as list).
- New tests: `crates/codex-cli/tests/surfaces.rs` (8) + the `eval_cmd` mode unit test; the REPL test
  drives a real pty via `script(1)` and is prompt-driven (no fixed sleeps).
- `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -- -D warnings`
  clean; `cargo test --workspace --no-fail-fast` **1166 passed, 0 failed** (prior 1157 + 8
  surfaces + 1 unit).
- Commit on `main`; push blocked by the approval guard.
