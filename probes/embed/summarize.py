#!/usr/bin/env python3
"""Print a compact results table from data/emb/idx/*.json for the report."""
import glob, json, os, sys
HERE = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, HERE)
import corpus as C

IDX = os.path.join(C.EMB_DIR, "idx")


def row(label, m):
    r = m.get("results") or {}
    out = []
    for j in ("J1", "J2", "J3", "J4", "J5"):
        if j in r and r[j]:
            o = r[j]["overall"]
            out.append(f"{o['recall@5']:.3f}/{o['ndcg@10']:.3f}/{o['recall@1']:.3f}")
        else:
            out.append("  -  ")
    return f"| {label:22s} | " + " | ".join(out) + f" | {m.get('ms_per_unit')} | {m.get('n_entries')} |"


print("recall@5 / nDCG@10 / recall@1")
for tag in ("main", "slice"):
    print(f"\n== {tag}")
    for f in sorted(glob.glob(os.path.join(IDX, f"*__{tag}.json"))):
        m = json.load(open(f))
        print(row(m["model"], m))
        for j in ("J1", "J2", "J3", "J4", "J5"):
            if j in (m.get("results") or {}):
                bs = m["results"][j]["by_source"]
                print("      ", j, " ".join(f"{k}:{v['recall@5']:.2f}" for k, v in bs.items()))
