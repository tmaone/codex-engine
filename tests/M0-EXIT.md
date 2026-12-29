# M0 exit checklist — criterion → evidence (ORD-007, M0-DoR §7)

Each binary row of `docs/implementation/plans/M0-DoR.md` §7 mapped to the test, command or file
that proves it. Run everything with:

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

State as of T7 (2026-12-29, `main`; D8 records and the 1-hour fuzz run are the last two items).

## §7 exit criteria

| # | criterion (M0-DoR §7) | evidence | state |
|---|---|---|---|
| 1 | `cargo test` green: unit + integration + golden JSON; parser fuzz target runs 1 h without a panic | unit: `codex-proto` 86, `codex-graph` 44, `codex-cli` 3; integration: `codex-cli` `tests/cli.rs` 19, `tests/fixtures_golden.rs` 11, `codex-graph` `tests/host.rs` 7; parser props: `codex-proto` `tests/parser_props.rs` 7 + `tests/parser_regressions.rs` 4; golden JSON in `tests/fixtures/golden/`; fuzz: `fuzz/` target `parse` — 10-min run clean at T5 (9,905,086 runs) and the **1-hour exit run at T7: `Done 34991427 runs in 3601 second(s)`, 9,717 exec/s, cov 1898, ft 10249, exit 0, no artifact** (command in `ORD-007` RESULT) | ✅ |
| 2 | `codex get env.PATH --json` returns valid JSON with value + facets on macOS and ubuntu-26.04 | goldens `tests/fixtures/golden/get-env-path.compact.json` + `.pretty.json` (`fixtures_golden::golden_get_env_path_json_compact/_pretty`), `codex-cli` `tests/cli.rs::get_env_path_json_compact_golden` + `host_smoke_get_and_depth_2_tree`; host run in `benches/M0.md`; same command run in the `codex-ubuntu-26.04` VM at T6 (`benches/results/linux-get-env-path.json`); Linux build in CI (`ubuntu-24.04`) | ✅ |
| 3 | `codex tree fs.~ --depth 2` returns the home tree (≤ 2 levels, truncated marker when capped) | fixture golden `tests/fixtures/golden/tree-home-depth2.masked.json` (`fixtures_golden::golden_tree_home_depth2_is_the_fixture_tree`: exact child set, file sizes, fixed mtimes, symlinks not followed, depth stops at 2, no `truncated`); cap + marker: `tests/cli.rs::tree_caps_a_large_listing_and_marks_it_truncated` (256 of 259, `truncated: true`, `… truncated` line), `tree_depth_0_shows_only_the_cell`, `tree_home_depth_2_json_has_the_fixture_tree`; host + VM runs in `benches/M0.md` | ✅ |
| 4 | both commands ≤ 80 ms p95 cold on macOS (host) and ubuntu-26.04 VM | `benches/M0.md` + raw `benches/results/{macos,linux}-*.json`: macOS p95 4.95 ms (`get`) / 43.83 ms (`tree`); Ubuntu 26.04 VM p95 0.62 ms / 2.63 ms (Annex I.2 budget 80 ms) | ✅ |
| 5 | unknown domain / missing facet / parse error → stable error code, exit 1, no panic | `fixtures_golden::golden_errors_are_stable_stderr_exit_1` with checked-in stderr goldens `error-unknown-domain.txt` (`E_UNKNOWN_DOMAIN`), `error-no-facet.txt` (`E_NO_FACET` + hint + path), `error-parse.txt` (`E_PARSE` + `at 1:10`), `error-not-found.txt` (`E_NOT_FOUND`); `tests/cli.rs::errors_are_stable_codes_on_stderr_exit_1`; never-panic: `codex-proto` `tests/parser_props.rs::arbitrary_text_never_panics_and_parse_errors_span_inside_the_input` + 10-min fuzz run; `codex-graph` `graph.rs` `unknown_domain_is_an_error`, `parse_errors_surface_as_parse_codes` | ✅ |
| 6 | `cargo clippy -- -D warnings`, `cargo fmt --check` clean | CI `.github/workflows/ci.yml` runs both on `ubuntu-24.04` and `cargo test --workspace`; run locally on macOS at T1–T7 | ✅ |
| 7 | README + benches + records written | `benches/M0.md` (T6) ✅; workspace README + ADR-style crate-boundary notes + record folding are **D8 / ORD-008** — pending | ⏳ D8 |

