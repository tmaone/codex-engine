# ORD-216 — T220: the evaluation completion wave — Inkling-2-Mini, the unmeasured embedders/rerankers, the 2–4B and 35B-class LLM candidates, the enlistment roster

status: queued · milestone: evaluation programme B (owner directive 2027-01-01: evaluation is
paramount, time is not the constraint; protocol D0366 applies) · refs: D0366, EVAL-LANDSCAPE-2027,
EMBEDDERS-RESULTS.md, RERANKERS-RESULTS.md, ORD-212 (T216), ORD-214 (T218), ORD-215 (T219)

**Standing rules (D0366):** an error is a troubleshooting problem, not a verdict (chunk/token
budget, pooling, prefix, quantisation, engine build, knobs — record the fallback tried); HF_TOKEN
on every HF call (never printed; weights under `/Volumes/ext/models`); the latest llama.cpp built
with all features; one GPU run at a time; every deep dive lands in the results; model evaluation
is never skipped.

## Goal

1. **Inkling-2-Mini — the owner-requested check, measured.** `thinkingmachines/Inkling-2-Mini`
   (Apache-2.0, 26.4B MoE / 3.4B active, 1M ctx) via `ISTA-DASLab/Inkling-2-Mini-GSQ-RCO-GGUF`
   IQ3_S (11.43 GB, recommended; IQ2_S 8.98 GB as the headroom fallback), llama.cpp ≥ b12611
   (v1.3.0 full build). Measure: load/memory at the wired limit (15 GB), tuner profile
   (`codex models tune`), prompt/gen speed, the coding-gate subset, a grammar/tool probe; compare
   with Qwen4-35B-A3B (the unblocked assessment in `QWEN4-35B-RESULTS.md`); adopt / keep as
   candidate / record the reason. Record in `QWEN4-35B-RESULTS.md` §Inkling (or its own
   `INKLING-2-MINI-RESULTS.md`) and in the research thread (2-R103).
2. **Embedders still unmeasured** (`EVAL-LANDSCAPE-2027` §3, on the frozen 531/212 set):
   Qwen3-Embedding 8B (Q4), pplx-embed-v2-late-9b (MIT, Q4), granite-embedding-small-english-r2
   (tiny fast tier), Qwen3-VL-Embedding-8B (multimodal), EmbeddingGemma-biomed, Param2-Embedding-1.4B,
   WeMM-Embedding-Omni-0.9B, Bilge-embedding-1B (licence `bilge-community-1.0` — read the terms);
   consolidate the wave-2 results (e5-large, nomic-v2-moe, KaLM mini, voyage-4-nano, mxbai-large-v1,
   Granite 97M r2, Arctic L v2.0, gte-Qwen2-1.5B, Qwen3-Embedding 4B) and the MRL/prefix/chunk
   variants into `EMBEDDERS-RESULTS.md` with the **ceiling statement and the long-run pick**
   (adoption-eligible; the CC-BY-NC set stays measure-only).
3. **Rerankers still unmeasured** (`EVAL-LANDSCAPE-2027` §4): gte-reranker-modernbert-base (the
   obvious fast-tier candidate, 150 MB), zerank-2 (Apache-2.0), Qwen3-Reranker 4B (and 8B at Q4),
   Nemotron-3.5-Rerank-1B (openmdw-1.1 — read the terms), hs-rerank-1 via an ONNX path if
   feasible, mxbai-rerank base/large v2; update the two-stage stack table and the pick/fallback in
   `RERANKERS-RESULTS.md`.
4. **LLM wave-3, 2–4B class** (`EVAL-LANDSCAPE-2027` §1): gemma-4-E2B-it, gemma-4-E4B-it (Apache-2.0),
   Qwen3.5-9B, LFM2.5-1.2B-Instruct, SmolLM3-3B, MiniCPM4-0.5B / 4.1-8B, Nemotron-3-Nano-4B —
   licence from the card, GGUF fetch with the token, tuner profile, the coding-gate subset.
5. **35B-class peers** (§2): Qwen3.6-35B-A3B, gemma-4-26B-A4B-it, Nemotron-3-Nano-30B-A3B,
   Qwen3.6-27B if a Q3 build fits — runnable ones measured the same way as Inkling; the rest
   recorded as enlist-only with the reason.
6. **The enlistment roster** — a code change entering the enlistment ledger (§5) in the model
   roster with status `enlisted` (provenance: card, no measured number; never adopted on an
   unmeasured number); `codex models` lists them accordingly.
7. **Docs** (plus the engine + variant results in `EVAL-ENGINES-RESULTS.md`): `docs/implementation/plans/EVAL-COMPLETION-RESULTS.md` (or per-section updates of the
   four results docs), record `D0367`, `tests/EVAL-COMPLETION-EXIT.md`, NEXT-STEPS; the research
   thread updated (2-R103/EVAL-LANDSCAPE-2027 with every number and fix).

