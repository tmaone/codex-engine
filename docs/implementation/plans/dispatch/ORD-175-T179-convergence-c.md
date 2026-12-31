# ORD-175 — T179: Convergence C — the small carried seams

status: queued · milestone: convergence C (carried from M5.9 and convergence A) · refs: `M5.9-RESULTS.md` carried; `CONVERGENCE-A-RESULTS.md` carried; `M6.7-RESULTS.md` carried; §7.3 (adapters), §15.4 (ensure chain), §15.1/§7.2 (facets), §17.6; deliverable `tests/CONVERGENCE-C-EXIT.md`

CLI paths: from ORD-171 the CLI is domains + surfaces — use the new paths in all new code,
help text and tests (`codex graph …`, `codex act …`, `codex machine <packages|tools|devenv|containers|providers> …`,
`codex config …`, `codex net …`, `codex daemon …`, `codex trust …`; surfaces `i/e/s/j/m`). Old
spellings survive only as hidden compatibility aliases and must not appear in new text.

## Goal
Close the small carried seams that keep the layers from seeing the same things:

1. **Gate adapter registry**: register the zsh/bash/env adapters in
   `codex_write::select::all()` so `graph set` on a shell rc or ENV surface goes through the
   gate's normal plan/commit path — `.codex-state` history entry, `@prev`, `rollback`
   (today convergence A routes them around the registry). Fish/json/toml unchanged.
2. **On-demand runners executed**: `act run` (intent run) executes a planned on-demand install
   step (`nix run`, `uvx`, `npx`) behind the write grant and consent, records it in the report
   (runner, argv, exit); a dry-run shows the step only; failure is a typed result, not a panic.
3. **`@chain`, `@doc`, `@values` facets in `codex-proto`** (today CLI-intercepted): the facet
   vocabulary gains them; `codex graph get <cell>@chain` / `@doc` / `@values` resolve through the
   graph's own facet dispatch; existing `@type`, `@desc`, `@source`, `@hist` unchanged.
4. **`unset` through the gate**: removing a variable/cell on an env surface
   (`codex config env unset NAME [--dry-run]`) stages a remove op through the adapter and saves
   through the gate with consent; bash/zsh/ENV removal through their adapters and history; a
   missing name is a typed not-found, not a silent success.
5. **`@providers` facet** on `toolchain.<id>@capabilities` (M6.7 carried) and **dash through the
   bash adapter** (M5 carried: `shell.installed.dash` / rc views resolve via bash semantics).
