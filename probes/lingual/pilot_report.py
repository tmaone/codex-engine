#!/usr/bin/env python3
"""probes/lingual/pilot_report.py — summarise the lingual produce into LINGUAL-pilot.json.

Reads data/lingual/releases/<rel>/records/*.jsonl (+ data/lingual/subjects.json) and writes
docs/2-research/data/program-surface/LINGUAL-pilot.json: counts, gate results by rule and by kind,
timing (s/record, tokens), floors, and the extrapolation to the full option/knob/card volume.
"""
from __future__ import annotations

import collections
import json
import os
import statistics
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(os.path.dirname(HERE))
sys.path.insert(0, HERE)
import vendor as V  # noqa: E402

REL = os.environ.get("LINGUAL_RELEASE", "2026-12-25.1")
OUT = os.path.join(REPO, "docs", "2-research", "data", "program-surface", "LINGUAL-pilot.json")
RECDIR = os.path.join(REPO, "data", "lingual", "releases", REL, "records")


def med(xs):
    xs = [x for x in xs if x is not None]
    return round(statistics.median(xs), 3) if xs else None


def rule_of(f):
    return f.split(" ")[0] + " " + " ".join(f.split(" ")[1:3]).split(" (")[0]


def summarize(rows):
    n = len(rows)
    out = {"n": n,
           "strict_pass": sum(1 for r in rows if r["gate"]["pass"]),
           "v11_pass": sum(1 for r in rows if r["gate"].get("v11_pass")),
           "below_floor": sum(1 for r in rows if r["floor"]["below_floor"]),
           "above_cap": sum(1 for r in rows if r["floor"]["above_cap"]),
           "adopted": dict(collections.Counter(r["adopted"] for r in rows)),
           "words_p50": med([r["metrics"].get("words") for r in rows]),
           "words_mean": round(statistics.mean([r["metrics"].get("words") or 0 for r in rows]), 1),
           "support_strict_p50": med([r["metrics"].get("mean_sentence_support") for r in rows]),
           "support_loose_p50": med([r["metrics"].get("mean_sentence_support_loose") for r in rows]),
           "support_strict_mean": round(statistics.mean([r["metrics"].get("mean_sentence_support") or 0 for r in rows]), 3),
           "support_loose_mean": round(statistics.mean([r["metrics"].get("mean_sentence_support_loose") or 0 for r in rows]), 3),
           "invented_total": sum(len(r["metrics"].get("invented_terms") or []) for r in rows),
           "invented_records": sum(1 for r in rows if r["metrics"].get("invented_terms")),
           "latency_s_p50": med([r["producer"].get("latency_s") for r in rows]),
           "total_wall_s_sum": round(sum(r["producer"].get("total_wall_s") or 0 for r in rows), 1),
           "attempts": dict(collections.Counter(r["producer"].get("attempts") for r in rows)),
           "prompt_tokens_p50": med([(r["producer"].get("tokens") or {}).get("prompt") for r in rows]),
           "out_tokens_p50": med([(r["producer"].get("tokens") or {}).get("out") for r in rows]),
           "prompt_tokens_sum": sum((r["producer"].get("tokens") or {}).get("prompt") or 0 for r in rows),
           "out_tokens_sum": sum((r["producer"].get("tokens") or {}).get("out") or 0 for r in rows),
           "anchor_chars_p50": med([len(r["anchor"].get("quote") or "") for r in rows]),
           "failures_strict": collections.Counter(rule_of(f) for r in rows for f in r["gate"]["failures"]).most_common(),
           "failures_v11": collections.Counter(rule_of(f) for r in rows for f in r["gate"]["v11_failures"]).most_common()}
    out["strict_pass_rate"] = round(out["strict_pass"] / n, 3) if n else None
    out["v11_pass_rate"] = round(out["v11_pass"] / n, 3) if n else None
    out["s_per_record"] = round(out["total_wall_s_sum"] / n, 2) if n else None
    return out


def main():
    kinds = {}
    all_rows = []
    for fn in sorted(os.listdir(RECDIR)):
        if not fn.endswith(".jsonl"):
            continue
        rows = [json.loads(l) for l in open(os.path.join(RECDIR, fn))]
        kinds[fn.replace(".jsonl", "")] = summarize(rows)
        all_rows += rows
    subj = json.load(open(os.path.join(REPO, "data", "lingual", "subjects.json")))
    # extrapolation at the measured medians
    opt = kinds.get("option.description", {})
    kn = kinds.get("system_knob", {})
    cd = kinds.get("card.description", {})
    extrap = {
        "options_106501_at_median_s": round(106501 * (opt.get("s_per_record") or 0) / 3600, 1),
        "knobs_82_at_median_s": round(82 * (kn.get("s_per_record") or 0) / 60, 1),
        "cards_2308_at_median_s": round(2308 * (cd.get("s_per_record") or 0) / 3600, 1),
        "note": "hours for options/cards, minutes for knobs; one host, one attempt counted twice where the gate "
                "asked for a regeneration",
    }
    out = {
        "meta": {"schema": "LINGUAL-pilot-v1", "round": "2-R44", "release": REL,
                 "model": V.MODEL, "recipe": "2-R42 §4.4 recipe as written (c 32768, wired limit 13824)",
                 "gate": {"rule_version": V.GATE_VERSION,
                          "v11": "record-level variant: stemmed (loose) support >= 0.80, action verb within the "
                                 "first words; reported beside the strict rule, see 2-R44 §4"},
                 "prompts": ["P-desc-opt-v1", "P-knob-v1", "P-desc-card-v1"],
                 "floors": "LINGUAL-floors.json v1"},
        "counts": {"records": len(all_rows), "by_kind": {k: v["n"] for k, v in kinds.items()},
                   "subjects": {"options": len(subj["options"]), "options_with_anchor":
                                sum(1 for x in subj["options"] if not x.get("error")),
                                "knob_subjects": len(subj["knobs"]), "knobs_with_anchor":
                                sum(1 for x in subj["knobs"] if not x.get("error")),
                                "knob_subjects_undocumented": sum(1 for x in subj["knobs"] if x.get("documented") is False),
                                "cards": len(subj["cards"])}},
        "by_kind": kinds,
        "all": summarize(all_rows),
        "extrapolation": extrap,
        "system_knob_coverage": {"total_knobs": 82,
                                 "documented": 74,
                                 "produced": kn.get("n"),
                                 "note": "49 of the 82 knobs have a man-page paragraph anchor (the rest have "
                                         "`doc: null` in LINGUAL-system.json; 8 are undocumented T6 candidates)"},
    }
    json.dump(out, open(OUT, "w"), indent=1)
    print(json.dumps(out["all"], indent=1)[:1500])
    print(json.dumps(out["extrapolation"], indent=1))
    print("wrote", OUT)


if __name__ == "__main__":
    main()
