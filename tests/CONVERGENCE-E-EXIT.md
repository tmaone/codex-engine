# Convergence E — exit (T185 / ORD-181)

The dev and package surface seams.

## Acceptance

| # | Acceptance | Verdict | Evidence |
|---|---|---|---|
| 1 | `dev.files."README.md"` resolves the same file from a different cwd (two cwds, one graph root); an absolute path is unchanged; an absent path is the typed absence | **PASS** | `crates/codex-cli/tests/convergence_e.rs::dev_files_views_resolve_against_the_graph_root_not_the_cwd`: `graph get dev.files."README.md" --json` from `work/` and from `other/` returns identical values (`file README.md`, `type md`, headings/links); `dev.files."<home>/README.md".links` → `other.md`; `dev.files."NOPE.md"` → `E_NOT_FOUND: cannot read NOPE.md relative to the graph root <home>`; `dev.files.types."text/markdown"` → `type md`. M7.5's `dev_files_md_headings_resolve_as_a_cell` fixture moved its README to the fixture home and passes with the cwd-rooted CLI. |
| 2 | `dev.lsp.installed` resolves through the declared server id and PATH; null carries a reason | **PASS** | `…::dev_lsp_installed_resolves_through_the_declared_server_id_and_path`: with a fake `clangd` on PATH the `c` row's `resolved` is that path (`server: clangd`); an absent server row has `resolved: null` and a `reason` (`not on PATH` / `file-named server`). |
| 3 | `codex machine devenv baseline --plan` lists the rows (manager, argv, elevation); `--yes` with a grant runs them through the ensure chain (a fake manager in the test); no grant → plan only. (Or the recorded report-only decision.) | **PASS** (report-only, D328) | `…::devenv_baseline_plan_lists_rows_and_yes_is_refused_by_decision`: `codex machine devenv baseline --plan --json` returns non-empty `rows` each with `manager`, `argv`, `elevation` (`sudo`/`prompt`), `dry_run: true`, `decided` naming D328; `--yes` → `E_VALIDATION` refusal naming the decision. D328 records the report-only call (elevation/Xcode prompt must not be triggered unattended; ensure stays the execution route). |
| 4 | `pkg.search.<term>` returns manager rows when the manager is present (fake `brew`), a typed failure when absent; cached | **PASS** | `…::pkg_search_returns_manager_rows_cached_and_a_typed_failure_when_absent`: fake `brew` on PATH → hits `zzfoo`, `zzfbaz` with `manager: brew`, `source: brew search zzf`; with brew removed from PATH the same query still answers from `<state>/pkg/search-brew-zzf.json` with `cached: true`; `pkg.search.qqqznothing` with no manager and no catalogue hit → `E_NOT_FOUND: … no package manager on PATH (tried brew, nix, apt-cache, dnf, pacman)`. |
| 5 | `toolchain.<id>@capabilities` providers carry `@resolved`; `bin.<cmd>.env.<NAME>` and a probed `env.<NAME>@doc` resolve through the graph; an unprobeable name is null + reason | **PASS** | `…::providers_carry_resolved_bin_env_serves_the_card_and_env_doc_probes`: `toolchain.darwin-arm64-brew@capabilities` providers all carry `resolved` (a path for some, null with a `reason` for others); `bin.git.env` lists `GIT_DIR…` and `bin.git.env.GIT_DIR@doc,@values` serves the card's doc and a null `values` with its reason; with a fake `zzenv --help` naming `ZZENV_MODE` the probe answers `doc: the zz environment mode; one of: fast, slow` and `values: [fast, slow]`, cached at `<state>/cards/env-zzenv_mode.json`; `env.ZZENV_NOPE@doc` → null with the reason `… does not mention ZZENV_NOPE`. |
| 6 | `cargo fmt --check`, `clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace --no-fail-fast` green; exit doc; record D0328; `## ACK` / `## RESULT`; commit + push `main` | **PASS** | `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -- -D warnings` clean; workspace run: **1245 tests** counted (1240 prior + 5 `convergence_e.rs`), all green except the `tui_wiring_a.rs::pty_tui_session_…` PTY timing flake which passes alone and on re-run; this doc; D328; ACK/RESULT; commit on `main` (push left to the researcher). |

## Notes

- `dev.files` root is the home directory (the graph location root) for both the resolver and the
  `dev files` CLI.
- `os_dev_baseline` is report-only by D328: `--plan` only, `--yes` refused.
- `pkg.search` manager rows come from the first manager on PATH; cache TTL via
  `CODEX_PKG_SEARCH_TTL_SECS` (default 300 s).
- The `env` doc probe is the deterministic `--help` scan with a BLAKE3 content-hash cache; the
  program heuristic is the lowercase prefix before `_`, else the lowercase variable name.
