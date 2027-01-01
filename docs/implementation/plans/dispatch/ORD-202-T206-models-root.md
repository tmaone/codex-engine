# ORD-202 — T206: the models root — a configurable model directory outside the codex home, `codex models paths|relocate|verify|prune`

status: queued · milestone: M9.8 (owner direction 2027-01-01: models on `/Volumes/ext/models`) · refs: 2-R101 §10, D346 §6.3, §30.3–§30.4 (model dir resolution), ORD-199 (the codex home)

**Why:** the models now live on an external SSD (`/Volumes/ext/models`: Qwen3.5-2B/4B, qwen4-35b,
adapters, adapt-rt, bge-small-en-v1.5) reached today by symlinks from `data/models`,
`data/adapters`, `data/adapt-rt` and `~/.cache/codex/models`. The owner asks for this as a
first-class capability: **a configurable models directory outside the home**, and a command that
relocates the models safely — move, verify, switch, clean up — so the user never keeps duplicates
or has to clean up by hand.

## Goal

1. **One resolver** — `models.dir` in `config.toml` (new key, default `$CODEX_HOME/models`, i.e.
   `~/.codex/models` after ORD-199; until then the state-dir default stays), env
   `CODEX_MODELS_DIR` (wins over config), and `CODEX_MODEL_DIR` kept as an alias for the embedder
   root (existing name in `codex-models/src/dir.rs`). Precedence: env > config > default. Every
   reader goes through it: `codex-models::dir` (embedder), the gguf model paths (`codex models
   run|serve|bench|enlist`), `codex-workspace`/`codex-cli` wherever a model file path is built.
2. **`codex models paths [--json]`** — the resolved roots (weights, embedder, state), which one
   came from where, and whether each exists.
3. **`codex models relocate <dir> [--copy|--move] [--yes]`** — the safe move:
   a. enumerate the model artefacts of the current root (weights, adapters, embedder);
   b. copy to `<dir>` (default `--copy`), **verify every file by content hash** (sha-256; a
      manifest is written to `<dir>/.codex-models.json` with sizes + hashes);
   c. write `models.dir = "<dir>"` into the config (the same config palette, no hand editing);
   d. prune the old root **only after** the verification passes (`--move`; default keeps the old
      copy and says so unless `--move` is given; the end state for `--move` is one copy);
   e. a missing/unreadable target after the switch → typed error naming the path; `--fallback`
      uses the default root; **refetch**: `codex models fetch <id>` re-downloads a missing model
      into the configured root and then prunes the old copy — the fallback the owner asked for.
4. **`codex models verify [--json]`** (hash the configured root against its manifest; report
   missing/changed files) and **`codex models prune [--yes]`** (remove a stale copy of the models
   in the default/home root when the configured root holds a verified copy — never the configured
   root, never an unverified one).
5. **Docs**: `docs/implementation/plans/MODELS-ROOT-RESULTS.md`, record `D0351`,
   `tests/MODELS-ROOT-EXIT.md`, `NEXT-STEPS.md`; config palette docs for `models.dir` (it appears
   in `codex config defaults` with its description).

## Scope (allowed paths)

`crates/codex-models/**`, `crates/codex-cli/src/{models_cmd.rs, config_cmd.rs, cli.rs, help.rs}`,
`crates/codex-config/**` (if the palette lives there), `crates/codex-cli/tests/**`,
`docs/implementation/plans/MODELS-ROOT-RESULTS.md`, `docs/implementation/records/dec/D0351-*.md`,
`tests/MODELS-ROOT-EXIT.md`, `docs/implementation/plans/NEXT-STEPS.md`, `docs/implementation/index/**`.

## Acceptance

1. `models.dir` in `config.toml` + `CODEX_MODELS_DIR` override; `CODEX_MODEL_DIR` still works;
   `codex models paths --json` reports the roots and their source; no reader ignores the setting.
2. `codex models relocate <dir>` copies, verifies by hash, writes the config, and with `--move`
   prunes the old root — no duplicates left; a hash mismatch aborts before the config change.
