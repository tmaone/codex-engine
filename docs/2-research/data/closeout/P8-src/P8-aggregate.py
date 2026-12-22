#!/usr/bin/env python3
"""P8 — aggregate P8 per-prompt JSONL files into the headline table.

Usage: python3 P8-aggregate.py --out P8-aggregate.json P8-0.8B-*.jsonl ...
"""
import json
import statistics
import sys
from collections import Counter

FIELDS = {
    "if_compact": ["intent", "source", "destination", "ckey", "cvalue", "pattern"],
    "if_tight": ["intent", "source", "destination", "ckey", "cvalue", "pattern"],
    "if_flat": ["intent", "source", "destination", "pattern", "ckey", "cvalue", "mode", "limit"],
    "contract_compact": ["mode", "source", "destination", "pattern", "limit"],
}


def summarise(paths):
    rows = {}
    for p in paths:
        for l in open(p):
            r = json.loads(l)
            rows[(r["target"], r["id"])] = r          # dedupe by (variant,id), last wins
    groups = {}
    for (t, _), r in rows.items():
        groups.setdefault(t, []).append(r)
    out = {}
    for target, rs in sorted(groups.items()):
        n = len(rs)
        valid = sum(1 for r in rs if r.get("schema_valid"))
        ne = sum(1 for r in rs if r.get("non_empty"))
        both = sum(1 for r in rs if r.get("schema_valid") and r.get("non_empty"))
        trunc = sum(1 for r in rs if r.get("finish_reason") == "length")
        eos = sum(1 for r in rs if r.get("finish_reason") == "eos")
        err = sum(1 for r in rs if r.get("error"))
        unparse = sum(1 for r in rs if not r.get("parsed"))
        toks = [r["tokens_predicted"] for r in rs if r.get("tokens_predicted") is not None]
        lat = [r["latency_ms"] for r in rs if r.get("latency_ms") is not None]
        mpt = [r["ms_per_token"] for r in rs if r.get("ms_per_token") is not None]
        fields = FIELDS[target]
        fstats = {}
        for f in fields:
            vals = [r["field_ok"][f] for r in rs if r.get("field_ok") and r["field_ok"].get(f) is not None]
            fstats[f] = {"n": len(vals), "correct": sum(1 for v in vals if v),
                         "acc": round(sum(1 for v in vals if v) / len(vals), 4) if vals else None}
        exact = sum(1 for r in rs if r.get("schema_valid") and r.get("non_empty") and r.get("field_ok")
                    and all(v for v in r["field_ok"].values() if v is not None))
        reasons = Counter()
        for r in rs:
            if r.get("schema_valid"):
                reasons["valid"] += 1
            elif r.get("error"):
                reasons["transport_error"] += 1
            elif not r.get("parsed"):
                reasons["unparseable_truncated" if r.get("finish_reason") == "length" else "unparseable_other"] += 1
            else:
                reasons["invalid:" + ((r.get("schema_errors") or [""])[0].split(":")[0].strip() or "other")] += 1
        s = {
            "n": n,
            "schema_valid": valid, "schema_valid_pct": round(100 * valid / n, 1),
            "non_empty": ne, "non_empty_pct": round(100 * ne / n, 1),
            "valid_and_non_empty": both, "valid_and_non_empty_pct": round(100 * both / n, 1),
            "truncated_length": trunc, "truncated_pct": round(100 * trunc / n, 1),
            "finish_eos": eos, "transport_errors": err, "unparseable": unparse,
            "exact_match": exact, "exact_match_pct": round(100 * exact / n, 1),
            "tokens_mean": round(statistics.mean(toks), 1) if toks else None,
            "tokens_median": statistics.median(toks) if toks else None,
            "tokens_min": min(toks) if toks else None,
            "tokens_max": max(toks) if toks else None,
            "latency_ms_median": round(statistics.median(lat), 0) if lat else None,
            "latency_ms_mean": round(statistics.mean(lat), 0) if lat else None,
            "latency_ms_p90": round(sorted(lat)[int(0.9 * (len(lat) - 1))], 0) if lat else None,
            "ms_per_token_median": round(statistics.median(mpt), 2) if mpt else None,
            "field_accuracy": fstats,
            "reasons": dict(reasons),
            "n_zero_objects_or_nodes": sum(1 for r in rs if (r.get("n_objects") == 0)),
        }
        r2 = [r for r in rs if "schema_valid_r2" in r]
        if r2:
            s["r2_schema_compatible_valid"] = sum(1 for r in r2 if r["schema_valid_r2"])
            s["r2_schema_compatible_n"] = len(r2)
        # deterministic subsample: same first 40 ids as P2's subset? not needed
        out[target] = s
    return out


if __name__ == "__main__":
    args = sys.argv[1:]
    outp = None
    if "--out" in args:
        i = args.index("--out")
        outp = args[i + 1]
        args = args[:i] + args[i + 2:]
    res = summarise(args)
    if outp:
        json.dump(res, open(outp, "w"), indent=1)
    print(json.dumps(res, indent=1))