## Requirements closed by M0 → evidence

| req | statement (short) | evidence |
|---|---|---|
| R1 | a domain with no provider exists and reports absence, never an error | `fixtures_golden::golden_absent_domain_is_a_cell_not_an_error` + golden `get-pkg-absent.json` (`get pkg --json`: `kind: null`, `value: null`, `facets.desc` = "absent: domain \`pkg\` has no provider on this machine (R1)", exit 0) and its child `pkg.brew.installed.eza`; `codex-graph` `graph.rs::an_absent_domain_exists_and_reports_absence`, `host_graph_mounts_sixteen_domains_three_with_providers`; `tests/cli.rs::get_absent_domain_json_golden` |
| R2 | any node is reachable by a cell path; the address is the same string everywhere | `fixtures_golden::r2_cell_path_string_is_identical_across_outputs` (`cell` field echoes the requested string for 7 addresses; error message quotes `fs.~.nope`; tree child = parent address + segment); `codex-proto` `path.rs` grammar tests + `tests/parser_props.rs` round-trip |
| R3 | files are opaque until a field/element is requested | `fixtures_golden::opaque_files_are_not_parsed_or_echoed` (`.env` and `settings.toml` content markers never appear in `get`/`tree` output, size is the byte length, `@hash` reads bytes only when asked and equals blake3 of the content, default value is the path) + `golden_get_dotenv_desc_is_metadata_not_content` + `golden/get-dotenv-desc.json`; `codex-graph` `fs.rs::hash_is_computed_only_on_request`, `a_file_reports_size_ext_and_a_deferred_hash` |
| R10 | a facet that cannot be computed is null with `@desc` saying why, never an error | `tests/cli.rs::get_null_facet_json_carries_the_reason_under_desc` (`@hash` on an env var → `"hash": null` + reason under `facets.desc`); `codex-graph` `fs.rs::facets_requested_that_are_not_computed_read_null_with_a_reason`, `hash_of_a_directory_reads_null_with_a_reason`, `an_unreadable_file_still_stats_and_hashes_to_null_with_a_reason`, `env.rs::facets_requested_are_null_with_a_reason`; `get-pkg-absent.json` |
| R14 | skeletons only at start: directory listings, `$PATH`, `/etc/shells`, `$SHELL`, process env; no file content parsed, no package manager spawned | `codex-graph` `env.rs` unit tests (`login_shells_are_read_line_wise_skipping_comments_and_blanks`, `path_is_a_list_split_on_the_platform_separator`, …), `bin.rs` unit tests (`executables_on_path_are_indexed_by_name`, `non_executables_directories_and_dangling_symlinks_are_not_commands` — index from `stat` only, nothing executed), `fs.rs` (`hash_is_computed_only_on_request`); R3 test above; code review: no `Command::new` anywhere in `crates/` (nothing spawns a process) |
| R28 | the expression surface is the cell-path grammar plus §8 (M0 subset: paths, facets, quoted strings/escapes, indices, `~`, `(args)` parsed, not evaluated) | `codex-proto` `path.rs` grammar tests; `tests/parser_props.rs` (round-trip, canonical stability, spans); `tests/parser_regressions.rs`; `fuzz/` target `parse`; documented subset in `codex-proto` `lib.rs` |

## Not in M0 (checked absent by scope)

No evaluator (`codex-lang`), no daemon/IPC, no write path, no discovery/index, no TUI, no
package/config resolvers, no `@ops` execution, no secret scrubbing — see M0-DoR §2. The CLI has
only `get` and `tree` (`codex --help` lists those two verbs).