3. `codex models verify` detects a corrupted/missing file; `codex models prune` removes only a
   stale copy with a verified one in the configured root; `fetch` refetches a missing model.
4. Tests hermetic (temp dirs, small fake files — never the real 37 GB in a test); `cargo fmt
   --check`, `clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace
   --no-fail-fast` green; exit doc; record D0351; `## ACK` / `## RESULT`; commit + push `main`.
5. On this host, after the order: `/Volumes/ext/models` set as `models.dir`; the symlinks in
   `data/` and `~/.cache/codex/models` removed in favour of the config (a note in the RESULTS).

Executor: **development** session (sprint 3); persona per `AGENTS.md`.

## ACK

Executor: development session (sprint 3), 2027-01-01. Goal: one configurable models root outside
the codex home (`[models] dir`, `CODEX_MODELS_DIR`, `CODEX_MODEL_DIR` kept), with
`codex models paths|relocate|verify|prune|fetch` so the models can move safely and never stay
duplicated. Out of scope: the real 37 GB in tests (temp dirs, byte-sized fake artefacts only), the
§30.4 network downloader, the `blobs/`+`snapshots/`+`assets.db` layout, `data/` (kept — guardrail +
probes), secrets, the GPU job, ORD-199/200 files.

## RESULT

Delivered; rows 1–4 pass, row 5 partial (documented).

1. **One resolver** (`crates/codex-models/src/root.rs`): `CODEX_MODELS_DIR` > `CODEX_MODEL_DIR`
   (alias) > `[models] dir` in `config.toml` (`~/` expanded) > default `$CODEX_HOME/models` (else
   `<state root>/models`). `codex-models::dir` has one candidate — the resolved root; the embedder,
   `codex embed`, `graph index semantic-build`, mountd/vfs all read it. `models.dir` is a palette
   key (`config defaults`, `config set/get/reset`), written by `config_cmd::set_models_dir`.
2. **`codex models paths [--json]`**: weights (path, source label + kind, exists), embedder
   (directory, found), state, default, config file.
3. **`codex models relocate <dir> [--copy|--move] [--yes] [--fallback]`**: enumerates the artefacts
   (state/dot entries excluded), copies, re-hashes every file and compares with the source, writes
   `<dir>/.codex-models.json` (`{path, bytes, sha256}`), writes `models.dir`; a different file at
   the target or a hash mismatch aborts **before** the config change (`E_MODEL_VERIFY`, copies
   removed); `--move --yes` prunes the old root's verified files (one copy left), `--move` without
   `--yes` refuses; `--fallback` clears `models.dir` when the target is unreadable; relocating onto
   itself or into a nested dir is refused.
4. **`codex models verify [--json]`** — exit 1 on missing/changed/extra, typed `E_MODEL_VERIFY` for
   a missing manifest; **`prune --yes`** — stale default-root copy only, only when the configured
   root verifies, never the configured root, state files untouched; **`fetch <id> [--from <dir>]`**
   — local restore by id (normalised match), sha256-verified, manifest updated. No network
   downloader in this build (carried, D351 §7).
5. **Host**: `models.dir = "/Volumes/ext/models"` set in `~/.config/codex/config.toml` through
   `codex config set`; `codex models paths` → `weights /Volumes/ext/models (config:models.dir)
   exists`, `embedder …/bge-small-en-v1.5 model.onnx found`; `~/.cache/codex/models` trashed;
   `data/{models,adapters,adapt-rt}` symlinks kept (standing guardrail + probes still name them;
   removal line in RESULTS § Host state).
6. **Gates**: `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -- -D
   warnings` clean; `cargo test --workspace --no-fail-fast` **1421 passed / 0 failed / 3 ignored**
   (237 rows, +20: `models_root.rs` 12, `root.rs` 3, `relocate.rs` 5); `python3 tools/docs/build.py`
   records 923. D351 written; exit `tests/MODELS-ROOT-EXIT.md`; results
   `docs/implementation/plans/MODELS-ROOT-RESULTS.md`; NEXT-STEPS § T206. Commit on `main` (not
   pushed — the researcher pushes).