8. **Engine evaluation (owner request 2027-01-01/02): the model is evaluated together with its
   engine.** On **Qwen4-35B-A3B** and **Inkling-2-Mini**, compare **llama.cpp v1.3.0 full build**
   against **Strata LLM** (`github.com/Niko1221/Strata`, `stratallm.org`, MIT, per-model packs,
   Metal/CUDA, MoE experts streamed from RAM, MTP/DFlash-2 drafter, optional Loop adapter) and
   **Splash** (`github.com/incoai/splash`, Apple-silicon-first, Homebrew CLI, per-model, thinking
   budgets / `reasoning_effort`, DFlash2 draft, 4-bit KV). For each: headless CLI/server usability
   (an engine that only works from a Desktop app cannot enter the engine slot — record it),
   performance-knob tuning (threads, ctx, KV quant, expert offload, drafter, batch), **thinking
   on/off and thinking budgets**, speed at 4K/8K, memory (RSS, wired), the coding-gate subset,
   licence. Adopt by measured Pareto profile, not by vendor claim. Results:
   `docs/implementation/plans/EVAL-ENGINES-RESULTS.md`, `EVAL-LANDSCAPE-2027.md` §8;
   the web facts already gathered are in 2-R103 §10 (consult the web again before running).
9. **Inkling variants from other labs** (owner request): the smaller/faster quantisations —
   ISTA IQ2_S (8.98 GB), Q2_K_XL (9.79 GB), unsloth UD-IQ1_S (7.76 GB), Xylolabs IQ2_XXS,
   lmstudio MLX 4/6/8-bit — measured the same way: speed at 4K/8K, memory, the coding-gate
   subset; adopt the best quality/speed variant or record why not. (Inkling-2-Small 594B/17B
   active is not runnable on 16 GB — enlist-only with the reason.)

## Scope

`eval/**`, `docs/implementation/plans/{EMBEDDERS,RERANKERS,QWEN4-35B,EVAL-LANDSCAPE-2027,EVAL-COMPLETION-RESULTS,NEXT-STEPS}.md`,
`docs/design/research/2-R103-*.md`, `docs/implementation/records/dec/D0367-*.md`,
`tests/EVAL-COMPLETION-EXIT.md`, `crates/codex-models/**` (roster only), `benches/**`,
`docs/implementation/index/**`; model files under `/Volumes/ext/models`.

## Acceptance

1. Inkling-2-Mini measured (tuner, speed, memory, gate subset) with the adopt/candidate verdict and
   the owner request recorded.
2. Every embedder and reranker listed in §2–§3 measured, or a recorded reason after the fallback
   chain (chunk/context/pooling/quant/engine) was tried; the consolidated tables with the ceiling
   and the long-run picks + fallbacks.
3. The LLM wave-3 candidates measured or recorded enlist-only.
4. The roster lists the enlisted models (`ELIGIBLE`/`ENLISTED` states, no unmeasured adoption).
5. fmt/clippy/tests green; exit doc; record D0367; `## ACK` / `## RESULT`; commit + push `main`.

Executor: **development** session (sprint 3); persona per `AGENTS.md`.

## ACK

ACK 2027-01-02 (partial delivery) — ORD-216 (T220) accepted in part. Delivered this sitting: the
roster enlistment code change (roster 2027-01-02.1 — 38 models, 32 `enlisted`, `inkling-2-mini`
`candidate`), the engine check on this host (`EVAL-ENGINES-RESULTS.md`: Splash 1.9.3 refuses to
run on the M1 — Apple GPU family 9 / M3+ required; Strata LLM Terminal 0.1.101 installs and serves
Inkling-2-Mini headless (decode ≈ llama.cpp tg128), Qwen4-35B-A3B scans ready-to-start), EVAL-LANDSCAPE §8
update, record D0367, `tests/EVAL-COMPLETION-EXIT.md` (Table A with the open rows). Prior sittings:
Inkling-2-Mini measured (D0368-era docs, §7), UD-IQ1_S variant, wave-2 embedders + deep dive,
Qwen4-35B, rerankers.

## RESULT

1. Roster: `crates/codex-model-domain/data/roster.json` → `2027-01-02.1`, 38 models (5 kept + 1
   candidate + 32 enlisted). `codex models list` prints `enlisted` states; no adoption changed.
2. Engines (§8): **Splash 1.9.3** — headless CLI but hard refusal on this host (`apple_gpu_family_9_required`,
   M3 or later; this M1 is family 7) → cannot be measured here, recorded. **Strata 0.101** (signed
   install.sh): `scan` → Inkling-2-Mini IQ3_S "can start"; `launch --no-tui --yes --tune skip
   --context 4096` serves it (`/health` ok, family inkling2); a 128-token completion took 24.99 s
   → ≈5.1 t/s end-to-end, marginal decode ≈7.6 t/s — on par with llama.cpp llama-bench tg128
   **7.49 t/s** (pp512 69.04) on the same file; a 15-token request reads ≈1.5 t/s (~8 s fixed
   overhead); engine RSS 11.5–27.6 MB, VSZ 517 GB (mmap); `scan` → Qwen4-35B-A3B "ready to
   start" (not served yet).
3. OPEN (recorded, not done): the 8 unmeasured embedders, 8 unmeasured rerankers, LLM wave-3 and
   35B-class peers (all entered `enlisted`), Strata on Qwen4-35B-A3B + tuning/thinking/8K/gate,
   Inkling variants IQ2_S/Q2_K_XL/IQ2_XXS/MLX. See `tests/EVAL-COMPLETION-EXIT.md` Table B.
4. Gates: fmt ✓, clippy ✓, tests ✓ (see commit), docs build ✓. Commit on `main`; push pending
   (remote-write guard).
