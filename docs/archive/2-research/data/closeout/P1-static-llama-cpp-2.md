# P1 — static `llama-cpp-2` build and shared-host grammar tax (close-out of R-IMPL-3 / R-IMPL-2 blockers)

| Field | Value |
|---|---|
| Probes | P1-A: static `llama-cpp-2 =0.1.161` build, size, vendored version, cold load, grammar acceptance (was R-IMPL-3 try-out 8, blocked on missing `cmake`) · P1-B: grammar CPU tax for 0.8B/2B/4B with the 600-rule contract grammar on Metal and CPU (was R-IMPL-2 `Q2.c` 2B/4B blocked probe) |
| Date | 2026-12-22 |
| Host | macOS 27.3.1 arm64, Apple M1, 16 GB, 234 GB free; `rustc`/`cargo` 1.100.1, `cmake` 4.5.2, `llama-completion` 1.2.0 (build 13368, commit `7b923e60a`, Homebrew) |
| Status | P1-A complete; P1-B measured twice on a **non-idle** host (sibling probes active all window) — relative grammar tax reliable, absolute latencies contended |
| Evidence grade | strong for crate build, binary size, dynamic deps, grammar acceptance, sampling-time delta sign; moderate for absolute cold-load (page cache warm, shared host) and grammar-tax magnitude (contention) |
| Artifacts | `P1-probe.json`, `P1-probeA-load.json`, `P1-probeA-grammar.json`, `P1-probeA-build.log`, `P1-probeA-gen.log`, `P1-probeA-schema.txt`, `P1-probeB-raw.json`, `P1-probeB-raw-pass1.json`, `P1-probeB-analysis.json`, `P1-probeB-outputs.json`, `P1-probeB-verbose.log`, source in `P1-src/` |

## 1. Verdict

- **Static `llama-cpp-2` link holds the 20-17 modelled size.** The release binary is **10,730,960 B (10.23 MiB)** with no llama.cpp dylib (`otool -L` → Foundation, Metal, MetalKit, Accelerate, libc++, libSystem, CoreFoundation, libobjc). The Homebrew link set + CLI measured in 2-R3 is 10,662,544 + 33,616 = 10,696,160 B, so the static build adds **+34,800 B (+0.033 MiB, +0.33 %)** to the equivalent dynamic install, and is within +0.065 MiB of the 10.17 MiB link set alone. The 2-R3 "≥10.2 MiB" modelled increment is therefore **confirmed measured** (10.23 MiB total, i.e. the whole llama.cpp is in the binary).
- **Vendored engine is not the Homebrew engine.** `llama-cpp-sys-2 0.1.161` compiles its bundled llama.cpp at **`0.6.0-dev`, commit `unknown`** (generated `llama-version.h`), versus Homebrew 1.2.0 / b13368 / `7b923e60a`. Engine-choice results must be re-validated on this build, not only on Homebrew.
- **Cold load at `-c 4096`, n_predict 1, 0.8B Q4_K_M, 4 threads:** Metal (`-ngl 999`) wall **0.64–0.81 s** (pass 2; load_ms 326–505, backend 81–125 ms, context 34–45 ms); CPU (`-ngl 0`) wall **1.37–1.45 s**. Homebrew `llama-completion` baseline is 0.54–0.58 s wall (2-R3). So 20-17's sub-second cold load **holds on the crate's Metal build** (~0.1–0.2 s slower), **does not hold CPU-only** (~2.5× slower on this shared host), and there is a **one-time first-run penalty of 10.04 s** (Metal library/pipeline compile: `backend_ms` 7,395; later runs 75–125 ms). First-run pipeline compile is a real launch-latency risk for the packaged app.
- **The crate accepts the 600-rule contract grammar.** `LlamaSampler::grammar(model, gbnf, "root")` parsed it in 5.4–8.1 ms; a 0.8B Metal run generated 300 tokens strictly inside the Contract skeleton (`{"id":"<uuidv7>","from":"user","nodes":[…`). JSON-schema→GBNF is available (`json_schema_to_grammar`, smoke-tested → 214 B grammar with `root ::=`). The crate also declares an optional `llguidance` feature (`llguidance` 1.7.5 + `toktrie` 1.7.5, `LlamaSampler::llguidance_tok_env`), not enabled here.
- **Grammar tax is real but lives in the sampler, not in `eval time`.** With `--grammar-file` (600 rules), llama.cpp's `sampling time` rises from 0.4–0.6 to **2.4–7.4 ms/token**; all 18/18 paired runs (3 models × 2 placements × 3 reps) and all 15/15 pass-1 pairs show a positive delta. Median sampler cost per emitted token (Metal primary): **0.8B +4.5 ms, 2B +2.3 ms, 4B +5.3 ms** (CPU secondary: +5.9 / +2.1 / +4.9). The `eval time` ms/token line has **no consistent delta** — 2-R2's "below noise" reading came from looking at `eval time` only; the cost shows in sampling time and therefore in user-visible token latency (+2–8 ms/token, +2–16 % of a 24–110 ms/token step on this host). Confidence: high on sign, moderate on magnitude (host was not idle, see §6).

