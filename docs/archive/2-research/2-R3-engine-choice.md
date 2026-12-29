# 2-R3 — Engine choice: `ort` vs llama.cpp bindings vs `mistral.rs` for the in-process `ModelRuntime` (`R-IMPL-3`)

| Field | Value |
|---|---|
| Item | `R-IMPL-3` → `2-R3` |
| Roadmap § | `docs/3-implementation/20-codex-engine-implementation-research.md` §6 row R-IMPL-3, §5 round 20-17 |
| Feeds | 20-17 (`ModelRuntime` deliverable, exit: no Python, no network at runtime, soft tiers measured); D140 pinning |
| Date | 2026-12-22 |
| Status | complete; one probe blocked (static `llama-cpp-2` binary — no `cmake` on host) |
| Evidence grade | strong for versions, licence, sizes, cold load, determinism (host-measured); moderate for CoreML-vs-CPU on a real encoder and for the `mistral.rs`/candle/burn exclusions (docs-only, no build attempted) |
| Fan-out | providers used: research-fused, brave, exa, parallel, keenable, tavily, firecrawl, donsetch · queries: 14 · calls: 74 · results: 1,299 · unique URLs: 866 · pages read: 16 |
| Host probes | 6 run (crates.io API, GitHub API, GGUF cold load ×6, determinism ×6, dylib/binary sizes, ort build+session+CoreML+PreferCPU ×7), 1 blocked |

## 1. Verdict

**`ort` 2.0.0-rc.15 (ONNX Runtime 1.31.0) for embed/rerank/classify and `llama-cpp-2` 0.1.161 for GGUF decoders, both statically linked into the multicall `codex` binary, both pinned with `=`.** They are the only candidates meeting §30.5 and §30.12 today: in-process, no Python, no daemon, grammar-constrained decoding (GBNF via the crate's `common` feature; LLGuidance via the crate's own `llguidance` sampler, which restores the engine R2 found missing from the Homebrew build). One correction to §30.5: `ort` rc.15's default session device policy is `MaxEfficiency`, and the crate's own doc says this "on macOS … always registers the CoreML EP", so "CPU by default" holds only if `codex-models` calls `.with_auto_device(AutoDevicePolicy::PreferCPU)`; the CoreML EP is available and registers on this M1 (measured) and stays opt-in. `mistral.rs` is out as primary (crates.io 0.8.1 of 2026-04-02 lags tag v0.9.5 of 2026-10-19; no rerank in its Rust SDK; it is a server/multimodal stack), ORT GenAI is out (no Rust API, no crate), shelling to `llama-cli` is out at 0.54 s per call. Cost: **+26.3 MiB** in `codex` for ORT static (measured) plus **≥10.2 MiB** for llama.cpp (modeled; static build blocked). Confidence high on the pair, moderate on the size total.

## 2. The research question

### 2.1 As posed by the roadmap

> **Engine choice**: `ort` 2.0 RC + CoreML EP vs CPU; llama.cpp bindings vs mistral.rs vs ONNX GenAI for 0.8B GGUF; binary size, cold load, determinism — D140 was provisional; pins versions and the trait shape.

### 2.2 What the question involves

| Sub-question | What answers it | Decision it moves |
|---|---|---|
| `Q3.a` Is `ort` 2.0 still RC, how does the API move, what is pinned? | crates.io versions/MSRV, releases, rc.15 source | pin in §30.5; upgrade cadence |
| `Q3.b` CoreML EP vs CPU: builds, registers, default? | ort feature build, `is_available`, registration, ORT EP docs, ort source | whether §30.5 needs an explicit policy call |
| `Q3.c` Which llama.cpp binding, and can it reach LLGuidance/GBNF? | crate features/source, README, maintenance | decoder crate + grammar engine for 20-17/20-18 |
| `Q3.d` Are `mistral.rs` / ORT GenAI substitutes? | publish state, SDK surface, GenAI API matrix | D140 fallback clause |
| `Q3.e` Are `candle` / `burn` viable for the same roles? | framework docs, activity, what is missing | closes the question |
| `Q3.f` Direct C API via bindgen, or shelling out? | what the crates are; spawn/load cost measured | rejected alternatives on record |
| `Q3.g` Binary size, cold load, determinism | host builds and runs of both stacks | packaging (§29.1); determinism flags |
| `Q3.h` Licence, redistribution, no-Python/no-daemon | licence fields, ORT notices, link model | bundling; build-time toolchain |
| `Q3.i` Trait shape in Rust | all of the above + §30.11 blueprint | the `ModelRuntime` signature set |

### 2.3 Scope

In scope: crate choices, link model, size, load, determinism, licence, trait shape. Out: grammar coverage and CPU tax (`2-R2`), tier RSS (R-IMPL-1), eval rate (R-IMPL-4/5), asset licensing (R-IMPL-14).

## 3. Background

### 3.1 What the specification commits to

