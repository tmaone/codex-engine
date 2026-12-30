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

Accepted and implemented on branch `main` (development session, sequential). Persona: Principal
Rust Architect (evaluator/host boundary, CLI, redirect refusals) + Principal Data Scientist
(fake-host and end-to-end test tables).

## RESULT

Implemented T115: `codex run <script.codex> [args…]` in `crates/codex-cli/src/{run.rs,cli.rs,main.rs}`,
the `Host` boundary in `crates/codex-lang/src/host.rs`, and external-call/cmd/stream/redirect
evaluation in `crates/codex-lang/src/eval.rs`. No grants/sandbox/job-shim (owner's own script),
no `set`/each (T116+), no new dependency, no new `unsafe`.

### Decisions

- **`args` binding**: a `List<Str>` bound as `args` in the root scope before evaluation; empty list
  when no trailing arguments. Values are the exact argv strings after the script path; flags after
  the script that are not `--json`/`--dry-run` are passed through to `args`.
- **Shebang strip**: a leading `#!…` line is **blanked** (its newline is kept), not removed, so
  parse/evaluation spans keep their original `line:col` numbers (`codex run` line 2 errors report
  `2:1`). A shebang-only script becomes an empty program (`null`, exit 0).
- **Print rules**: text output is newline-terminated except `Null` (prints nothing) and an empty
  `Str` (prints nothing). A `Str` is printed verbatim; a newline is appended only when it does not
  already end in `\n`. A non-empty `List<Str>` is printed as lines joined by `\n` plus a trailing
  newline. Other values use `to_text()` plus a newline. `--json` prints one compact JSON value plus
  newline: `Null/Bool/Int/Float/Str/List/Map` map naturally; `Size`/`Duration`/`Percent`/`Regex`/
  `CellPath`/`Opaque`/`Closure`/`Error` become their text as a JSON string; non-finite floats are
  strings; a successful run never has an error value. Errors stay `CODE: message` + optional
  `  at line:col` on stderr, exit 1 (`E_BUDGET` the same); the CLI's existing renderer is reused.
- **`Host` trait shape**: `run_external(&mut self, bin: &str, argv: &[String], stdin: Option<&[u8]>)
  -> Result<ExternalOutput, EvalError>` where `ExternalOutput { status: i32, stdout: Vec<u8>,
  stderr: Vec<u8> }`; `status` is the exit code (signal → `128 + signal`). Two defaulted redirect
  methods (`read_redirect(path)`, `write_redirect(path, append, bytes)`) refuse with
  `E_VALIDATION` unless a host implements them, so a fake host only needs `run_external`.
  `Ctx::set_host(Box<dyn Host>)` installs the host; without one, `bin.*` is `E_NOT_FOUND` naming
  the binary.
- **External resolution/argv**: `bin.<name>(args)` and bare `bin.<name>` (zero argv) resolve to the
  external binary `<name>` when the base identifier `bin` is not lexically bound; a Map field
  still wins scope-first. `cmd_stmt` (`ls -l`, `printf … > file`) runs its verb as an external
  binary with its argument atoms and returns the status Bool. Arguments are converted to one argv
  entry each: `Str` as-is, `Int`/`Float`/`Size`/`Duration`/`CellPath` via text, flag atoms as
  written, `List<Str>` as repeated argv entries; `Bool` and other shapes are refused `E_TYPE`.
  Named arguments are refused `E_TYPE`; there is never shell quoting, splitting, glob expansion
  or interpolation. `std::process::Command` is invoked with an argv vector only.
- **L0 output / non-zero**: direct `bin.*` in value context returns stdout bytes decoded lossily as
  UTF-8 `Str` (exactly the bytes, including a trailing newline; no trimming); stderr is ignored on
  success. Non-zero exit is an error value with code **`E_VALIDATION`** (wire `ErrorCode::Validation`)
  and message ``command `<bin>` exited with status N`` plus `; stderr: <tail>`; the tail keeps the
  last 4096 characters after trimming trailing whitespace. Missing binaries are `E_NOT_FOUND`
  naming the binary (host spawn `NotFound`).
- **External caps**: stdout capture cap **8 MiB** (`STDOUT_CAP = 8 * 1024 * 1024`), enforced while
  reading by the CLI host → `E_TOO_LARGE`; stderr cap **8 MiB**, keeping the tail for the error
  message (not an error itself); stdin `<` file read uses the same 8 MiB cap → `E_TOO_LARGE`.
  Lowered-limit unit test in `run.rs` (`CliHost::with_limits(false, 2, …)`) verifies
  `E_TOO_LARGE` without running `yes`.
- **Cmd statements and status chains**: `cmd_stmt` returns `Bool(status == 0)`, writes redirects,
  returns `true`/`false` (stderr ignored). `bin.*` operands of `&&`/`||` and of `!`/`not` are
  evaluated in **status context** (status 0 → `true`, non-zero → `false`, no non-zero error), so
  `bin.false && bin.true` short-circuits to `false`, `bin.true || bin.false` short-circuits to
  `true`, and `!bin.false` is `true`; an execution error still stops the chain. Standalone
  `bin.false` remains the non-zero error above. Bare `cmd && cmd` with shell verbs is not grammar
  (the parser's `cmd_stmt` is one verb; the chain test form is `bin.false`/`bin.true` expressions,
  as in the order's test note).
- **L1 line stream value**: a **`List<Str>`** (no new value variant). Left pipeline input: a `Str`
  is fed verbatim; a `List<Str>` is fed as lines joined by `\n` with a trailing newline; anything
  else is `E_TYPE`. An external call in a pipeline (`lines |> bin.grep(p) |> bin.wc(-l)`) takes the
  left value on stdin and returns stdout split by lines (`str::lines()`, List<Str>); a non-zero
  exit is the same `E_VALIDATION` error. List<Str> prints as lines joined by `\n` + newline, so
  `wc -l`'s `       2\n` prints as that line (tests trim to compare the count).
- **Redirects**: `<` reads the target into stdin (overrides a piped stdin when both are present);
  `>` truncates and `>>` appends stdout to the target (created with mode 0600, existing mode kept).
  Targets are evaluated as `Str` (a non-Str is `E_TYPE`), `~/` is expanded from `HOME` (`~` alone
  and `~user` are refused `E_UNSAFE_PATH`), relative paths resolve against the process cwd, and
  `..` components are refused `E_UNSAFE_PATH`. Stdout redirect consumes the captured stdout:
  value context returns `""`, stream context returns `[]`, Cmd statement still returns status.
  `!>`, `!>>`, `:>`, `:>>` are not implemented in T115 and return `E_VALIDATION` naming the
  limitation. Redirects apply to the statement's external command; on a non-external expression
  the leftover redirect is `E_VALIDATION`.
- **Redirect containment**: the CLI host reuses `codex_write::Refusals::classify` with
  `FileMeta` of the resolved target (or a synthetic 0600 regular meta for a new file) and
  `Op::Set`, so `/nix/store` (`E_MANAGED`), macOS preferences domains, SIP-protected paths,
  elevation-required system directories, Homebrew kegs, root-owned 0444 files, non-regular targets
  and hard links are refused with the write gate's codes; in addition the codex state directory
  (`StateDir::resolve`) is refused `E_FORBIDDEN`. Codes are mapped 1:1 into `EvalErrorCode`
  (`E_TOO_LARGE`, `E_UNSAFE_PATH`, `E_FORBIDDEN`, `E_MANAGED`, `E_NEEDS_ELEVATION`,
  `E_NOT_WRITABLE` added with wire mappings). The full gate-routed redirect (adapter/containment
  roots and grants) stays T116's `set` work; this is the minimal refusal list recorded here.
- **`--dry-run`**: the script is fully evaluated, but the CLI host prints each planned invocation
  as `dry-run: bin.<name> argv=[…] cwd=<abs> stdin=<none|N bytes>` and each redirect plan as
  `dry-run: stdin < <path>` / `dry-run: stdout >|>> <path>`; it executes nothing and writes
  nothing (write containment is still checked before planning). External calls return a placeholder
  `ExternalOutput { status: 0, stdout: [], stderr: [] }`, i.e. empty `Str` in value context, empty
  `List` in stream context, `true` in status context, so the script finishes and prints its final
  value as usual after the plan lines. T116 extends `--dry-run` to `set` plans.
- **Budget**: external output charges the heap meter (`stdout` length and per-line chars);
  `while true {}` hits `E_BUDGET` at 10M steps with a span and exits 1.
- **Error code catalogue**: `E_ENCODING`, `E_TOO_LARGE`, `E_UNSAFE_PATH`, `E_FORBIDDEN`,
  `E_MANAGED`, `E_NEEDS_ELEVATION`, `E_NOT_WRITABLE` added to `EvalErrorCode` with `as_str` /
  `to_wire_code` / `from_wire`; `into_result` maps them to the matching `ErrorCode`.

### Tests / gates

`crates/codex-lang/tests/host.rs` (5 tests): fake host argv assembly without shell splitting or
globbing, Bool argument refusal, L0 value/non-zero/status chains, L1 line-stream stdin/stdout
and List<Str> result, missing host error. `crates/codex-cli/tests/run_cli.rs` (9 tests): value and
`--json` printing, null, args binding + shebang line preservation, error code/message/span and
`E_BUDGET`, `bin.echo`/`bin.printf` argv-only, L1 grep/wc pipeline, non-zero/stderr tail/missing
binary/status chains/short-circuit side-effect check, `<`/`>`/`>>`/Cmd redirects and mode 0600,
`/nix/store` refusal, `--dry-run` plan + no execution, stdlib through `codex run`. `run.rs` unit
tests (2): lowered stdout cap → `E_TOO_LARGE`, shebang blanking. Workspace: **531 passed, 0
failed** (515 prior unchanged + 16 new); `cargo fmt --all -- --check` clean;
`cargo clippy --workspace --all-targets -- -D warnings` clean; no new `unsafe`. Committed on
`main`; push blocked by the unattended remote-write guard and reported to the user.
