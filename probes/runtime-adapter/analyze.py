#!/usr/bin/env python3
"""Step R: failure taxonomy on the 71 holdout cases — baseline vs adapter (same scorer, same
request files).  Reads the scored records written by eval.py (`RTADAPT-results.jsonl`) and the
2-R35 baseline (`RUNTIME-results.jsonl`), emits `RTADAPT-taxonomy.json`.

  python3 probes/runtime-adapter/analyze.py <baseline_tag> <adapt_tag> [cfg]
"""
import json
import os
import sys

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
OUT = os.path.join(REPO, "docs", "2-research", "data", "program-surface")


def load(path, tag, cfg):
    recs = {}
    for line in open(path):
        r = json.loads(line)
        if tag in (None, r.get("tag")) and (cfg is None or r.get("cfg", "grammar_n0") == cfg):
            recs.setdefault(r["case_id"], r)
    return recs


def main():
    base_tag = sys.argv[1] if len(sys.argv) > 1 else None
    adapt_tag = sys.argv[2]
    cfg = sys.argv[3] if len(sys.argv) > 3 else "grammar_n0"
    base = load(os.path.join(OUT, "RUNTIME-results.jsonl"), None, cfg) if base_tag == "original" else \
        load(os.path.join(OUT, "RTADAPT-results.jsonl"), base_tag, cfg)
    adapt = load(os.path.join(OUT, "RTADAPT-results.jsonl"), adapt_tag, cfg)
    cases = sorted(set(base) | set(adapt))
    fixed, broke, still_miss, still_hit = [], [], [], []
    for c in cases:
        b, a = base.get(c), adapt.get(c)
        if b is None or a is None:
            continue
        bo, ao = bool(b["e2e_correct"]), bool(a["e2e_correct"])
        row = {"case": c, "cat": a["cat"], "gold": a["gold_status"],
               "base_pred": b["pred"], "adapt_pred": a["pred"], "base_ok": bo, "adapt_ok": ao}
        (still_hit if bo and ao else fixed if ao else broke if bo else still_miss).append(row)
    tax = {"base_tag": base_tag, "adapt_tag": adapt_tag, "cfg": cfg, "n": len(fixed) + len(broke) + len(still_miss) + len(still_hit),
           "fixed": len(fixed), "broke": len(broke), "still_miss": len(still_miss), "still_hit": len(still_hit),
           "fixed_cases": fixed, "broke_cases": broke, "still_miss_cases": still_miss}
    # aggregate by category
    by_cat = {}
    for c in cases:
        b, a = base.get(c), adapt.get(c)
        if b is None or a is None:
            continue
        d = by_cat.setdefault(a["cat"], {"n": 0, "base_ok": 0, "adapt_ok": 0})
        d["n"] += 1
        d["base_ok"] += int(bool(b["e2e_correct"]))
        d["adapt_ok"] += int(bool(a["e2e_correct"]))
    tax["by_cat"] = by_cat
    json.dump(tax, open(os.path.join(OUT, f"RTADAPT-taxonomy-{adapt_tag}-vs-{base_tag}.json"), "w"), indent=1, ensure_ascii=False)
    print(json.dumps({k: tax[k] for k in ("n", "fixed", "broke", "still_miss", "still_hit", "by_cat")}, indent=1))
    print("FIXED:", [(r["case"], r["cat"]) for r in fixed])
    print("BROKE:", [(r["case"], r["cat"]) for r in broke])


if __name__ == "__main__":
    main()
