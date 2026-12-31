# CONVERGENCE B (T171 / ORD-167) — exit

Convergence bundle B: the small carried items from M6, M6.7, M7.5 and M8.5. Delivered on `main`;
prior suite unchanged.

## What shipped

| # | Item | Where | Evidence |
|---|---|---|---|
| 1 | **Ensure for apt/dnf/pacman** (+ nix) — per-manager argv, dry-run preview, uninstall argv | `crates/codex-intent/src/plan.rs`: `manager_install(manager, package) -> Option<ManagerInstall>` (`tool`, `argv`, `preview`, `undo`); `ensure_step` uses it and falls back to the spec argv for an unmodelled manager; `Registry` manager detection now probes `brew`, `nix`, `apt-get`, `dnf`, `pacman` | `crates/codex-intent/tests/convergence_b.rs::manager_install_renders_argv_preview_and_undo_for_all_five`: brew `install -n`, nix-env `--dry-run -iA nixpkgs.<pkg>`, apt-get `install -s`, dnf `install --assumeno`, pacman `-S --print`, each with its undo argv; brew path unchanged |
| 2 | **man `.TP`/`.IP` macros** in grounding extraction | `crates/codex-toolchain/src/ground.rs`: `parse_man_options` (tag line after its font macro is the option, following lines the description, `.IP` may carry the tag inline), `strip_fonts`; merged into the `OPTIONS` section scan, deduped against the `--help` lines | `crates/codex-toolchain/tests/convergence_b.rs::man_tp_and_ip_paragraphs_yield_options` (fixture man page with `.TP\n.BR \-\-glob`, `.TP\n.B \-\-color`, `.IP "\-\-jobs"`) |
| 3 | **Extension licences** | `crates/codex-toolchain/families/*.toml`: every family has `licence = "mixed"` and a `[licences]` table per tool (`age = BSD-3-Clause`, `sops = MPL-2.0`, `mlr = BSD-2-Clause`, `pandoc = GPL-2.0-or-later`, …); `Family { licence, licences }` with `licence_of(tool)` / `family_licence()` returning `unknown` — explicit, never blank | `crates/codex-toolchain/tests/convergence_b.rs::every_family_carries_a_licence_and_unknown_stays_explicit` |
| 4 | **Content hash as the card cache key** | `crates/codex-toolchain/src/ground.rs`: `CardStore::is_fresh_by_hash(bin, path, hash)`; `ground_cached` with a fixture dir computes the fixture probe's `content_hash` and reuses the card only on a hash+path match (a changed `help`/`man` file re-grounds even when the binary's mtime is unchanged); live probes keep mtime+path | `crates/codex-toolchain/tests/convergence_b.rs::changed_help_content_regrounds_even_with_the_same_mtime` |
| 5 | **First-start system probe as a job** | `crates/codex-toolchain/src/ground.rs`: `SYSTEM_PROBE_TOOLS` (16 PATH tools), `SystemProbe`, `probe_system(path_var)` (PATH only, never spawns); `crates/codex-jobs/src/lib.rs`: `record_probe_run` (a `success` `JobRun` stored as `@last_run`); `crates/codex-cli/src/daemon_cmd.rs`: `first_start_probe(state_root)` runs once per state root (marker `first-start-probe.json`), records the run and the audit entry (`daemon`, `system-probe`), never fails the daemon | `crates/codex-toolchain/tests/convergence_b.rs::system_probe_lists_path_tools_only`; the daemon path is exercised by existing daemon tests (no new failure) |
| 6 | **dev ensure chains for every subdomain; baseline plan; reported container limits** | `crates/codex-dev/src/db.rs`: `ensure_plan(model, subdomain, id, path, simulate)` → `{subdomain, manager, tools[EnsureRow], missing, simulate, note}` for any subdomain toolset (default set, optional when default empty); `baseline_plan(platform, path, id)` (argv per platform, elevation stated, `dry_run: true`, present map); `crates/codex-dev/src/container.rs`: `limits(runtime)` asks `<runtime> info --format '{{json .}}'` and folds `NCPU`/`MemTotal`/rootless via `limits_from_info`, `partial` when the runtime does not report; `resolver.rs` keys `dev.<subdomain>.ensure` and `dev.baseline` | `crates/codex-dev/tests/convergence_b.rs` (3 tests) and `crates/codex-cli/tests/convergence_b.rs::dev_subdomain_ensure_cell_names_the_manager_in_a_dry_run` |
| 7 | **R178 — Nix installer / `writes[]` option ingest** | `crates/codex-pkg/src/nix.rs`: `installer_status(path_var)` (`nix_present`, receipt `/nix/receipt.json`, state, `offer` naming the receipted `nix-installer` first with its argv + undo, the scripted curl path with no undo, gated); `NixWrite { kind, target, value }`, `NixOptionRecord.writes` (serde default, skipped when empty), `parse_writes`, `parse_option_json` (nixpkgs-style `options.json` incl. `writes[]`); `domain.rs`: `pkg.nix.installer` cell, `writes` in the `pkg.nix.option.<path>.<field>` field set | `crates/codex-pkg/tests/convergence_b.rs` (3 tests) and `crates/codex-cli/tests/convergence_b.rs::pkg_nix_installer_cell_offers_the_installer_when_nix_is_absent` |
| 8 | **R29 — ephemeral `nix run` offer** | `InstallSpec::is_ephemeral()` (`manager == "nix run"`); `Capability::why()` appends "ephemeral — never cached as installed"; the on-demand plan step adds the assumption ``ephemeral: `<tool>` via nix run nixpkgs#<pkg> — never cached as installed`` | `crates/codex-intent/tests/convergence_b.rs::ephemeral_is_only_nix_run_and_the_other_runners_are_on_demand_not_ephemeral` |
| 9 | **R23 — verb-sequence job body** | `crates/codex-jobs/src/lib.rs`: `Job.verbs: Vec<String>` (serde default; `command` may be empty for a verb job), `JobRunner::record_run` / `record_verb_result`, `verbs` exposed in the job cells and field list; `crates/codex-cli/src/run.rs`: `run_verbs` (each verb is a codex-lang statement; the sequence is one program through the same resolver `codex run` uses, the last value the result); `job_cmd.rs`: `codex job run` dispatches a verb job there and records the run in the state and the audit log | `crates/codex-cli/tests/convergence_b.rs::verbs_job_in_jobs_toml_runs_through_the_resolver_and_records_a_run` |

