# Convergence C — exit (T179 / ORD-175)

The small carried seams closed: the gate adapter registry (zsh/bash/env with history and
rollback), on-demand runners executed by `act run`, the `@chain`/`@doc`/`@values` facets in the
facet vocabulary and through the graph, `unset` through the gate, `@providers` on toolchains and
`dash` through the bash adapter.

## What was built

| # | Piece | Where |
|---|---|---|
| 1 | **Adapter registry** — `select::all()` = `[json, toml, fish, zsh, bash, env]`; `adapter_for` resolves shell rc files / ENV surfaces by name (`codex_formats::adapter_for_path`) after the extension hint; `write.rs::adapter_set_cell` plans + commits through the gate (`plan_write`, `commit_plan`, one CAS re-plan), same CLI rendering; history entry + `graph rollback` + `@prev` apply. | `crates/codex-write/src/select.rs`, `crates/codex-cli/src/write.rs` |
| 2 | **Gate fixes** — `canonicalize_root` (a root not yet on disk); W2 accepts `SetRemove` absent read-back; `SetAppend` accepts the shell string append; the adapter-path outside refusal names `--allow-outside-state`; `shell_adapter::shell_plan` result hash over the spliced bytes for `SetRemove`. | `crates/codex-write/src/gate.rs`, `crates/codex-formats/src/shell_adapter.rs` |
| 3 | **On-demand runners** — `Goal::Install` + verb `install` + `Fields.package`; `Registry::resolve_package`; `plan::build_install`; `RunOptions { allow_runners, dry_run }`, `execute_with`, `is_runner_step`, `run_on_demand`; `StepOutcome { runner, argv }`; `engine::run_with`; runner steps excluded from contract tool nodes. | `crates/codex-intent/src/{model.rs, capability.rs, plan.rs, run.rs, engine.rs, lib.rs}` |
| 4 | **CLI `act run`** — `act run <sentence\|id> [--yes] [--dry-run] [--json]`; refusal is `E_GRANT_DENIED` before any step runs; text shows the runner line (runner, argv, exit). | `crates/codex-cli/src/{cli.rs, intent_cmd.rs, help.rs}` |
| 5 | **Facets** — `Facet::{Chain, Doc, Values, Capabilities, Providers}` (section facets §10.2–§10.3, §10.5, §11.1, §11.3); `Graph::facets` fills missing wanted facets null-with-reason; `EnvResolver` `@chain` (PlaneSet system+program over the process snapshot) and `@doc`/`@values` (curated seed cards); `ToolchainResolver` `@capabilities`/`@providers`; `get_{env.X@chain}` text stays on the env renderer, `--json` reads the graph facet. | `crates/codex-proto/src/facet.rs`, `crates/codex-graph/src/{graph.rs, env.rs}`, `crates/codex-toolchain/src/resolver.rs`, `crates/codex-cli/src/main.rs` |
| 6 | **`config env unset`** — `EnvCommand::Unset`, `env_cmd::run_unset`, `write::unset_file_cell`; dry-run plans, `--yes` commits through the bash/zsh/env adapter, absent name `E_NOT_FOUND`, ENV surface judged against the config home (`--allow-outside`). Registry entry `config env unset` (old `env unset`). | `crates/codex-cli/src/{cli.rs, env_cmd.rs, write.rs, help.rs}` |
| 7 | **dash** — `shell.installed.<name>` with `adapter` (`dash` → `bash`) and `@adapter`. | `crates/codex-graph/src/shell.rs` |
| 8 | **Docs** — `plans/CONVERGENCE-C-RESULTS.md`, record D313, this doc, NEXT-STEPS, order ACK/RESULT. | `docs/implementation/…` |

## Acceptance

