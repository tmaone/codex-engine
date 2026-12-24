# 2-R37 — Engine knobs: broad `llama-cpp-2` build and runtime sweep (step K)

| Field | Value |
|---|---|
| **Status** | measured — verdict: pinned feature set `common, metal, llguidance` (+ `openmp` only where an OpenMP toolchain exists) and the knob values in §5; prefix reuse by sequence state is the one large runtime win |
| **Question** | Which `llama-cpp-2 0.1.161` features belong in the pinned build (`sampler`, `openmp`, `dynamic-backends` on top of `common, metal, llguidance`), and what are the runtime knob values (flash attention, KV type, KV/prefix reuse, `n_batch`/`n_ubatch`, threads, mmap/mlock, context size) on our own tasks — quality, latency, RSS? (D188) |
| **Basis** | Model `Qwen3.5-2B-Q4_K_M.gguf` (sha256 `aaf42c8b…99223`, 24 layers, hybrid Gated DeltaNet + attention, `is_hybrid = true`), greedy, llguidance 1.11.0 grammar sampler. Quality: 20-doc slice of `EVAL-set-150.jsonl` (man-00..09, help-00..05, sub-00..03), P2 preamble, `EVAL-schema-150.json`, scorer `eval/eval150/score_lib.py`. Latency: 6-case turn replica from `data/runtime/req_grammar_n0.jsonl` — one real 1,915-token card prefix (case `M06`, median-length prompt) with 6 real user suffixes (14–20 tokens) and the case's per-turn schema, ≤ 40 generated tokens. Host macOS 27.3.1 arm64, Apple M1, 16 GB, `cargo/rustc 1.100.1`, cmake 4.5.2, Xcode 27.3. One run at a time; two baselines `tb-base` / `tb-base2` bracket run-to-run noise (±2.6 % on turn total). |
| **Artifacts** | code `probes/engine-matrix/` (`Cargo.toml`, `src/knobs.rs`, `src/main.rs` — `turnbench` subcommand + `EM_*` env knobs), `eval/engine/knobs_*.{sh,py}`; data `docs/2-research/data/program-surface/KNOB-build.json`, `KNOB-turnbench.json`, `KNOB-quality.json`; git-ignored `data/knobs/` (turn cases, raw runs, build logs, variant binaries) |
| **Feeds** | D188 (spec v3.5), §30.5 engine pin, §29.1 binary budget, 2-R33 (pinned pair), 2-R35 (runtime turn shape), 2-R27 (2B characterisation), 2-R36 (2B stays standard) |

## 1. Verdict

**The broad build is mostly a no-op and one hard failure.** `sampler` is an empty feature in
`llama-cpp-2 0.1.161` (`sampler = []`, no `cfg` anywhere in the crate) — no API change, no
behaviour change, 208 B of binary difference are the probe's own build-info string. `openmp` builds
on macOS but is **inert**: cmake sets `GGML_OPENMP=ON`, `FindOpenMP` fails under AppleClang
(`OpenMP_C_FLAGS=NOTFOUND`), ggml records `GGML_OPENMP_ENABLED=OFF`, no `libomp` is linked and the
binary is byte-for-byte the same size as base — the CPU path is unchanged here, so its value can
only be measured on a Linux/OpenMP host. **`dynamic-backends` does not build**: the sys crate's
build script hard-links shared libs into a `target/<profile>/deps` directory that does not exist in
a fresh target dir, and with that pre-created the cmake install step dies in `install_name_tool:
no LC_RPATH load command … -delete_rpath` on `libllama-common.0.6.0.dylib`. Both errors are recorded
verbatim in §3; `dynamic-backends` implies `dynamic-link` (`BUILD_SHARED_LIBS=ON`), so no
"one binary across hosts" claim can be tested on this toolchain. **Pin the build to
`common, metal, llguidance` (+ `openmp` on Linux hosts, where it costs nothing here), and leave
`sampler`, `dynamic-backends`, `vulkan`, `mkl`, `opencl`, `cuda`, `rocm` off.**

