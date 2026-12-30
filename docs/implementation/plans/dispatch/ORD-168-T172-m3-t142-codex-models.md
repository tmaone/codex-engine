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