- **§30.5** — one `ModelRuntime`, two engines: `ort` "(ONNX Runtime 2.0 RC, pinned exact version)" for embed/rerank/classify, "CPU execution provider by default, optional CoreML/DirectML/CUDA EP, deterministic threading (`intra_op` ≤ tier budget), fixed sequence length padding class, batched encode"; "llama.cpp bindings (GGUF)" for decoders, "one process, one model loaded at a time", "optional LLGuidance or GBNF grammar". ORT GenAI secondary; `mistral.rs` "a fallback engine, not a requirement".
- **§30.2** manifest `[runtime] engine = "ort" | "llama.cpp" | "genai"`. **§30.3** `grammars/<schema-hash>.gbnf`. **§30.6** the governor is the only loader. **§29.4(d)** a dedicated ONNX inference worker (`intra_op ≤ 2` lite / `≤ 4` full). **§29.1** two binaries. **§30.11** blueprint trait (`load`, `embed`, `rerank`, `generate(…, grammar)`). **§30.12** no external daemon. **D140**, **R237**, **R239**. Standing decisions: licences never exclude; no Python at runtime; the runtime never becomes a daemon.
- **`2-R2`** settled the grammar side: the `Contract` schema converts to GBNF (600 rules, 2.3 ms); Homebrew llama.cpp is GBNF-only; `IntentFrame` (52 rules) is the emit target.

### 3.2 State of the field (2026-12-22)