**The knobs that matter at 2B are prefix/KV reuse and mmap; the rest are flat or worse.**
A cold turn on our runtime shape costs **4.28 s prefill + 1.42 s generation = 5.7 s** (1,915-token
card prefix + short suffix, 40 tokens out, timers closed with a device sync; unsynced timers report
3.34 s + 2.20 s for the same 5.5 s turn). `kv_cache_seq_rm` — the cheap in-process KV-trim path —
**fails on Qwen3.5 because the model is hybrid** (`Couldn't remove partial sequence`, also with
`n_rs_seq = 4`). The working path is sequence state: `LlamaContext::state_seq_get` /
`state_seq_set` (43.8 MB per 1,915-token prefix, 0.85 s to capture once, restore + suffix prefill
**93 ms** with the device sync; unsynced 6 ms) — with the prefix state restored into a kept context
the turn drops from **5.7 s to 1.51 s (−73 %)**, the prefill share from 4.28 s to **0.09 s**, and
**6/6 outputs are byte-identical** to the cold run. On the quality knobs flash attention (`off`
−0 % quality, 20/20 docs identical, +2 % latency), KV `f16 → q8_0` (aggregate recall identical,
3/20 docs changed, −43 MiB) and `q4_0` (2/20 docs identical, invented names **31.0 % vs 13.5 %**,
−68 MiB) show that **KV stays f16** and **`q4_0` is the one knob rejected on quality**. `n_batch`
128–1024 and `n_ubatch` ≤ 1024 are flat on Metal (turn total 5.35–5.55 s, all within noise) and
`n_ubatch = 4096` is worse (5.85 s, +162 MiB). Threads change nothing on Metal (5.61–5.63 s for
2/6/8 vs 5.54 s at 4); on the **CPU-only path 4 threads is confirmed**: 157.7 / 157.5 / 150.7 /
98.4 tok/s prefill at 4 / 6 / 8 / 2. `mmap` stays on (off: load 696 vs 345 ms, RSS +815 MiB),
`mlock` earns nothing on this host, and `n_ctx 4096` saves 47 MiB with identical latency — usable
for the runtime turn, not for extraction.

## 2. Method

### 2.1 Build variants (`eval/engine/knobs_build.sh`)

