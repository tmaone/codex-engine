# T174 — The CLI surfaces (`eval`/REPL, `script`, path-as-command, default mode): sign-off (2026-12-31)

**Status:** closed · **Order:** ORD-170 (T174) · **Tests:** 1166 passing · **Exit:**
`tests/CLI-SURFACES-EXIT.md` · **Decisions:** D0308 · commit `1ae9d2f`

## What landed
- `codex eval` / `e`: one-shot expression (`'1 + 1'` → `2`), `--json`; no args on a TTY → the
  eval REPL (`codex> ` prompt, errors don't end the loop, `:quit`/EOF exit 0); stdin not a TTY
  → the piped program is evaluated; `-f <file>` runs a script. New `eval_cmd.rs` (217 lines).
- `codex script` / `s <file> [args…]`: `run_script` with `args`; `codex run` kept as hidden alias.
- Path-as-command: a first positional that is a file runs it (`.codex` or `#!` → script
  semantics with the shebang stripped; extensionless without shebang → evaluated as a program);
  `#!/usr/bin/env codex` works when executable; unknown non-file arg keeps the exit-2 usage error.
- Default mode: bare `codex` → REPL on a TTY, root help on stdout (exit 0) otherwise; precedence
  `CODEX_CLI_MODE` > `cli.mode` > `repl`; new `[cli] mode` palette section.
- Shorts `i e s j m` (visible aliases). Spec §17.6 amended.
- Bonus from the order's needs: `env.NAME` now binds in `codex run` scripts as well as `eval`.

## Verification
fmt clean, clippy `-D warnings` clean, **1166 passed / 0 failed** (1157 + 9: `surfaces.rs` 425
lines + palette round-trip), exit doc rows 1–9 PASS. The REPL test is prompt-driven through a
pty (the first sleep-based version flaked under full-suite load; fixed in the same commit).

## Carried
- the root help is still clap's flat listing — the domain tree and the custom renderer are
  ORD-171 (next);
- `eval` is an expression/program surface only: no graph-read builtin added to `codex-lang`
  (that would be a language change, not part of this order).

## Next
ORD-171 (T175): the domains + the help.
