#!/usr/bin/env python3
"""P2 — aggregate per-prompt records into the headline table.

Usage: python3 P2-aggregate.py P2-0.8B-intentframe.jsonl P2-0.8B-contract.jsonl
Writes JSON to stdout; --out <file> to save.
"""
import json
import statistics
import sys
from collections import Counter

FIELDS_IF = ["intent", "source", "destination", "ckey", "cvalue", "pattern"]
FIELDS_C = ["mode", "source", "destination", "pattern", "limit"]


def summarise(paths, out_path=None):
    rows = []
    for p in paths:
        rows.extend(json.loads(l) for l in open(p))
    by_target = {}
    for r in rows:
        by_target.setdefault(r["target"], []).append(r)

    result = {"per_target": {}, "n_total": len(rows)}
    for target, rs in by_target.items():
        n = len(rs)
        valid = sum(1 for r in rs if r.get("schema_valid"))
        nonempty = sum(1 for r in rs if r.get("non_empty"))
        structural_ne = sum(1 for r in rs if r.get("structural_non_empty"))
        both = sum(1 for r in rs if r.get("schema_valid") and r.get("non_empty"))
        trunc = sum(1 for r in rs if r.get("finish_reason") == "length")
        eos = sum(1 for r in rs if r.get("finish_reason") == "eos")
        errs = sum(1 for r in rs if r.get("error"))
        unparse = sum(1 for r in rs if not r.get("parsed"))
        lat = [r["latency_ms"] for r in rs if r.get("latency_ms") is not None]
        dec = [r["decode_ms"] for r in rs if r.get("decode_ms") is not None]
        toks = [r["tokens_predicted"] for r in rs if r.get("tokens_predicted") is not None]
        mpt = [r["ms_per_token"] for r in rs if r.get("ms_per_token") is not None]

        # field accuracy over rows that parsed
        fields = FIELDS_IF if target == "intentframe" else FIELDS_C
        fstats = {}
        for f in fields:
            vals = [r["field_ok"][f] for r in rs if r.get("field_ok") and r["field_ok"].get(f) is not None]
            fstats[f] = {"n": len(vals), "correct": sum(1 for v in vals if v),
                         "acc": round(sum(1 for v in vals if v) / len(vals), 4) if vals else None}
        # exact match = valid & non-empty & every scorable field correct
        exact = 0
        for r in rs:
            if not (r.get("schema_valid") and r.get("non_empty") and r.get("field_ok")):
                continue
            ok = all(v for k, v in r["field_ok"].items() if v is not None)
            if ok:
                exact += 1

        # invalid reasons
        reasons = Counter()
        for r in rs:
            if r.get("schema_valid"):
                reasons["valid"] += 1
                continue
            if r.get("error"):
                reasons["transport_error"] += 1
            elif not r.get("parsed"):
                reasons["unparseable_truncated" if r.get("finish_reason") == "length" else "unparseable_other"] += 1
            else:
                err0 = (r.get("schema_errors") or [""])[0]
                key = err0.split(":")[0].strip() or "other"
                # finer split for oneOf/required
                if key == "oneOf":
                    key = "oneOf"
                reasons[f"invalid:{key}"] += 1
        summary = {
            "n": n,
            "schema_valid": valid, "schema_valid_pct": round(100 * valid / n, 1),
            "non_empty": nonempty, "non_empty_pct": round(100 * nonempty / n, 1),
            "structural_non_empty": structural_ne,
            "valid_and_non_empty": both, "valid_and_non_empty_pct": round(100 * both / n, 1),
            "truncated_length": trunc, "truncated_pct": round(100 * trunc / n, 1),
            "finish_eos": eos,
            "transport_errors": errs, "unparseable": unparse,
            "exact_match": exact, "exact_match_pct": round(100 * exact / n, 1),
            "latency_ms": {"mean": round(statistics.mean(lat), 0), "median": round(statistics.median(lat), 0),
                           "p90": round(sorted(lat)[int(0.9 * (len(lat) - 1))], 0), "max": round(max(lat), 0)},
            "decode_ms_median": round(statistics.median(dec), 0),
            "tokens_predicted_median": round(statistics.median(toks), 1),
            "tokens_predicted_mean": round(statistics.mean(toks), 1),
            "ms_per_token_median": round(statistics.median(mpt), 2),
            "ms_per_prompt_from_tokens": round(statistics.mean(mpt) * statistics.mean(toks), 0),
            "field_accuracy": fstats,
            "reasons": dict(reasons),
            "n_empty_output_string": sum(1 for r in rs if r.get("raw") == ""),
            "n_zero_objects_or_nodes": sum(1 for r in rs if (r.get("n_objects") == 0 or r.get("n_nodes") == 0)),
        }
        if target == "intentframe":
            obj_counts = [r.get("n_objects") for r in rs if r.get("n_objects") is not None]
            summary["objects_count"] = {"median": statistics.median(obj_counts) if obj_counts else None,
                                        "max": max(obj_counts) if obj_counts else None}
            lit = sum(r["slots"]["span_stats"]["items_with_literal"] for r in rs if r.get("slots"))
            exact_span = sum(r["slots"]["span_stats"]["span_exact"] for r in rs if r.get("slots"))
            inr = sum(r["slots"]["span_stats"]["span_in_range"] for r in rs if r.get("slots"))
            summary["spans"] = {"items_with_literal": lit, "span_in_range": inr, "span_exact_match": exact_span,
                                "exact_rate_of_literal_items": round(exact_span / lit, 4) if lit else None}
            conf = [r.get("confidence") for r in rs if isinstance(r.get("confidence"), (int, float))]
            summary["confidence"] = {"n": len(conf), "median": statistics.median(conf) if conf else None}
        if target == "contract":
            kinds = Counter()
            for r in rs:
                for k, c in (r.get("node_kinds") or {}).items():
                    kinds[k] += c
            summary["node_kinds"] = dict(kinds.most_common())
            nc = [r.get("n_nodes") for r in rs if r.get("n_nodes") is not None]
            summary["nodes_count"] = {"median": statistics.median(nc) if nc else None, "max": max(nc) if nc else None}
            summary["from_values"] = dict(Counter(r.get("from") for r in rs if r.get("from")).most_common())
            summary["uuid_literal_repeat"] = dict(Counter(r.get("uuid_id") for r in rs if r.get("uuid_id")).most_common(3))
        result["per_target"][target] = summary

    # load average seen during the runs
    loads = [(r.get("loadavg") or [None])[0] for r in rows if r.get("loadavg")]
    loads = [l for l in loads if l is not None]
    if loads:
        result["loadavg_1m"] = {"min": round(min(loads), 2), "median": round(statistics.median(loads), 2),
                                "max": round(max(loads), 2)}
    if out_path:
        json.dump(result, open(out_path, "w"), indent=1)
    return result


if __name__ == "__main__":
    args = sys.argv[1:]
    out = None
    if "--out" in args:
        i = args.index("--out")
        out = args[i + 1]
        args = args[:i] + args[i + 2:]
    print(json.dumps(summarise(args, out), indent=1))