| # | Acceptance | Verdict | Evidence |
|---|---|---|---|
| 1 | `codex graph set config."~/.zshrc".PATH += "…"` (fixture) produces a `.codex-state` history entry and `codex graph rollback` restores it byte-exact; same for a bash file and an ENV surface (temp fixture) | **PASS** | `convergence_c.rs::zsh_bash_and_env_writes_go_through_the_gate_with_history_and_rollback`: zsh `+=` on PATH → committed via gate, a `*.jsonl` history file under the state dir, `graph rollback` byte-exact; bash `shell.bash.config.EDITOR` set + rollback byte-exact; bash statement added then removed (`-=`) restores the original bytes (the `result_hash` fix); ENV surface refuses without `--allow-outside-state`, commits with it, rollback byte-exact. `codex-formats/tests/shell.rs::adapter_remove_reports_the_result_hash_of_the_removed_statement` pins the hash/validate fix. `convergence_a.rs` (zsh/bash/env through the adapter path) still passes unchanged. |
| 2 | `codex act run "install <tool>"` with the package manager absent and `nix`/`uvx`/`npx` on PATH: the report records the on-demand step; without the write grant it is refused; dry-run plans it only | **PASS** | `convergence_c.rs::act_run_executes_the_on_demand_install_step_behind_the_write_grant`: `act plan "install rsync"` names `nix run nixpkgs#rsync -c`; `act run` without `--yes` → non-zero, `E_GRANT_DENIED`, nix not spawned; `--dry-run --json` → step `state: "deferred"`, `runner: "nix"`, argv recorded, nothing spawned; `--yes --json` → step `op: "ensure"`, `state: "ok"`, `exit: 0`, runner spawned (marker file); failing runner (exit 3) → `outcome.ok == false`, step `ok: false`, `exit: 3`, error `E_EXEC`, no panic. |
| 3 | `codex graph get env.PATH@chain`, `…@doc`, `…@values` resolve through the graph; `--json` carries the facet; a cell without the facet returns the null facet + reason, not an error | **PASS** | `convergence_c.rs::chain_doc_and_values_facets_resolve_through_the_graph`: `env.PATH@chain --json` facets.chain rows (`system` plane, effective row, value); `env.RIPGREP_CONFIG_PATH@doc --json` non-empty string; `env.PATH@values --json` null + desc "no discovery card documents `PATH`"; `shell.default@chain --json` null + reason, exit 0. Proto: `facet::tests::facet_set_is_complete_against_7_4` names the five section facets and keeps the §7.4 checks; `facet_names_are_unique_and_round_trip` asserts the count = §7.4 lists + `SECTION_FACETS`. |
| 4 | `codex config env unset NAME [--dry-run]` on a fixture removes the line through the gate; `rollback` restores it; unsetting an absent name is a typed not-found | **PASS** | `convergence_c.rs::config_env_unset_removes_the_line_through_the_gate_and_rollback_restores_it`: `--dry-run` prints the bash plan and writes nothing; `--yes` removes the `PAGER` line with a history entry; `graph rollback config."<bashrc>".PAGER` restores the bytes; `NOPE` → non-zero + `E_NOT_FOUND`; ENV surface: refused without `--allow-outside` (`--allow-outside-state` hint), removed with `--allow-outside`. |
| 5 | `toolchain.<id>@capabilities` carries `@providers`; `shell.installed.dash` resolves via the bash adapter | **PASS** | `convergence_c.rs::toolchain_providers_and_dash_through_the_bash_adapter`: `toolchain.darwin-arm64-brew@capabilities --json` facets.capabilities non-empty, each with `providers`; `…@providers --json` providers carrying `"toolchain": "darwin-arm64-brew"`; `shell.installed.dash --json` value `adapter: "bash"`, `@adapter` facet `"bash"`, text output value JSON with `"adapter":"bash"`. |
| 6 | fmt, clippy, workspace suite green (prior suite unchanged); exit doc; record D0313; ACK/RESULT; commit + push `main` | **PASS** | `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -- -D warnings` clean; `cargo test --workspace --no-fail-fast` **1218 passed, 0 failed** (prior 1212 + 5 `convergence_c.rs` + 1 `codex-formats/tests/shell.rs`); this doc; D313; `## RESULT`; commit on `main` (push left to the researcher). |

## Notes

- `codex get env.X@chain` **text** keeps the pretty chain block (M5.9 test pinned); `--json` reads
  the graph's `@chain` facet.
- `@doc`/`@values` on env variables come from the curated seed cards when one documents the
  variable (`env.RIPGREP_CONFIG_PATH@doc`); otherwise null + reason. The `bin.<cmd>.env` card
  cells remain reachable through `codex config env` (the graph `env` resolver reads the seed).
- `act run` default (`codex_intent::Engine::run`) is the no-grant path: a plan containing an
  on-demand ensure step is refused with `E_GRANT_DENIED` until `--yes` (`RunOptions.allow_runners`).
- `E_GRANT_DENIED` is codex-proto's "outside the agent's grant" code (`ErrorCode::GrantDenied`).
- Gate W2 semantics: `SetRemove` succeeds when the cell is absent afterwards; `SetAppend` accepts
  a scalar string append (`old:addition`), a list element or map entries.
- `--allow-outside` (the `config env` flag name) is translated to the gate's
  `allow_outside_state`; `graph set`/`graph rollback` use `--allow-outside-state`.
