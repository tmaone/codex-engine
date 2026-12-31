---
id: "D308"
type: "dec"
title: "T174 (ORD-170) CLI surfaces: codex eval/e (expression, stdin program, plain-stdio REPL on a TTY, -f script), codex script/s with hidden run alias, path-as-command (file + .codex/shebang = script, extensionless = program), bare codex default mode (CODEX_CLI_MODE > cli.mode > repl; non-TTY prints root help exit 0), cli palette section (cli.mode), short aliases i/e/s/j/m, env.NAME bound in evaluate_source"
status: "agreed"
defined_in: "17.6 CLI"
reason: "ORD-170 (T174) delivered; tests/CLI-SURFACES-EXIT.md"
refs: ["17.6", "17.7", "21", "15", "T115"]
---

ORD-170 delivered; `tests/CLI-SURFACES-EXIT.md`.

- `codex eval` (alias `e`): one expression → text or `--json`; no args on a TTY → plain stdio REPL
  (`codex> `, null prints nothing, empty no-op, error continues, `:quit`/EOF exit 0); stdin not a
  TTY → program from stdin; `-f file [args…]` → script. `codex script` (alias `s`); `codex run`
  hidden but working. Path-as-command: known commands win; a file runs (`.codex`/shebang → script
  with `args`; extensionless → evaluated program); unknown non-file → clap exit 2.
- Default mode: bare `codex` → `CODEX_CLI_MODE` > `cli.mode` > `repl`; non-TTY → root help exit 0.
- Palette `[cli] mode` (`repl|tui|help`, default `repl`) in `config.toml`; `palette_string` reads
  it env → file → default.
- Aliases: `i` tui, `e` eval, `s` script, `j` session, `m` mcp (visible).
- `evaluate_source` binds the process environment: flat `env.NAME` (for the ALL_CAPS `EnvRead`,
  SR-06), the `env` map for `env.NAME` member reads, `PATH` as a list split on `:`.
- Spec §17.6 updated with the surface forms, aliases and the default-mode sentence.