## 2. P1-A — method and commands

Crate pin (features checked in the unpacked registry source `llama-cpp-2-0.1.161/Cargo.toml`: `common` → `llama-cpp-sys-2/common`, `metal` → `llama-cpp-sys-2/metal`, `llguidance` optional):

```toml
[dependencies]
llama-cpp-2 = { version = "=0.1.161", default-features = false, features = ["common", "metal"] }
```

```sh
cd ~/.hermes/cache/scratch/closeout-P1/rsbin   # copied to data/closeout/P1-src/
/usr/bin/time -l cargo build --release --offline
```

Cold build: **68.98 s real** (C++/cmake/bindgen in `llama-cpp-sys-2`; max RSS 552,665,088 B = 527 MiB; `target/` 279 MB after build). Incremental rebuild after a source fix: 2.58 s. Probe binary (`src/main.rs`): backend init → model load (`ngl` from `P1_NGL`, default 999) → context 4096 / 4 threads → tokenize → decode → one greedy sample; prints JSON timings and `n_vocab`/`n_ctx_train`; subcommands `load`, `gen <model> <gbnf|-> <n>`, `schema`.

Cold-load invocation (fresh process per run, 3 runs per placement):

```sh
P1_NGL=999 P1_THREADS=4 target/release/p1probe load Qwen3.5-0.8B-Q4_K_M.gguf
```

### 2.1 Build, size, dependencies (measured)

| Item | Value | Basis |
|---|---|---|
| `llama-cpp-2` / `llama-cpp-sys-2` | `=0.1.161` | `Cargo.lock` |
| Vendored llama.cpp version | `0.6.0-dev`, `LLAMA_COMMIT "unknown"` | generated `target/release/build/llama-cpp-sys-2/*/out/build/src/llama-version.h`; crate tarball has no `.git` |
| Release binary | 10,730,960 B (10.23 MiB) | `ls -l` |
| Homebrew link set + CLI (2-R3) | 10,662,544 B + 33,616 B = 10,696,160 B | 2-R3 measured |
| Static increment vs Homebrew install | **+34,800 B (+0.033 MiB, +0.33 %)** | arithmetic on the two measured values |
| Static increment vs no-llama baseline | 10.23 MiB (all of llama.cpp) | measured |
| `otool -L` | Foundation, Metal, MetalKit, Accelerate, libc++.1, libSystem.1, CoreFoundation, libobjc | measured; no `libllama`/`libggml` dylib |
| Build disk | `target/` 279 MB | `du -sh` |
| Build time / peak RSS | 68.98 s / 527 MiB | `/usr/bin/time -l` |

