### T.3 The engine decision (`2-R33`)

**Pin `llama-cpp-2 =0.1.161` (`common`, `metal`, `llguidance`) + `llguidance 1.11.0` /
`toktrie 1.11.0`.** The crate's own sampler (`LlamaSampler::llguidance_tok_env`,
`From<llguidance::Matcher>`) queries the LLGuidance token mask per step in-process; the grammar
asset is the JSON Schema, compiled per turn. Measured on 2B Q4_K_M, Metal:

| Criterion | Measured | Result |
|---|---|---|
| `maxLength: 7000` | accepts 7,000 chars, rejects 7,001 and 7,500; streaming masks at exactly 7,000 | pass |
| `pattern` (`^--[a-z][a-z0-9-]+$`) | 15/15 accept/reject cases | pass |
| enums / numeric bounds / `maxItems` | 4/4 / 7/7 / 4/4 | pass |
| compile per turn | **0.27 ms** median (642 B fixed card); **0.68 ms** (7,180 B 50-card host schema, 50 programs / 522 options) vs GBNF 5.4–8.1 ms (600 rules); first mask 9–28 µs | pass |
| sampler tax | **+0.7–1.3 ms/token** over plain greedy; GBNF in the same crate build **+20.1 / +20.3 ms/token** | pass |
| tokenizer wiring | 0 byte mismatches over **248,320** tokens; 5/5 EOG ids; 58/58 tricky Unicode strings | pass |
| quality parity (40 docs) | **40/40 byte-identical** to GBNF; 39/40 to the incumbent server run; 100 % valid, 0 % truncated, 83.5 / 95.1 % recall, 99.9 % dash, median 7.19 s (GBNF 10.90 s, server 7.59 s) | pass |
| binary / build | **+3.23 MiB** (13.30 vs 10.07 MiB, same crate); +8.6 s build; cold load 0.43–0.46 s | recorded |
| one-time factory | `tok_env` 115–126 ms + `ParserFactory` 431 ms per model, built once or lazily | recorded |
| contradictory schema | `minLength 10` / `maxLength 2` **compiles** — schema sanity is a manifest-time rule | noted |

Rejections, with reasons: **`mistral.rs` 0.8.1** — its GGUF architecture enum has no `qwen35`
(and `quantized_qwen3` bails on any other arch), the pinned crate's Metal build fails on this host
(missing Metal Toolchain) and the CPU build fails to resolve (`toktrie_hf_tokenizers` 1.11.0
against `tokenizers` 0.21.4); crates.io lags the repo; **`candle`** (a tensor framework — we would
own tokenizer, KV cache, sampler and serving); **`mlx-rs`/MLX** (Apple-only, Python runtime, not
embeddable); **`ort`** (embeddings and rerank only, no decoder path); **`outlines-core` 0.2.14**
(recorded fallback, unused — the tokenizer gate passed). `llama-cpp-4` stays the escape hatch.
