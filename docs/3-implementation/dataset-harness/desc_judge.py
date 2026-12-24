#!/usr/bin/env python3
"""desc_judge.py — build the judge item list and summarise judge scores (2-R30 step 5 fluency).

Judge set: 6 docs (2 man, 2 help, 2 sub; mixed buckets) with all four texts present (floor >= 20
words, expanded, synth, compress) -> 24 outputs, rated 1-5 for readability/coherence by the same 2B
(rubric judge; self-judgement bias noted in the report). Fluency is otherwise measured with
heuristics in desc_score.py (mean sentence length, repeated 5-gram rate, duplicate sentences).

usage: desc_judge.py --runs DIR --score DESC-score.json [--out DIR/judge-items.json]
"""
import argparse, json, os, statistics, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import desc_lib as L

PICK = ["man-05", "man-14", "help-24", "help-29", "sub-43", "sub-47"]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--runs", required=True)
    ap.add_argument("--score", default=L.SURF + "DESC-score.json")
    ap.add_argument("--judge", default="")
    ap.add_argument("--out", required=True)
    args = ap.parse_args()
    extract = {r["id"]: r for r in json.load(open(L.SURF + "DESC-extractive.json"))["docs"]}
    items = []
    for i in PICK:
        e = extract[i]
        for method, text in (("floor", e["floor"]["text"]), ("expanded", e["expanded"]["text"])):
            items.append({"id": i, "method": method, "text": text})
    score = json.load(open(args.score))
    for row in score["docs"]:
        if row["id"] not in PICK:
            continue
        for m in ("synth", "compress"):
            if row.get(m) and row[m].get("text"):
                items.append({"id": row["id"], "method": m, "text": row[m]["text"]})
    with open(args.out, "w") as f:
        json.dump(items, f, ensure_ascii=False, indent=1)
    print("wrote", args.out, len(items), "items")
    from collections import Counter
    print(Counter(x["method"] for x in items))

    if args.judge and os.path.exists(args.judge):
        rows = [json.loads(l) for l in open(args.judge)]
        by = {}
        for r in rows:
            if r.get("score") is not None:
                by.setdefault(r["method"], []).append(r["score"])
        summ = {m: {"n": len(v), "mean": round(statistics.mean(v), 2), "median": statistics.median(v),
                    "scores": v} for m, v in by.items()}
        out = os.path.join(os.path.dirname(args.out), "judge-summary.json")
        json.dump({"judge_model": "Qwen3.5-2B-Q4_K_M (self, rubric 1-5 readability)", "prompt_id": "D2-judge",
                   "items": len(items), "by_method": summ,
                   "rows": [{"key": r["id"], "score": r.get("score"), "reason": r.get("reason", "")[:160]} for r in rows]},
                  open(out, "w"), ensure_ascii=False, indent=1)
        print("wrote", out)
        for m, s in summ.items():
            print(m, s["n"], s["mean"], s["median"], sorted(s["scores"]))


if __name__ == "__main__":
    main()
