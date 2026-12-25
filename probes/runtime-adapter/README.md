# probes/runtime-adapter — 2B runtime LoRA (step R / 2-R38)

Trains and evaluates a LoRA adapter for the runtime task of `probes/runtime`: host + session line +
retrieved candidate cards + intent → `{"program","operation","args"}` or
`{"error":"unavailable","reason"}`, against the 2-R35 grammar baseline on the 71-case holdout.
Verdict: **NO-GO** (see the report).

Report: `docs/2-research/2-R38-runtime-adapter.md`.

## Files

| File | Role |
|---|---|
| `gen_data.py` | deterministic graph-driven data generator → `data/adapt-rt/{train,valid}.jsonl` (+ `*_meta.jsonl`, `gen_stats.json`). Classes: option, value, simple, hostsplit, hostsplit_value, permission, refuse, history (2-turn). Candidates from the real bge-small retriever (k=5, m=5 shown labels) with the gold label stripped from every distractor; fitted per row to the token budget (≤800 tokens, answer included) with the engine tokenizer. |
| `convert.py` | MLX checkpoint → PEFT (`ADAPT-src/ADAPT-mlx-to-peft.py`) → GGUF f16/q8_0 (`llama.cpp/convert_lora_to_gguf.py --base base-config`) + sha256/size JSON. |
| `eval.py` | `valid` (generated validation subset, same short prompt), `holdout` (replays the *exact* 2-R35 request files `data/runtime/req_<cfg>.jsonl`, scores with `runtime_eval.score_one` / `agg`), `latency` (2-R37 `turnbench` replicas, cold vs state1, base vs adapter), `summarize`. |
| `analyze.py` | per-case fixed/broke/still-miss taxonomy between two scored runs on the 71 cases → `RTADAPT-taxonomy-*.json`. |
| `width_ablation.py` | re-renders the same 71 holdout cases at training width (k=5, m=5 labels/card, syn 60, ldesc 45, no description) and runs base vs adapter → `RTADAPT-width-ablation.json`. |
| `width_ablation_restricted.py` | rescoring view of that run on the 57 cases whose gold `(program, operation)` is still admitted by the narrowed candidates → `RTADAPT-width-ablation-restricted.json`. |

Engine side (`probes/engine-matrix`): `EM_LORA=<gguf>` + `EM_LORA_SCALE=1.0` load a LoRA adapter
with `llama-cpp-2 0.1.161` (`lora_adapter_init` + `lora_adapter_set`) on the `runtime` and
`turnbench` paths, so adapter runs use the same prompts, schemas, timers and state-reuse code as
the baseline. `crate::runtime::{lora_from_env,lora_scale_from_env}` in `runtime.rs`.

## Reproduce (what was actually run)

```sh
# data (1000 train / 200 valid, ≤800 tokens per row)
python3 probes/runtime-adapter/gen_data.py --n-train 1000 --n-valid 200 --max-tokens 800
# train (MLX, bf16 base, 816-token cap, r 8 / scale 2.0 / 16 layers, lr 1e-4, adamw,
# mask_prompt, grad_checkpoint). The 360-iter config (data/adapt-rt/lora-rt.yaml) died on a Metal
# OOM after 40 steps; the run was resumed in 240-step chunks from that checkpoint
# (data/adapt-rt/lora-rt2.yaml, seed 20261239, 240 iters), checkpoints in data/adapt-rt/ck2.
/Users/mds/.hermes/cache/scratch/adapt-E/.venv/bin/mlx_lm.lora -c data/adapt-rt/lora-rt.yaml
/Users/mds/.hermes/cache/scratch/adapt-E/.venv/bin/mlx_lm.lora -c data/adapt-rt/lora-rt2.yaml
# convert the checkpoints (s120 … s280 = total optimizer steps 120 … 280)
python3 probes/runtime-adapter/convert.py data/adapt-rt/ck2/0000160_adapters.safetensors data/adapt-rt/rt-lora-0000160
# checkpoint selection by task eval on the 84-row validation subset (10–12 rows / class)
python3 probes/runtime-adapter/eval.py valid --tag s200 --lora data/adapt-rt/rt-lora-0000160-f16.gguf --limit 96 --save
# holdout (2-R35 request files, same scorer); base rescore first if needed
python3 probes/runtime-adapter/eval.py holdout --cfg grammar_n0 --tag base --rescore
python3 probes/runtime-adapter/eval.py holdout --cfg grammar_n0 --tag adapt --lora data/adapt-rt/rt-lora-0000160-f16.gguf
python3 probes/runtime-adapter/eval.py holdout --cfg json_n0 --tag adapt_json --lora data/adapt-rt/rt-lora-0000160-f16.gguf
python3 probes/runtime-adapter/eval.py latency --tag adapt --lora data/adapt-rt/rt-lora-0000160-f16.gguf
python3 probes/runtime-adapter/analyze.py base adapt grammar_n0
python3 probes/runtime-adapter/eval.py summarize
python3 probes/runtime-adapter/width_ablation.py
python3 probes/runtime-adapter/width_ablation_restricted.py
```

Everything under `data/` is git-ignored (adapters, checkpoints, training data, runs); the
adapter sha256, sizes and base identity are recorded in
`docs/2-research/data/program-surface/RTADAPT-adapter.json`, and copies live in `data/adapters/`
(`qwen35-2b-runtime-r8-s200-{f16,q8_0}.gguf`, `qwen35-2b-runtime-r8-s200.safetensors`).