The crate exposes Step K features 1:1 to `llama-cpp-2`: `sampler`, `openmp`,
`dynamic-backends`. Each variant is built with `cargo build --release` into its own target dir
(`target/`, `target-dyn/`, `target-omp/`), binary copied to `data/knobs/bin/em-<variant>`; build
seconds, byte size, `otool -L` and the exact error text are in `KNOB-build.json` and
`data/knobs/build-logs/`. Behaviour is checked with `turnbench` (features probed in-process through
`cfg!(feature = …)` and reported in every record's `knobs` block), a CPU-only run for `openmp`, and a
one-doc `man-00` quality check with the `em-sampler` binary (text identical to `q-base`).

### 2.2 The turn benchmark (`turnbench`, `src/knobs.rs`)

`probes/engine-matrix turnbench <model> <cases.jsonl> <out.json>` with env knobs `EM_NGL`,
`EM_CTX`, `EM_THREADS`, `EM_BATCH`, `EM_UBATCH`, `EM_FLASH`, `EM_TK`, `EM_TV`, `EM_MMAP`,
`EM_MLOCK`, `EM_RS`, `EM_TB_MODE`, `EM_SYNC`. Cases come from `eval/engine/knob_cases.py`: the
`req_grammar_n0.jsonl` prompt whose length is closest to the 2-R35 median (1,959 tokens) is split at
`Request: ` into a shared card prefix and the user suffix; five other real requests' `Request: …`
tails are attached to the same prefix (same schema), giving six turns that share 1,915 tokens and
differ only in the last 14–20 tokens. Every case is prefilled and decoded greedily (≤ 40 tokens)
under the per-turn llguidance schema; per case the record stores `prefill_ms`, `gen_ms`, `n_out`,
`compile_ms`, a text hash and RSS (sampled with `ps -o rss=` after backend init, model load,
context creation and the turn). The modes are `cold` (new context per case, prefix+suffix decoded
every turn), `seqrm` (one context; `kv_cache_seq_rm(0, n_prefix, None)` before each later turn),
`state` (prefix decoded once, `state_seq_get` → fresh context → `state_seq_set` → suffix),
`statefile` (`state_seq_save_file` / `state_seq_load_file`) and `state1` (one long-lived context,
`clear_kv_cache` + `state_seq_set` per turn). `EM_SYNC=1` calls `ctx.synchronize()` after each
prefill chunk.

**Timing hygiene (important for reading the table).** On Metal, `ctx.decode` can return before the
device retires the graph. For a prefill larger than one `n_ubatch` the boundary moves: `n_batch
= 1024, n_ubatch = 1024` reports "prefill 2.27 s, gen 3.31 s" while the same turn at `n_batch 4096`
reports "prefill 3.34 s, gen 2.20 s" — **the turn total is the comparable number** (5.55 vs 5.54 s);
the per-phase split is only clean when the prefill is one ubatch or followed by a sync
(`state_seq_get`, or `EM_SYNC=1`). §4 therefore leads with turn total and uses the two synced runs
for the true split.

### 2.3 Quality runs

`probes/engine-matrix eval - llg` on the 20-doc slice, P2 preamble, `EVAL-schema-150.json`,
n_predict 3500, greedy, same scorer as 2-R33 (`eval/eval150/score_lib.py`; valid %, recall_all,
recall_long, invented %, dash retention, gen tokens) plus a doc-level text-equality count against
`q-base`. Runs: `q-base` (all defaults), `q-flash-off` (`EM_FLASH=off`), `q-kv-q8`, `q-kv-q4`.
Each run is ~6 min for 20 docs (median 7–32 s/doc). `eval/engine/knobs_score.py` →
`KNOB-quality.json`.

## 3. Results — broad build

| Variant | Features `llama-cpp-2` | Build | Binary | Outcome |
|---|---|---|---:|---|
| base | `common, metal, llguidance` | 3 s incremental (cold 65.9 s, 2-R33) | 14,146,192 B (13.49 MiB) | reference; the 0.19 MiB over 2-R33's 13,946,320 B is the Step K probe code |
| + `sampler` | + `sampler` | 3 s | 14,145,584 B (13.49 MiB) | built. **No-op**: the crate declares `sampler = []` and has no `cfg(feature = "sampler")` in `src/`; no API change; the −208 B is the probe's `feat_sampler` string. Turnbench and quality identical to base |
| + `openmp` | + `openmp` | 71 s cold | 14,145,792 B (13.49 MiB, Δ 0 B) | built. **Inert on macOS**: `GGML_OPENMP=ON` but `OpenMP_C_FLAGS:STRING=NOTFOUND`, `OpenMP_COMPILE_RESULT_CXX_Xclang fopenmp:FALSE`, `GGML_OPENMP_ENABLED:INTERNAL=OFF`; `otool -L` identical, no `libomp`. CPU-only prompt tok/s 147 vs 158 for base (no gain; noise) |
| + `dynamic-backends` | + `dynamic-backends` (= + `dynamic-link`) | **fails at 77 s** | — | build script panic, two layers below |

`dynamic-backends` failure, verbatim:

1. Fresh target dir — `llama-cpp-sys-2-0.1.161/build.rs:1568:56`:
   `called Result::unwrap() on an Err value: Os { code: 2, kind: NotFound, message: "No such file or directory" }`
   from `std::fs::hard_link(asset, target/<profile>/deps/<lib>).unwrap()` — the build script runs
   before cargo creates `deps/`. Workaround: `mkdir -p target-dyn/release/deps`.
2. With `deps/` pre-created, the configure succeeds (`GGML_BACKEND_DL=ON`,
   `GGML_CPU_ALL_VARIANTS=ON`, `BUILD_SHARED_LIBS=ON`), then `cmake --build … --target install` fails:
   `error: /Applications/Xcode.app/.../install_name_tool: no LC_RPATH load command with path:
   …/out/build/bin found in: …/out/lib/libllama-common.0.6.0.dylib (for architecture arm64),
   required for specified option "-delete_rpath …/out/build/bin"` — and the build script then
   panics at 1568 on the missing lib asset.

This is a llama.cpp/CMake-4.5.2/Xcode-27.3 shared-library install incompatibility, not probe code:
`dynamic-backends` forces `dynamic-link`, so both shared-lib features are blocked on this host until
llama.cpp's cmake install script is fixed. Metal-at-runtime could not be observed.

**Cold load**: 340–385 ms with mmap (11 fresh processes, model 1.28 GB, Metal libraries cached after
the first compile — 2-R33 measured 6.8 s once for the first pipeline compile); 696 ms without mmap.
`tok_env` + `ParserFactory` per process are not in `load_ms`; 2-R33 timed them at 0.55 s, built once
per process in the governor.

## 4. Results — knobs on the 2B (Metal unless noted)

### 4.1 Turn total and its parts

| Run | Knob | Turn total (median) | Prefill | Gen | Output = cold | RSS after turn |
|---|---|---:|---:|---:|---:|---:|
| `tb-base` | defaults | 5.54 s | 3.34 s | 2.20 s (17.0 tok/s) | 6/6 | 1,658 MiB |
| `tb-base2` | defaults | 5.40 s | 3.29 s | 2.12 s (17.8 tok/s) | 6/6 | 1,657 MiB |
| `tb-sync-base` | defaults + `EM_SYNC=1` | 5.68 s | **4.28 s** | **1.42 s (27.9 tok/s)** | 6/6 | 1,658 MiB |

The prefix is 1,915 tokens. The unsynced runs (the table's baseline and every knob run below) show
3.3 s prefill and 2.2 s gen at 17 tok/s; the synced baseline shows **4.28 s prefill (451 tok/s) and
1.42 s gen (27.9 tok/s)** for the same output. The 0.94 s difference is GPU prefill work that the
unsynced `prefill` timer did not retire and the gen timer absorbed. **True split of a cold turn:
prefill 75 %, generation 25 %** — 2-R35's 5.05 s (3.22 s + 1.83 s / 37 tokens) was timed the
unsynced way, so its "60 % prefill" is the same under-count; the prefill share is ~75 %. The sync
run's turn total is 2.5 % above the unsynced one (synchronisation itself).

### 4.2 Knob table

| Knob (run) | Baseline | Changed | Quality | Latency (turn total) | RSS after load / turn |
|---|---|---|---|---:|
| flash attention (`tb-flash-on`, `tb-flash-off`) | `auto` == `on` (5.54 vs 5.58 s) | `on` 5.58 s; `off` 5.67 s (+2.4 %) | 20-doc `q-flash-off`: **identical on every metric and 20/20 docs** | — / no change | 1,366 / 1,658–1,667 MiB |
| KV type (`tb-kv-q8`, `tb-kv-q4`) | `f16` 5.54 s, 1,658 MiB | `q8_0` 5.56 s, 1,615 MiB; `q4_0` 5.52 s, 1,590 MiB | `q8_0`: recall identical (80.9 / 91.0), 17/20 docs identical, invented 13.7 vs 13.5; `q4_0`: **2/20 docs identical**, invented **31.0 % vs 13.5 %** | flat | q8 −43 MiB, q4 −68 MiB |
| prefix/KV reuse (`tb-seqrm`) | cold 5.54 s | `kv_cache_seq_rm(0, 1815)` → **error** `Couldn't remove partial sequence` on 5/5 later turns; `EM_RS=4` → same error | n/a | n/a | — |
| prefix state (`tb-state`, `tb-state1`, `tb-statefile`, `tb-sync-state1`) | cold 5.68 s (sync) | **1.51 s** with sync (4.7 ms restore + 88.7 ms suffix prefill + 1.42 s gen); 1.31–1.32 s unsynced | 6/6 identical to cold | **−4.17 s/turn (−73 %)** | +29 MiB for the in-memory state |
| `n_batch` / `n_ubatch` (`tb-batch*`) | 4096 / default(512) → 5.54 s, 1,658 MiB | 128/128 5.40 s; 256/256 5.35 s; 512/512 5.40 s; 1024/1024 5.55 s; 1024/512 5.50 s; 4096/4096 **5.85 s** | 6/6 identical in every case | flat within ±2 % except 4096/4096 (+5.6 %) | 1,620 / 1,629 / 1,658 / 1,733 (1024u1024) / 1,658 / **1,820** MiB |
| threads, Metal (`tb-threads2/6/8`) | 4 → 5.54 s | 2: 5.63 s; 6: 5.63 s; 8: 5.61 s | 6/6 identical | **no effect** (the Metal path is GPU-bound) | 1,658 MiB |
| threads, CPU-only (`cpu-t2/4/6/8`, `n_gpu_layers=0`, 1 case, 8 tokens) | — | prefill 98.4 / **157.7** / 157.5 / 150.7 tok/s at 2 / 4 / 6 / 8 threads (12.2–19.6 s for 1,929 tokens) | — | **4 threads best**: 6 = 4 (0 %), 8 −4.5 %, 2 −38 %; CPU prefill is 3.7× slower than Metal; CPU gen ≈ 30 tok/s (8 tokens) ≈ Metal | 2,577 / 2,880 MiB (model on host memory) |
| mmap (`tb-nommap`) | on: load 345–385 ms, 1,366 / 1,658 MiB | off: **load 696 ms**, **2,181 / 2,460 MiB** | 6/6 identical | +0 (5.62 s) | **+815 / +802 MiB** |
| mlock (`tb-mlock`) | off: load 350 ms | on: load 432 ms (+23 %) | 6/6 identical | +0 (5.66 s) | no change (1,659 MiB) — no win on this host |
| `n_ctx` (`tb-ctx4096`) | 8192: 5.54 s, 1,658 MiB | 4096: 5.63 s (noise), **1,611 MiB** | 6/6 identical | flat | **−47 MiB** |

### 4.3 Prefix/KV reuse in detail

| Path | What it does | Save | Restore | Per-turn prefill | Turn total |
|---|---|---:|---:|---:|---:|
| `kv_cache_seq_rm` (`tb-seqrm`, `tb-seqrm-rs4`) | trim KV after the shared prefix, re-decode the suffix | — | — | **fails**: `PartialSequenceRemovalFailed` (`Couldn't remove partial sequence`), `n_rs_seq` 0 or 4 | cold |
| `state` (`tb-state`) | decode prefix once → `state_seq_get(0, flags)` → fresh ctx per turn → `state_seq_set` → suffix | 0.85 s, 43,779,580 B | 2.0 ms (async) | 2.4 ms | **1.31 s** |
| `state1` (`tb-state1`) | one long-lived ctx; `clear_kv_cache` + `state_seq_set` per turn | 0.84 s | 4.2 ms (async) | 6.2 ms | **1.32 s** |
| `statefile` (`tb-statefile`) | `state_seq_save_file` (0.88 s, 43,787,244 B) → `state_seq_load_file` per turn into a fresh ctx | 0.88 s | 5.6 ms (async) | 2.3 ms | **1.31 s** |
| `state1` + sync (`tb-sync-state1`) | as `state1`, timers closed with `EM_SYNC=1` | 0.84 s | **4.7 ms** | **88.7 ms** (restore H2D + suffix decode) | **1.51 s** |

- The state is 43.8 MB for a 1,915-token prefix (KV f16 + the hybrid recurrent state), i.e. ~23 KB
  per prompt token: writing it to disk costs 0.88 s and reading it back 5.6 ms, so persisting pays
  off from the second turn on the same card set and is the cross-process path (a fresh process on
  the next turn restores the prefix state instead of re-prefilling).
- **The restore is asynchronous.** Unsynced, the restore shows 2–6 ms and the suffix prefill 2–6 ms;
  the synced run pays the real device transfer: 4.7 ms restore + 88.7 ms suffix prefill. The honest
  per-turn prefill-side cost is therefore **~93 ms** (vs 4,280 ms cold), and the turn total is
  **1.51 s** (gen 1.42 s + 0.09 s) vs 5.68 s cold: **−4.17 s per turn, −73 %**.
- `state`/`statefile` pay a **60 ms context create** per turn (Metal graph + compute buffers);
  keeping one context (`state1`) avoids it. Recommended: one context per process, restore the prefix
  state into it.
- Outputs are **byte-identical to cold in all six cases** for all three state paths: the restore is
  exact, not approximate.
- The prefix prefill itself (`prefix_prefill_ms`) was 3,254–3,308 ms across the three runs; the
  synced cold prefix prefill is 4.28 s, i.e. the same work — the whole saving is "don't redo the
  prefix".

### 4.4 Quality (20-doc slice of EVAL-set-150, llguidance grammar)

| Run | Knob | Valid % | Recall all % | Recall long % | Invented % | Docs byte-identical to `q-base` |
|---|---|---:|---:|---:|---:|---:|
| `q-base` | defaults (flash auto, KV f16) | 100.0 | 80.9 | 91.0 | 13.5 | 20/20 |
| `q-flash-off` | flash attention `off` | 100.0 | 80.9 | 91.0 | 13.5 | **20/20** |
| `q-kv-q8` | KV `q8_0` / `q8_0` | 100.0 | 80.9 | 91.0 | 13.7 | 17/20 |
| `q-kv-q4` | KV `q4_0` / `q4_0` | 100.0 | 82.8 | 91.7 | **31.0** | **2/20** |

Read: flash attention off is indistinguishable from the default on our tasks (same outputs, same
recall). `q8_0` KV keeps recall exactly and changes 3/20 docs' output text (1 extra invented name:
13.7 vs 13.5 %) — it is *not* bit-lossless, and −43 MiB is 2.6 % of RSS, so f16 stays. `q4_0` KV
**doubles the invented-name rate (31.0 % vs 13.5 %)**, changes 18/20 docs, and raises recall only
because it lists more names — a net quality loss that rejects it. Full scorer output in
`KNOB-quality.json`.

## 5. Recommended pinned profile for v0.1

| Item | Value | Reason (measured) |
|---|---|---|
| `llama-cpp-2` features | `common, metal, llguidance`; on Linux hosts add `openmp` where the toolchain has OpenMP | `sampler` is a no-op feature; `openmp` is inert on macOS (0 B, no `libomp`, CPU run 147 vs 158 tok/s, no gain) and only takes effect under GCC/Clang-with-OpenMP; `dynamic-backends` does not build (§3) |
| Not enabled | `dynamic-backends`, `dynamic-link`, `sampler`, `vulkan`, `mkl`, `opencl`, `cuda`, `rocm`, `mtmd` | `dynamic-backends`: build failure recorded; `sampler`: empty feature; GPU backends other than Metal: not our host/family, add per host only |
| Binary budget | 13.49 MiB for the probe binary (+0.19 MiB over 2-R33 is probe code); features add 0 B | measured per variant |
| `n_ctx` | **8192** extraction path; **4096** runtime path (per-turn) | 4096 saves 47 MiB and is flat on latency; extraction prompts reach 3,300 tokens + up to ~600 generated (2-R33 parity run), runtime turns are 1,930 tokens + 40 out |
| `n_threads` / `n_threads_batch` | **4** | Metal: 2/6/8 make no difference (GPU-bound); CPU-only: 4 = 6 = 157.5–157.7 tok/s, 8 −4.5 %, 2 −38 % (2-R27 confirmed) |
| `n_batch` / `n_ubatch` | **4096 / default (512)** | totals flat 5.35–5.55 s for batch 128–1024; `ubatch 4096` is +5.6 % time and +162 MiB; no reason to deviate from the default |
| flash attention | **auto** (== `enabled` on this model) | `on` and `auto` identical; `off` +2.4 % slower; 20-doc quality identical on every metric and 20/20 docs |
| KV type (`type_k`/`type_v`) | **f16** | `q8_0` keeps recall (80.9 / 91.0) but changes 3/20 docs and adds 1 invented name (13.7 vs 13.5 %) for −43 MiB; `q4_0` is rejected: 2/20 docs identical, invented **31.0 % vs 13.5 %** |
| mmap / mlock | **mmap on, mlock off** | mmap off: load +0.35 s, RSS +815 MiB; mlock: load +23 %, RSS unchanged, no gain |
| KV/prefix reuse | **required for runtime**: `state_seq_get`/`state_seq_set` on one long-lived context, per prefix (cache to disk with `state_seq_save_file`; key = hash of prefix + KV type + n_ctx); one 43.8 MB state per 1,915-token card set | cold 5.68 s → 1.51 s per turn (−73 %); `kv_cache_seq_rm` fails on hybrid qwen35; restore+suffix 93 ms synced, outputs bit-identical |
| `n_gpu_layers` | 99 (Metal), 0 on CPU-only hosts | 2-R27 |
| Context creation | one `LlamaContext` per process, reused across turns | creating a context costs 56–73 ms; the state restore is 2–6 ms |
| Rejected with numbers | `q4_0` KV (quality), `n_ubatch 4096` (+5.6 % / +162 MiB), `mlock` (+23 % load, no RSS gain), `mmap off` (+815 MiB), `dynamic-backends` (build failure), `kv_cache_seq_rm` (fails on hybrid) | — |

## 6. Limits

- **6 turn cases / one shared prefix / ≤ 40 generated tokens, n = 1 per knob** (two baselines:
  5.40 and 5.54 s, ±2.6 %). The 1,915-token prefix is the RUNTIME median shape, not the worst case;
  generation is 40 tokens, whereas real turns emit 18–40 by construction and extraction emits up to
  ~550.
- **Quality is a 20-doc slice** (man-00..09, help-00..05, sub-00..03) of the pinned 150; the 2-R33
  40-doc parity figures are not directly comparable. Deterministic greedy decoding means a change in
  a doc's output chain is a real numeric change, but a single differing doc is not a quality drop by
  itself — the recall deltas are the measure.
- **Metal async timing**: per-phase split is unreliable for multi-ubatch prefills and for the async
  state restore; the report uses turn total plus the two synced runs (`tb-sync-base`,
  `tb-sync-state1`) for the true split (prefill 75 % / gen 25 %; restore+suffix 93 ms). Sync adds
  ~2.5 % to the turn total.
- **`openmp` was not exercised with a working OpenMP runtime**: AppleClang has none on this host.
  The Linux-host CPU path remains to be measured there — the CPU-only build here does 157.7 tok/s
  prompt at 4 threads, and the `openmp` binary does 147 tok/s (inert feature, same code path, no
  `libomp` linked).
- **`dynamic-backends` was not reached**: no Metal-at-runtime observation; the fix belongs in
  llama.cpp's cmake install (rpath deletion) or the sys crate's build script (hard-link before
  `deps/` exists).
- **State size and save cost are specific to this prefix**: 43.8 MB for 1,915 tokens at KV f16;
  with `q8_0` KV it would roughly halve, not measured.
- **RSS** is `ps -o rss=` of the process; Metal buffers count in RSS here (1.66 GB turn RSS vs
  1.37 GB after load), but macOS may compress/reclaim earlier; treat RSS deltas as relative.

## 7. Reproduction

```
python3 eval/engine/knob_cases.py                 # data/knobs/turn-cases.jsonl (6 real turns)
python3 eval/engine/knob_case1.py                 # single-case CPU file
bash eval/engine/knobs_build.sh base              # also: sampler | openmp | dynamic
bash eval/engine/knobs_phase1.sh                  # turnbench knob runs + CPU threads
bash eval/engine/knobs_phase2.sh                  # reuse modes + 20-doc quality runs
python3 eval/engine/knobs_agg.py                  # KNOB-turnbench.json
python3 eval/engine/knobs_score.py                # KNOB-quality.json
```

`EM_BIN=data/knobs/bin/em-sampler|em-openmp` selects a variant binary for any run. Raw records,
stderr logs and variant binaries live in git-ignored `data/knobs/`.
