# MODELS-ROOT-RESULTS — T206: the models root outside the codex home (ORD-202)

Date: 2027-01-01 · Order: ORD-202 · Record: D351 · Exit doc: `tests/MODELS-ROOT-EXIT.md`

## Verdict

The models root is one configurable directory: `[models] dir` in `config.toml`, `CODEX_MODELS_DIR`
over it, `CODEX_MODEL_DIR` kept as an alias, the default `$CODEX_HOME/models` (else the state-dir
default `<state root>/models`). `codex models paths|relocate|verify|prune|fetch` implement the
safe move: enumerate the artefacts, copy, verify every file by sha256, write the manifest
`<dir>/.codex-models.json`, switch the config through the palette, and (with `--move --yes`)
prune the old copy only once the copy verified. On this host `/Volumes/ext/models` is now
`models.dir`.

## What landed

### 1. The resolver (`crates/codex-models/src/root.rs`)

`resolve_root(lookup) -> ModelsRoot { root, source, default_root, config_file, exists }`, precedence:

| Tier | Value | `source` label |
|---|---|---|
| env | `CODEX_MODELS_DIR` | `env:CODEX_MODELS_DIR` |
| env (alias) | `CODEX_MODEL_DIR` — the embedder's historical name | `env:CODEX_MODEL_DIR` |
| config | `[models] dir` in `config.toml` (`~/` expands against HOME) | `config:models.dir` |
| default | `$CODEX_HOME/models`; without `CODEX_HOME`, `<state root>/models` (the state-dir default stays until ORD-199) | `default` |

`codex-models::dir` now has one candidate: the resolved root (`candidate_roots` returns it;
`resolve` finds `bge-small-en-v1.5/model.onnx`, or `model.onnx` at the root top). Every reader that
resolved the embedder (`ort_embedder::from_env`, `codex embed`, `codex graph index
semantic-build`, the mountd/vfs `CODEX_MODEL_DIR` reads) goes through it.

### 2. `codex models paths [--json]`

The four roots and where each came from: weights (path, source, source kind, exists), embedder (its
directory, `model.onnx` found), state (`<state root>/models`), default, and the config file with
whether it sets `models.dir`.

### 3. `codex models relocate <dir> [--copy|--move] [--yes] [--fallback]`

1. enumerate the model artefacts of the current root — every file except the state entries
   (`enlisted.json`, `bindings.json`, `tuning.json`, `bench/`) and dot entries; symlinks followed
   with a depth cap;
2. copy each to `<dir>`; a target file that exists with a different hash is **refused before any
   change**; an identical file is adopted, not rewritten;
3. re-hash every copied file and compare with the source sha256 — a mismatch removes the copies it
   made and fails with `E_MODEL_VERIFY` **before the config write**;
4. write the manifest `<dir>/.codex-models.json` (`{version: 1, root, created, files: [{path,
   bytes, sha256}]}`);
5. write `models.dir` through the palette (`config_cmd::set_models_dir` → the same `set_in_file`
   `codex config set` uses);
6. after the switch the target must be a readable directory, else `E_MODEL_UNAVAILABLE` naming the
   path; `--fallback` clears `models.dir` back to the default root instead;
7. `--move` (needs `--yes`; without it the command refuses and says why) prunes the old root's
   manifest files whose hash still matches, removes empty directories, and removes the stale
   manifest when nothing is kept — the end state is one copy. `--copy` (the default) keeps the old
   copy and says so. Relocating to the current root, or into a nested directory, is refused (lenient
   canonicalisation so `/var` and `/private/var` compare equal).

### 4. `codex models verify [--json]`

Hashes the configured root against its manifest: `missing`, `changed`, `extra`; exit 1 on a
failure; a missing manifest is a typed `E_MODEL_VERIFY` naming the path.

### 5. `codex models prune --yes`

Removes the stale copy in the **default** root — only manifest files whose hash still matches the
verified configured root — and refuses when the configured root does not verify, when it is the
default root (`IS the default root`), or when the two are the same directory. State files never
enter the manifest, so they are never removed. Needs `--yes`.

### 6. `codex models fetch <id> [--from <dir>]`

