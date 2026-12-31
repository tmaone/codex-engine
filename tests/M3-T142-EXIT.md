# M3 · T142 (ORD-168) — exit: `codex-models` + `OrtEmbedder` (CPU only)

The model runtime crate with the `ModelRuntime` trait, the embedder contract as data with a stable
`contract_hash`, the CPU-only `OrtEmbedder` (`ort` 2.0.0-rc.15 pinned exact) on bge-small-en-v1.5,
lazy load + idle unload, model-dir resolution with sha256 verification, the hermetic
`TinyEmbedder`, and a `codex embed` probe. No semantic index (T143), no CLI search changes (T144),
no timing gates (T145).

## What shipped

| File | What it holds |
|---|---|
| `crates/codex-models/src/contract.rs` | `EmbedderContract { model_id, file_sha256, dims 384, pooling "cls", normalise true, max_length 256, truncation "tail", batch 32, query_prefix "", doc_prefix "", quant "int8" }`; `canonical_json()` (struct field order, no whitespace) → `contract_hash()` (blake3 hex, 64 chars); `validate()` (max_length ≤ 512 hard max, dims, pooling, truncation, batch ≤ 64, quant); `padded_len()` (fixed padding class 8, clamped to `max_length`); `BGE_SMALL_ONNX_SHA256 = 828e1496…940cf35` |
| `crates/codex-models/src/runtime.rs` | `ModelRuntime` trait (`contract`, `contract_hash`, `embed`, `state`, `tick(now)`, `unload`, `degradation`, `available`); `RuntimeState { model_id, loaded, last_used_unix, loads, unloads, idle_unloads }`; `Degrade { model_id, reason, semantic_off }`; `ModelError { Unavailable, Load, Inference, Contract, BadInput }`; `IDLE_UNLOAD_SECS = 300`; `l2_normalise`, `l2_norm`, `quantise_int8`; `unix_secs` |
| `crates/codex-models/src/ort_embedder.rs` | `OrtEmbedder` + `OrtConfig { intra_op_threads (default 4), idle_unload_secs (default 300) }`: process-global ONNX Runtime `Environment` (`ort::environment::init()`, one per process), `Session::builder(env)?.with_intra_threads(n)?.commit_from_file(model.onnx)`, no custom ops registered (standard ONNX ops only), CPU EP (ort's default — no other EP is requested), BERT WordPiece tokenizer from `tokenizer.json`, per-tensor `input_ids` / `attention_mask` / (`token_type_ids` when the graph declares it), CLS pooling (row 0), L2 normalise, finite check; lazy load on the first `embed`; `tick(now)` unloads after `idle_unload_secs` of idle (counts `idle_unloads`, keeps `last_used_unix`); `open()` **never fails**: contract invalid / model missing / sha256 mismatch / tokenizer missing each become `degradation()` (semantic off) and `embed` answers `ModelError::Unavailable(reason)`; `degrade_reason()` |
| `crates/codex-models/src/dir.rs` | model-dir resolution order `CODEX_MODEL_DIR` → `<config_home>/models` → `~/.cache/codex/models` (config home = `CODEX_CONFIG_HOME` \| `XDG_CONFIG_HOME/codex` \| `~/.config/codex`; a root may also hold `model.onnx` directly); `ModelDir { dir, model_path, tokenizer_path, found, candidates }` + `missing_reason()`; `sha256_file` (sha2, 64 KiB stream) + `verify_sha256` |
| `crates/codex-models/src/tokenizer.rs` | `BertTokenizer` from `tokenizer.json` (vocab, `added_tokens` special ids, BertNormalizer lowercase / accent-strip flag, `##` continuation prefix, `max_input_chars_per_word`): clean text, lowercase, strip accents, split on whitespace and punctuation, greedy longest-match WordPiece, `[CLS] … [SEP]`, tail truncation to `max_length`, `encode_padded(contract)` → ids / mask / type_ids at `contract.padded_len()` |
| `crates/codex-models/src/tiny.rs` | `TinyEmbedder` (D7): deterministic 384-dim vectors from blake3 of the (prefixed) text, L2-normalised, same contract shape and same lifecycle (lazy load, idle unload, explicit unload); its own `model_id` `tiny-hash-384` so its `contract_hash` never collides with the real namespace |
| `crates/codex-cli/src/embed_cmd.rs` + `Command::Embed` | `codex embed [--json] [--tiny] <text>…` probe: contract hash, dims, pooling, state, elapsed ms, per-vector norm and head; a degraded embed prints `degraded: semantic off — <reason>` and **exits 0** |
| `crates/codex-cli/Cargo.toml`, `Cargo.toml` | `codex-models` workspace member + direct dep; `ort = "=2.0.0-rc.15"` exact (default features: onnxruntime 1.31 prebuilt fetched by `ort-sys` at build time into `target/`) |

## Measurements (real model, this host: macOS arm64, CPU, 4 intra-op threads)

Model: `BAAI/bge-small-en-v1.5` `onnx/model.onnx` (133,093,490 B) sha256
`828e1496d7fabb79cfa4dcd84fa38625c0d3d21da474a00f08db0f559940cf35`; `tokenizer.json` (711,396 B)
sha256 `d241a60d5e8f04cc1b2b3e9ef7a4921b27bf526d9f6050ab90f9267a1f9e5c66`. Both live in
`~/.cache/codex/models/bge-small-en-v1.5/` — **outside the repo, never committed**.

| Measurement | Value |
|---|---|
| contract_hash (bge-small, this contract) | `d4e556f537822ef92a1c490fc82d6c070ca7fdb8311f796e8f2f78c64b555971` |
| dims / pooling / norm after embed | 384 / CLS / norm `1.000000` |
| cold first `embed` (session load + 3 texts, in-test) | **1887 ms** (incl. ONNX Runtime session build; `codex embed` probe: 1701–1795 ms wall for the same path) |
| warm `embed` batch of 3 (in-test) | **84 ms** (~28 ms/text, debug build) |
| same text twice (2 runs) | max abs diff **0.00e0** |
| batch of 3 vs single text (padding class fixed) | max abs diff **0.00e0** |
| varied lengths (1 token vs ~22 tokens) | both 384-dim, norm > 0.99 |
| lazy load | `state().loaded == false` before the first embed; `loads == 1` after |
| idle unload (`tick(now + 301 s)`) | `loaded == false`, `idle_unloads == 1`, `last_used_unix` kept; next embed reloads (`loads == 2`) |

The in-test numbers are a `cargo test` debug build; **the latency/RSS gates are T145's** (not this
order) and were not attempted here.

