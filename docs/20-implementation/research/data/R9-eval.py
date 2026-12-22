#!/usr/bin/env python3
"""R9 eval — base vs LoRA-adapted Qwen3.5-0.8B-4bit on the 30 held-out rows.

    python R9-eval.py --model mlx-community/Qwen3.5-0.8B-4bit \
        --adapter adapters --eval data/eval.json --out eval-adapted.json

Scoring: the generated text is cut at the last </think> (Qwen3.5 emits an empty
think block by template), then the first {...} JSON object is parsed.
  valid   = a JSON object parsed
  exact   = parsed dict equals the gold dict on all five fields
Greedy decoding (temp 0.0), max_tokens 96.
"""
import argparse
import json
import re
import time
from pathlib import Path

from mlx_lm import load
from mlx_lm.generate import generate
from mlx_lm.sample_utils import make_sampler

FIELDS = ["intent", "target", "key", "scope", "value"]


def answer_of(text: str) -> str:
    if "</think>" in text:
        text = text.rsplit("</think>", 1)[1]
    return text.strip()


def parse_obj(text: str):
    m = re.search(r"\{.*\}", text, re.S)
    if not m:
        return None
    try:
        obj = json.loads(m.group(0))
    except Exception:
        return None
    return obj if isinstance(obj, dict) else None


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--model", default="mlx-community/Qwen3.5-0.8B-4bit")
    ap.add_argument("--adapter", default=None)
    ap.add_argument("--eval", default="data/eval.json")
    ap.add_argument("--out", required=True)
    ap.add_argument("--max-tokens", type=int, default=400)
    ap.add_argument("--thinking", default="default", choices=["default", "false"])
    a = ap.parse_args()

    model, tok = load(a.model, adapter_path=a.adapter) if a.adapter else load(a.model)
    rows = [json.loads(l) for l in open(a.eval, encoding="utf-8")]
    system = json.loads(open("data/train.jsonl", encoding="utf-8").readline())["messages"][0]["content"]

    out_rows, t0 = [], time.time()
    for r in rows:
        msgs = [{"role": "system", "content": system}, {"role": "user", "content": r["prompt"]}]
        kwargs = {}
        if a.thinking == "false":
            kwargs = {"enable_thinking": False}
        toks = tok.apply_chat_template(msgs, add_generation_prompt=True, tokenize=True, **kwargs)
        t1 = time.time()
        text = generate(model, tok, prompt=toks, max_tokens=a.max_tokens,
                        sampler=make_sampler(temp=0.0))
        dt = time.time() - t1
        ans = answer_of(text)
        obj = parse_obj(ans)
        gold = r["gold"]
        field_hits = {f: bool(obj is not None and obj.get(f) == gold[f]) for f in FIELDS}
        out_rows.append({
            "prompt": r["prompt"], "gold": gold, "raw": text, "answer": ans,
            "parsed": obj, "valid": obj is not None, "exact": obj == gold,
            "fields": field_hits, "secs": round(dt, 2),
        })
    n = len(out_rows)
    summary = {
        "model": a.model, "adapter": a.adapter, "n": n,
        "exact": sum(r["exact"] for r in out_rows),
        "valid": sum(r["valid"] for r in out_rows),
        "exact_all_fields": sum(all(r["fields"].values()) for r in out_rows),
        "field_accuracy": {f: round(sum(r["fields"][f] for r in out_rows) / n, 3) for f in FIELDS},
        "median_secs": sorted(r["secs"] for r in out_rows)[n // 2],
        "elapsed_s": round(time.time() - t0, 1),
        "rows": out_rows,
    }
    Path(a.out).write_text(json.dumps(summary, indent=1))
    print(json.dumps({k: v for k, v in summary.items() if k != "rows"}, indent=1))


if __name__ == "__main__":
    main()
