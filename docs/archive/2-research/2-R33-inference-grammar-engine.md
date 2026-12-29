# 2-R33 — Inference engine × grammar engine matrix (Step H)

| Field | Value |
|---|---|
| **Status** | complete — measured; **verdict: pin `llama-cpp-2 =0.1.161` + `llguidance 1.11.0` / `toktrie 1.11.0`**; Cell 2 (mistral.rs) rejected; Cell 3 (outlines-core) not needed |
| **Question** | Which inference engine + grammar engine pair do we lock into spec v3.4? Test in order: (1) `llama-cpp-2` + LLGuidance (custom sampler), (2) `mistral.rs` (second), (3) `llama-cpp-2` + `outlines-core` (fallback only if Cell 1 fails a vocab edge case). Measure expressiveness, compile time, sampler tax, binary size/build, quality parity on the 150-doc set, and tokenizer wiring. Record the rejects (`candle`, `mlx-rs`, `ort`) with reasons. |
| **Basis** | Base model `Qwen3.5-2B-Q4_K_M.gguf`, 1,280,835,840 B, sha256 `aaf42c8b7c3cab2bf3d69c355048d4a0ee9973d48f16c731c0520ee914699223` (vocab 248,320; arch `qwen35`; 24 layers, hybrid Gated DeltaNet + attention). Eval docs = `EVAL-set-150.jsonl` + pinned `EVAL150-texts-snapshot.jsonl`; P2 preamble = `EVAL150-preambles.json`; schema = `EVAL-schema-150.json` / `.gbnf`; scorer = `eval/eval150/score_lib.py` unchanged. Probe crate `probes/engine-matrix/`; scripts `eval/engine/`. |
| **Host** | macOS 27.3.1 arm64, Apple M1, 16 GB; `rustc`/`cargo` 1.100.1; single probe at a time (NFR81) |
| **Artifacts** | `docs/2-research/data/program-surface/ENGINE-*.json|jsonl|txt` (`info`, `tokcheck`, `maskcheck`, `compile`, `tax`, `eval-llg`, `eval-gbnf`, `eval-summary`, `eval-parity`, `schema-fixed`, `schema-cards50`, `cards50-build`, `preamble-P2`, `mistral-attempt`); `probes/engine-matrix/` (`src/main.rs`, `Cargo.lock`, `mistral-probe/`); `eval/engine/` |
| **Feeds** | spec v3.4 §30.5/§30.3 (runtime + grammar asset), §29.1 (binary size), `2-R2`/`2-R4` (grammar coverage), `2-R26` (eval harness), `2-R30` (GBNF gaps), `P1` (incumbent numbers) |

## 1. Verdict

**Pin `llama-cpp-2 =0.1.161` (features `common`, `metal`, `llguidance`; default-features off) + `llguidance = "1.11"` / `toktrie = "1.11"`, resolved `llguidance 1.11.0` / `toktrie 1.11.0` (crates.io latest, 2026-12-17).** The crate's own LLGuidance sampler (`llama-cpp-2` feature `llguidance`, `src/llguidance_sampler.rs`, `LlamaSampler::llguidance_tok_env` / `From<llguidance::Matcher>`) gives a thin, in-process custom `llama_sampler` that queries the LLGuidance token mask each step; no C API (`llg_new_matcher`) or fork is needed. It closes both measured GBNF expressiveness gaps and is faster than GBNF in the same crate build, with byte-identical output on the 40-doc parity sample.

Cell 1 passes every gate: **maxLength 7000 enforced at exactly 7,000 chars** (streaming blocks at 7,000), **`pattern` 15/15**, enums 4/4, numeric bounds 7/7, `maxItems` 4/4; schema compile **0.27 ms fixed / 0.68 ms 50-card** (vs GBNF 5.4–8.1 ms 600-rule); sampler tax **+0.7–1.3 ms/token vs plain greedy** in-process on 2B Metal (GBNF in the same build: **+20 ms/token**); binary **+3.23 MiB** (13.30 vs 10.07 MiB baseline, same crate), build **+8.6 s**; tokenizer wiring **gate passed** (0 byte mismatches across 248,320 tokens, identical 5-token EOG set, 58/58 tricky Unicode strings accepted); quality **byte-identical to GBNF 40/40** docs and 39/40 to the incumbent llama-server run (100 % valid, 0 % truncated, 83.5 % / 95.1 % recall, median latency 7.19 s vs 7.59 s incumbent).

