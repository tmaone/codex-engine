# M3 T142 — `codex-models` + `OrtEmbedder`: sign-off (2026-12-31)

**Status:** closed (M3 pre-work, CPU-only) · **Order:** ORD-168 (T172) · **Tests:** 1152 passing
· **Exit:** `tests/M3-T142-EXIT.md` · **Decisions:** D0306

## What landed
New crate **`crates/codex-models`**: `ModelRuntime` trait (contract, contract_hash, embed, state,
tick(now), unload, degradation, available), `RuntimeState { loaded, last_used_unix, loads,
unloads, … }`; **`EmbedderContract` as data** (`model_id`, `file_sha256`, dims 384, pooling cls,
normalise, max_length 256 (≤512), truncation tail, batch 32, prefixes, quant int8) with a stable
`contract_hash`; **`OrtEmbedder`** (`ort = =2.0.0-rc.15` exact, CPU EP, intra_op threads in
`OrtConfig`, self-contained BERT WordPiece tokenizer, CLS pooling, L2 normalise, padding class 8,
lazy load on first call, idle unload after 5 min); degradation on missing model / sha mismatch /
missing tokenizer (recorded at `open()`, never an error); model-dir resolution `CODEX_MODEL_DIR`
→ `<config_home>/models` → `~/.cache/codex/models`; `TinyEmbedder` (blake3 vectors, own
`tiny-hash-384` contract); `codex embed [--json] [--tiny] <texts>` probe.

**Real model run**: BAAI/bge-small-en-v1.5 `model.onnx` 133,093,490 B (sha256 `828e1496…940cf35`)
+ tokenizer.json in `~/.cache/codex/models/bge-small-en-v1.5/` (outside the repo, git-ignored);
the real `OrtEmbedder` test ran on it (dims/time recorded in the exit doc).

Tests: +18 new; **1152 passed / 0 failed**; fmt/clippy clean. Deviation recorded: intra_op
threads live in `OrtConfig`, not in the contract (a thread count inside the contract would mint
a new vector namespace for a scheduling knob).

## Not this order (M3 proper, T143–T146)
Semantic index sidecar build (needs the finished card descriptions), hybrid recall/router,
the evaluation gates (the timing/RSS gates belong to T145 with the GPU free), M3 sign-off.

## Next
ORD-169 (T173): release hardening — the last order in the overnight queue.
