---
id: "D351"
type: "dec"
title: "T206 (ORD-202) the models root — one resolver (`CODEX_MODELS_DIR` > `CODEX_MODEL_DIR` > `[models] dir` > default `$CODEX_HOME/models` / `<state root>/models`), `codex models paths|relocate|verify|prune|fetch`, the `.codex-models.json` manifest, hash-verified relocate with the config written through the palette"
status: "agreed"
defined_in: "§30.3 store layout; §30.4 acquisition and verification; D346 §6.3 (where state lives)"
reason: "ORD-202 (T206) delivered; tests/MODELS-ROOT-EXIT.md; results docs/implementation/plans/MODELS-ROOT-RESULTS.md"
refs: ["2-R101", "D346", "30.3", "30.4", "D345", "D344"]
---

ORD-202 delivered; `tests/MODELS-ROOT-EXIT.md` is the acceptance record and
`docs/implementation/plans/MODELS-ROOT-RESULTS.md` the account.

1. **One resolver** (`crates/codex-models/src/root.rs`): `resolve_root(lookup) -> ModelsRoot { root,
   source, default_root, config_file, exists }`. Precedence: `CODEX_MODELS_DIR` (env) >
   `CODEX_MODEL_DIR` (env, the embedder's historical name, kept as an alias) > `[models] dir` in
   `config.toml` (a leading `~/` expands against HOME) > the default. The default is
   `$CODEX_HOME/models` when `CODEX_HOME` is set, else `<state root>/models` (the state-dir default
   stays until the codex home lands, ORD-199) — `CODEX_STATE_DIR` → `$XDG_STATE_HOME/codex` →
   `~/.local/state/codex`. `ModelsRoot.source` is `RootSource::{Env(name), Config, Default}` with a
   label (`env:CODEX_MODELS_DIR`, `config:models.dir`, `default`).
2. **Every reader goes through it.** `codex-models::dir` (`candidate_roots` is now the single
   resolved root; `resolve` looks for `bge-small-en-v1.5/model.onnx` or `model.onnx` at its top —
   the embedder, `ort_embedder::from_env`, `codex graph index semantic-build`, `codex embed`, the
   mountd/vfs `CODEX_MODEL_DIR` reads all resolve through the same function). `models.dir` is a
   palette key (`config_cmd::SECTIONS` → `models.dir`, `Ty::Str`, default `""`, in
   `codex config defaults`); `codex models relocate` writes it with the palette's own
   `set_in_file` (a new `config_cmd::set_models_dir`), never hand-editing.
3. **`codex models paths [--json]`**: weights (path, source label, source kind, exists),
   embedder (its directory inside the root, `model.onnx` found), state (`<state root>/models`,
   exists), default (path, exists), config (file, whether it sets `models.dir`).
4. **`codex models relocate <dir> [--copy|--move] [--yes] [--fallback]`**: enumerates the model
   artefacts of the current root (every file except state entries — `enlisted.json`,
   `bindings.json`, `tuning.json`, `bench/` — and dot-entries, symlinks followed with a depth cap),
   copies them to `<dir>`, re-hashes **every file at the destination** and compares with the
   source sha256, writes `<dir>/.codex-models.json` (version, root, created, files: `{path, bytes,
   sha256}`), then writes `models.dir` through the palette. A destination file that exists with a
   different hash is refused (never overwritten) **before** any config change; a hash mismatch
   after copying removes the copies it made and fails with `E_MODEL_VERIFY` before the config
   change. Default is `--copy` (the old copy kept, said so); `--move` prunes the old root's
   manifest files whose hash still matches, removes empty dirs, drops the stale manifest and is
   gated on `--yes` (the destructive step; without it the command refuses and says why). Relocating
   to the current root or into a nested directory is refused (lenient canonicalisation so
   `/var` and `/private/var` compare equal). After the switch the target must be a readable
   directory, else `E_MODEL_UNAVAILABLE` naming the path; `--fallback` clears `models.dir` back to
   the default root instead. When the source came from an env var the report says so (the env
   still wins over the written config).
5. **`codex models verify [--json]`**: hashes the configured root against its manifest and reports
   `missing` / `changed` / `extra`; exit 1 on a failure (or on a missing manifest, a typed
   `E_MODEL_VERIFY` naming the path).
6. **`codex models prune --yes`**: removes the stale copy in the **default** root — only the
   manifest files whose hash still matches the verified configured root; refuses when the
   configured root does not verify, when it is the default root itself (`IS the default root`), or
   when the two are the same directory; state files are never in the manifest; needs `--yes`.
7. **`codex models fetch <id> [--from <dir>]`**: restores the artefacts matching a model id (both
   sides normalised to lowercase alphanumerics: `qwen3.5-2b` matches `Qwen3.5-2B-Q4_K_M.gguf`,
   `qwen4-35b` matches `qwen4-35b/model.gguf`, `adapters` matches `adapters/…`) from the source
   root (default: the default root) into the configured root, verified by sha256 and recorded in
   the manifest. **No network downloader in this build** — the fetch is the local restore from the
   old/default copy; a real re-download needs the §30.4 downloader (`assets.db`, mirrors), carried.
8. **Host state** (acceptance 5): `models.dir = "/Volumes/ext/models"` is set in
   `~/.config/codex/config.toml`; `~/.cache/codex/models` (a symlink to the SSD) was trashed; the
   `data/{models,adapters,adapt-rt}` symlinks are **kept** — the standing guardrail says never
   touch `data/`, and `probes/lingual/produce_cards_full.py` / `probes/runtime-adapter/*` still
   name those paths (removing them would break the probes; the note and the restore/remove
   commands are in the RESULTS). `codex models paths` on the host reports `config:models.dir`,
   embedder found.
9. **Carried**: the network downloader for `fetch`; the `assets.db`/`blobs/`+`snapshots/` layout of
   §30.3 (the manifest here is the flat `.codex-models.json` the order asked for, one row per
   file); a manifest for the host root (write one with a relocate to a fresh directory; verify then
   works); `codex home` (ORD-199) replacing the state-dir default.
