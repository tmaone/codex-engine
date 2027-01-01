# MODELS-ROOT-EXIT — T206: the models root outside the codex home (ORD-202)

Date: 2027-01-01 · Order: ORD-202 · Record: D351 ·
Results: `docs/implementation/plans/MODELS-ROOT-RESULTS.md` ·
Host: Apple M1 (arm64), macOS 27.3.1, rustc 1.101.0.

**Verdict.** Rows 1–4 pass; row 5 is **PARTIAL** — `/Volumes/ext/models` is set as `models.dir` and
`~/.cache/codex/models` is removed, the `data/` symlinks were kept (standing guardrail: never
touch `data/`; the probes still name those paths), the commands and the restore/remove line are in
the RESULTS.

## Acceptance rows

| # | Criterion | Verdict | Evidence |
|---|---|---|---|
| 1 | `models.dir` in `config.toml` + `CODEX_MODELS_DIR` override; `CODEX_MODEL_DIR` still works; `codex models paths --json` reports the roots and their source; no reader ignores the setting | **PASS** | `models_root.rs::paths_reports_the_roots_and_their_source_with_the_precedence` (default → `config:models.dir` → `env:CODEX_MODEL_DIR` → `env:CODEX_MODELS_DIR`; `CODEX_HOME` names the default; json `weights.source/source_kind/exists`, `embedder.found`, `state`, `default`, `config.sets_models_dir`); `::a_reader_follows_the_configured_root` (config only, no env: `embedder.found` true inside the configured root, `codex embed` does not report `model.onnx not found`); `::models_dir_is_in_the_config_palette_and_the_domain_help` (`config defaults` lists `models.dir`, `config set/get/reset`, the env override, the help); unit: `root.rs::precedence_is_env_models_dir_then_alias_then_config_then_default`, `::a_tilde_in_the_config_expands_against_home`, `::the_root_exists_bit_follows_the_filesystem`; `dir.rs::candidate_roots_is_the_one_resolved_models_root`. |
| 2 | `codex models relocate <dir>` copies, verifies by hash, writes the config, and with `--move` prunes the old root — no duplicates left; a hash mismatch aborts before the config change | **PASS** | `relocate_copies_verifies_writes_the_config_and_keeps_the_old_copy` (3 files, manifest with bytes + sha256 per file, state excluded, `config get models.dir` = <dir>, old copy kept, `verify` ok); `relocate_move_prunes_the_old_root_once_verified_and_needs_yes` (`--move` without `--yes` refuses and copies nothing; `--move --yes` prunes 3 files, new root holds them, old root's artefacts gone, `enlisted.json` kept, `verify` ok); `a_conflicting_target_file_aborts_before_the_config_change` (a different file at the target → refused, no config written, no manifest, target untouched, root still default); unit `relocate.rs::copy_verified_writes_the_manifest_and_verify_detects_changes` (a post-copy sha mismatch is `E_MODEL_VERIFY` and the copies are removed); `relocate_adopts_identical_files_already_present_and_never_overwrites_a_different_one`; `relocate_refuses_the_root_itself_and_a_nested_target`; `relocate_fallback_keeps_the_default_root_when_the_target_is_gone`. |
| 3 | `codex models verify` detects a corrupted/missing file; `codex models prune` removes only a stale copy with a verified one in the configured root; `fetch` refetches a missing model | **PASS (fetch: local restore)** | `verify_detects_a_corrupted_and_a_missing_file` (changed → exit 1 + `changed: Qwen3.5-2B-Q4_K_M.gguf`; missing → `missing: bge-small-en-v1.5/tokenizer.json`; json `ok:false`; no manifest → typed `E_MODEL_VERIFY`, exit 1); `prune_removes_only_a_verified_stale_copy_in_the_default_root` (no `--yes` refuses; a corrupted configured root refuses and leaves the stale copy; verified → 3 stale files removed, configured root and `enlisted.json` untouched, second prune 0; configured root == default root → refused); `fetch_refetches_a_missing_model_into_the_configured_root` (`fetch qwen3.5-2b` restores the file from the default root, manifest updated, `verify` ok; `--from <dir>`; unknown id → `E_MODEL_UNAVAILABLE`; the configured root is not its own source); unit `relocate.rs::prune_removes_only_hash_matching_files`, `::fetch_matches_ids_loosely_and_updates_the_manifest`. **Carried**: the network re-download is not in this build — `fetch` restores from a local source root (D351 §7). |
| 4 | Tests hermetic (temp dirs, small fake files — never the real 37 GB in a test); `cargo fmt --check`, `clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace --no-fail-fast` green; exit doc; record D0351; `## ACK` / `## RESULT`; commit + push `main` | **PASS (commit; push left to the researcher, as the sprint prompt says)** | § Checks; every fixture is a `tempfile::tempdir()` with byte-string fake artefacts (15 bytes total). |
| 5 | On this host, after the order: `/Volumes/ext/models` set as `models.dir`; the symlinks in `data/` and `~/.cache/codex/models` removed in favour of the config (a note in the RESULTS) | **PARTIAL** | `codex config set models.dir /Volumes/ext/models` → `~/.config/codex/config.toml` has `[models] dir = "/Volumes/ext/models"`; `codex models paths` on the host: `weights /Volumes/ext/models (config:models.dir) exists`, `embedder /Volumes/ext/models/bge-small-en-v1.5 model.onnx found`. `~/.cache/codex/models` trashed (`/usr/bin/trash -v` → `~/.Trash/models`). **Kept**: `data/models`, `data/adapters`, `data/adapt-rt` — the standing guardrail forbids touching `data/`, and `probes/lingual/produce_cards_full.py` + `probes/runtime-adapter/*` still name those paths; removal line and reason in RESULTS § Host state. |

## Checks

- `cargo fmt --all -- --check` → clean (exit 0).
- `cargo clippy --workspace --all-targets -- -D warnings` → clean (exit 0).
- `cargo test --workspace --no-fail-fast` → **1421 passed, 0 failed, 3 ignored** (237 rows).
- `python3 tools/docs/build.py` → `built: records 923 sections 507 edition 1177146 chars;
  unknown ids 1; dup []`; `check.py` → records 923, no duplicate ids, the only unresolved reference
  the pre-existing `Q01` (D351 indexed).

## Suite

- New: `crates/codex-models/src/root.rs` (3 unit tests), `crates/codex-models/src/relocate.rs`
  (5 unit tests), `crates/codex-cli/tests/models_root.rs` (12 tests).
- Changed: `dir.rs` (single-root resolution + its test), `help.rs` (5 Cmds, the models domain line
  and config line), `cli_help.rs` (root page snapshot), `config_cmd.rs` (`models.dir` KeySpec +
  `set_models_dir`), `cli.rs` (5 `ModelsCommand` variants), `models_cmd.rs` (the five verbs).

## Notes

- `E_MODEL_VERIFY` is a new `domain::ModelError` constructor (the §30.4 code); `ModelError` codes
  surface in the message as `E_VALIDATION: E_MODEL_VERIFY: …` through the existing `coded()`
  wrapper (the models family pattern).
- `models paths` reports `state` = `<state root>/models` (`enlisted.json`, `bindings.json`,
  `tuning.json`, `bench/`) separately from the weights root — the state stays in the state dir
  when the models move.
- `relocate` with an env source still writes the config but says the env wins (note in the output);
  `--fallback` clears `models.dir` back to the default root.
- Carried: the §30.4 downloader for `fetch`; the `blobs/`+`snapshots/`+`assets.db` layout; a
  manifest for the host root (a relocate to a fresh directory writes it); ORD-199's `codex home`
  replacing the state-dir default.
