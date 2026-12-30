# ORD-115 — T115: `codex run` — L0/L1 execution, external calls, line streams, redirects, `--dry-run`

status: queued for the development session · milestone: M1.5 · refs: M1.5-DoR D6; spec §8.7 (L0/L1
table, `codex run script.codex args…`, `#!/usr/bin/env codex-run`, redirection syntax), §8.6 (typed
argv), §8.4 (pipelines `|>` / `->`), §8.11/§8.12 (no shell; the caller's env), §17.3 (`E_BUDGET`,
`E_VALIDATION`, `E_NOT_FOUND`, `E_TOO_LARGE`); ORD-112/113/114 RESULT

## Goal
`codex run <script.codex> [args…]`: parse + evaluate a script with the stdlib and print its value;
a call resolving to **`bin.<name>`** executes an external binary **argv-only, never a shell**;
**L1** line-stream pipelines (`xs |> bin.grep(pat) |> bin.wc(-l)`); `cmd && cmd` / `||` execution
chains with the language's short-circuit; redirections `<`, `>`, `>>` on external commands;
`--json`; `--dry-run`; errors as `CODE: message` + span, exit 1. No grants/sandbox/job-shim
(M4/M5 — M1.5 runs the owner's own script, recorded); no `set` writes (T116); no `each`.

## Scope (allowed paths)
`crates/codex-cli/src/{run.rs, cli.rs, main.rs}`, `crates/codex-cli/tests/run_cli.rs`,
`crates/codex-lang/**` (a `Host` trait + cmd/external-call AST evaluation + stream value),
this order file, one line in `plans/NEXT-STEPS.md`.

## What to build

- **CLI**: `codex run <script.codex> [args…]` (new subcommand; follow the CLI's existing error
  conventions). Read the script, **strip a leading shebang line** (`#!…`, e.g.
  `#!/usr/bin/env codex-run`), parse, evaluate in a `Ctx` with the stdlib + registry (T113/T114),
  script arguments exposed as **`args`** (`List<Str>`, empty when none — record), print the final
  value in the canonical text form (newline-terminated; `Null` prints nothing — record), `--json`
  prints the JSON form (record the mapping for units/errors). An uncaught error → `CODE: message`
  (with `line:col` from the span) on stderr, **exit 1**; `E_BUDGET` the same. Exit 0 on success.
- **`Host` trait in `codex-lang`** so the evaluator stays pure: `run_external(bin, argv, stdin) ->
  { status, stdout, stderr }`; the CLI implements it with `std::process::Command` — argv vector
  only, **never a shell**, no glob expansion, cwd = the process cwd, the process env passed through
  (the owner's env; §9.6 is the daemon's view, not this), stdin closed unless piped, **stdout
  capture cap** (suggest 8 MiB → `E_TOO_LARGE`, record the number; stderr capped too, keep the
  tail for the error message).
- **Resolution `bin.<name>`** (§8.7 L0): a call/postfix path `bin.ls(...)` (and the pipeline
  target `|> bin.wc(-l)`) resolves to the external binary named `wc`/`ls` (PATH lookup like
  `which`; missing → `E_NOT_FOUND` naming the binary). Arguments: Str/Int/Float/Size/Duration →
  their text form, Path-ish → Str, flag atoms (`-l`, `--color=auto`) as written, List[Str] →
  repeated args (record), `Bool` → refuse `E_TYPE`; **no shell quoting ever** (each argument is one
  argv entry).
- **L0 stdout → value**: the command's stdout as a `Str` (trailing newline trimmed? record the
  rule — suggest: exactly the bytes as a Str; printing adds nothing), stderr ignored unless
  non-zero. **Non-zero exit → `EvalValue::Error`** with the status and a stderr tail in the
  message (choose the code among the catalogue — `E_VALIDATION` with the status, or a `Status`
  variant mapped like `E_SHAPE`'s interim; record the decision and the wire mapping).
- **Cmd statements + L1**: the parser's `cmd_stmt` form (`cmd && cmd`, `cmd || cmd`, redirects) is
  evaluated now: run the command; status 0 → `true`, else `false`; `&&`/`||` short-circuit on the
  status (left error stops); `!`/`not` negates. A **line stream** value (Str with newlines / List
  of lines / the `lines` result) piped into `bin.*` is fed on stdin, one line each; the result is
  the command's stdout as lines (List<Str> or a `Stream`-like value — decide, record how it
  prints: lines joined by `\n`). `dir |> bin.grep(pat) |> bin.wc(-l)` must work with `dir` a
  List<Str> from the stdlib (or `split`/`lines`).
- **Redirections** `<`, `>`, `>>` on external commands (§8.7 syntax from v3.9): `<` file → stdin;
  `>` truncate / `>>` append stdout to a file (create 0600, tilde-expanded); a **write** must pass
  the same containment refusals the write gate applies to managed paths (reuse
  `codex-write`'s refusals/path rules if they are reachable from `codex-cli`; otherwise a minimal
  list — `/nix/store`, the codex state dir, read-only system trees — and say so). Record that the
  full gate-routed redirect is T116's `set` work; no grant system yet.
- **`codex run --dry-run`**: evaluates but prints the planned external invocations (argv, cwd,
  stdin/redirect targets) instead of executing them, and prints the final value as usual
  (external calls return a placeholder — decide what the script sees so it can still finish;
  record; T116 extends `--dry-run` to `set` plans).
- **Tests** (`crates/codex-cli/tests/run_cli.rs`, temp HOME/XDG, built binary): print value +
  `--json`; error → `CODE: message` + span on stderr, exit 1; `args` binding; shebang stripped;
  `bin.echo("hi")`, `bin.printf("%s\n", "a")`; L1 pipeline `lines |> bin.grep("x") |> bin.wc(-l)`
  returning the count; non-zero exit → error value and exit 1; `cmd && cmd` / `||` short-circuit
  (a `false`/`true` shell builtin or `bin.false`/`bin.true`); redirects `<`, `>`, `>>` write/read a
  temp file and refuse `/nix/store`; `--dry-run` prints argv and does not execute; a script with
  `while true {}` → `E_BUDGET`, exit 1; stdout cap (a script calling `bin.yes` with a tiny cap is
  not practical — test the cap by unit-testing the runner with a lowered limit).
  Also a small `codex-lang` unit test for the `Host` trait with a fake host (argv assembly, no
  shell metacharacter splitting: `bin.echo("a; b")` passes one argument `a; b`).

## Acceptance
`cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`
green (515 prior tests unchanged); no new `unsafe`; append `## ACK` / `## RESULT` (decisions: `args`
binding, shebang strip, print/null/json rules, `Host` trait shape, stdout/stderr caps, non-zero
status code + wire mapping, stream value shape, redirect containment list, `--dry-run` semantics);
commit + push `main`.

Executor: the **development** session (sequential, `main`); persona per `AGENTS.md`.
Env: host macOS arm64, cargo 1.101; repo `main` at `ba14fa8` (T114) — 515 tests green; the CLI
has `get`, `tree`, `set`, `rollback`, `fn`; `codex-lang` has the evaluator, budget, `fn_store`,
`stdlib` (incl. `exists`/`read`/`which`, `re_match`, `lines`, `split`); CI runs ubuntu + macOS + docs.

## ACK
