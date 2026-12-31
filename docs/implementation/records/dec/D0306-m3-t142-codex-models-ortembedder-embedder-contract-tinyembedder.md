---
id: "D306"
type: "dec"
title: "M3 T142 (ORD-168): codex-models crate — ModelRuntime trait, embedder contract as data with a stable contract_hash (blake3 of canonical JSON, dims 384, cls, normalise, max_length 256, padding class 8, int8 quant), CPU-only OrtEmbedder on ort 2.0.0-rc.15 exact (bge-small-en-v1.5, self-contained BERT WordPiece tokenizer, lazy load, 5-minute idle unload, process-global ONNX Runtime environment), model-dir resolution (CODEX_MODEL_DIR, config home, cache) with sha256 verification and recorded degradation, hermetic TinyEmbedder, codex embed probe"
status: "agreed"
defined_in: "M3 T142"
reason: "ORD-168 (T172) delivered; tests/M3-T142-EXIT.md"
refs: ["30.1", "30.2", "30.3", "30.4", "30.6", "30.11"]
---

ORD-168 delivered; `tests/M3-T142-EXIT.md`.

- **codex-models** (new crate): `contract.rs` (`EmbedderContract`, canonical JSON, `contract_hash`
  blake3, `validate`, `padded_len` with the fixed padding class 8, `BGE_SMALL_ONNX_SHA256`),
  `runtime.rs` (`ModelRuntime`, `RuntimeState`, `Degrade`, `ModelError`, `IDLE_UNLOAD_SECS` 300,
  `l2_normalise`/`l2_norm`/`quantise_int8`), `ort_embedder.rs` (`OrtEmbedder`, `OrtConfig`,
  `degrade_reason`, process-global `ort` Environment, `with_intra_threads`, CLS pooling, lazy
  load, idle unload, `Unavailable` on degradation), `dir.rs` (`candidate_roots`, `resolve`,
  `sha256_file`, `verify_sha256`), `tokenizer.rs` (BERT WordPiece from `tokenizer.json`),
  `tiny.rs` (`TinyEmbedder`).
- **codex-cli**: `Command::Embed` + `embed_cmd.rs` probe (`--json`, `--tiny`; degraded exit 0);
  `codex-models` dependency; workspace member.
- **Measurements** (real model, macOS arm64 CPU, debug build): contract hash `d4e556f5…`; cold
  first embed 1887 ms incl. session load; warm batch of 3 84 ms; same text twice and batch-vs-single
  max diff 0.0; dims 384, norm 1.0; idle unload at 301 s, reload `loads == 2`. Model
  `BAAI/bge-small-en-v1.5` onnx (133,093,490 B, sha256 `828e1496…940cf35`) + tokenizer.json in
  `~/.cache/codex/models/bge-small-en-v1.5/` — outside the repo, never committed.
- **Deviations**: `intra_op` threads are `OrtConfig` (runtime config), not a contract field — a
  thread count must not mint a new vector namespace; the tokenizer is self-contained (no
  `tokenizers` dependency); `quant` is the sidecar's int8 storage form while the runtime returns
  f32 vectors (plus `quantise_int8`).
- **Tests**: `crates/codex-models` unit 8 + `tests/t142.rs` 6 (real model ran) + doc 1;
  `crates/codex-cli/tests/m3_t142.rs` 3 (real model ran).
- **Carried**: T143 sidecar/RRF/router wiring on `TinyEmbedder`; T144 CLI search modes; T145
  latency/RSS gates with the GPU lease free.
