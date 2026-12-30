# ORD-116 — T116: writes from the language — `set <addr> (=|+=|-=) expr` through the gate

status: queued for the development session · milestone: M1.5 · refs: M1.5-DoR D7; spec §8.5 (set
statement), §8.7 ("writes go through `set` (the gate), never a `write()` call"), §24.5/§24.8 (gate
refusals, E_CONFLICT re-plan), §9.x addresses (`config."<file>"<.path>`, `shell.fish.config.<path>`,
`shell.fish.confd.<name>.<path>`, `shell.fish.functions.<name>`); ORD-105/107/108 (gate, CLI
addresses, rollback), ORD-115 RESULT (Host trait, cmd/redirect handling, `--dry-run`)

## Goal
The language's write path: `set config."~/.config/fish/config.fish".PATH = [...]` (and `+=`/`-=`,
optional `set` keyword form already parsed as `Assign { set: true, .. }`) resolves the address
**exactly as the M1 CLI** does, plans through the write gate (`codex-write`), commits (one re-plan
on `E_CONFLICT`), honours `codex run --dry-run`, and surfaces a refusal as `EvalValue::Error`
(the script may stop; the CLI prints `CODE: message` and exits 1). No new grant model (M4/M5);
`each` stays unimplemented unless trivial (record); no writes outside the gate.

## Scope (allowed paths)
`crates/codex-lang/**` (evaluator: `set` statement on a cell-path target; a `Host` write method),
`crates/codex-cli/src/{write.rs, run.rs}` (expose the address parser + plan/commit helpers to
`run.rs`; the real host impl), `crates/codex-cli/tests/run_cli.rs` (or a new `run_set_cli.rs`),
this order file, one line in `plans/NEXT-STEPS.md`.

## What to build

- **Address from the AST target**: the target of a `set` statement is a cell path
  (`config."~/.config/fish/config.fish".PATH`, `shell.fish.config.paths`,
  `shell.fish.confd.<name>.<path>`, `shell.fish.functions.<name>`, `env.PATH`? — the M1 CLI's
  accepted set, nothing more). Derive the address text from the target's **source slice**
  (spans are in the AST; the original source is available) and pass it to the **CLI's existing
  address parser** — refactor `codex-cli/src/write.rs` so its address parsing / plan / commit
  helpers are callable from `run.rs` (pub(crate) or a module split; no behaviour change for the
  `codex set` / `codex rollback` CLI — existing tests must stay green).
- **`Host` write hook in `codex-lang`**: e.g. `Host::write_cell(addr: &str, op: AssignOp, value:
  &EvalValue) -> Result<WriteOutcome, EvalErrorInfo>`; a default implementation returns
  `E_VALIDATION` ("writes are not available in this host") so pure tests can use a fake host that
  records calls (argv-style unit test: address text, op, value). The evaluator evaluates the
  value expression first (a failing value expression → its error, no write attempted), converts
  `EvalValue` → `DataValue` (units/errors mapped as T111 decided), then calls the host. `set` as a
  statement yields `null` on success? or the committed value? — decide and record (suggest: the
  value written, or `null`; the script's last expression is what `codex run` prints).
  `+=`/`-=` map to the CLI's append/remove semantics exactly (`Op::SetAppend` / `Op::SetRemove`
  on the cell, as `codex set … +=` does). A plain `=` maps to `Op::Set` (the gate's whole-value
  set). Non-cell-path targets (`set x = 1` without `set` keyword is a local assignment — T112;
  with the keyword on a bare identifier: decide — record; suggest: `set` on a bare identifier is
  `E_VALIDATION` "not a cell address").
- **Host implementation in `run.rs`**: call `codex_write::plan_write` (the same `CommitOptions`
  the CLI builds — state dir from `CODEX_STATE_DIR`/XDG as `commit_options()` does), on success
  `commit_request` with the CLI's `CommitRequest`; **one re-plan on `E_CONFLICT`** (the CLI's
  `should_replan` rule); any `CodexError` → the `EvalErrorInfo` with its `CODE: message` text
  (e.g. `E_NOT_FOUND`, `E_UNSUPPORTED`, `E_VALIDATION` W2, `E_CONFLICT` after the re-plan,
  `E_MANAGED`); `--dry-run`: print the plan like the CLI's dry-run does (cell, file, op, anchor,
  warnings — one line per plan, `dry-run:` prefix; keep the `codex set --dry-run` JSON shape
  available in RESULT) and do **not** commit; the script continues as if it succeeded (record
  the value the statement yields under `--dry-run`).
