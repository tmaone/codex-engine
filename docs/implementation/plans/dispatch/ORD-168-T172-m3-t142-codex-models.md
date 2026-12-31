# ORD-168 — T172: M3 pre-work — T142 `codex-models` + `OrtEmbedder` (CPU-only)

status: queued · milestone: M3 task T142 (owner word 2026-12-30: T142 may run before the lease
ends; the timing gates are deferred) · refs: `M3-DoR.md` D1, D2, D7, task T142; spec §30.1–§30.6,
§30.8, §30.11, §25.4–§25.5, §26.4; deliverable `tests/M3-T142-EXIT.md`

## Goal
The `codex-models` crate with the `ModelRuntime` trait and the `OrtEmbedder` behind it, the
**embedder contract as data** with a stable `contract_hash`, lazy load / idle unload, model-dir
resolution, and the hermetic `TinyEmbedder` test path. CPU only, no semantic index yet (T143
waits for the finished descriptions), no CLI search changes (T144).

## Scope (allowed paths)
New `crates/codex-models/**`, `Cargo.toml` (`codex-models`; `ort = "=2.0.0-rc.15"` pinned exact,
`sha2`/`blake3` as used elsewhere, `serde`), `crates/codex-cli/src/{*.rs, tests/*}` only if a
small probe verb is added (`codex embed` — optional, record), `README.md`, this order,
`plans/NEXT-STEPS.md`, `tests/M3-T142-EXIT.md`. No `unsafe`; no `unwrap`/`expect` in library
code; no literal secret-shaped strings; the model file is git-ignored under the model dir — never
commit it; tests hermetic via `TinyEmbedder`.

## What to build (M3-DoR D1, D2, D7)
1. `ModelRuntime` trait: embed batch → vectors (L2-normalised f32 or int8 contract output),
   `contract()` (id, dims, pooling, normalise, max_length, truncation, batch, prefixes,
   quant), `contract_hash()` (canonical JSON → blake3/sha256 as D2 says), load/unload state,
   last-used timestamp.
2. `EmbedderContract` data: `{model_id, file_sha256, dims 384, pooling "cls", normalise true,
   max_length 256 (512 hard max), truncation, batch, query_prefix "", doc_prefix "",
   quant int8}`; canonical JSON; `contract_hash` stable across runs; any change of the struct
   yields a new hash (unit test).
3. `OrtEmbedder`: `ort` **2.0.0-rc.15 exact**; CPU execution provider; `intra_op` threads from
   the contract; custom ops disabled; bounded metadata reader; fixed length padding class
   (max_len 256; 512 hard max); CLS pooling; L2 normalise; tokenizer from the model dir
   (bge-small-en-v1.5 family — tokenizer.json).
4. Lazy load on first semantic call; **idle unload after 5 min**; last-used timestamp in
   state; a missing model file is a recorded degradation (`semantic off`, lexical answers —
   never a startup error).
5. Model-dir resolution: `CODEX_MODEL_DIR` / `<config_home>/models` / `~/.cache/codex/models`
   (documented order); `file_sha256` checked when the file exists; a mismatch records the
   reason and degrades.
6. `TinyEmbedder` (deterministic vectors from a hash) so sidecar/RRF tests can run hermetically
   later (T143 uses it); the real `OrtEmbedder` test runs when the model file resolves, else
   skipped with a recorded reason.
7. If the bge-small ONNX + tokenizer are not on this host: **download them** into the model dir
   (HF `BAAI/bge-small-en-v1.5` onnx, ~130 MB — pre-authorized), run the `OrtEmbedder` test on
   the real file, and record dims/time/variances in the exit doc. The file stays git-ignored.

## Acceptance
1. `contract_hash` deterministic across runs; changing any contract field changes it;
2. `OrtEmbedder` embeds a fixture sentence → 384-dim L2-normalised vector; batch consistency
   (same text → same vector; padding class fixed) recorded;
3. lazy load + idle unload observable (state timestamps);
4. missing model → degraded, no error;
5. `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
   `cargo test --workspace --no-fail-fast` green (prior suite unchanged, 991+ by then);
   `tests/M3-T142-EXIT.md`; `## ACK` / `## RESULT`; commit + push `main`.
   Timing gates (latency/RSS) are NOT this order — they belong to T145 with the GPU free.

Executor: **development** session (sequential, `main`); persona per `AGENTS.md`.

## ACK

## RESULT

Delivered on `main`; `tests/M3-T142-EXIT.md`; record D306.

- `codex-models` crate (workspace member): `ModelRuntime` trait; `EmbedderContract` as data with
  blake3 `contract_hash` of its canonical JSON (any field change mints a new namespace);
  `OrtEmbedder` on `ort = "=2.0.0-rc.15"` exact (CPU EP, `intra_op` threads from `OrtConfig`,
  no custom ops, BERT WordPiece tokenizer, CLS pooling, L2 normalise, fixed padding class 8,
  max_length 256 ≤ 512); lazy load on the first embed; idle unload after 300 s with `loads`/
  `unloads`/`idle_unloads`/`last_used_unix` in `RuntimeState`; model-dir resolution
  `CODEX_MODEL_DIR` → `<config_home>/models` → `~/.cache/codex/models` with sha256 verification
  and a recorded degradation (semantic off, `ModelError::Unavailable`) when missing/mismatched —
  never a startup error; `TinyEmbedder` for hermetic tests; `codex embed [--json] [--tiny]` probe.
- Model downloaded to `~/.cache/codex/models/bge-small-en-v1.5/` (git-ignored, outside the repo):
  `model.onnx` sha256 `828e1496d7fabb79cfa4dcd84fa38625c0d3d21da474a00f08db0f559940cf35`, tokenizer
  sha256 `d241a60d5e8f04cc1b2b3e9ef7a4921b27bf526d9f6050ab90f9267a1f9e5c66`. The real `OrtEmbedder`
  tests ran on it: dims 384, norm 1.0, cold first embed 1887 ms (incl. session load), warm batch
  of 3 = 84 ms, same-text and batch-vs-single max diff 0.0; timing gates remain T145's.
- Tests added: 18 (codex-models unit 8, `tests/t142.rs` 6, doctest 1; `codex-cli/tests/m3_t142.rs`
  3).
- `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -- -D warnings`
  clean; `cargo test --workspace --no-fail-fast` **1152 passed, 0 failed** (prior 1134 + 18).
- Commit on `main`; push blocked by the approval guard.