**Cell 2 `mistral.rs` is rejected on architecture.** crates.io latest is `mistralrs 0.8.1` (2026-04-02; repo tag v0.9.5 of 2026-10-19 is not published). Its GGUF loader (`src/gguf/mod.rs:16` `GGUFArchitecture`) enumerates `Llama, Mpt, Gptneox, Gptj, Gpt2, Bloom, Falcon, Mamba, Rwkv, Phi2, Phi3, Starcoder2, Qwen2, Qwen3, Qwen3MoE, Mistral3` — **no `qwen35`**; `quantized_qwen3` bails on any architecture other than `qwen3`, and `qwen3next` (the GDN hybrid) has only a safetensors/normal loader, no quantized GGUF path. `general.architecture = qwen35` in our base file therefore cannot load; the build/run attempt is recorded in §5.

**Cell 3 `outlines-core` is not opened**: the fallback is conditional on Cell 1 hitting a vocab edge case, and Cell 1's tokenizer gate passed 100 % (0 mismatches, 58/58 tricky strings). `outlines-core 0.2.14` (2026-01-09) remains recorded as an unused fallback, not excluded.

Rejects already settled earlier and restated with reasons in §6: **candle** (tensor framework, we would own kernels, tokenizer/KV/sampler/grammar; 2-R3 §5.5), **mlx-rs** (Apple-only, Python/MLX fastest ceiling but forbidden at runtime; MLX was 24–28 ms/token on 0.8B but is a Python runtime and not embeddable — P7), **ort** (embeddings/rerank only; keep ONNX Runtime for embedders/reranker, not decoders — 2-R3).

## 2. Criteria and results (Cell 1 scorecard)

| Criterion | Gate | Measured (2B, Metal) | Result |
|---|---|---|---|
| `maxLength: 7000` | enforced by mask | accepts 6999/7000-char value, rejects 7001 and 7500; streaming consumes exactly **7000** chars then masks the next char token | **pass** |
| `pattern` (option names `^--[a-z][a-z0-9-]+$`) | enforced | 15/15 accept/reject cases match the regex | **pass** |
| enums / numeric bounds / `maxItems` | enforced | 4/4 / 7/7 / 4/4 | **pass** |
| per-turn compile, fixed card schema | cheap vs GBNF 5.4–8.1 ms | 642 B schema: cold 0.53 ms, **median 0.27 ms** (0.26–0.53); first mask 0.028 ms | **pass** |
| per-turn compile, 50-card host schema | cheap | 7,180 B, 50 programs / 522 options: cold 0.76 ms, **median 0.68 ms** (0.65–0.80); first mask 0.009 ms | **pass** |
| sampler tax at 2B Metal | ≤ GBNF +2.3 ms/tok (incumbent figure) | **+0.7–1.3 ms/tok vs plain greedy** in-process; GBNF in same crate **+20 ms/tok** | **pass** |
| prompt/decode throughput | ≥ incumbent 500 prompt / 31 gen tok/s | prompt 771–787 tok/s; steady gen 29.8–30.5 tok/s (llg) vs 29.1–29.2 plain vs 18.9–19.0 GBNF | **pass (gen ≈0.95× incumbent)** |
| binary size delta | 2–4 MiB claim | **+3.23 MiB** (13,946,320 B vs 10,558,544 B baseline, same crate, static; otool -L system frameworks only) | **pass** |
| build time | record | cold 65.93 s (baseline 57.36 s) → **+8.6 s (+15 %)**; peak RSS 557 MB | **recorded** |
| cold load (2B Metal) | ≤ 1 s | process wall **0.43–0.46 s** (3 runs); load_ms 330–351; plus one-time tok_env 115–126 ms + ParserFactory 431 ms | **pass** |
| tokenizer wiring | EOS/EOT + byte fallback + UTF-8 must match llama.cpp exactly | n_vocab 248,320 = 248,320; **0 byte mismatches** over all tokens; EOG 5 ids identical; trie EOS = `<|im_end|>` 248046; **58/58** tricky cases accepted | **gate pass** |
| quality parity (40 docs, P2 + schema) | mask must not change what the model can say | llguidance vs GBNF **byte-identical text 40/40**; both 100 % valid, 0 % truncated, 83.5 % recall all / 95.1 % long, 14.9 % invented, 99.9 % dash, median 7.19 s (llg) vs 10.90 s (GBNF) vs 7.59 s (incumbent) | **pass** |

