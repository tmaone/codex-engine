#!/usr/bin/env python3
"""2-R42: same-53 comparison of the 2B (2-R40 residue sample) and the ultra tier on the eligible set.

usage: ultra_desc_compare.py [--out JSON]
Reads data/cards/_model_sample/runs_synth.jsonl (2B, 225 cards) and
data/cards/_model_sample_qwen4/runs_synth.jsonl (ultra, 53 eligible), restricts both to the 53
eligible ids, and prints/serialises the same aggregates cards/model_residue.py --mode summary uses.
"""
import argparse, json, os, statistics

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
A = os.path.join(REPO, "data/cards/_model_sample/runs_synth.jsonl")
B = os.path.join(REPO, "data/cards/_model_sample_qwen4/runs_synth.jsonl")


def agg(rs):
    lat = [r["latency_s"] for r in rs if r.get("latency_s") is not None]
    words = [r.get("words", 0) for r in rs]
    valid = [r for r in rs if r.get("valid_json")]
    return {
        "n": len(rs),
        "valid": len(valid),
        "valid_pct": round(100 * len(valid) / len(rs), 1) if rs else None,
        "truncated": sum(1 for r in rs if r.get("truncated")),
        "truncated_pct": round(100 * sum(1 for r in rs if r.get("truncated")) / len(rs), 1) if rs else None,
        "latency_median_s": round(statistics.median(lat), 2) if lat else None,
        "latency_mean_s": round(statistics.mean(lat), 2) if lat else None,
        "words_median": statistics.median(words) if words else 0,
        "words_mean": round(statistics.mean(words), 1) if words else 0,
        "mean_support_median": round(statistics.median([r.get("mean_support", 0) for r in valid]), 3) if valid else None,
        "mean_support_mean": round(statistics.mean([r.get("mean_support", 0) for r in valid]), 3) if valid else None,
        "sentences_ge_08_mean": round(statistics.mean([r.get("sentences_ge_08", 0) for r in valid]), 3) if valid else None,
        "support_gate_passed": sum(1 for r in rs if r.get("support_gate_passed")),
        "gate_pct_of_eligible": round(100 * sum(1 for r in rs if r.get("support_gate_passed")) / len(rs), 1) if rs else None,
        "invented_options_total": sum(r.get("invented_options", 0) for r in rs),
        "invented_options_docs": sum(1 for r in rs if r.get("invented_options", 0) > 0),
        "words_after_06_gate_median": statistics.median([r.get("words_after_06_gate", 0) for r in valid]) if valid else None,
    }


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", default="")
    args = ap.parse_args()
    a = [json.loads(l) for l in open(A)]
    b = [json.loads(l) for l in open(B)]
    ids = {r["id"] for r in b}
    a53 = [r for r in a if r["id"] in ids]
    res = {"eligible_ids": sorted(ids), "2B_225": agg(a), "2B_53": agg(a53), "ultra_53": agg(b)}
    print(json.dumps(res, indent=1))
    if args.out:
        json.dump(res, open(args.out, "w"), indent=1)


if __name__ == "__main__":
    main()