6. (Not in this order — stays carried: the env discovery cards' man/`--help`/runtime probing.)

## Scope (allowed paths)
`crates/codex-write/**` (registry), `crates/codex-intent/**` (runner execution), `crates/codex-proto/**` (facets), `crates/codex-graph/**` (facet dispatch, `@providers`, dash), `crates/codex-formats/**`, `crates/codex-cli/src/*.rs` + tests `crates/codex-cli/tests/*` (new `convergence_c.rs`), `docs/implementation/plans/CONVERGENCE-C-RESULTS.md` (short), new record D0313, `tests/CONVERGENCE-C-EXIT.md`, this order, `plans/NEXT-STEPS.md`. No `unsafe`; no `unwrap`/`expect` in library code; temp fixtures only; never edit real rc files.

## Acceptance
1. `codex graph set config."~/.zshrc".PATH += "…"` (fixture) produces a `.codex-state` history
   entry and `codex graph rollback` restores it byte-exact; same for a bash file and an ENV
   surface (temp fixture).
2. `codex act run "install <tool>"` with the package manager absent and `nix`/`uvx`/`npx` on
   PATH: the report records the on-demand step; without the write grant it is refused; dry-run
   plans it only.
3. `codex graph get env.PATH@chain`, `…@doc`, `…@values` resolve through the graph; `--json`
   carries the facet; a cell without the facet returns the null facet + reason, not an error.
4. `codex config env unset NAME [--dry-run]` on a fixture removes the line through the gate;
   `rollback` restores it; unsetting an absent name is a typed not-found.
5. `toolchain.<id>@capabilities` carries `@providers`; `shell.installed.dash` resolves via the
   bash adapter.
6. `cargo fmt --check`, `clippy --workspace --all-targets -- -D warnings`, `cargo test
   --workspace --no-fail-fast` green (prior suite unchanged); exit doc; record D0313;
   `## ACK` / `## RESULT`; commit + push `main`.

Executor: **development** session (sequential, `main`); persona per `AGENTS.md`.

## ACK

ACK — ORD-175 (T179) taken: gate adapter registry (`crates/codex-write/src/select.rs`,
`crates/codex-cli/src/write.rs`, `crates/codex-write/src/gate.rs`, `crates/codex-formats/**`),
on-demand runner execution (`crates/codex-intent/**`, `crates/codex-cli/src/{cli.rs, intent_cmd.rs}`),
section facets + dispatch (`crates/codex-proto/src/facet.rs`, `crates/codex-graph/**`,
`crates/codex-toolchain/**`), `config env unset` (`env_cmd.rs`, `write.rs`, `help.rs`), new
`crates/codex-cli/tests/convergence_c.rs`, `plans/CONVERGENCE-C-RESULTS.md`, record D313,
`tests/CONVERGENCE-C-EXIT.md`, NEXT-STEPS.

## RESULT

Delivered on `main`; `tests/CONVERGENCE-C-EXIT.md`; `docs/implementation/plans/CONVERGENCE-C-RESULTS.md`;
record D313; NEXT-STEPS entry added.

- **Gate adapter registry** — `crates/codex-write/src/select.rs`: `all()` = `[json, toml, fish, zsh,
  bash, env]`; `adapter_for` resolves shell rc / ENV surfaces by name hint (`adapter_for_path`).
  `crates/codex-cli/src/write.rs`: `adapter_set_cell` plans and commits through the gate
  (`plan_write`/`commit_plan`, one CAS re-plan), same rendering; `unset_file_cell` for `unset`.
  Gate: `canonicalize_root` (missing root), W2 `SetRemove` absent read-back, `SetAppend` scalar
  string append, `--allow-outside-state` in the adapter-path outside refusal. Shell adapter:
  `shell_plan` result hash over the spliced bytes for `SetRemove` (pinned by
  `codex-formats/tests/shell.rs::adapter_remove_reports_the_result_hash_of_the_removed_statement`).
- **On-demand runners** — `codex-intent`: `Goal::Install` (verb `install`, `Fields.package`),
  `Registry::resolve_package`, `plan::build_install`, `RunOptions { allow_runners, dry_run }`,
  `run::{execute_with, is_runner_step, run_on_demand}`, `StepOutcome { runner, argv }`,
  `engine::run_with`. CLI `act run <sentence|id> [--yes] [--dry-run] [--json]`: refusal
  `E_GRANT_DENIED` before any step runs; `--dry-run` → step `deferred`; `--yes` spawns the runner
  argv and records runner, argv, exit; a failing runner is an `E_EXEC` step failure.
- **Facets** — `Facet::{Chain, Doc, Values, Capabilities, Providers}` (section facets; the proto
  test names them in `SECTION_FACETS`, count = §7.4 lists + section facets, every `ALL` facet must
  be listed); `Graph::facets` fills missing wanted facets null-with-reason; `EnvResolver` `@chain`
  and `@doc`/`@values` from the curated seed cards; `ToolchainResolver` `@capabilities`/`@providers`;
  text `get env.X@chain` stays on the env renderer, `--json` reads the graph facet.
- **`config env unset`** — `EnvCommand::Unset`, `env_cmd::run_unset`, `write::unset_file_cell`;
  absent name `E_NOT_FOUND`; ENV surfaces judged against the config home (`--allow-outside`);
  registry entry `config env unset` (old `env unset`).
- **`dash`** — `shell.installed.<name>` resolves with `adapter` (`dash` → `bash`) and `@adapter`.
- Tests: `codex-cli/tests/convergence_c.rs` (5), `codex-formats/tests/shell.rs` (+1), proto facet
  test extended; `convergence_a.rs` and `m59.rs` unchanged and green.
- `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -- -D warnings`
  clean; `cargo test --workspace --no-fail-fast` **1218 passed, 0 failed**; docs built.
- Remains carried: env card man/`--help`/runtime probing; `bin.<cmd>.env` card cells not served
  through the graph resolver (the seed lookup covers `env.<NAME>@doc`).