- **Tests** (through the built binary with a temp HOME/XDG/CODEX_STATE_DIR, plus a
  `codex-lang` fake-host unit test):
  - a script that `set`s a fish PATH append on a temp config file through the gate: file edited,
    comments intact, a commit exists (`codex rollback <addr>` reverts it — run the rollback CLI in
    the test or check the state dir/epoch file);
  - `+=` list append then `-=` removal; `=` whole-value set; a script setting a value from a
    computed expression (stdlib: `split`/`filter`/`sort`) — the M1.5 exit script's shape;
  - a refusal (a read-only/unsupported target, e.g. `config."…json".nope` missing key) → the
    script stops, stderr `E_…: …` with span, exit 1, file unchanged;
  - `--dry-run`: plan printed, file unchanged, exit 0;
  - `E_CONFLICT` path: a unit test with a fake host or a race test is optional — at least the
    `should_replan` path is exercised via the CLI helper if cheap (record what was tested);
  - existing `codex set` / `rollback` CLI tests unchanged and green.
- **Docs**: RESULT records the address grammar accepted in scripts (must equal the CLI's),
  statement value, dry-run semantics, the error mapping, and whether `each` was left out.

## Acceptance
`cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`
green (531 prior tests unchanged); no new `unsafe`; append `## ACK` / `## RESULT`; commit + push
`main`.

Executor: the **development** session (sequential, `main`); persona per `AGENTS.md`.
Env: host macOS arm64, cargo 1.101; repo `main` at `b8b550d` (T115) — 531 tests green;
`codex-cli` has `run.rs` (Host impl), `write.rs` (CLI addresses/plan/commit); `codex-write` has
`plan_write`/`commit_request`; CI runs ubuntu + macOS + docs on every push.

## ACK

Accepted and implemented on branch `main` (development session, sequential). Persona: Principal
Rust Architect (evaluator/host write boundary, CLI address/plan/commit refactor) + Principal Data
Scientist (through-the-gate and refusal test tables).

## RESULT

Implemented T116: `set <addr> (=|+=|-=) expr` in `crates/codex-lang` (parser quoted address
segments, `Host::write_cell`, evaluator statement, source-slice address extraction), the real host
write hook in `crates/codex-cli/src/run.rs`, and the shared gate helper in
`crates/codex-cli/src/write.rs`. No new dependency, no new `unsafe`, no grants/sandbox/job-shim
(M4/M5), no writes outside the gate, no `each` (left unimplemented).

### Decisions

- **Address grammar accepted in scripts** is exactly the M1 CLI's: whatever the target's source
  slice spells is passed verbatim to `write::resolve` (`config."<file>".<path>`,
  `shell.fish.config.<path>`/`shell.fish.config.paths`, `shell.fish.confd.<name>.<path>`,
  `shell.fish.functions.<name>`); roots/addresses the CLI parser rejects (e.g. `env.PATH`) are
  rejected the same way (`E_PARSE`). A **quoted member segment** (`config."…"`) was missing from
  the parser's postfix step; it is now accepted after `.` (plain string only), and `writer.rs`
  already quotes non-identifier segments so `write_canonical` round-trips the address. The parser
  change is limited to `.` followed by a `Str` token. With `Ctx::set_source` set (the CLI does this
  for `codex run`), the target's exact source slice is used; pure/fake hosts without a source get
  a structural fallback that produces the canonical address text with quoted non-plain segments.
- **`set` on a bare identifier** (`set x = 1`) is refused before the host call with
  `E_VALIDATION` "`set` requires a cell address, not the local binding `x`" (span at the target,
  e.g. `1:5`), distinct from a plain local assignment `x = 1` which stays T112. Non-`Str` target
  shapes are rejected the same way.
- **Evaluation order and value**: the value expression is evaluated **before** address resolution
  and host invocation; a failing value expression returns its own error and attempts no write.
  The value is converted `EvalValue → DataValue` via T111's `to_data_value` (unit conversions are
  T111's; closures and other non-data values are `E_VALIDATION` and attempt no write). A
  successful `set` statement yields **`null`** (also under `--dry-run` and `Unchanged`), consistent
  with local assignment; `codex run` prints the script's final value as usual.
- **Operators**: `=` → `Op::Set` (whole-value set); `+=` → `Op::SetAppend`; `-=` → `Op::SetRemove`
  — the same ops `codex set … =|+=|-=` builds. `break_link` is false for language writes (no
  flag in `set` syntax).
- **`Host::write_cell`**: `fn write_cell(&mut self, addr: &str, op: AssignOp, value: &DataValue)
  -> Result<WriteOutcome, EvalError>`; `WriteOutcome::{Committed, Unchanged, DryRun}` is exported
  from `codex-lang`. The default implementation returns `E_VALIDATION` "writes are not available
  in this host"; with no host installed the evaluator returns the same message. Fake hosts only
  implement what they need (the T115 fake host continues to compile unchanged). Host failures are
  attached at the statement span (`1:1` for a one-line `set`).
- **Gate integration / refactor**: `write.rs` now exposes `pub(crate) fn set_cell(addr, op,
  value: DataValue, dry_run, break_link) -> Result<SetOutcome, CodexError>` and
  `SetOutcome::{Committed { record, warnings }, Unchanged { file }, DryRun { plan }}`. It resolves
  the address with `AddressEnv::from_env()`, builds `WriteTarget`/`PlanOptions` as before, calls
  `plan_write`, then `commit_options()` (the CLI's `CODEX_STATE_DIR`/XDG state discovery) and
  `commit_request`; a CAS `E_CONFLICT` before rename is re-planned **once** using the existing
  `should_replan` rule (post-rename `overwritten_by_other`, a second conflict, and non-Conflict
  errors surface). `run_set` now calls `set_cell` and formats the three outcomes exactly as
  before; `codex set` / `codex rollback` output/behaviour is unchanged and their tests stay green.
  `run.rs`'s `CliHost::write_cell` maps `AssignOp` → `Op`, calls `set_cell`, and maps any
  `CodexError` to an `EvalError` via `EvalErrorCode::from_wire` with the payload's message (so
  `E_NOT_FOUND`, `E_UNSUPPORTED`, `E_VALIDATION` W2, `E_CONFLICT`, `E_MANAGED`, … keep their
  codes; the CLI renderer then prints `CODE: message` + span and exits 1). `E_PARSE`,
  `E_UNSUPPORTED`, `E_CONFLICT` were added to `EvalErrorCode` with wire round-trips.
- **`--dry-run`**: `CliHost` passes `dry_run = true` into `set_cell`; the gate plans (and validates
  the address/refusals) but never builds commit options or commits. `CliHost::write_cell` pushes
  `codex_write::render_plan(&plan)` lines (each line joins the existing plan output; the first
  carries the `dry-run:` prefix, then cell/file/op/anchor/warnings and `nothing written
  (dry-run)`) before the script's final value; the statement yields `null` and the script
  continues as if it succeeded. `codex run --dry-run --json` still prints the plan lines followed
  by the JSON final value (the plan itself is text in `run`); the `codex set --dry-run --json`
  shape is unchanged (`WritePlan::to_json`, e.g. `{"dry_run":true,"file":…,"op":…,"cell":…,
  "anchor":…,"warnings":[…]}`, still available through the existing `codex set` CLI). Nothing is
  written and no epoch/state is created.
- **Commit outcomes in scripts**: on `Committed` or `Unchanged` the script continues silently
  (no `committed:` line is printed by `codex run`; the write is recorded in the state dir);
  a refusal/error stops the script with `CODE: message` + `at line:col` on stderr, exit 1, file
  unchanged. Note from the M1 gate (verified while testing): adding a missing key to an existing
  JSON object is an **add** in the M1 adapter, not a refusal; refusal tests use `/nix/store`
  (`E_MANAGED`) and a missing target file (`E_NOT_FOUND`, M1 never creates files). A state-dir
  redirect refusal from T115 is unchanged.
- **`each`**: left out (no implementation) — T116 is `set` only; `each` remains gated for a later
  order.

### Tests / gates

`crates/codex-lang/tests/host.rs` (+3): fake write host records address/op/DataValue for
`config."…".PATH +=`, `shell.fish.config.paths = [...]` (statement yields `null`), and
`shell.fish.confd.tools.parser = "x"`; bare `set x = 1` refused with no host call; failing value
expression and closure conversion never write; default write hook refuses. New
`crates/codex-cli/tests/run_set_cli.rs` (4): fish append/remove/computed expression through the
gate with comments intact and commit/epoch created; `codex rollback` of the script's address
restores the original file; refusals (`/nix/store` `E_MANAGED`, missing file `E_NOT_FOUND`, bare
`set x` `E_VALIDATION`, failing value) stop with `E_…:` + span, exit 1, file unchanged, no epoch;
`--dry-run` prints the plan lines + final value, file unchanged, no commit. `should_replan` is
exercised by the existing `write.rs` unit tests (CAS before rename re-plans once, second conflict
and `overwritten_by_other` do not, non-Conflict codes do not); no race test was added. Workspace:
**538 passed, 0 failed** (531 prior unchanged + 7 new); `cargo fmt --all -- --check` clean;
`cargo clippy --workspace --all-targets -- -D warnings` clean; no new `unsafe`. Committed on
`main`; push blocked by the unattended remote-write guard and reported to the user.
