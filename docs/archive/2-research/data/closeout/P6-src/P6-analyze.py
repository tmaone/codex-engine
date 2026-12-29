#!/usr/bin/env python3
"""P6 analysis — paired base vs adapted eval comparison at n = 200.

  * exact-match counts, per-field accuracies (all rows and non-null gold rows)
  * exact McNemar test on the discordant pairs
  * paired bootstrap (10k resamples, rows) CI for the adapted-base difference and for
    each rate (percentile method)
  * per-template breakdown and the "observable" subset (templates whose prompt text
    contains every gold slot: everything except T7/T8, whose gold `pattern` is not in the text)

Usage: P6-analyze.py --base eval-base-nothink.json --adapted eval-adapted-nothink.json --out P6-analysis.json
"""
import argparse
import json
import math
import random

FIELDS = ["intent", "source", "destination", "pattern", "mode", "ckey", "cvalue", "limit"]
UNOBSERVABLE = {"T8"}  # T8 text contains no {pattern}; its gold pattern is drawn independently


def mcnemar_exact(b, c):
    n = b + c
    if n == 0:
        return 1.0
    k = min(b, c)
    tail = sum(math.comb(n, i) for i in range(0, k + 1)) / (2 ** n)
    return min(1.0, 2 * tail)


def boot_ci(hits_a, hits_b, B=10000, seed=1234):
    rng = random.Random(seed)
    n = len(hits_a)
    idx = list(range(n))
    da, db, dd = [], [], []
    for _ in range(B):
        s = [idx[rng.randrange(n)] for _ in range(n)]
        a = sum(hits_a[i] for i in s) / n
        b = sum(hits_b[i] for i in s) / n
        da.append(a)
        db.append(b)
        dd.append(a - b)
    def ci(v):
        v = sorted(v)
        return [round(v[int(0.025 * B)], 4), round(v[int(0.975 * B) - 1], 4)]
    return {"adapted": ci(da), "base": ci(db), "delta": ci(dd)}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--base", required=True)
    ap.add_argument("--adapted", required=True)
    ap.add_argument("--out", required=True)
    a = ap.parse_args()
    B_ = json.load(open(a.base))
    A_ = json.load(open(a.adapted))
    rb, ra = B_["rows"], A_["rows"]
    assert len(rb) == len(ra) == B_["n"] == A_["n"]
    n = len(rb)
    assert [r["id"] for r in rb] == [r["id"] for r in ra]
    hb = [1 if r["exact"] else 0 for r in rb]
    ha = [1 if r["exact"] else 0 for r in ra]
    b_only = sum(1 for x, y in zip(hb, ha) if x == 1 and y == 0)
    a_only = sum(1 for x, y in zip(hb, ha) if x == 0 and y == 1)
    both = sum(1 for x, y in zip(hb, ha) if x == 1 and y == 1)
    neither = sum(1 for x, y in zip(hb, ha) if x == 0 and y == 0)

    def acc(rows, f, nonnull=False):
        sub = [r for r in rows if (r["gold"][f] is not None or not nonnull)]
        return round(sum(1 for r in sub if r["fields"][f]) / len(sub), 4) if sub else None

    per_field = {}
    for f in FIELDS:
        per_field[f] = {
            "base_all": acc(rb, f), "adapted_all": acc(ra, f),
            "delta_all": round(acc(ra, f) - acc(rb, f), 4),
            "n_nonnull": sum(1 for r in rb if r["gold"][f] is not None),
            "base_nonnull": acc(rb, f, True), "adapted_nonnull": acc(ra, f, True),
            "delta_nonnull": round((acc(ra, f, True) or 0) - (acc(rb, f, True) or 0), 4),
        }

    templates = {}
    for t in sorted({r["template"] for r in rb}):
        sb = [r for r in rb if r["template"] == t]
        sa = [r for r in ra if r["template"] == t]
        templates[t] = {"n": len(sb), "base_exact": sum(r["exact"] for r in sb),
                        "adapted_exact": sum(r["exact"] for r in sa)}

    obs_b = [1 if r["exact"] else 0 for r in rb if r["template"] not in UNOBSERVABLE]
    obs_a = [1 if r["exact"] else 0 for r in ra if r["template"] not in UNOBSERVABLE]

    out = {
        "n": n, "base": a.base, "adapted": a.adapted,
        "exact": {"base": sum(hb), "adapted": sum(ha),
                  "base_rate": round(sum(hb) / n, 4), "adapted_rate": round(sum(ha) / n, 4),
                  "delta_pp": round(100 * (sum(ha) - sum(hb)) / n, 1)},
        "valid": {"base": B_["valid"], "adapted": A_["valid"]},
        "paired": {"both": both, "base_only": b_only, "adapted_only": a_only, "neither": neither,
                   "mcnemar_exact_p": round(mcnemar_exact(b_only, a_only), 5)},
        "bootstrap_ci95": boot_ci(ha, hb),
        "field_accuracy": per_field,
        "per_template": templates,
        "observable_subset": {"templates_excluded": sorted(UNOBSERVABLE),
                              "n": len(obs_a), "base_exact": sum(obs_b), "adapted_exact": sum(obs_a),
                              "base_rate": round(sum(obs_b) / len(obs_b), 4),
                              "adapted_rate": round(sum(obs_a) / len(obs_a), 4)},
    }
    json.dump(out, open(a.out, "w"), indent=1)
    print(json.dumps(out, indent=1))


if __name__ == "__main__":
    main()
