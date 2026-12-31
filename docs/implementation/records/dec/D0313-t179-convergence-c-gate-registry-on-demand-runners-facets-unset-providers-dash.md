---
id: "D313"
type: "dec"
title: "T179 (ORD-175) convergence C — zsh/bash/env adapters registered in codex-write::select (gate plan/commit with history and rollback), on-demand runners executed by act run behind the write grant, @chain/@doc/@values/@capabilities/@providers as section facets, config env unset through the gate, dash through the bash adapter"
status: "agreed"
defined_in: "10.2 The plane model: every variable on every plane; 10.3 env.<NAME>@chain, @doc, @values, @secret, @type; 15.4 The ensure chain: present, on-demand, manager, cannot; 7.3 Adapters; 7.4 Facets; 11.3 Capabilities, providers"
reason: "ORD-175 (T179) delivered; tests/CONVERGENCE-C-EXIT.md"
refs: ["7.3", "7.4", "10.2", "10.3", "10.5", "11.1", "11.3", "15.4", "17.6", "24.6"]
---

ORD-175 delivered; `tests/CONVERGENCE-C-EXIT.md`; `docs/implementation/plans/CONVERGENCE-C-RESULTS.md`.

- **Adapter registry.** `codex-write::select::all()` is `[json, toml, fish, zsh, bash, env]`;
  `adapter_for` resolves shell rc files and ENV surfaces by name hint (`codex_formats::adapter_for_path`)
  after the extension hint and before `sniff`. `codex-cli/src/write.rs` plans and commits those
  targets through the gate (`plan_write`/`commit_plan`, one re-plan on `E_CONFLICT`), so they
  record history (`.codex-state`) and `graph rollback` restores them; the CLI rendering of the
  adapter outcomes is unchanged.
- **Gate.** Missing roots canonicalise through their existing ancestor; the request W2 accepts a
  `SetRemove` whose read-back is absent; `SetAppend` accepts the shell string append; the outside
  refusal on the adapter path names `--allow-outside-state`. `shell_adapter::shell_plan`'s
  `result_hash` for `SetRemove` is over the spliced bytes.
- **On-demand runners.** `codex-intent`: `Goal::Install`, `Registry::resolve_package`,
  `plan::build_install`, `RunOptions { allow_runners, dry_run }`, `run::execute_with` /
  `is_runner_step` / `run_on_demand`; `StepOutcome { runner, argv }`; `engine::run_with`. CLI
  `act run <sentence|id> [--yes] [--dry-run] [--json]`. Refusal without the grant is
  `E_GRANT_DENIED` before any step runs; a runner failure is an `E_EXEC` step failure with the
  exit code; runner steps are not compiled into contract tool nodes.
- **Facets.** `Facet::{Chain, Doc, Values, Capabilities, Providers}` are section facets
  (§10.2–§10.3, §10.5, §11.1, §11.3); the proto test names them in `SECTION_FACETS` and keeps the
  §7.4 completeness assertion. `Graph::facets` fills missing wanted facets as null with a reason.
  `EnvResolver` computes `@chain` (PlaneSet over the process snapshot) and `@doc`/`@values` from
  the curated seed cards; `ToolchainResolver` computes `@capabilities`/`@providers`.
- **Unset.** `codex config env unset NAME --file F --root R [--dry-run] [--yes] [--allow-outside]`;
  absent name → `E_NOT_FOUND`; ENV surfaces judged against the config home.
- **Shell.** `shell.installed.<name>` resolves with its adapter (`dash` → `bash`).