### 2.2 Cold load, 0.8B Q4_K_M (532,517,120 B, 248,320 vocab, trained ctx 262,144)

| Placement | Pass | wall s | load_ms | backend_ms | ctx_ms | load avg |
|---|---|---|---|---|---|---|
| `-ngl 999` (Metal) | 1 (first ever, cold Metal cache) | 10.036 | 733.5 | 7,394.9 | 253.9 | not logged |
| `-ngl 999` | 1 runs 2–3 | 0.882–0.900 | 563.5–581.0 | 75.8–83.4 | 48.8–49.4 | ~4.3 |
| `-ngl 999` | 2 runs 1–3 | **0.639–0.814** | 325.8–505.4 | 81.0–124.5 | 33.7–45.3 | 3.74 |
| `-ngl 0` (CPU) | 1 runs 1–3 | 1.437–2.582 | 1,151.6–2,023.6 | 72.9–81.0 | 10.6–47.6 | 4.2–8.8 |
| `-ngl 0` | 2 runs 1–3 | **1.369–1.446** | 1,115.8–1,155.5 | 79.3–83.4 | 10.0–14.0 | 3.7–4.0 |
| Homebrew `llama-completion` | 2-R3 baseline | 0.54–0.58 (mmap) / 0.61–0.71 (no mmap) | printed `load time` 26.0–28.1 | — | — | shared host, page cache warm |

Notes: the crate logs much more than Homebrew (full metadata dump + graph debug lines; `P1-probeA-gen.log`), and its `load_ms` is genuine model load (mmap/upload), so compare **wall** not `load time`. Page cache was warm in both probes. `n_ctx_train`=262,144, `n_vocab`=248,320; `-ngl 999` puts all 24 layers on `MTL0` (verbose log). The crate's Metal backend compiles on backend-init even for `-ngl 0` (backend_ms 72–83 ms), and its first-ever Metal run compiles ~35 embedded Metal libraries/pipelines (10.04 s once; cached afterwards).

### 2.3 Grammar surface and acceptance (measured)

| Token/feature | Evidence |
|---|---|
| GBNF string | `LlamaSampler::grammar(&model, grammar_str, "root")` (uses `llama_rs_sampler_init_grammar` under `common`) — compiled 600-rule **R2-contract.gbnf** (51,961 B, 600 rules) in **5.4–8.1 ms** |
| JSON schema → GBNF | `llama_cpp_2::json_schema_to_grammar(schema)` — smoke test OK: 214 B, contains `root ::=` (`P1-probeA-schema.txt`) |
| LLGuidance | feature `llguidance` (default off) pulls `llguidance 1.7.5` + `toktrie 1.7.5`; source `src/llguidance_sampler.rs`; entry point `LlamaSampler::llguidance_tok_env(&model)`; **not compiled in this build** |
| 600-rule grammar accepted | `gen … R2-contract.gbnf 64` and `… 300` on 0.8B `-ngl 999`: compile OK, output strictly grammar-shaped (`{"id":"12345678-9012-7890-8901-123456789012","from":"user","nodes":[…`), 15.5 tok/s over 299 steps (contended), n=300 did not yet close the JSON (model loops node objects; grammar allows it) |

Pitfall for the implementation: `LlamaSampler::sample()` **already accepts** the sampled token. Calling `sampler.accept(tok)` again after `sample` corrupts grammar state: the crate aborts on the second token with `GGML_ASSERT(!stacks.empty()) failed` at vendored `llama-grammar.cpp:948` — reproducible with any grammar (even `root ::= "{" space "\\"id\\"" space ":" space string "}"`). Remove the extra `accept`.

## 3. P1-B — grammar CPU tax, 0.8B / 2B / 4B

Command template (interleaved A/B, 3 reps each, alternating order; **Metal primary `-ngl 999`, CPU secondary `-ngl 0`**):

