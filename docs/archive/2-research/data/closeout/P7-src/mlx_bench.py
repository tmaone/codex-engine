#!/usr/bin/env python3
"""P7: MLX (mlx-lm 0.32.2 / mlx 0.33.0) on mlx-community/Qwen3.5-0.8B-4bit.
Direct stream_generate, raw prompt (no chat template), greedy, n=200.
Reports load s, ttft, ms/token, prompt/gen token counts, peak RSS, MLX peak/active memory."""
import json, os, resource, sys, time

import mlx.core as mx
from mlx_lm import load, stream_generate
from mlx_lm.sample_utils import make_sampler

SCRATCH = "/Users/mds/.hermes/cache/scratch/closeout-P7"
MPATH = "/Users/mds/.hermes/cache/huggingface/hub/models--mlx-community--Qwen3.5-0.8B-4bit/snapshots/da28692b5f139cb0ec58a356b437486b7dac7462"
PROMPT = "Reply with a JSON object."
N = 200
OUT = SCRATCH + "/mlx-results.jsonl"


def loadavg():
    return [round(x, 2) for x in os.getloadavg()]


def devinfo():
    d = {}
    try:
        d["mlx_metal_is_available"] = bool(mx.metal.is_available())
        info = mx.metal.device_info()
        for k, v in dict(info).items():
            if isinstance(v, (int, float, str, bool)):
                d["dev_" + str(k)] = v
    except Exception as e:
        d["devinfo_err"] = repr(e)
    try:
        d["mx_device"] = str(mx.default_device())
    except Exception as e:
        d["mx_device_err"] = repr(e)
    return d


def run(mpath, chat_template=None, reps=1, label="raw"):
    t0 = time.perf_counter()
    model, tok = load(mpath)
    load_s = time.perf_counter() - t0
    mlx_peak_after_load = mx.get_peak_memory() / 1e9
    prompt = PROMPT
    if chat_template == "nothink":
        prompt = tok.apply_chat_template([{"role": "user", "content": PROMPT}], add_generation_prompt=True, enable_thinking=False)
    elif chat_template == "default":
        prompt = tok.apply_chat_template([{"role": "user", "content": PROMPT}], add_generation_prompt=True)
    sampler = make_sampler(temp=0.0)
    rec = {"path": "mlx-lm-stream_generate", "label": label, "model": mpath, "load_s": round(load_s, 3),
           "loadavg_before": loadavg(), "mlx_peak_after_load_gb": round(mlx_peak_after_load, 3),
           "prompt_repr": prompt[:200]}
    rec.update(devinfo())
    for rep in range(1, reps + 1):
        n = 0
        t0 = time.perf_counter()
        ttft = None
        last = None
        text = ""
        for r in stream_generate(model, tok, prompt, max_tokens=N, sampler=sampler):
            if ttft is None:
                ttft = time.perf_counter() - t0
            n = r.generation_tokens
            text += r.text
            last = r
        total = time.perf_counter() - t0
        rec2 = dict(rec)
        rec2.update({
            "rep": rep, "ttft_ms": round(ttft * 1000, 2), "total_s": round(total, 3),
            "prompt_tokens": last.prompt_tokens, "gen_tokens": last.generation_tokens,
            "ms_per_tok": round((total - ttft) * 1000 / max(1, last.generation_tokens - 1), 3),
            "tps_reported": round(last.generation_tps, 2), "prompt_tps_reported": round(last.prompt_tps, 2),
            "max_rss_b": resource.getrusage(resource.RUSAGE_SELF).ru_maxrss,
            "mlx_peak_gb": round(mx.get_peak_memory() / 1e9, 3),
            "mlx_active_gb_end": round(mx.get_active_memory() / 1e9, 3),
            "finish_reason": last.finish_reason, "text_head": text[:120],
        })
        with open(OUT, "a") as f:
            f.write(json.dumps(rec2) + "\n")


if __name__ == "__main__":
    reps = int(sys.argv[1]) if len(sys.argv) > 1 else 1
    ct = sys.argv[2] if len(sys.argv) > 2 else "raw"
    run(MPATH, None if ct == "raw" else ct, reps, label=ct)
