# CODEX-HOME-EXIT — T203 (ORD-199) the codex home — exit

Date: 2027-01-01 · Order: ORD-199 · Record: D347 · Results:
`docs/implementation/plans/CODEX-HOME-RESULTS.md` · Spec: §6.3 (D346).

## Acceptance (ORD-199) — Table A

| # | Criterion | Verdict | Evidence |
|---|---|---|---|
| A1 | A fresh `HOME` gives `~/.codex` as the root; `CODEX_HOME=/x` moves everything; `CODEX_STATE_DIR` still works as an alias (warn once); no file created under `~/.config/codex`, `~/.local/state/codex`, `~/.local/share/codex`, `~/Library/Caches/codex` by default | **PASS** | `crates/codex-cli/tests/codex_home.rs::a_fresh_home_gives_dot_codex_as_the_root` (root `.codex`, source `default`, mode `0700` on disk, none of the four legacy dirs exists after the command); `::codex_home_moves_the_root_and_the_config_write_lands_there` (`CODEX_HOME=/x` → root/config/state `x`, `x/state`; `config set models.dir …` writes `x/config.toml`, nothing under `.config/codex`); `::codex_state_dir_still_works_as_an_alias_and_warns_once` (`state_root = $CODEX_STATE_DIR`, source `env:CODEX_STATE_DIR`, stderr has the deprecation line exactly once, naming `codex home migrate`); `crates/codex-proto/src/home.rs` unit tests (`fresh_home_gives_dot_codex`, `codex_home_moves_everything`, `legacy_env_still_resolves_and_is_flagged`, `codex_home_beats_legacy_variables`, `legacy_tree_is_read_only_when_the_new_path_is_absent`, `every_subtree_has_a_distinct_name`, `subtrees_map_onto_the_six_three_table`); every reader table in `CODEX-HOME-RESULTS.md` § Readers moved. |
| A2 | `codex home path`, `size [--json]`, `prune [--deep]`, `migrate [--prune]` behave as specified; `migrate` copies a legacy tree, verifies, and leaves the old one unless `--prune` | **PASS** | `crates/codex-cli/tests/codex_home.rs`: `::a_fresh_home_gives_dot_codex_as_the_root` (path, plain + `--json`), `::size_reports_each_subtree_with_its_retention`, `::prune_removes_cache_and_logs_and_deep_adds_index_never_models` (dry-run first; shallow removes cache+logs only; `--deep` adds index; models and graph survive), `::migrate_copies_verifies_and_leaves_the_legacy_tree_until_prune` (4 files copied → `config.toml`, `agents/a.toml`, `state/sessions/s.jsonl`, `index/tantivy.dat`; `verified = 4`; old tree left; second run `already_present = 4`; `--prune` removes the three legacy dirs, the home copy stays), `::migrate_refuses_to_overwrite_a_conflict_and_prunes_nothing` (exit ≠ 0, conflict named, home file intact, legacy tree intact). Help: `codex-cli/tests/cli_help.rs` root page lists the four new verbs; `help.rs` `screens_*` / `root_page_lines_fit_ninety_six_columns` green. |
| A3 | The runtime dir is canonical (`/run/codex`, `/var/run/codex`; per-user `$XDG_RUNTIME_DIR/codex` or `$TMPDIR/codex`; never `/tmp`); path length checked against `sun_path`; root `0700` | **PASS** | `codex-proto/src/home.rs::tests::runtime_dir_prefers_xdg_then_tmpdir_and_never_tmp` (`XDG_RUNTIME_DIR` → `/run/user/501/codex`; `TMPDIR` → `/var/folders/x/T/codex`; `XDG_RUNTIME_DIR=/tmp` rejected, result never under `/tmp`); `::sun_path_is_checked` (103/107 usable bytes, boundary exact); `::ensure_root_creates_0700`; `system_runtime_dir()` = `/run/codex` (Linux) · `/var/run/codex` (macOS); the CLI socket resolver is `codex-cli/tests/service_cli.rs::unit_launchd_is_a_well_formed_plist_with_required_keys` (`$XDG_RUNTIME_DIR/codex/daemon.sock`), and the same rule in `codex-client::state::resolve_socket_path`, `codex-intent::lease::arbiter_socket_path`, `codex-cli::service_cmd::resolve_socket`. |
| A4 | All tests hermetic (temp `HOME`); `cargo fmt --check`, `clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace --no-fail-fast` green; exit doc; record D0347; `## ACK` / `## RESULT`; commit + push `main` | **PASS** | `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -- -D warnings` exit 0; `cargo test --workspace --no-fail-fast` green: 239 rows, 1445 passed / 0 failed / 3 ignored (`/tmp/t203-test-full2.log`, the run after the help-width fix); `python3 tools/docs/build.py` records 926, `check.py` only the pre-existing `Q01`; this doc; D347; ACK/RESULT in `dispatch/ORD-199-T203-codex-home.md`; commit on `main` (push per the sprint rule). Every new test builds its own temp `HOME`/`CODEX_HOME` and clears the legacy variables. |