```sh
llama-completion -m Qwen3.5-<size>-Q4_K_M.gguf -c 4096 -t 4 -ngl {999|0} --temp 0 \
  -n 200 --no-warmup -no-cnv --no-display-prompt -p "Reply with a JSON object." \
  [--grammar-file docs/2-research/data/R2-contract.gbnf]
```

Grammar: `R2-contract.gbnf`, 51,961 B, **600 rules** (count of `name ::= ` lines; `llama-completion 1.2.0` does not print `n_rules` at INFO or `-v`, and `libllama-common.1.2.0.dylib` contains no such string — rule count is from the file). Vocab, all three models: **248,320** (GGUF `tokenizer.ggml.tokens` length + `print_info: n_vocab` in `P1-probeB-verbose.log` + crate `model.n_vocab()`).

**Grammar applied?** Yes in every run: 18/18 pass-2 and 15/15 pass-1 `--grammar-file` outputs start with the Contract skeleton (`{"id":"<uuidv7>","from":"user","nodes":[…]`, valid format, ordered keys, grammar-legal node kinds); 0/18 no-grammar outputs do (they emit prose, e.g. `The JSON object should contain the following keys: "title"…`). `P1-probeB-outputs.json` holds the full output texts. None of the n=200 runs closes the JSON (model loops nodes until `-n`); structural conformance is verified on the generated prefix, not by a whole-document JSON parse.

### 3.1 Pass 2 (primary; 3 reps, median of per-run values; load avg 3.0–10.1)

| Model | Placement | Grammar | eval ms/tok | sampling ms/tok | total ms/tok | wall s |
|---|---|---|---|---|---|---|
| 0.8B | Metal `-ngl 999` | none | 24.37 | 0.55 | 24.59 | 6.0 |
| 0.8B | Metal | 600 rules | 23.29 | **5.04** | **28.23** | 6.8 |
| 0.8B | CPU `-ngl 0` | none | 41.69 | 0.52 | 41.56 | 10.1 |
| 0.8B | CPU | 600 rules | 37.52 | **6.44** | 43.14 | 10.8 |
| 2B | Metal | none | 45.32 | 0.41 | 45.30 | 11.4 |
| 2B | Metal | 600 rules | 48.54 | **2.74** | 50.98 | 11.4 |
| 2B | CPU | none | 49.14 | 0.35 | 48.58 | 12.3 |
| 2B | CPU | 600 rules | 48.51 | **2.43** | 50.02 | 12.3 |
| 4B | Metal | none | 101.29 | 0.43 | 100.12 | 23.7 |
| 4B | Metal | 600 rules | 106.18 | **5.76** | 109.83 | 23.0 |
| 4B | CPU | none | 103.07 | 0.35 | 101.53 | 25.2 |
| 4B | CPU | 600 rules | 101.52 | **5.21** | 104.82 | 22.8 |

Paired sampling-time delta (grammar − none): **all 18/18 positive**, range **+2.06 to +7.45 ms/token** (pass 1: 15/15 pairs positive, +2.09 to +9.05). Per-model p50 sampler tax (pass 2 / pass 1): **0.8B 4.5 (Metal) / 5.9 (CPU)** [pass 1 3.4 / 6.8], **2B 2.3 (Metal) / 2.1 (CPU)** [2.1 / 3.0], **4B 5.3 (Metal) / 4.9 (CPU)** [5.1 / n=1 abort]. Total-time paired deltas per model (pass 2, Metal): 0.8B +3.6 ms/tok; 2B +2.6; 4B +8.1 (range −4.2 to +11.5 from eval noise). `eval time` alone oscillates around zero in both directions (e.g. 2B ngl999: −0.7, +0.4, +3.7 ms/tok) — the sampler cost is not in that counter.

Pass 1 (contended, 4B CPU-only run hit swap thrash at 833 ms/tok and was aborted) confirms the same structure: sampler medians 0.41–0.59 ms/tok without grammar vs 2.66–7.38 with; total medians +0.3 (2B Metal) to +3.0 (0.8B Metal) ms/token. Full rows: `P1-probeB-raw-pass1.json`.

