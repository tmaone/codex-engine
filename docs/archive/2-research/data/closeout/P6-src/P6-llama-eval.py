#!/usr/bin/env python3
"""P6 — base Qwen3.5-0.8B (GGUF, llama.cpp) on the frozen P2 200-prompt set, grammar on vs off.

Same prompt the MLX eval uses (training system prompt + user prompt, no-think template
identical to the one P2 verified against llama.cpp's own template rendering), greedy,
one request at a time, cache_prompt disabled.

  grammar on  : P6-flat.gbnf (the 8-field schema above, fixed field order)
  grammar off : no grammar, n_predict 256, stop at the model's EOS

Scores with the P6 metric: valid = the first {...} parses; exact = parsed == gold (8 fields).
Usage: P6-llama-eval.py --port 8090 --out P6-gguf-base-grammar.json [--grammar P6-flat.gbnf]
"""
import argparse
import json
import os
import re
import time
import urllib.request

FIELDS = ["intent", "source", "destination", "pattern", "mode", "ckey", "cvalue", "limit"]
TEMPLATE = ("<|im_start|>system\n{system}<|im_end|>\n<|im_start|>user\n{user}<|im_end|>\n"
            "<|im_start|>assistant\n<think>\n\n</think>\n\n")


def parse_obj(text):
    m = re.search(r"\{.*\}", text, re.S)
    if not m:
        return None
    try:
        obj = json.loads(m.group(0))
    except Exception:
        return None
    return obj if isinstance(obj, dict) else None


def post(port, body, timeout=240):
    req = urllib.request.Request(f"http://127.0.0.1:{port}/completion",
                                data=json.dumps(body).encode(),
                                headers={"Content-Type": "application/json"})
    t0 = time.time()
    with urllib.request.urlopen(req, timeout=timeout) as r:
        return json.loads(r.read()), (time.time() - t0) * 1000


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--port", type=int, default=8090)
    ap.add_argument("--dataset", required=True)
    ap.add_argument("--train", required=True)
    ap.add_argument("--grammar", default=None)
    ap.add_argument("--n-predict", type=int, default=256)
    ap.add_argument("--out", required=True)
    ap.add_argument("--tag", default="")
    a = ap.parse_args()

    rows = [json.loads(l) for l in open(a.dataset, encoding="utf-8")]
    system = json.loads(open(a.train, encoding="utf-8").readline())["messages"][0]["content"]
    grammar = open(a.grammar).read() if a.grammar else None

    out_rows, t0 = [], time.time()
    for i, r in enumerate(rows):
        prompt = TEMPLATE.format(system=system, user=r["prompt"])
        body = {"prompt": prompt, "n_predict": a.n_predict, "temperature": 0.0, "seed": 42,
                "top_k": 1, "cache_prompt": False}
        if grammar:
            body["grammar"] = grammar
        resp, ms = post(a.port, body)
        text = resp.get("content", "")
        obj = parse_obj(text)
        gold = r["gold"]
        hits = {f: bool(obj is not None and obj.get(f) == gold[f]) for f in FIELDS}
        out_rows.append({"id": r["id"], "template": r["template"], "prompt": r["prompt"],
                         "gold": gold, "raw": text, "parsed": obj, "valid": obj is not None,
                         "exact": obj == gold, "fields": hits,
                         "latency_ms": round(ms, 1), "loadavg": os.getloadavg(),
                         "stop_type": resp.get("stop_type"),
                         "tokens_predicted": resp.get("tokens_predicted")})
        if (i + 1) % 25 == 0:
            print(f"  {i+1}/{len(rows)} elapsed {time.time()-t0:.0f}s", flush=True)

    n = len(out_rows)
    field_acc = {f: round(sum(r["fields"][f] for r in out_rows) / n, 4) for f in FIELDS}
    field_nonnull = {}
    for f in FIELDS:
        sub = [r for r in out_rows if r["gold"][f] is not None]
        field_nonnull[f] = {"n": len(sub),
                            "acc": round(sum(r["fields"][f] for r in sub) / len(sub), 4) if sub else None}
    summary = {"tag": a.tag, "n": n, "grammar": bool(grammar), "n_predict": a.n_predict,
               "exact": sum(r["exact"] for r in out_rows),
               "valid": sum(r["valid"] for r in out_rows),
               "field_accuracy": field_acc, "field_accuracy_nonnull": field_nonnull,
               "median_latency_ms": sorted(r["latency_ms"] for r in out_rows)[n // 2],
               "loadavg_start_end": [out_rows[0]["loadavg"], out_rows[-1]["loadavg"]],
               "elapsed_s": round(time.time() - t0, 1), "rows": out_rows}
    open(a.out, "w").write(json.dumps(summary, indent=1))
    print(json.dumps({k: v for k, v in summary.items() if k != "rows"}, indent=1))


if __name__ == "__main__":
    main()