## Table B — the §6.3 tree and the stated exceptions

| element | implemented | evidence |
|---|---|---|
| root `CODEX_HOME` (`~/.codex`), mode `0700` | `codex_proto::home::{resolve, ensure_root}` | proto tests; `codex_home.rs::a_fresh_home…` (mode on disk) |
| the §6.3 subtrees + root files | `Dir::ALL` (18: agents fn prompts routines domains profiles seeds models embeddings index graph claims captures shares state cache logs net), `ROOT_FILES` | `subtrees_map_onto_the_six_three_table` |
| retention and prune set | `Retention`, `prune_set` = cache, logs (+ index deep) | `prune_set_is_cache_and_logs_and_deep_adds_index`; `codex_home.rs::prune_…` |
| legacy trees read only by `migrate` (compat read where new is absent, warned) | `legacy`, `resolve_kind` (`Source::{LegacyEnv,LegacyTree}`), `warn_once` | proto tests; `migrate_…` tests |
| `CODEX_STATE_DIR` alias, deprecation window | `STATE_ALIAS_ENV` in `legacy_env_root`; warning naming `codex home migrate` | `codex_state_dir_still_works_as_an_alias_and_warns_once` |
| runtime dir exception (never `/tmp`, `sun_path`) | `runtime_dir`, `runtime_dir_acceptable`, `check_sun_path` | proto tests; `service_cli` socket test |
| the machine cache stays a separate system root | not moved (documented in §6.3 / D346) | `CODEX-HOME-RESULTS.md` |
| a project's `.codex/` stays project-local | unchanged | — |

## Notes

- **Scope**: the order's allowed paths were `codex-home/**` · `codex-proto/**` · `codex-netnode/**` ·
  `codex-cli/**` · `codex-graph/**` · `codex-models/**` · `codex-index/**` · `codex-jobs/**` ·
  `codex-cron/**` · `codex-secrets/**` · `codex-daemon/**` · `codex-cli/tests/**` + the three docs.
  Acceptance 1 ("no `~/.config/codex`, `~/.local/state/codex`, `~/.local/share/codex`,
  `~/Library/Caches/codex` default remains") needs every reader, so the resolver lines of nine
  further crates were changed to call `codex_proto::home` (nothing else in them): `codex-client`,
  `codex-write`, `codex-lang`, `codex-intent`, `codex-mcp`, `codex-pkg`, `codex-toolchain`
  (`codex-dev` follows its store), `codex-workspace`. Recorded in D347 §4 and the results doc.
- **Carried**: `codex-graph::layers` (XDG source-layer table) unchanged; the mountd/vfs volume
  runtime dir unchanged; `codex-mcp::Session::for_home` (isolated test constructor) unchanged.
- **Adjusted tests** for the moved defaults: `models_root.rs` fixture (default `<home>/models`,
  state dir pre-created), `codex-models` `root::tests::precedence…` and
  `dir::tests::candidate_roots…`, `service_cli` socket path, `surfaces` stderr (a warning line may
  precede the error), `cli_help` root page (home verbs). No test was weakened beyond the path
  expectation the order changed.
