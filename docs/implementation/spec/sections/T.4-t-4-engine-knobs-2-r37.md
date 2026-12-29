### T.4 Engine knobs (`2-R37`)

Broad build: **`sampler` is an empty feature** in the crate (`sampler = []`, no `cfg` — 208 B of
difference are the probe's own build string); **`openmp` is inert on macOS** (cmake sets
`GGML_OPENMP=ON`, `FindOpenMP` fails under AppleClang, `GGML_OPENMP_ENABLED=OFF`, no `libomp`,
binary byte-identical in size, CPU run 147 vs 158 tok/s); **`dynamic-backends` does not build**
(the sys crate hard-links shared libs into a `deps/` directory that does not exist, and with it
pre-created the install step dies in `install_name_tool: no LC_RPATH load command`).

Profile (D190): features `common, metal, llguidance` (+`openmp` on Linux only); `n_ctx` 8192
extraction / 4096 runtime (−47 MiB, flat latency); 4 threads (CPU-only 157.7 tok/s; 2 −38 %, 8
−4.5 %; Metal is GPU-bound and indifferent); `n_batch` 4096, default `n_ubatch` (batch 128–1024
flat, `ubatch 4096` +5.6 % / +162 MiB); flash attention `auto` (== `on`; `off` 20/20 docs
identical, +2.4 % slower); KV `f16` (`q8_0` 17/20 docs, invented 13.7 vs 13.5 %, −43 MiB; `q4_0`
**2/20 docs identical, invented 31.0 % vs 13.5 %** → rejected); mmap on (off: load 696 vs 345 ms,
RSS +815 MiB); mlock off (+23 % load, no RSS gain); `-ngl 99`; one `LlamaContext` per process,
reused (context creation 56–73 ms).

| Path | Per-turn prefill | Turn total | Output = cold |
|---|---:|---:|---|
| cold (prefix + suffix decoded every turn) | 4.28 s (synced; 75 % prefill / 25 % generation) | **5.68 s** | 6/6 |
| `kv_cache_seq_rm(0, n_prefix)` | fails: `Couldn't remove partial sequence` on the hybrid — also with `n_rs_seq = 4` | — | — |
| `state_seq_get` → `state_seq_set` (one long-lived context) | **0.09 s** (4.7 ms restore + 88.7 ms suffix) | **1.51 s (−73 %)** | **6/6** |
| `state_seq_save_file` / `load_file` (43.8 MB; save 0.88 s, load 5.6 ms) | 0.09 s | 1.31 s | 6/6 |

The state is 43.8 MB for a 1,915-token prefix (KV f16 + the hybrid recurrent state), ≈ 23 KB per
prompt token. **Reuse is mandatory on the runtime path** (NFR82); the restore is exact, not
approximate. Erratum: 2-R35's "prefill 60 % of the turn" is the unsynchronised Metal split — the
synced split is 75 % prefill / 25 % generation.
