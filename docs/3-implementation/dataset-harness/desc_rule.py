#!/usr/bin/env python3
"""desc_rule.py — test the description length rule (protocol 23 §7 Q1) against the measured data.

Candidate rules for target_words:
  R1 constant 400 (band floor)
  R2 band by bucket: thin 400 / normal 600 / long 1000
  R3 current: clamp(round100(400 + 600*c), 400, 1000), c = 0.6*min(1,window/12000) + 0.4*min(1,options/40)
  R4 available material: clamp(round100(available_words), 400, 1000)
  R5 R3 bounded by what the document holds: min(R3, available_words) floored at 400

For each rule: target distribution, how many docs hold enough eligible material to reach it
(available_words >= target), how many the deterministic expanded extractor reaches, and the median
words it actually produces. Also rank correlations: available_words vs doc chars / option count /
2B synth word count.

usage: desc_rule.py --score DESC-score.json -> DESC-length-rule.json
"""
import argparse, json, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import desc_lib as L


def rank(v):
    order = sorted(range(len(v)), key=lambda i: v[i])
    r = [0.0] * len(v)
    i = 0
    while i < len(order):
        j = i
        while j + 1 < len(order) and v[order[j + 1]] == v[order[i]]:
            j += 1
        avg = (i + j) / 2.0 + 1
        for k in range(i, j + 1):
            r[order[k]] = avg
        i = j + 1
    return r


def spearman(a, b):
    ra, rb = rank(a), rank(b)
    n = len(a)
    ma, mb = sum(ra) / n, sum(rb) / n
    num = sum((x - ma) * (y - mb) for x, y in zip(ra, rb))
    da = sum((x - ma) ** 2 for x in ra) ** 0.5
    db = sum((y - mb) ** 2 for y in rb) ** 0.5
    return round(num / (da * db), 3) if da and db else None


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--score", default=L.SURF + "DESC-score.json")
    ap.add_argument("--out", default=L.SURF + "DESC-length-rule.json")
    args = ap.parse_args()
    sc = json.load(open(args.score))
    rows = sc["docs"]
    for r in rows:
        r["_avail"] = r["available_words"]
    rules = {
        "R1_constant_400": lambda r: 400,
        "R2_bucket_band": lambda r: {"thin": 400, "normal": 600, "long": 1000}[r["bucket"]],
        "R3_size_options": lambda r: r["target_words"],
        "R4_available_material": lambda r: int(min(1000, max(400, round(r["_avail"] / 100.0) * 100))),
        "R5_R3_bounded_by_available": lambda r: int(min(r["target_words"], max(400, round(r["_avail"] / 100.0) * 100))),
    }
    out = {"_note": "Length-rule test for the description field (2-R30, protocol 23 §7 Q1). "
                    "available_words = words in all eligible extractive material of the document; "
                    "exp_words = words the deterministic expanded extractor produced; synth_words = 2B "
                    "400-1000 prompt word count.", "rules": {}}
    for name, fn in rules.items():
        tg = [fn(r) for r in rows]
        ok_avail = sum(1 for r, t in zip(rows, tg) if r["_avail"] >= t)
        reach = sum(1 for r, t in zip(rows, tg) if r["expanded"]["words"] >= t)
        expw = [r["expanded"]["words"] for r in rows]
        gaps = sorted(abs(r["expanded"]["words"] - t) for r, t in zip(rows, tg))
        syn = [r["synth"]["words"] for r in rows if r.get("synth") and r["synth"].get("text")]
        syn_t = [fn(r) for r in rows if r.get("synth") and r["synth"].get("text")]
        syn_ok = sum(1 for w, t in zip(syn, syn_t) if 0.8 * t <= w <= 1.2 * t)
        out["rules"][name] = {
            "target_mean": round(sum(tg) / len(tg), 1), "target_min": min(tg), "target_max": max(tg),
            "targets": {str(t): tg.count(t) for t in sorted(set(tg))},
            "n_available_ge_target": ok_avail, "n_available_lt_target": len(rows) - ok_avail,
            "n_expanded_reaches_target": reach,
            "expanded_words_median": sorted(expw)[len(expw) // 2],
            "median_abs_gap_expanded_vs_target": gaps[len(gaps) // 2],
            "synth_within_20pct_of_target": syn_ok, "synth_n": len(syn),
        }
    av = [r["_avail"] for r in rows]
    out["correlations_spearman"] = {
        "available_words_vs_text_chars": spearman(av, [r["text_chars"] for r in rows]),
        "available_words_vs_window_chars": spearman(av, [r["window_chars"] for r in rows]),
        "available_words_vs_n_options": spearman(av, [r["n_options"] for r in rows]),
        "target_R3_vs_eval_available": spearman([r["target_words"] for r in rows], av),
        "synth_words_vs_text_chars": spearman([r["synth"]["words"] for r in rows if r.get("synth") and r["synth"].get("text")],
                                              [r["text_chars"] for r in rows if r.get("synth") and r["synth"].get("text")]),
        "synth_words_vs_n_options": spearman([r["synth"]["words"] for r in rows if r.get("synth") and r["synth"].get("text")],
                                             [r["n_options"] for r in rows if r.get("synth") and r["synth"].get("text")]),
        "synth_words_vs_available_words": spearman([r["synth"]["words"] for r in rows if r.get("synth") and r["synth"].get("text")],
                                                   [r["_avail"] for r in rows if r.get("synth") and r["synth"].get("text")]),
        "synth_words_vs_target_R3": spearman([r["synth"]["words"] for r in rows if r.get("synth") and r["synth"].get("text")],
                                             [r["target_words"] for r in rows if r.get("synth") and r["synth"].get("text")]),
    }
    out["available_words_distribution"] = {
        "min": min(av), "p10": sorted(av)[int(0.1 * len(av))], "median": sorted(av)[len(av) // 2],
        "p90": sorted(av)[int(0.9 * len(av))], "max": max(av),
        "n_ge_400": sum(1 for x in av if x >= 400), "n_ge_1000": sum(1 for x in av if x >= 1000),
    }
    json.dump(out, open(args.out, "w"), indent=1)
    print(json.dumps(out["rules"], indent=1))
    print(json.dumps(out["correlations_spearman"], indent=1))
    print(json.dumps(out["available_words_distribution"], indent=1))
    print("wrote", args.out)


if __name__ == "__main__":
    main()