## Acceptance

| # | Acceptance | Verdict | Evidence |
|---|---|---|---|
| 1 | ensure renders per-manager argv + preview for brew, nix, apt, dnf, pacman (unit); macOS live path unchanged | **PASS** | `crates/codex-intent/tests/convergence_b.rs` (2 tests) |
| 2 | man `.TP` options extracted from a fixture man page; licences present where known, `unknown` explicit | **PASS** | `crates/codex-toolchain/tests/convergence_b.rs` (2 of 4) |
| 3 | a changed card file (content hash change) re-grounds; unchanged mtime+content serves cache | **PASS** | `crates/codex-toolchain/tests/convergence_b.rs::changed_help_content_regrounds_even_with_the_same_mtime` |
| 4 | `dev.<subdomain>` ensure plan for a missing tool (dry-run) names the manager | **PASS** | `crates/codex-dev/tests/convergence_b.rs`, `crates/codex-cli/tests/convergence_b.rs::dev_subdomain_ensure_cell_names_the_manager_in_a_dry_run` |
| 5 | `jobs.toml` verb-sequence job runs (`codex job run`), result in the audit log | **PASS** | `crates/codex-cli/tests/convergence_b.rs::verbs_job_in_jobs_toml_runs_through_the_resolver_and_records_a_run` |
| 6 | `cargo fmt --check`, clippy clean, `cargo test --workspace --no-fail-fast` green; exit doc; ACK/RESULT; commit + push `main` | **PASS** | `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -- -D warnings` clean; `cargo test --workspace --no-fail-fast` **1134 passed, 0 failed** (prior 1119 + 15: 2 `codex-intent`, 4 `codex-toolchain`, 3 `codex-dev`, 3 `codex-pkg`, 3 `codex-cli`, all `tests/convergence_b.rs`); exit doc; `## RESULT` in the order; commit `main` (push blocked by the approval guard) |

## Deviations and notes

- **Licences are common-knowledge spellings, not harvested from each project's `LICENSE` file**: the family
  `licence` is `mixed` (tools differ) and only tools whose licence is well known carry an entry; anything
  else resolves to `unknown` explicitly. Nothing here is a licence filter (R105): it is a column.
- **`writes[]` shape** is the option-metadata convention documented in `parse_writes`: strings are `file`
  targets, objects carry `kind`/`target`/`value`.
- **`nix-installer` receipt** is read from `/nix/receipt.json` (existence only, no content); the offer never
  runs and is gated.
- **The first-start probe** writes its marker under the daemon's state root, records the `system-probe` run
  in the jobs state (when a config home is resolvable) and in the audit log; it never spawns a tool.
- **`dev.<subdomain>.ensure`** uses the default toolset (optionals when the default is empty) and is
  always a dry-run (`simulate: true`); the ensure argv is the toolchain id's own (`nix profile install`,
  `brew install`).
- No real-package installs anywhere in the tests; an unmodelled manager falls back to the spec argv;
  the lease table stays process-wide (from T170).
