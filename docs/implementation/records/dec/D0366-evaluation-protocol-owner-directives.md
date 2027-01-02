---
id: "D366"
type: "dec"
title: "Evaluation protocol — the owner's directives: an error is a troubleshooting problem, not a verdict; HF token always; latest llama.cpp with all features; sequential measurements; every deep dive lands in the results"
status: "agreed"
defined_in: "§25.8 evaluation; §30.5 runtime; §30.16 tuner; M3.5-DoR; 2-R103; EVAL-LANDSCAPE-2027"
reason: "owner directives to the development sprint (2027-01-01): failed embedder/reranker/LLM runs were being written off (HTTP 400 from a 512-token training context at 1024-char chunks; a 404 treated as absence; an unbuilt llama.cpp) while the models were runnable — the missed candidates and the fixes are recorded in EVAL-LANDSCAPE-2027 §6"
refs: ["D326", "D359", "D361", "D363", "25.8", "30.16"]
---

**Owner's directives (2027-01-01), adopted as the standing evaluation protocol.** They were given to
the development sprint during T215/T216/T218 and are binding for every evaluation order that
follows (T217, T219, T220):

1. **An error is not a verdict.** A run that fails is a troubleshooting problem to resolve before
   the candidate is called a failure: the context/token budget (a 512-token training context at
   1024-char chunks → HTTP 400 → rerun with `--chunk-chars 384`), the pooling mode
   (`--pooling last|mean|cls`), the query instruction prefix, the quantisation, the engine build,
   the knobs. Record which fallback was tried, and the numbers when it works.
2. **A 404 is rarely absence.** The Hugging Face token (`HF_TOKEN`, in the owner's env file) is
   sent on every HF call — model API lookups and downloads. The HF cache home is stale; weights go
   under the models root (`/Volumes/ext/models`). A name that resolves 404 with the token may just
   be the wrong repo name — check the family (`EVAL-LANDSCAPE-2027` §6: `Harrier-OSS-v1-27B`,
   `gte-Qwen3-8B`, `KaLM-embedding-gemma3-12B` 404; the family repos exist and were measured).
3. **The engine is the latest, fully featured.** Use the newest llama.cpp release build from source
   with all features enabled (Metal, Accelerate, BLAS, native, CPU repack, dynamic backends,
   OpenSSL, server, tools) and rebuild when a recent PR is the bottleneck — don't let a stale
   Homebrew build bound what can be measured. **Engine reference (owner update, 2027-01-02):**
   Homebrew `llama.cpp` built from git master HEAD — 1.3.0-dev build 13900, commit 02d8662d5 —
   at `/opt/homebrew/bin/llama-server` (Metal + BLAS/Accelerate backends; llguidance integrated for
   grammar / JSON-schema constrained decoding). The older `~/.hermes/tools/llama.cpp-v1.3.0`
   build (1.3.0-dev build 1, f1abd29) is gone after the Hermes update; eval defaults point at
   `/opt/homebrew/bin` (`LLAMA_SERVER` / `LLAMA_CPP_BIN` still override). Grammar / JSON-schema
   caps (`eval/caps/probe_caps.py`) are re-probed with the new engine.
4. **Sequential measurements.** One GPU-using run at a time (GPU leases are exclusive); the
   evaluations wait rather than compete.
5. **Time is not the constraint; the evaluation is.** Exceptions to an order's scope are allowed
   when an identified measurement needs them (owner: "I comment and allow exceptions as needed,
   suggested, or identified").
6. **Everything comes back to the research record.** Every deep dive, search, measurement, fix and
   try-out lands in the results doc the order names, and in the research thread (2-R103 + the
   results docs), so the adopting research thread sees it.
7. **Model evaluation is never skipped.** Chunk/token/knob tuning misses have already cost
   candidates and performance (the four failed embedders of wave 1, the 512-context 400s, the
   Qwen4 "missing shard" which was an n-gram table by naming convention); the rule is: retry,
   tune, measure, record.
8. **Owner-requested candidates are recorded as such** — e.g. Inkling-2-Mini (T220).
9. **The engine is part of the evaluation.** A model is measured with its engine (llama.cpp full
   build, Strata LLM, Splash) and its **thinking mode** (on/off, budgets); engine alternatives
   named by the owner are tried when the model is runnable and the engine offers a headless CLI or
   server, and adopted on measured profiles (owner request 2027-01-01, T220).
10. **Variants count as candidates.** A smaller/faster quantisation or lab variant of a candidate
   model is measured when it could change the adopt verdict (owner request: Inkling variants).

## What the protocol already recovered (evidence)

- `EVAL-LANDSCAPE-2027` §6: Qwen4-35B unblocked (the "missing second shard" was the n-gram table
  under a naming convention; the link was created and the model loads); llama.cpp v1.3.0
  full-feature build; the HF token wired into every call; the 404 family check.
- T218 continuation: the wave-2 embedder retries (e5-large, nomic-v2-moe, KaLM-mini, voyage-4-nano,
  mxbai-large-v1, Granite 97M r2, Arctic L v2.0, gte-Qwen2-1.5B, Qwen3-Embedding 4B) with the
  right chunk/context/pooling; Inkling-2-Mini found runnable (ISTA-DASLab GSQ-RCO single-file
  GGUF, Apache-2.0, IQ3_S 11.43 GB, 99.2 % of base on the card's benchmarks) and its measurement
  queued in T220.