## 3. Cell 1 method

- **Crate**: `probes/engine-matrix/Cargo.toml`:
  `llama-cpp-2 = { version = "=0.1.161", default-features = false, features = ["common","metal"] }`, crate feature `llg` adds `llama-cpp-2/llguidance`, `llguidance = { version = "1.11", optional = true }`, `toktrie = { version = "1.11", optional = true }`, `serde_json = "1"`. `Cargo.lock` resolves `llama-cpp-2 0.1.161`, `llama-cpp-sys-2 0.1.161` (vendored llama.cpp `0.6.0-dev`), `llguidance 1.11.0`, `toktrie 1.11.0`. Baseline binary = same crate built `--no-default-features`.
- **Sampler wiring** (as in the crate's `src/llguidance_sampler.rs`): build `TokEnv` once per model with `LlamaSampler::llguidance_tok_env(&model)`; build `ParserFactory::new_simple(&tok_env)` once; per request `Matcher::new(factory.create_parser(TopLevelGrammar::from_json_schema(schema)))`; chain `[LlamaSampler::from(matcher), LlamaSampler::greedy()]`. `LlamaSampler::sample()` accepts the token (do not call `accept` again — P1 pitfall).
- **Tokenizer**: `TokEnv` built from llama.cpp's own vocab (no HF `tokenizer.json` download): for each of 248,320 token ids, `token_to_piece(false)` else `0xFF`-marked `token_to_piece(true)`; primary EOS = `eot()` (248046), all `is_eog` ids registered via `with_eos_tokens`.
- **Schemas**: `eval/engine/build_schemas.py` builds (a) `ENGINE-schema-fixed.json`, 642 B, same fields as `EVAL-schema-150.json` plus a name `pattern`; (b) `ENGINE-schema-cards50.json`, 7,180 B, 50 programs of the macOS 27.3 snapshot (`data/programs/macos-27.3-arm64-2026-12-23/programs.jsonl`), each card with `id` const + `summary` maxLength 600 + `options` enum of that program's 25 extracted option names (522 unique names), the whole host schema carrying the 50-card enum of ids and `cards` array 1..50.
- **Tax**: one process, model loaded once, fresh context per run; prompt = P2 preamble + `Program: praudit\n\n` + 12k-char man-00 window (777 tokens), greedy; modes plain / GBNF (`EVAL-schema-150.gbnf`) / llguidance (`EVAL-schema-150.json`), 2 runs each, up to 250 tokens (natural EOG at 162).
- **Parity eval**: 40 docs (man-00..13, help-00..12, sub-00..12), same P2 preamble, 12,000-char window, template `<|im_start|>system\n…<|im_end|>\n<|im_start|>user\n…<|im_end|>\n<|im_start|>assistant\n<think>\n\n</think>\n\n`, greedy, `n_predict` 3500, `n_ctx` 8192, 4 threads, Metal (`ngl 999`), `tokenize(add_special=true, parse_special=true)`; prompt token counts match the incumbent server run exactly on man-00 (776). Scored with `eval/eval150/score_lib.py` (`eval/engine/score_matrix.py`), parity checked with `compare_runs.py`.

Re-run: `bash eval/engine/run_matrix.sh` (one heavy step at a time).

## 4. Cell 1 findings

### 4.1 Expressiveness (the exact 2-R30 GBNF gaps)

`ENGINE-maskcheck.json`:

| Test | Result |
|---|---|
| `maxLength: 7000` string field | 6,999 and 7,000-char JSON accepted; 7,001 and 7,500 rejected; step-wise mask allows exactly **7,000** chars then blocks the next token |
| `pattern` `^--[a-z][a-z0-9-]+$` | 15/15 (`--foo-bar`, `--version`, `--a1-b2`, `--foo-`, `--foo--bar` accepted; `--a`, `--Foo`, `--foo_bar`, `-x`, `foo`, `--1foo`, `--foo bar`, `--`, `--foo\n`, `--é` rejected) |
| enum of 50 card ids | 4/4 (`card-00`, `card-49` accepted; `card-50`, `card-0` rejected) |
| integer 1..10 | 7/7 (`1,5,10` accepted; `0,11,-3,5.5` rejected) |
| array `maxItems: 3`, string maxLength 4 | 4/4 |
| `format: "uuid"` (bonus) | non-UUID rejected — llguidance validates string formats |
| contradictory `minLength 10 / maxLength 2` | **compiles without error** (`contradictory_schema_compiles: true`) — schema sanity must stay a manifest-time validator rule, not rely on the compiler |

### 4.2 Compile time (per turn)

| Schema | Bytes | Cold ms | Median ms | Min–max ms | First mask ms |
|---|---|---|---|---|---|
| fixed card (`ENGINE-schema-fixed.json`) | 642 | 0.53 | **0.27** | 0.26–0.53 | 0.028 |
| 50-card host (`ENGINE-schema-cards50.json`, 50 programs / 522 options) | 7,180 | 0.76 | **0.68** | 0.65–0.80 | 0.009 |

One-time per model load: `tok_env` build **115–126 ms**; `ParserFactory::new_simple` **431 ms** (sliced-bias precompute over 248k tokens). Compile is ~8–12× cheaper than the incumbent GBNF path (5.4–8.1 ms for 600 rules) and the 50-card dynamic schema costs <1 ms per turn.

### 4.3 Sampler tax and throughput (2B Q4_K_M, Metal, 2 runs each)

`ENGINE-tax.json`, steady-state per generated token = `(gen_ms − first_sample_ms) / (n_out − 1)` (the first sample includes the Metal-graph sync/prefill wait; per-step `decode + sample` includes the async GPU wait, so only the sum is meaningful):

| Mode | n_out | prompt tok/s | gen tok/s | steady ms/tok | Δ vs plain | sample mean ms | decode median ms |
|---|---|---|---|---|---|---|---|
| plain greedy | 98 | 481 / 785 | 29.4 / 28.9 | 29.05 / 29.20 | — | 30.6 / 31.1 | 3.2 / 3.6 |
| GBNF (`EVAL-schema-150.gbnf`) | 162 | 782 / 777 | 19.0 / 18.9 | 49.16 / 49.46 | **+20.1 / +20.3** | 51.8 / 51.9 | 0.87 / 0.87 |
| llguidance (`EVAL-schema-150.json`) | 162 | 787 / 771 | 30.3 / 29.6 | 29.77 / 30.47 | **+0.7 / +1.3** | 29.6 / 30.1 | 3.16 / 4.01 |

The llguidance mask tax is **+0.7–1.3 ms/token** over plain greedy (not +2–8 ms), and it is **~19–20 ms/token faster than the crate's GBNF sampler** on this schema. The 40-doc run agrees: median per-token sample time 29.1 ms (llg) vs 48.6 ms (GBNF); median latency 7.19 s vs 10.90 s. Note the crate vendors llama.cpp `0.6.0-dev`; the GBNF cost here (≈+20 ms/tok) is much higher than P1-B's +2.3 ms/tok measured in Homebrew llama-server 1.2.0, so the "GBNF is cheap" figure does not carry over to the static crate build — another reason to move the mask to LLGuidance.

### 4.4 Size and build

| Item | llguidance build | baseline (`--no-default-features`) | Delta |
|---|---|---|---|
| Release binary | 13,946,320 B (**13.30 MiB**) | 10,558,544 B (**10.07 MiB**) | **+3,387,776 B = +3.23 MiB (+32 %)** |
| Cold build (separate targets) | 65.93 s real / 333 s user / 557 MB RSS | 57.36 s real / 267 s user / 555 MB RSS | +8.6 s (+15 %) |
| Dynamic deps (`otool -L`) | Foundation, Metal, MetalKit, Accelerate, libc++, libSystem, CoreFoundation, libobjc, libiconv | same | none |

The 2–4 MiB claim holds (3.23 MiB). `target/` 420 MB. Cold load of the 2B model in the llguidance binary: **0.43–0.46 s wall** over 3 fresh processes (load_ms 330–351 ms; Metal libraries were cached after the first run; the very first Metal pipeline compile after a fresh build took 6.8 s once). Startup adds `tok_env` 115–126 ms and `ParserFactory` 431 ms if built eagerly; both can be done lazily or once per process in the governor.

### 4.5 Tokenizer wiring gate

`ENGINE-tokcheck.json`: n_vocab 248,320; all 248,320 tokens have **identical bytes** in the `TokTrie` and in llama.cpp's `token_to_piece` (27 tokens use the `0xFF`-marked special-byte form); EOG set `[248044, 248046, 248063, 248064, 248065]` matches llama.cpp's printed EOG list exactly; model EOS = EOT = 248046 `<|im_end|>` = `trie.eos_token()`, and all five EOG ids are registered (`trie_eos_tokens`); `<|im_end|>` tokenizes to `[248046]` with `parse_special=true`. 29 tricky strings × 2 wrappers = **58/58** accepted through the schema matcher using llama.cpp's own tokenization (Unicode `café`, `naïve`, `e—`, `–`, `…`, `日本語`, `Ελληνικά`, `😀`, `🦀-flag`, combining `e\u{0301}`, ZWSP, `μs`, `±1`, `ﬁle`, `--[no-]color`, `--opt=value`, `a\b`, quotes, newlines, tabs, CJK, `§2.1`). No vocab edge case found; Cell 3 not triggered.

### 4.6 Quality parity (40 docs, P2 + schema, greedy, 12k window)

`ENGINE-eval-summary.json` / `ENGINE-eval-parity.json`:

| Metric | llguidance (crate) | GBNF (crate) | incumbent server 2B-P2 (same ids) |
|---|---|---|---|
| docs | 40 | 40 | 40 |
| valid JSON | 100.0 % | 100.0 % | 100.0 % |
| truncated | 0.0 % | 0.0 % | 0.0 % |
| recall all / long | 83.5 / 95.1 % | 83.5 / 95.1 % | 83.5 / 95.1 % |
| invented names | 14.9 % (85) | 14.9 % (85) | 14.7 % (84) |
| dash retention | 99.9 % | 99.9 % | 99.9 % |
| gen tokens total | 13,365 | 13,365 | 13,304 |
| gen tok/s median | 28.6 | 18.1 | 31.4 |
| latency median / mean | **7.19 / 12.68 s** | 10.90 / 19.01 s | 7.59 / 12.68 s |
| identical text vs llguidance | — | **40/40** | **39/40** |

The mask does not change what the model can say: llguidance and GBNF produce **byte-identical output on every one of the 40 docs**; 39/40 are byte-identical to the earlier llama-server run, and the one difference (`man-10`, summary wording differs before the option list) is the crate's vendored llama.cpp `0.6.0-dev` vs server 1.2.0 numerics, not the grammar engine (both crate modes agree with each other on that doc). Latency is 0.95× the incumbent's median and faster in-process than the incumbent server path; throughput measured in this direct loop (28.6 gen tok/s median incl. first-token sync) is within 9 % of the server's 31.4 tok/s.

## 5. Cell 2 — `mistral.rs` (rejected on architecture)

- **Version**: crates.io `mistralrs 0.8.1`, published 2026-04-02, is the latest; upstream repo carries v0.9.5 (2026-10-19) but that is a git dependency, against the pinned-manifest rule (already recorded in 2-R3 §5.4).
- **Architecture support (source, `mistralrs-core-0.8.1`)**: GGUF files are dispatched by `src/gguf/mod.rs` `GGUFArchitecture` (16 variants: Llama, Mpt, Gptneox, Gptj, Gpt2, Bloom, Falcon, Mamba, Rwkv, Phi2, Phi3, Starcoder2, Qwen2, Qwen3, Qwen3MoE, Mistral3). `qwen35` is absent; `quantized_qwen3` (`src/models/quantized_qwen3.rs:177`) bails unless arch == `qwen3`, `quantized_qwen3_moe` accepts only `qwen3`/`qwen3moe`, and the GDN hybrid exists only as a safetensors `qwen3next` loader (`normal_loaders.rs:4900`) with no quantized GGUF counterpart. `qwen3_5` in the crate is the multimodal vision model, not the text GGUF path.
- **Build/run attempt** (`probes/engine-matrix/mistral-probe/`, `ENGINE-mistral-attempt.json`): **Metal build fails** after 426 crates (~2 min) in `mistralrs-quant 0.8.1 build.rs:267` — `cannot execute tool 'metal' due to missing Metal Toolchain; use: xcodebuild -downloadComponent MetalToolchain` (mistralrs compiles its own `.metal` kernels with `xcrun metal`; the host has no Metal Toolchain — `llama-cpp-2` ships an embedded metallib so it does not need one). **CPU build** (`features=[]`; also needs a direct `tokenizers 0.21.4` + `fancy-regex` dependency because `mistralrs-core` declares `tokenizers` with `default-features = false` and no regex feature) then fails in `mistralrs-core-0.8.1/src/pipeline/llg.rs:18`: `E0308` — `toktrie_hf_tokenizers = "1.2.0"` resolves to 1.11.0 (which uses `tokenizers 0.23.2`) against `mistralrs-core`'s `tokenizers 0.21.4`; a fresh resolution of the pinned 0.8.1 crate is thus broken. **Runtime load was not reached in either configuration**; binary size, load time, tok/s, LoRA and its LLGuidance grammar path could not be measured. (Had it built, `general.architecture = qwen35` would fail in `GGUFArchitecture::from_value` with "Unknown GGUF architecture `qwen35`" before any tensor load.)
- **Decision**: drop. Source-level the pinned 0.8.1 GGUF path cannot load our Qwen3.5 file; on this host it does not build with Metal at all without an extra Xcode component; the crate is a server/multimodal/agent stack without rerank (2-R3 §5.4), and the pinned version lags the repo. Gate: unsupported architecture / build blocked → record and move on.

## 6. Other rejections (reasons)

| Candidate | Status | Reason (citation) |
|---|---|---|
| `candle` / `burn` | rejected | Tensor frameworks, not runtimes: no tokenizer loading, KV cache, sampler chain, schema→grammar or batching; adopting means writing the serving stack first (2-R3 §5.5; candle-core 0.11.1). |
| `mlx-rs` / MLX | rejected | Apple-only, Python runtime forbidden at runtime (§30.1) and not embeddable; MLX was fastest on this host (24–28 ms/token on 0.8B, P7) — a ceiling, not a candidate. mlx-rs would own the Metal kernels too. |
| `ort` (ONNX Runtime) | kept for embeddings/rerank only | 2-R3: `ort 2.0.0-rc.15` pinned static (+26.3 MiB) for embed/rerank/classify; no decoder/grammar path, ORT GenAI has no Rust API. Not a decoder engine. |
| `llama-cpp-4` / `llama-cpp-bindings` | escape hatch | 2-R3 §5.3: `llama-cpp-2` =0.1.161 has 2.47 M downloads vs 38.7 k; record `llama-cpp-4` (vendors b13588) as escape hatch if the crate's `0.6.0-dev` skew blocks a model. |
| `outlines-core` 0.2.14 | fallback, unused | Only if Cell 1 had a vocab edge case; Cell 1 tokenizer gate passed. |

## 7. What was measured vs claimed

| Claim | Status | Evidence |
|---|---|---|
| llguidance ~50 µs mean mask, <1 ms | **measured** | sample mean 29.6–30.1 ms/token includes GPU wait; net tax +0.7–1.3 ms/tok over greedy; compile 0.27–0.68 ms; first mask 9–28 µs |
| 2–4 MiB binary delta | **measured** | +3.23 MiB (13.30 vs 10.07 MiB same crate) |
| GBNF gaps: pattern not enforced, maxLength >2000 ignored | **confirmed closed** | LLGuidance enforces both (maskcheck) |
| llama.cpp EOS/EOT/byte-fallback parity risk | **measured, no mismatch** | 0/248,320 token byte mismatches; 5/5 EOG ids; 58/58 tricky strings |
| LLGuidance is ~2–8× faster to compile than GBNF | **measured** | 0.27–0.68 ms vs 5.4–8.1 ms (600 rules) |
| GBNF tax +2.3 ms/tok at 2B (incumbent) | **superseded in-crate** | +20 ms/tok in `llama-cpp-2 0.1.161` (vendored `0.6.0-dev`) vs +0.7–1.3 ms/tok for llguidance; the Homebrew 1.2.0 figure does not apply to the static crate |
| mistral.rs supports Qwen3.5 GGUF | **refuted** | `GGUFArchitecture` has no `qwen35`; build/run error §5 |
| cold load ≤ 1 s at 2B | **measured** | 0.43–0.46 s wall (2B Metal, warm page cache, Metal libs cached) |
| model parity (mask changes nothing) | **measured** | 40/40 byte-identical llg vs GBNF |

## 8. Residual risks

1. **Factory startup cost**: `tok_env` 115–126 ms + `ParserFactory::new_simple` 431 ms per model load if built eagerly. Mitigation: build lazily on first structured call, or keep one factory per loaded model in the governor; budget ~0.55 s one-time against the 0.45 s model load.
2. **Schema validity at compile time**: contradictory schemas (`minLength 10 > maxLength 2`) compile without error; invalid-regex patterns should be validated at manifest time (same rule as before; don't rely on the grammar compiler).
3. **Pinned crate skew**: `llama-cpp-2 0.1.161` vendors llama.cpp `0.6.0-dev` (not Homebrew 1.2.0); one of 40 docs diverged from the server output (numerics). Re-validate on every `llama-cpp-2` bump; keep `llama-cpp-4` as escape hatch.
4. **Version coupling**: crate declares `llguidance = "1.7.5"`/`toktrie = "1.7.5"` with caret semantics; this probe forced `1.11` at the top level and compiled cleanly. Lock the resolved pair in `Cargo.lock` (1.11.0) and re-run `maskcheck`/`tokcheck` on any bump.
5. **Memory**: RSS not re-measured for the llguidance binary in this pass (incumbent 2B RSS 1.67 GB from 2-R27; the `TokTrie` build over 248k tokens completed in 115–126 ms, no OOM); record per-process RSS in the implementation probe.
6. **Host prerequisite for the pinned toolchain**: `cmake` + `clang`/libclang for `llama-cpp-sys-2` (as in P1). No Metal Toolchain is required — the crate ships an embedded metallib — unlike mistralrs, which needs `xcrun metal`.

## 9. Suggested change list for spec v3.4

- §30.5: pin engine pair **`llama-cpp-2 =0.1.161` (features `common`, `metal`, `llguidance`) + `llguidance 1.11.0` / `toktrie 1.11.0`**, custom `llama_sampler` mask per step (crate's `LlamaSampler::llguidance_tok_env` / `From<Matcher>`); keep GBNF as a fallback only (available but slower and incomplete on `pattern`/`maxLength`).
- §30.3: grammar asset = JSON Schema compiled by LLGuidance at manifest time; cache by `schema_hash`; `maxLength`/`pattern` are grammar-enforced (drop the "validator-only" workaround for `maxLength 7000` from 2-R30 — keep the semantic validator as defence).
- §29.1 / budgets: add **+3.23 MiB** static binary and **+8.6 s** build; model cold load 0.43–0.46 s at 2B Metal; one-time factory ~0.55 s.
- §30.7: record sampler tax **+0.7–1.3 ms/token** at 2B Metal with LLGuidance (replaces +2.3 ms/token GBNF figure).
- Rejections: record mistral.rs 0.8.1 (no `qwen35` GGUF path, crates.io lags repo), candle (framework), mlx-rs/MLX (Apple-only/Python), ort (embed/rerank only), outlines-core (unused fallback).

## 10. Sources

Host measurements: `docs/2-research/data/program-surface/ENGINE-{info,tokcheck,maskcheck,compile,tax,eval-summary,eval-parity}.json`; probe source `probes/engine-matrix/src/main.rs` + `Cargo.lock`; scripts `eval/engine/{build_schemas,score_matrix,compare_runs}.py`, `eval/engine/run_matrix.sh`. Prior reports: `2-R3` (engine choice, rejections), `2-R2` (grammar coverage), `2-R4` (constrained decoding failures), `2-R26`/`2-R27` (eval 150, 2B), `2-R30` (GBNF gaps), `P1-static-llama-cpp-2.md` (incumbent static build), `P7-m1-acceleration.md` (MLX/llama.cpp). Crates: crates.io API for `llguidance` 1.11.0 (2026-12-17), `toktrie` 1.11.0, `mistralrs` 0.8.1 (2026-04-02), `llama-cpp-2` 0.1.161; local registry sources `llama-cpp-2-0.1.161/src/{llguidance_sampler.rs,sampling.rs}`, `llguidance-1.11.0/src/{factory.rs,api.rs}`, `mistralrs-core-0.8.1/src/{gguf/mod.rs,pipeline/gguf.rs,models/quantized_qwen3.rs}`.