Restores the artefacts matching an id from a source root (default: the default root) into the
configured root, verified by sha256 and recorded in the manifest. Matching normalises both sides to
lowercase alphanumerics: `qwen3.5-2b` → `Qwen3.5-2B-Q4_K_M.gguf`, `qwen4-35b` →
`qwen4-35b/model.gguf`, `adapters` → `adapters/…`. An unknown id is `E_MODEL_UNAVAILABLE` naming
what the source holds. **No network downloader in this build**: `fetch` is the local restore from
the old/default copy (carried: the §30.4 downloader).

### 7. The palette and the help

`models.dir` is a palette key (`Ty::Str`, default `""`, description "the models root: where
weights, adapters and the embedder live (empty = $CODEX_HOME/models, else <state root>/models; env
CODEX_MODELS_DIR wins; T206)") — it appears in `codex config defaults`, `config set/get/reset
models.dir` work, and `CODEX_MODELS_DIR` is the palette's env var for it. The five verbs are in the
`models` domain page (`codex help models`), the root page's models line, and the CMDS registry
(`help.rs`).

## Numbers

- New crate code: `crates/codex-models/src/root.rs` (~330 lines), `relocate.rs` (~640 lines);
  `crates/codex-models/Cargo.toml` gains `toml = "0.8"` (already in the workspace).
- New CLI code: `crates/codex-cli/src/models_cmd.rs` (+~400 lines: `run_paths`, `run_relocate`,
  `run_verify`, `run_prune`, `run_fetch`), `config_cmd.rs` (+ `set_models_dir`, one KeySpec),
  `cli.rs` (5 `ModelsCommand` variants), `help.rs` (5 Cmd entries, domain line, one config line).
- Tests: `crates/codex-cli/tests/models_root.rs` (12), `root.rs` 3 unit tests, `relocate.rs` 5 unit
  tests, `dir.rs` reworked candidate test; `cli_help.rs` root page re-pinned.
- Suite: see § Checks.

## Host state (acceptance 5)

- `models.dir = "/Volumes/ext/models"` written to `~/.config/codex/config.toml` through
  `codex config set models.dir /Volumes/ext/models`; `codex models paths` on the host:
  ```
  weights   /Volumes/ext/models  (config:models.dir)  exists
  embedder  /Volumes/ext/models/bge-small-en-v1.5  model.onnx found
  state     /Users/mds/.local/state/codex/models  missing
  default   /Users/mds/.local/state/codex/models  missing
  config    /Users/mds/.config/codex/config.toml  (models.dir = /Volumes/ext/models)
  ```
- `~/.cache/codex/models` (symlink → `/Volumes/ext/models`) removed with `/usr/bin/trash`
  (`~/.Trash/models`); the config replaces it.
- `data/models`, `data/adapters`, `data/adapt-rt` symlinks are **kept**: the standing guardrail
  says never touch `data/`, and `probes/lingual/produce_cards_full.py` and
  `probes/runtime-adapter/*` still name `data/models/…` and `data/adapt-rt/…` (removing them would
  break the probes). Remove them when the probes move to the config:
  `/usr/bin/trash -v data/models data/adapters data/adapt-rt`.
- The host root has no manifest yet (`codex models verify` reports `no manifest`); writing one
  means a `relocate` to a fresh directory (the 37 GB copy is the owner's call).

## Checks

- `cargo fmt --all -- --check` → clean.
- `cargo clippy --workspace --all-targets -- -D warnings` → clean.
- `cargo test --workspace --no-fail-fast` → **1421 passed, 0 failed, 3 ignored** (237 rows; +20
  over 1401: `models_root.rs` 12 + `root.rs` 3 + `relocate.rs` 5; log
  `/tmp/t206-workspace-test.log`).
- `python3 tools/docs/build.py` → `built: records 923 sections 507 edition 1177146 chars;
  unknown ids 1; dup []`; `check.py` → records 923, no duplicate ids, the only unresolved
  reference the pre-existing `Q01` (D351 indexed).

## Not done / carried

- The §30.4 network downloader for `fetch` (this build restores from a local source root).
- The `blobs/` + `snapshots/` + `assets.db` layout of §30.3 (the order asked for the flat
  `.codex-models.json` manifest; content-addressed storage is a separate step).
- `codex home` (ORD-199) replacing the state-dir default for the unset case.
- A manifest for the host root (a relocate to a fresh directory writes it; 37 GB to copy).
