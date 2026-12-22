#!/usr/bin/env python3
"""P6 eval — base vs LoRA-adapted Qwen3.5-0.8B-4bit on the frozen P2 200-prompt set (MLX).

Same protocol as R9-eval.py (same prompt as training, greedy temp 0, answer cut at the
last </think>, first {...} JSON object parsed) with the P2 8-slot gold:
  valid  = a JSON object parsed
  exact  = parsed dict equals gold dict on all 8 fields (intent, source, destination,
           pattern, mode, ckey, cvalue, limit)
  field  = per-field equality; both over all rows and over rows whose gold is non-null

    python P6-eval.py --adapter ../adapters --eval data/eval.json --out eval-adapted-nothink.json
"""
import argparse
import json
import re
import time
from pathlib import Path

from mlx_lm import load
from mlx_lm.generate import generate
from mlx_lm.sample_utils import make_sampler

FIELDS = ["intent", "source", "destination", "pattern", "mode", "ckey", "cvalue", "limit"]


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


def system_prompt(train_path: str) -> str:
    return json.loads(open(train_path, encoding="utf-8").readline())["messages"][0]["content"]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--model", default="mlx-community/Qwen3.5-0.8B-4bit")
    ap.add_argument("--adapter", default=None)
    ap.add_argument("--eval", required=True)
    ap.add_argument("--train", default="data/train.jsonl")
    ap.add_argument("--out", required=True)
    ap.add_argument("--max-tokens", type=int, default=256)
    ap.add_argument("--thinking", default="false", choices=["default", "false"])
    ap.add_argument("--limit", type=int, default=0, help="score only the first N rows (peek)")
    a = ap.parse_args()

    model, tok = load(a.model, adapter_path=a.adapter) if a.adapter else load(a.model)
    rows = [json.loads(l) for l in open(a.eval, encoding="utf-8")]
    if a.limit:
        rows = rows[: a.limit]
    system = system_prompt(a.train)

    out_rows, t0 = [], time.time()
    for i, r in enumerate(rows):
        msgs = [{"role": "system", "content": system}, {"role": "user", "content": r["prompt"]}]
        kwargs = {"enable_thinking": False} if a.thinking == "false" else {}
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
            "id": r["id"], "template": r["template"], "prompt": r["prompt"], "gold": gold,
            "raw": text, "answer": ans, "parsed": obj, "valid": obj is not None,
            "exact": obj == gold, "fields": field_hits, "secs": round(dt, 2),
        })
        if (i + 1) % 25 == 0:
            print(f"  {i+1}/{len(rows)} elapsed {time.time()-t0:.0f}s", flush=True)

    n = len(out_rows)
    fields = {f: round(sum(r["fields"][f] for r in out_rows) / n, 4) for f in FIELDS}
    fields_nonnull = {}
    for f in FIELDS:
        sub = [r for r in out_rows if r["gold"][f] is not None]
        fields_nonnull[f] = {"n": len(sub),
                             "acc": round(sum(r["fields"][f] for r in sub) / len(sub), 4) if sub else None}
    summary = {
        "model": a.model, "adapter": a.adapter, "thinking": a.thinking, "n": n,
        "exact": sum(r["exact"] for r in out_rows),
        "valid": sum(r["valid"] for r in out_rows),
        "field_accuracy": fields,
        "field_accuracy_nonnull": fields_nonnull,
        "median_secs": sorted(r["secs"] for r in out_rows)[n // 2],
        "elapsed_s": round(time.time() - t0, 1),
        "rows": out_rows,
    }
    Path(a.out).write_text(json.dumps(summary, indent=1))
    print(json.dumps({k: v for k, v in summary.items() if k != "rows"}, indent=1))


if __name__ == "__main__":
    main()