- **`ort`** — 2.0.0-rc.15, 2026-10-19 (rc.14 a week earlier, rc.13 2026-07-28); 32.5 M downloads; stable-release question (issue #451) open since 2025-08-18 with no date; MSRV 1.92, edition 2024; ONNX Runtime 1.31.0. rc.15 API: `ort::init().with_name(..).build()` → `Session::builder(&env)`; `ort::version()` removed (`ort::info()`). Repo active (pushed 2026-12-22), 2,664 stars. FastEmbed-rs (7.58 M downloads) is prior art for embed/rerank on `ort`.
- **`llama-cpp-2`** — 0.1.161, 2026-11-03; repo `utilityai/llama-cpp-rs` redirects to `dialai-ca/llama-cpp-rs` (690 stars). README: "very close to raw bindings, and does not follow semver meaningfully"; crate README: "this crate is *not safe*". Features include `common`, `llguidance`, `dynamic-link`, `system-ggml`, `metal`, `cuda`, `mtmd`. Build needs `clang` (bindgen) and `cmake` (probe, §6).
- **Fragmentation.** `llama-cpp-4` 0.13.0 (eugenehp fork, 2026-12-22, vendors b13588/v1.2.0, optional `prebuilt`), `llama-cpp-bindings` 0.35.0 (intentee, 2026-11-26), dead `llama_cpp` 0.3.2 (2024-04-29) alongside `llama-cpp-2`.
- **`mistral.rs`** — crates.io 0.8.1 (2026-04-02) vs GitHub v0.9.5 (2026-10-19); GGUF, `generate_structured`, embeddings, no rerank; 7,968 stars, pushed 2026-12-04; MIT.
- **ORT GenAI** — README support matrix: Python, C#, C/C++, Java; **no Rust**; no crates.io crate (404). Constrained decoding via `json_schema`/`regex`/`lark_grammar`.
- **`candle` / `burn`** — candle-core 0.11.1 (2026-10-31), 21.6 k stars, no releases; burn 0.23.0-pre.4 (2026-12-21), `burn-candle` deprecated. Tensor frameworks; GGUF lives in `candle-transformers`; neither ships tokenizer + KV + sampler + grammar.
- **`llguidance`** 1.11.0, 2026-12-17, MIT — reachable as a crate feature rather than a llama.cpp CMake flag.

## 4. Fan-out method and yield

| Provider | Calls | Results | Unique URLs | Failures | Median latency |
|---|---|---|---|---|---|
| research-fused (10 angles) | 10 | 200 | — | 0 | 6,359 ms |
| brave | 10 | 195 | — | 0 | 1,098 ms |
| exa | 10 | 200 | — | 0 | 647 ms |
| parallel | 10 | 200 | — | 0 | 737 ms |
| keenable (cap 10) | 10 | 100 | — | 0 | 670 ms |
| tavily | 10 | 200 | — | 0 | 362 ms |
| firecrawl | 10 | 164 | — | 0 | 3,578 ms |
| donsetch `intent=code` | 4 | 40 | — | 0 | n/a |
| **total** | **74** | **1,299** | **866** | **0** | — |

Records: `data/R3-fanout.jsonl`; roll-up `R3-fanout-summary.json`. `web_search_plus` ran through the plugin CLI (same `wsp_core` engine) so calls could be timed and logged; two background invocations failed on a subprocess import error and were re-run in the foreground (failed calls not counted). `donsetch_search intent=code` returned bravesearch hits, not keyless verticals — recorded as `D-donsetch`.

Angles: state of field; ort status/API; CoreML EP; ORT GenAI Rust; llama.cpp bindings; mistral.rs; candle/burn; size/cold load/determinism; direct C API vs shelling; ORT licence. Pages read (16): `pykeio/ort` README, `ort.pyke.io` linking + EP pages, issues #451/#666 (+comment); `llama-cpp-rs` README, `llama-cpp-2` README/`src/lib.rs`/`llguidance_sampler.rs`, `llama-cpp-sys-2/build.rs` + vendored `CMakeLists.txt`; `mistral.rs` README, Rust SDK page, docs.rs crate page; ORT CoreML EP docs; ORT GenAI README. Field not thin (250 GitHub, 101 docs.rs URLs); noise is 2026 aggregator comparisons (hysenlabs, forgepc, xerj), treated as secondary.

## 5. Findings

### 5.1 `Q3.a` — `ort` is a moved-target RC that must be pinned exactly

2.0.0-rc.15, 2026-10-19; no 2.x stable; issue #451 open since 2025-08-18; MIT OR Apache-2.0; MSRV 1.92; edition 2024; 32.5 M downloads (crates.io API, 2026-12-22, `R3-crates-ort.json`). Bundled ORT 1.31.0 (`ORT Build Info: git-branch=rel-1.31.0`, host probe). The API moved inside the RC line: `Session::builder(&env)` now needs an `Environment`, `ort::version()` is gone (compile of `ortprobe`). MSRV 1.92/edition 2024 sit above what 20-11 assumed (host `rustc` 1.100.1 is fine): pin `= 2.0.0-rc.15` and set `rust-version = "1.92"` in `codex-models`.

### 5.2 `Q3.b` — CoreML is available; the default is *not* CPU

Measured: with `features = ["coreml"]` the crate compiles at +2,992 B, `CoreML::is_available()` is `Ok(true)`, the EP registers in 0.10 ms, a session commits in 8.78 ms and runs (`R3-probe-ort.json`). But rc.15 `src/session/builder/mod.rs:123` sets `SessionOptionsSetEpSelectionPolicy(.., AutoDevicePolicy::MaxEfficiency)` on every session, and the `with_auto_device` doc says this "on macOS … always registers the CoreML EP, which may be incompatible with some models or slower than CPU", while `PreferCPU` "will never automatically register any EPs". Issue #666 (2026-10-22, closed) reports that silent policy crashing VITS-style graphs in `libBNNS.dylib`; the maintainer replies it was documented in rc.15 and "I will probably choose `PreferCPU` as the default on macOS in future versions". So "CPU by default" requires `with_auto_device(PreferCPU)` (measured: commit 8.6/2.2 ms) — which is also what makes embeddings reproducible across machines. CoreML's speed on a real encoder is **UNVERIFIED** (no ONNX encoder on disk; candidates 300–600 MB).

### 5.3 `Q3.c` — `llama-cpp-2` is the decoder crate, and its `llguidance` feature closes R2's gap

`llama-cpp-2` 0.1.161 (2026-11-03, MIT OR Apache-2.0, 2.47 M downloads) exposes `common` (the `json_schema_to_grammar` converter R2 exercised) and a crate-internal `llguidance_sampler` behind `features = ["llguidance"]` (pulling `llguidance` 1.11.0). The module header reads: "Pure Rust llguidance sampler for constrained decoding … implements a custom `llama_sampler` using the `llguidance` and `toktrie` Rust crates to enforce grammar constraints (JSON schema, regex, Lark, etc.)" (local registry source, 2026-12-22); `llama-cpp-sys-2/build.rs` has no `LLAMA_LLGUIDANCE` CMake define — the crate's own sampler, not llama.cpp's C++ integration. So a Rust build with `llguidance` gives LLGuidance without the build flag `2-R2` found missing from Homebrew. Upstream skew: the crate vendors llama.cpp declaring `LLAMA_VERSION 0.6.0` and its arch table includes `qwen35`/`qwen35moe`, while the host binary is 1.2.0/b13368 and `llama-cpp-4` vendors b13588/v1.2.0; 20-17 must re-validate conversion and decode against the crate snapshot, not `llama-completion`.

Counter-evidence: README says "does not follow semver meaningfully", "very close to raw bindings", "this crate is *not safe*"; build needs `clang` **and `cmake`** (probe fails here — no `cmake`). `llama-cpp-4` tracks upstream faster and offers `prebuilt`, but has 38.7 k downloads to 2.47 M and 57 stars to 690. Choose `llama-cpp-2`, pin `= 0.1.161`, record `llama-cpp-4` as the escape hatch.

### 5.4 `Q3.d` — `mistral.rs` and ORT GenAI are not substitutes

`mistral.rs` 0.8.1 is the last crates.io release (2026-04-02) while the repo ships v0.9.5 (2026-10-19): current mistral.rs means a git dependency, breaking pinned-manifest discipline. Its Rust SDK has embeddings and `generate_structured`, **no rerank** (docs.rs crate page: `rerank` absent), and it carries a server, multimodal, diffusion and agent runtime. It could not cover rerank, so we would still run two engines. ORT GenAI supports Python/C#/C/C++/Java only with no crates.io crate; from Rust it means hand-written FFI over `ort_genai_c.h` plus converting GGUF decoders to ONNX, contradicting the manifest's GGUF `llm.parse` role. Keep both as D140 fallbacks, neither as a dependency.

### 5.5 `Q3.e` — `candle`/`burn` are frameworks, not runtimes

Both active (candle-core 0.11.1, 2026-10-31, 21.6 k stars; burn 0.23.0-pre.4, 2026-12-21); `burn-candle` deprecated for `burn-cubecl`. Neither supplies tokenizer loading, KV cache, sampler chain, stop criteria, schema-to-grammar or batching. Adopting either means writing a serving stack first; the honest use is a later pure-Rust embedder if ORT's 26.3 MiB ever becomes unacceptable.

### 5.6 `Q3.f` — shelling out is 0.54 s per call; direct bindgen is what the crate already is

Measured (`llama-completion -c 4096 -n 1 --no-warmup` on the 0.8B Q4_K_M): process wall **0.54–0.58 s** (mmap) / **0.61–0.71 s** (`-lm none`), page cache warm (`R3-probe-coldload.json`). A subprocess per call discards the KV cache, parses JSON off stdout, offers no cancellation and is a per-call daemon behind a one-shot CLI — against §30.5 and §30.12. Direct `bindgen` is the layer `llama-cpp-sys-2` maintains; the C API is at b13368 (Homebrew) to b13588 (`llama-cpp-4`, 2026-12-22) — hundreds of builds per minor version — so writing it ourselves buys nothing.

### 5.7 `Q3.g` — size, cold load, determinism (all measured)

| Stack | Bytes | Basis |
|---|---|---|
| `ort` static binary (`ortprobe`, rc.15 defaults, CPU) | 27,571,904 (26.29 MiB) | measured |
| `ort-sys` download `libonnxruntime.a` (ORT 1.31) | 83,546,072 (79.7 MiB) | measured, build cache |
| ORT dylib proxy (host Python ORT 1.32) | 35,272,344 (33.64 MiB) | measured, not used by probe |
| llama.cpp Homebrew link set (`libllama` 4,111,264 + `libllama-common` 5,776,016 + `libllama-completion-impl` 138,032 + `libggml-base` 576,192 + `libggml` 61,040) | 10,662,544 (10.17 MiB) + 33,616 binary | measured, `otool -L` |
| static `llama-cpp-2` binary | blocked (no `cmake`); modeled ≥ 10.2 MiB | modeled |

Cold load, 0.8B Q4_K_M (532,517,120 B, 248,320 vocab): llama.cpp `backend init` 0.6–0.8 ms, model load starts ~100 ms, threadpool at 459–505 ms (mmap) / 547–618 ms (no mmap); llama.cpp's printed `load time` is only **26.0–28.1 ms** (context/graph allocation). With no `-c` it allocates the trained 262,144 ctx and wall rises to 0.82–0.92 s. `ort`: environment 9.1–11.6 ms, session commit 2.0–6.4 ms (median 2.3), init 11.1–18.1 ms, warm wall 0.02 s, first wall 0.43 s. Determinism: greedy (`--temp 0 --seed 42`, n=48) output **bit-identical in 6/6 runs across 1, 4 and 8 threads** (`2963f4075b5e4c90`) — one short CPU decode; cross-machine or Metal differences are untested and belong in the determinism flags.

### 5.8 `Q3.h` — licences are permissive; the build toolchain is the real constraint

`ort`/`ort-sys` MIT OR Apache-2.0; ONNX Runtime MIT (`ThirdPartyNotices.txt`); `llama-cpp-2` MIT OR Apache-2.0; `mistral.rs` MIT; `candle` Apache-2.0; `llguidance` MIT. Nothing blocks redistribution; shipping ORT inside `codex` requires the MIT notice and ORT third-party notices. Runtime: nothing links Python, nothing binds a socket. `ort`'s `download-binaries` fetches the `.a` **at build time** (from `ort.pyke.io`), so offline CI needs it vendored or `load-dynamic` with a shipped dylib. `llama-cpp-2` needs `cmake` + `clang`/libclang — the blocker on this host.

## 6. Try-outs and evaluation

| # | Try-out | Method | Result | Verdict | Artifact |
|---|---|---|---|---|---|
| 1 | crates.io metadata, 9 crates | API, 2026-12-22 | versions/licences/MSRV/features | pass | `R3-crates-*.json` |
| 2 | GitHub state, 9 repos | REST releases + repo | ort rc.15 2026-10-19; mistral.rs v0.9.5 not on crates.io | pass | `R3-probe-gh-releases.json` |
| 3 | GGUF cold load | `llama-completion`, 3× mmap + 3× `-lm none` | wall 0.54–0.58 / 0.61–0.71 s; load 26.0–28.1 ms | pass | `R3-probe-coldload.json` |
| 4 | Determinism | greedy n=48, `-t 1/4/8`, 2 reps | 6/6 identical | pass | `R3-probe-determinism.json` |
| 5 | Sizes | `ls -l`, `otool -L` | 10.17 MiB llama set; 26.29 MiB ort binary; 79.7 MiB `.a` | pass | `R3-probe-sizes.json` |
| 6 | `ort` build + CPU session | throwaway cargo project, `logreg_iris.onnx` | builds cold ~10 min; 27.57 MB; init 11–18 ms | pass | `R3-probe-ort.json` |
| 7 | CoreML EP + PreferCPU | `features=["coreml"]`; 2 bins | available, registers, +2,992 B; `PreferCPU` runs | pass | `R3-probe-ort.json` |
| 8 | `llama-cpp-2` build + size | throwaway project `=0.1.161` | **blocked**: `cmake` not found (exit 101) | blocked | `R3-probe-llamacpp-build.txt` |
| 9 | `mistral.rs` build/size | — | not attempted (crates.io lag, budget) | out of scope | — |
| 10 | CoreML vs CPU, real encoder | — | blocked: no encoder on disk; 300–600 MB > 200 MB limit | blocked | — |

## 7. Observations

- **`llama-cli` rejects `-no-cnv`** in 1.2.0 and boots a chat loop; `llama-completion` is the one-shot binary (same conclusion as `2-R2`).
- **The 0.8B's trained context is 262,144** and `n_ctx = 0` means "train ctx": one `-n 1` run without `-c` took 0.82–0.92 s, with `-c 4096` 0.54 s. The manifest's `ctx` is a cold-load knob, not only RSS.
- **`ort`'s default link is static** (`otool -L`: no `libonnxruntime.dylib`), yet `CoreML.framework` is referenced even with no EP requested.
- **A `PreferCPU` default is promised upstream**; rc.16 may flip it, so a test asserting "CoreML not registered unless asked" should exist either way.
- **The binding ecosystem is fragmenting** (four families, three released Nov–Dec 2026, repo redirect across orgs): pin, and make the upgrade check "do `common`/`llguidance` still exist".
- **`cmake` is missing from this host** — a CI finding: building `codex-models` with `llama-cpp-2` needs `cmake`, `clang`/libclang, C++17.
- **The engine will run a different llama.cpp than measured here** (vendored 0.6.0-declared vs Homebrew 1.2.0/b13368), so 20-17 exit numbers belong to the crate build.

## 8. Suggestions

1. **S1 — Pin `ort = "=2.0.0-rc.15"` (`default-features = false`; `std, ndarray, api-31, download-binaries, tls-native`; `coreml` behind a cargo feature) and `llama-cpp-2 = "=0.1.161"` (`default-features = false`; `common, openmp, metal`; `llguidance` optional).** (<1 h) — implies §30.5 names the pins.
2. **S2 — CPU by default in code: `with_auto_device(AutoDevicePolicy::PreferCPU)`; CoreML only when the manifest's `ep` param asks.** (<1 h) — implies §30.5 "CPU by default" becomes a testable requirement; §30.7 gains an `ep` knob that mints a contract version.
3. **S3 — Adopt the §14 trait shape, keeping §30.11's names.** (days) — implies §30.11 updated; §30.9 journal gains `engine`, `ep`, `n_threads`.
4. **S4 — GBNF default from the crate's `common` converter; `llguidance` feature off until `2-R2`'s tax is re-measured idle.** (<1 h) — implies D140 annotation amended: LLGuidance is reachable in-process via the crate, not via llama.cpp's build flag.
5. **S5 — Add `cmake`, `clang`, C++17 to the build image; vendor `libonnxruntime.a` with sha256 for offline builds.** (days) — implies 20-17 exit gains "builds offline".
6. **S6 — Record binary size and cold load in Annex I.3 when the static llama.cpp probe can run.** (<1 h) — implies Annex I.3 rows.
7. **S7 — Document `llama-cpp-4` as the escape hatch with a three-month review trigger.** (<1 h) — implies register row, D140 note.

## 9. Summary

- `ort` 2.0.0-rc.15 (ORT 1.31.0) + `llama-cpp-2` 0.1.161 (`common`, optional `llguidance`) is the in-process pair; MIT OR Apache-2.0; pinned exactly.
- ORT GenAI has no Rust API/crate; `mistral.rs` is git-only at 0.9.x and has no rerank; candle/burn lack the serving stack; shelling out costs 0.54 s/call.
- `ort`'s default macOS policy auto-registers CoreML (`MaxEfficiency`); `PreferCPU` must be explicit. CoreML registers on this M1, +3 KB.
- Cost: `codex` +26.29 MiB (ORT static; 79.7 MiB `.a` at build time); llama.cpp link set 10.17 MiB (static build blocked).
- Cold load: llama.cpp 0.54–0.58 s wall (0.8B Q4, `-c 4096`, warm cache), of which the printed 26–28 ms is context allocation only; `ort` init 11–18 ms.
- Determinism: greedy decode identical across 1/4/8 threads, 6/6.

## 10. Conclusion

Position: **two engines behind one trait — `ort` for encoders/rerankers/classifiers, `llama-cpp-2` for GGUF decoders — static-linked, exact-pinned, CPU-pinned by default, GBNF default with LLGuidance via the crate feature.** Confidence high: the alternatives fail on a hard fact (no Rust API, no crates.io release, no rerank, 0.54 s/call) and sizes/loads are measured on the target host. What would change it: an `ort` 2.0 stable with a different link default; a measured CoreML win on a real encoder; `mistral.rs` 0.9.x on crates.io with rerank; or a CI that cannot carry `cmake`/`clang`.

## 11. Sources

**Primary — repo:** spec §29.1, §29.4, §30.1–§30.12, D140, R237, R239; roadmap §5 (20-17), §6 R-IMPL-3; `2-R2-grammar-coverage.md`; `docs/1-specification/02-research/learning-and-model-runtime.md` §1; `data/models.json`.
**Primary — registries (2026-12-22):** crates.io `/api/v1/crates/*` and `?q=` for the crates in §13; GitHub REST for `pykeio/ort` (releases, #451, #666 + comment), `dialai-ca/llama-cpp-rs`, `eugenehp/llama-cpp-rs`, `EricLBuehler/mistral.rs`, `microsoft/onnxruntime-genai`, `huggingface/candle`, `guidance-ai/llguidance`, `microsoft/onnxruntime`, `intentee/llama-cpp-bindings`.
**Primary — pages/source:** ort README, `ort.pyke.io/setup/linking` (2026-08-23), `/perf/execution-providers` (2026-09-29), `ort-2.0.0-rc.15` `session/builder/mod.rs` + `impl_options.rs`; `llama-cpp-rs` README, `llama-cpp-2` README/`src/lib.rs`/`src/llguidance_sampler.rs`, `llama-cpp-sys-2/build.rs`, vendored `llama.cpp/CMakeLists.txt`; `mistral.rs` README, docs.rs `mistralrs` 0.8.1, Rust SDK page; ORT CoreML EP docs; ORT GenAI README.
**Secondary (no numbers relied on):** 2026 comparison posts (hysenlabs, forgepc, xerj, medium, macgpu, redlinesoft), DeepWiki mirrors. UNVERIFIED where they state figures.
**Host measurements:** `R3-crates-*.json`, `R3-probe-gh-releases.json`, `R3-probe-coldload.json`, `R3-probe-determinism.json`, `R3-probe-sizes.json`, `R3-probe-ort.json`, `R3-probe-llamacpp-build.txt`, `R3-fanout.jsonl`, `R3-fanout-summary.json`; probes in `/Users/mds/.hermes/cache/scratch/codex-research-R3/`.

## 12. Proposed change list

| Target | Change |
|---|---|
| spec §30.5 | name the pins (`ort =2.0.0-rc.15`, ORT 1.31.0; `llama-cpp-2 =0.1.161`); state CPU EP is chosen explicitly (`PreferCPU`) because the crate default registers CoreML on macOS; CoreML opt-in via manifest `ep` |
| spec §30.5 grammar clause | GBNF default via `llama-cpp-2`'s `common` converter; LLGuidance via the crate's `llguidance` feature, not llama.cpp's `-DLLAMA_LLGUIDANCE=ON` |
| spec §30.11 | replace the blueprint trait with §14's shape (classify, `Cancel`, `Grammar`, determinism) |
| spec §30.7 | add `ep` (`cpu \| coreml`) and `engine`; changing `ep` mints a contract version |
| spec §30.9 journal | add `engine`, `ep`, `n_threads` beside `grammar_hash` |
| spec D140 | annotate: ORT GenAI has no Rust API; `mistral.rs` is git-only at 0.9.x with no rerank |
| spec Annex I.3 | add `codex` binary rows: ORT static +26.3 MiB (measured), llama.cpp link set 10.17 MiB (measured), static llama.cpp to be measured in 20-17 |
| roadmap 20-17 | build image has `cmake`, `clang`, C++17; `libonnxruntime.a` vendored with sha256; exit adds "CPU EP pinned by default; CoreML only on request" |
| register | R-IMPL-3 row: measured, this report; no new requirement id |

## 13. Pinned version matrix

| Crate | Version | Published | Licence | MSRV | Features | Role |
|---|---|---|---|---|---|---|
| `ort` | `=2.0.0-rc.15` | 2026-10-19 | MIT OR Apache-2.0 | 1.92 | `default-features = false`; `std`, `ndarray`, `api-31`, `download-binaries`, `tls-native`; `coreml` behind a cargo feature | embed / rerank / classify |
| `ort-sys` | `=2.0.0-rc.15` (transitive) | 2026-10-19 | MIT OR Apache-2.0 | 1.92 | default (static `libonnxruntime.a`, ORT 1.31.0) | — |
| `llama-cpp-2` | `=0.1.161` | 2026-11-03 | MIT OR Apache-2.0 | not declared | `default-features = false`; `common`, `openmp`, `metal`; `llguidance` optional (pulls `llguidance` 1.11.0, `toktrie`) | GGUF decoders |
| `llama-cpp-sys-2` | `=0.1.161` (transitive) | 2026-11-03 | MIT OR Apache-2.0 | not declared | default; build needs `cmake` + `clang` | — |
| `llguidance` | `=1.11.0` | 2026-12-17 | MIT | 1.87 | only with `llama-cpp-2/llguidance` | optional grammar engine |
| *not used* `mistralrs` / `mistralrs-core` | 0.8.1 (repo v0.9.5) | 2026-04-02 / 2026-10-19 | MIT | 1.88 | — | rejected |
| *not used* `candle-core` | 0.11.1 | 2026-10-31 | MIT OR Apache-2.0 | not declared | — | rejected for 20-17 |
| *not used* ORT GenAI | v0.20.0 (no Rust crate) | 2026-11-14 | MIT | — | — | rejected (no Rust API) |

## 14. Recommended `ModelRuntime` trait shape

```rust
// codex-models::runtime — sync methods; the daemon drives them on the dedicated
// inference worker (§29.4(d)) over bounded mpsc + oneshot, so this crate never
// depends on tokio. `ModelRuntime` replaces §30.11's blueprint.
pub trait ModelRuntime: Send + Sync {
    /// Manifest `[runtime].engine` decides the backend: ort | llama.cpp | genai.
    fn engine(&self) -> Engine;

    /// Only the MemoryGovernor calls this (§30.6); one model per handle.
    fn load(&self, m: &Manifest, budget: &MemoryBudget) -> Result<LoadedModel, ModelError>;
    fn unload(&self, h: LoadedModel) -> Result<(), ModelError>;

    fn embed(&self, h: &LoadedModel, req: &EmbedRequest, cancel: &Cancel)
        -> Result<EmbedResponse, ModelError>;
    fn rerank(&self, h: &LoadedModel, req: &RerankRequest, cancel: &Cancel)
        -> Result<Vec<f32>, ModelError>;                       // one score per doc, same order
    fn classify(&self, h: &LoadedModel, req: &ClassifyRequest, cancel: &Cancel)
        -> Result<Vec<Labelled>, ModelError>;
    fn generate(&self, h: &LoadedModel, req: &GenRequest, cancel: &Cancel,
                on_token: &mut dyn FnMut(&str)) -> Result<GenResponse, ModelError>;
}

pub struct EmbedRequest<'a> {
    pub role: Role,               // EmbedCode | EmbedText: picks prefix/pooling preset (§30.2, §30.7)
    pub inputs: &'a [&'a str],    // one batch; runtime chunks by params.batch and params.max_length
    pub params: &'a ParamSet,     // pooling, normalise, prefixes, max_length, batch, truncation, padding_class
}
pub struct EmbedResponse { pub vectors: Vec<Vec<f32>>, pub dims: usize, pub usage: Usage }
// contract: vectors.len() == inputs.len() and order is preserved

pub struct RerankRequest<'a> { pub query: &'a str, pub docs: &'a [&'a str], pub params: &'a ParamSet }
pub struct ClassifyRequest<'a> { pub inputs: &'a [&'a str], pub params: &'a ParamSet }

pub struct GenRequest {
    pub prompt: Prompt,               // rendered by codex-lang from the pinned template (§30.9)
    pub sampling: Sampling,           // seed, temperature (0.0 for parse), top_p, repeat_penalty, max_tokens, stop
    pub grammar: Option<Grammar>,     // compiled + cached by codex-models::grammar; hash journalled
    pub ctx: u32,                     // 0 = manifest default (never the trained 262k by accident)
    pub determinism: Determinism,
}
pub struct GenResponse { pub text: String, pub tokens: u32, pub grammar_hash: GrammarId,
                         pub stop: StopReason, pub usage: Usage }

pub enum Grammar { Gbnf(Arc<str>), LlGuidance(Arc<str>),
                   JsonSchema { schema: Arc<JsonSchema>, engine: GrammarEngine } }
pub enum GrammarEngine { Gbnf, LlGuidance, OrtGenAi }   // unknown engine => E_GRAMMAR_ENGINE, no silent GBNF
pub struct GrammarId([u8; 32]);                          // sha256(canonical schema + engine id)
pub struct Sampling { pub seed: u64, pub temperature: f32, pub top_p: f32, pub repeat_penalty: f32,
                      pub max_tokens: u32, pub stop: Vec<String> }

pub struct Determinism { pub threads: u16, pub batch: u16, pub ep: Ep, pub strict: bool }
// ep: Cpu (ort: with_auto_device(PreferCPU)) | CoreMl | CoreMlAnE ; strict => greedy only, batch pinned
pub struct Cancel(std::sync::Arc<std::sync::atomic::AtomicBool>); // checked between batches and between tokens
```

Decisions encoded above: `embed`/`rerank`/`classify`/`generate` take `&LoadedModel` so the governor owns lifecycle; `cancel` is cooperative (a token is never killed mid-`llama_decode`); batching belongs to the runtime so padding class and `batch` stay in one place; `grammar` is a value type so schema hash and engine are both journalled.

## 15. Packaging consequence for the multicall binary

- **Static (recommended).** `codex` carries ORT statically: **+26.29 MiB** measured CPU-only. A static `llama-cpp-2` link adds **≥10.17 MiB** modeled from the Homebrew link set (blocked: no `cmake`). Net: one executable, no rpath, no extra files to codesign/notarise, no `load-dynamic` init — consistent with §29.1's two binaries and §29.2's store layout (models, not code).
- **Dynamic (deferred).** `ort` `load-dynamic` + `init_from(path)` and `llama-cpp-2` `dynamic-link` keep `codex` thin but ship a `libonnxruntime.dylib` (proxy 33.64 MiB) beside `libllama`/`libllama-common`/`libggml` (~10.2 MiB; 12.3 MiB with `libmtmd`), plus rpath resolution, signing each dylib and an init-before-any-use rule. Only if a size budget appears (none in Annex I today).
- **Build-time network.** `download-binaries` fetched the 83.5 MiB `.a` from `ort.pyke.io` during `cargo build`; releases must vendor it with a sha256; runtime stays offline.

## 16. What would overturn the choice

1. `ort` stalling (no rc for ~6 months), its MSRV/edition outrunning the workspace, or a stable 2.0 with a different link default.
2. `llama-cpp-2` losing `common`/`llguidance`, or `llama-cpp-4` becoming the maintained line with the same features (a pin change, not a trait change).
3. A measured CoreML EP win (≥1.5×) on the real encoder with acceptable reproducibility — moves `ep`'s default, not the trait.
4. `mistral.rs` publishing 0.9.x to crates.io with rerank and a smaller footprint — the only single-crate substitute covering both roles.
5. CI that cannot require `cmake` + `clang`, forcing `dynamic-link` + system llama.cpp or a prebuilt-bindings crate.
6. A GBNF per-token tax on an idle host large enough that the crate's LLGuidance sampler becomes the default grammar engine.

---

## 13. Close-out probe update — P1 (static crate build, 2026-12-22)

`data/closeout/P1-static-llama-cpp-2.md`, `P1-probe.json`, `P1-src/` — `llama-cpp-2 =0.1.161`,
default features off, `common` + `metal`, built with cmake 4.5.2.

| Measurement | Result |
|---|---|
| Cold build | 68.98 s, peak RSS 527 MiB, `target/` 279 MB |
| **Binary** | **10,730,960 B (10.23 MiB)**, static — no llama dylib (`otool -L`: Foundation, Metal, MetalKit, Accelerate, libc++, libSystem, CoreFoundation, libobjc) |
| Increment over the Homebrew link set + CLI (10,696,160 B) | **+34,800 B (+0.033 MiB, +0.33 %)** — the modeled ≥10.2 MiB link holds measured |
| **Vendored engine** | **llama.cpp `0.6.0-dev`, commit unknown** — *not* the Homebrew 1.2.0/b13368 the cold-load and grammar numbers were measured on |
| Cold load, 0.8B Q4_K_M, `-c 4096`, 4 threads, n=1 | **Metal `-ngl 999`: 0.64–0.81 s** (load 326–505 ms); **CPU `-ngl 0`: 1.37–1.45 s**; **first-ever run: 10.04 s** for the Metal pipeline compile |
| Grammar surface | GBNF via `LlamaSampler::grammar(model, gbnf, "root")`; JSON Schema via `json_schema_to_grammar` (smoke OK); `llguidance` optional feature (1.7.5, not enabled); **600-rule contract grammar accepted**, compiled 5.4–8.1 ms |
| Pitfall found | `LlamaSampler::sample` already accepts; calling `accept` again aborts with `GGML_ASSERT(!stacks.empty())` at `llama-grammar.cpp:948` |

**What this changes.** The §5 "≥10.2 MiB modeled" number is measured: +10.2 MiB for the crate link,
no dylib. The 20-17 sub-second cold load holds **on the crate build with Metal** (0.64–0.81 s) but
not CPU-only (1.37–1.45 s), and the **first-run Metal pipeline compile (~10 s) is a real launch
cost** that the spec does not mention — a fresh install's first `codex` model call will block for
ten seconds; the doctor/`ensure` path should warm it (or ship a precompiled metallib).
The crate vendors llama.cpp 0.6.0-dev while all other measurements here are on 1.2.0 — 20-17 must
re-run the grammar and cold-load numbers on the crate build (P1 did the cold load on it: 0.64–0.81 s
Metal). Determinism was not re-checked on the crate engine.

---

## 14. Close-out probe update — P7 (Metal vs CPU on the same model, 2026-12-22)

`data/closeout/P7-m1-acceleration.md`: same 0.8B GGUF, n=200, 4 threads, ctx 4096:

| Path | ttft | ms/token median (best) | peak RSS |
|---|---|---|---|
| Homebrew llama.cpp 1.2.0, Metal `-ngl 999` | 87 ms | 36.3 (**19.3**) | **764 MiB** |
| Homebrew llama.cpp, CPU `-ngl 0` | 73 ms | 35.3 (31.7) | 1,259 MiB |
| crate `llama-cpp-2` 0.1.161, Metal | 103.5 ms | 44.6 (**16.5**) | 746 MiB |
| crate build, CPU | 63.6 ms | 34.7 (29.1) | 1,242 MiB |

**A GPU with a free device is 1.6–1.9× faster than CPU (16.5–19.3 vs 29–32 ms/token); under GPU
contention (a sibling training or serving on Metal) it is slower than CPU** (36–54 vs 35 ms/token).
The crate build is ~18 % slower than Homebrew 1.2.0 (it vendors 0.6.0-dev), so the engine choice
should be re-benchmarked after a crate bump. And **Metal decodes with ~500 MiB less RSS** than
CPU-only at the same context (764 vs 1,259 MiB for 0.8B) — the tier maths is on the Metal path, so
"CPU by default" has a memory cost. One GPU tenant rule: the process must not train and decode
concurrently (MLX on the GPU during decode is exactly that contention).