## Acceptance

| # | Acceptance | Verdict | Evidence |
|---|---|---|---|
| 1 | `contract_hash` deterministic across runs; changing any contract field changes it | **PASS** | unit `contract.rs::contract_hash_is_deterministic_and_field_sensitive` (11 field mutations each change the hash, JSON round-trip re-hashes equal); integration `t142.rs::contract_hash_is_stable_across_runs_and_mints_a_new_namespace_on_any_change`; identical probe hash `d4e556f5…` across `codex embed` runs |
| 2 | `OrtEmbedder` embeds a fixture sentence → 384-dim L2-normalised vector; batch consistency recorded | **PASS** | `crates/codex-models/tests/t142.rs::ort_embedder_embeds_with_the_real_model_when_present` (3 texts → 384 dims, norm 1 ± 1e-4; same text twice diff 0.0; batch vs single diff 0.0; varied lengths); `crates/codex-cli/tests/m3_t142.rs::embed_real_model_when_the_model_dir_resolves`; numbers above |
| 3 | lazy load + idle unload observable (state timestamps) | **PASS** | `t142.rs::tiny_embedder_returns_normalised_deterministic_vectors_with_a_lazy_load_and_idle_unload` (not loaded → loaded, `loads 1`, 100 s stays loaded, 301 s unloads with `idle_unloads 1` and `last_used_unix` kept, reload → `loads 2`, explicit `unload` not counted as idle); the real-model test asserts the same on `OrtEmbedder` |
| 4 | missing model → degraded, no error | **PASS** | `t142.rs::a_missing_model_file_is_a_recorded_degradation_not_an_error` (embed → `Unavailable`, state unloaded, reason names the roots), `a_sha256_mismatch_degrades_with_the_reason_recorded`; `crates/codex-cli/tests/m3_t142.rs::embed_without_a_model_degrades_with_exit_zero` (exit 0, `degraded: semantic off — …`) |
| 5 | `cargo fmt --check`, clippy `-D warnings`, `cargo test --workspace --no-fail-fast` green; exit doc; ACK/RESULT; commit + push `main` | **PASS** | `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -- -D warnings` clean; `cargo test --workspace --no-fail-fast` **1152 passed, 0 failed** (prior 1134 + 18: 8 codex-models unit, 6 `tests/t142.rs`, 1 doctest, 3 `codex-cli/tests/m3_t142.rs`); this doc; `## RESULT` in the order; commit `main` (push blocked by the approval guard) |

## Notes and deviations

- **`intra_op` threads are runtime config (`OrtConfig`, default 4), not a contract field.** D1 says
  "intra_op threads from the contract", but D2's contract is the *data* whose hash namespaces the
  vector sidecar: a thread count there would mint a new namespace for a scheduling knob. The
  contract is exactly the D2 field set; threads live in `OrtConfig`.
- **The contract carries `file_sha256` = the downloaded `model.onnx` sha256** (filled from the
  measured download above); an empty `file_sha256` skips the check (used by the sha test).
- **`quant` is `int8`** (the storage form of the sidecar, D3); the runtime returns **f32**
  L2-normalised vectors and `quantise_int8` provides the int8 codes (`round(v·127)`).
- **Tokenizer is a self-contained BERT WordPiece** reading `tokenizer.json` (no `tokenizers`
  dependency: the allowed dependency list names `ort`, `sha2`/`blake3`, `serde`); accent stripping
  covers the Latin-1/Latin-Extended letters, which is what bge-small-en text needs.
- **ONNX Runtime version**: `ort = "=2.0.0-rc.15"` with its default `download-binaries` feature
  fetches the prebuilt onnxruntime 1.31 for this host into `target/` at build time (build-time
  network, not a runtime dependency of the repo).
- **`codex embed` probe** added (the order's optional verb): `--tiny` for the hermetic path, JSON
  output for machines; a degraded semantic tier prints the reason and exits 0.
- **The `OrtEmbedder` tests skip with a printed reason** when `model.onnx` does not resolve (D7);
  on this host they ran for real (numbers above).
- **Carried**: T143 sidecar/RRF/router/gate wiring (`TinyEmbedder` is the hermetic driver);
  T144 CLI search `--mode`; T145 latency/RSS gates with the GPU lease free.
