# 2-R98 — Model classes, dynamic quants and MoE/engram offload: the evidence behind SR-16

**Date:** 2026-12-30 · **Feeds:** SR-16 → §30.13–§30.17, D258–D265, R343–R350 · **Owner prompt:**
the SR on model selection, adoption, support, tuning.

## 1. What the landscape said (2026-12-28/29 releases)

| fact | source |
|---|---|
| **Unsloth Dynamic v3.5 (UD3.5)** algorithm announced 2026-12-28, first on **Qwen4-35B-A3B** GGUFs | unsloth.ai docs "Unsloth Dynamic 3.5 GGUFs" (2026-12-29); r/LocalLLaMA (2026-12-28); GitHub releases (2026-12-29) |
| UD3.5 = per-tensor mixed dynamic quant with an **agentic imatrix** calibration; claims strongest on **Terminal Bench 4.1**, near-BF16 recovery (AICrier: up to 97.1 % of FP8 at 4-bit), 10–20 % less reasoning tokens than rival quants, thinking length closest to FP8 | same |
| Qwen4-35B-A3B is an MoE model whose **n-gram table (engram, ~11.5 GB) can live on SSD** and be read on demand; "3-bit GGUFs run on 18 GB RAM, with the 11.5 GB engram on SSD" | unsloth.ai docs "Qwen4 35B-A3B: How to Run Locally" (2026-12-28); meghraj.dev quant post (2026-12-16: the model is "really 57B") |
| llama.cpp MoE cache: `--moe-cache-mib` (GPU cache of CPU-resident experts), `--moe-cache-host-mib`, `--moe-cache-cpu-share`; `--n-cpu-moe N`; `-cmoe`; `--fit`/`--fit-target` auto offload | llama.cpp `docs/moe-cache.md` (ggml-org + unsloth fork); llama.app docs; tokios guide (2026-12-18) |
| llama.cpp `--moe-cache-fit` (build b13435, 17 Dec 2026, PR #29887; stable v1.2.0/b13368 lacks it): auto-picks the MoE-cache args not given (experts kept in the CPU, `--moe-cache-mib`, `--moe-cache-host-mib`, `--load-mode`, threads, ubatch/batch) from free memory and CPUs; docs/moe-cache.md limits: `-ub`/`-np` ≤ 32, cache slots `min(n_ubatch*n_expert_used, n_expert)` per layer group; third-party 2.20× on an RTX 5090 (xerj.org 2026-12-18) | llama.cpp docs/moe-cache.md, tools/cli/README.md (web checked 2027-01-02); D0369 |
| Qwen3.5 family (2026-08; 35B-A3B, 27B, 122B-A10B, 397B-A17B; small 0.8B/2B/4B/9B; 256K ctx; thinking + non-thinking; "agentic coding, vision, chat") — the family our adopted 2B/4B/35B come from | unsloth.ai docs "Qwen3.5" (2026-08-13); HF model card (2026-12-04) |
| Earlier Qwen3.5 quants (Mar 5 update): new imatrix, quant algorithm updated; MXFP4 retired from most quants; imatrix costs 5–10 % speed | unsloth.ai "Qwen3.5 GGUF Benchmarks" |

**Read.** The techniques are real and recent and they change what fits a 16 GB host; the third-
party claims are published, not measured by us — hence candidate status (D265), not adoption.

## 2. What the design takes from it (folded)

1. **Variant = quant scheme + placement**, first-class fields in the roster (§30.14): `scheme`
   (e.g. UD3.5, Q4_K_M), `file_bytes` vs **`loads_bytes`**, `min_ram_mb`, `offload {engram:
   ssd|ram, experts: gpu|ram|cpu|ssd}`. Fit is judged by `loads_bytes`.
2. **The tuner's knobs** (§30.16) include the MoE placement (`n_cpu_moe`, `moe_cache_mib`,
   `moe_cache_host_mib`, `moe_cache_cpu_share`, `moe_cache_fit` — D0369, measured in ORD-218/T222) and `engram` ssd|ram; the derived profile records
   `estimated_rss_mb` against the §30.6 tier budget.
3. **The candidate test** (D265, under the GPU lease): UD-Q3_K_XL and UD-Q4_K_XL on Qwen4-35B-A3B
   vs the adopted 35B variant on — the language extraction ladder (§32.8), the semantic subset
   (its embeddings do not change; the language side), a coding/terminal task set (Q126), with
   tok/s, RSS, SSD-hit behaviour and thinking length recorded. Import rule: nothing adopted on a
   vendor's benchmark.
4. **A note on the classes**: the owner named `models.language` and `models.coding`; embedding and
   rerank follow from §26/§30.2 and complete the set (R344). Vision/audio are reserved names.

## 3. Open

- **Q125 → D269** *(closed)*: external APIs are supported in principle but **post-first-release**;
  until then local models and codex network nodes only.
- **Q126 → D270** *(closed)*: the coding gate is a **codex-proficiency** gate — the model is scored
  on working inside codex (functions, capabilities, mappings, tool calls and typed arguments,
  graph subsets, semantic alignments and correspondences, try-outs, chains routed through codex
  to deliver) plus code/terminal quality against tests and safety invariants.
