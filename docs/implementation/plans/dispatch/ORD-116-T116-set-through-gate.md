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
