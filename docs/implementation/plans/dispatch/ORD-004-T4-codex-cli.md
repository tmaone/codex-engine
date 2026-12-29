# ORD-004 — T4: `codex-cli` — `codex get` / `codex tree` (`--json`, `--depth`), stable errors

status: queued for the development session · milestone: M0 · refs: M0-DoR D4 + T4; spec
§17.3 (envelope + error catalogue), §7.2, §7.4; R10

## Goal
The `codex` binary's M0 verbs: `get` and `tree`, wired over `codex-graph`/`codex-proto`.

## Scope (allowed paths)
`crates/codex-cli/**`, root `Cargo.toml`/`Cargo.lock`, this order file, one line in `plans/NEXT-STEPS.md`.

## What to build (M0-DoR D4; minimal choices per DoR §5, recorded in RESULT)
- `codex get <cell> [--json]`: default facet `@value`, or `<cell>@facet` / `@type,@desc` batching;
  `--json` = one JSON object, **keys sorted**: `cell`, `kind`, `value`, `type`, `epoch`, `facets`
  (requested facets only; `null` + reason when uncomputable per R10). Text mode: the value.
- `codex tree <cell> [--depth N] [--json]`: default depth 1; children name + kind (+ `@size`/`@mtime`
  when stat is cheap); `@truncated` marker when capped; sorted output; `fs.~ --depth 2` works.
- Errors per §17.3: stable code (`E_PARSE`, `E_NOT_FOUND`, `E_NO_FACET`, `E_UNKNOWN_DOMAIN`, …) on
  stderr, exit 1; `--version`; `--help`; never a panic.
- Golden JSON tests (pretty + compact) and CLI integration tests (assert_cmd or std::process).

## Acceptance
fmt / clippy -D warnings / test workspace green; `./target/debug/codex get env.PATH --json` and
`codex tree fs.~ --depth 2` run on this host; append `## ACK` / `## RESULT`; commit + push `main`.

Executor: the **development** session (formerly implementation), working sequentially in the main checkout on branch `main`; persona per repo `AGENTS.md` (name your principal mode(s) first line); commit + push `main`. Kanban is the ledger only; the researcher verifies and folds.

Env: host macOS arm64, cargo 1.101; ultra GPU job running (do not touch); Lima VMs stopped except when this order says otherwise; colima/dockhand running (do not touch); repo main includes T2 merged (`a6edc8e`) and this order.