### 3.2 Confidence statement

- **Sign of the sampling-time tax: high** (18/18 + 15/15 positive pairs; sign test p < 10⁻⁵).
- **Magnitude: moderate** — all numbers come from a shared host; sampling work is CPU-side and was likely inflated by competing CPU load, and absolute `eval` times are 2.6–4.5× the 2-R2 baseline (2-R2: 0.8B ~9.3 ms/token; here 24 ms Metal / 42 ms CPU). Treat absolute ms/token as upper bounds for an idle M1, and the per-model p50 sampler cost as ~2–7 ms/token (the 2B lower value is consistent across both placements and passes; the 0.8B/4B higher values likewise).
- **Metal vs CPU: not established on this host.** Metal was faster for 0.8B (24 vs 42 ms/tok eval; 0.64–0.81 vs 1.37–1.45 s cold load) but equal to CPU for 4B (101 vs 103 ms/tok) and 2B was comparable (45 vs 49 ms/tok). With swap 6.7–14.6 GB used and a sibling llama-server active on MTL0, these are contention artefacts; GPU-vs-CPU needs an idle re-run.

## 4. Host contention (recorded per run)

The host was **never idle** during P1-B. Per-run `loadavg_before` and heavy-process snapshots are in `P1-probeB-raw.json` / `P1-probeB-raw-pass1.json`. Load averages observed: **2.85–10.09**. Siblings throughout: an onnxruntime Python probe (`venv/bin/python measure.py` at 52–400 % CPU, up to 16 % RAM), a persistent `llama-server` for 0.8B (8–36 % CPU) and one for 2B resident, plus another `llama-completion` at 399 % CPU during part of pass 2. macOS swap: **6.7–14.6 GB used of 8–15 GB** (free RAM pages < 3,000 of 16 KB at worst). This is why absolute latencies are inflated and why pass 1's 4B CPU run thrashed (833 ms/token, 184 s wall) and was killed after one rep. No window with both sibling llama and CPU-heavy processes absent was available within the run.

## 5. What remains unmeasured / failed

- **True idle-host per-token latency** for 0.8B/2B/4B (both placements). Needed before freezing any absolute number in 20-17; the delta here is defensible, the absolute ms/token is not.
- **Complete valid `Contract` JSON end-to-end under the 600-rule grammar** at n=200: the model loops nodes and never closes the object; full-document schema validation needs a bounded node grammar or a stop criterion (R-IMPL-4 scope).
- **LLGuidance** path: feature present in the crate (`llguidance` 1.7.5) but not built/measured; also whether vendored llama.cpp's own `-DLLAMA_LLGUIDANCE` differs.
- **Metal first-run cost in a packaged binary**: 10.04 s observed once; whether the Metal pipeline cache survives app relocation/first launch on a clean user account.
- **x86_64 / Linux static build**, stripping (binary was not stripped; `0.6.0-dev` debug logging strings are included), codesign/notarisation size, and deterministic-output re-check on the crate build (2-R3's bit-identical 6/6 was on Homebrew b13368, a different llama.cpp).
- **n_rules from the CLI**: not obtainable from Homebrew 1.2.0 (does not print it); used 600 from the grammar file.

## 6. Method artifacts

Surfaces: scratch `~/.hermes/cache/scratch/closeout-P1/` (`rsbin/` cargo project, `probeB.py`, `probeB2.py`, `analyze_final.py`, `probeB-out-pass1/`, `probeB-out-pass2/`). Provenance copies in `P1-src/` and `P1-*` in this directory. Cross-check: `docs/2-research/data/R3-probe-coldload.json` (Homebrew baseline), `docs/2-research/data/R2-probe-cpu-tax-0.8B.json` (2-R2 baseline), `docs/2-research/data/R2-contract.gbnf`.
