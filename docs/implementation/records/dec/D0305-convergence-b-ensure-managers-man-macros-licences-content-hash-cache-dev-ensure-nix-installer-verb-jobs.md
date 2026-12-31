---
id: "D305"
type: "dec"
title: "Convergence B (T171): per-manager ensure argv/preview (brew, nix, apt, dnf, pacman), man .TP/.IP option macros, family and per-tool licences (unknown explicit), content-hash card cache key, first-start PATH-only system probe as a job run, dev.<subdomain>.ensure plans and dev.baseline report, container limits from the runtime report, Nix installer status/offer and writes[] option metadata (R178), ephemeral nix run offer (R29), jobs.toml verb-sequence job bodies through the codex-lang resolver (R23)"
status: "agreed"
defined_in: "convergence B"
reason: "ORD-167 (T171) delivered; tests/CONVERGENCE-B-EXIT.md"
refs: ["15.4", "11.4", "12.6", "13.8", "8", "28.3"]
---

ORD-167 delivered; `tests/CONVERGENCE-B-EXIT.md`.

- **codex-intent**: `plan::manager_install(manager, package) -> Option<ManagerInstall { tool, argv,
  preview, undo }>` for `brew`, `nix` (`nix-env`), `apt`/`apt-get`, `dnf`, `pacman`; `ensure_step`
  renders from it and falls back to the spec argv; `InstallSpec::is_ephemeral()` (R29, `nix run`) and
  the plan assumption "never cached as installed"; registry probes `brew`, `nix`, `apt-get`, `dnf`,
  `pacman`.
- **codex-toolchain**: `ground::parse_man_options` (`.TP`/`.IP` paragraphs, `strip_fonts`),
  `CardStore::is_fresh_by_hash`, `ground_cached` compares the fixture probe's `content_hash`;
  `Families` read `licence` and a `[licences]` table per family TOML with `licence_of` /
  `family_licence` (`unknown` explicit); `probe_system` + `SYSTEM_PROBE_TOOLS` + `SystemProbe`.
- **codex-jobs**: `Job.verbs: Vec<String>` (serde default; command may be empty), `record_run`,
  `record_verb_result`, `record_probe_run`; `verbs` in the job cells and field list.
- **codex-dev**: `db::ensure_plan` (any subdomain toolset, dry-run rows with manager/argv),
  `db::baseline_plan` (report only, elevation stated), `container::limits_from_info` and
  `limits(runtime)` reading `<runtime> info --format '{{json .}}'`; resolver keys
  `dev.<subdomain>.ensure`, `dev.baseline`.
- **codex-pkg**: `installer_status(path_var)` + `pkg.nix.installer` cell; `NixWrite`, `NixOptionRecord.writes`,
  `parse_writes`, `parse_option_json`; `writes` in the option field set.
- **codex-cli**: `run::run_verbs` + `evaluate_source` (one resolver path with `codex run`); `job run`
  dispatches verb jobs and records the run + audit; daemon `first_start_probe` (marker under the state
  root, `system-probe` job run + audit, PATH only, never fails the daemon).
- Tests: `crates/codex-intent/tests/convergence_b.rs` (2), `crates/codex-toolchain/tests/convergence_b.rs`
  (4), `crates/codex-dev/tests/convergence_b.rs` (3), `crates/codex-pkg/tests/convergence_b.rs` (3),
  `crates/codex-cli/tests/convergence_b.rs` (3) — 15 new tests.
- Deviations: licences are common-knowledge spellings (family `mixed`, unknown explicit); `writes[]`
  accepted as string targets or `{kind, target, value}` objects; `nix-installer` receipt checked by
  existence of `/nix/receipt.json`; the offer and the first-start probe never execute anything.
- Carried: no real installs in tests; lease table still process-wide (T170).
