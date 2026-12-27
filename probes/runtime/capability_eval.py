#!/usr/bin/env python3
"""Evaluation of the runtime capability query (2-R79): the intent set of capability_cases.py.

  python3 probes/runtime/capability.py eval            # score + print
  python3 probes/runtime/capability.py eval --write    # also write the results + summary JSON

Metadata captured per case: resolved capability, score, hit@1/hit@3 (top-3 ids), abstain, latency,
and for every `how` expectation the top implementation `how <capability> --family F` returns.
Metrics: hit@1, hit@3, abstain rate (answerable cases), control abstain rate, how accuracy per
family (given the capability), end-to-end coverage (capability hit AND how right), latency
median/p90.  Failures are the residue list for the next census.
"""
from __future__ import annotations

import json
import os
import statistics
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
if HERE not in sys.path:
    sys.path.insert(0, HERE)
import capability as C  # noqa: E402
from capability_cases import CASES  # noqa: E402

OUT_DIR = os.path.join(C.REPO, "docs", "2-research", "data", "program-surface")
RESULTS = os.path.join(OUT_DIR, "RUNTIME-capability-results.jsonl")
SUMMARY = os.path.join(OUT_DIR, "RUNTIME-capability-summary.json")


def _pct(a, b):
    return round(100.0 * a / b, 1) if b else None


def run(write=False, cases=None):
    cases = cases or CASES
    t0 = time.perf_counter()
    idx = C.CapabilityIndex()
    build_ms = round((time.perf_counter() - t0) * 1000.0, 1)
    rows, lat = [], []
    for c in cases:
        t = time.perf_counter()
        res = idx.resolve(c["query"], top=3)
        ms = (time.perf_counter() - t) * 1000.0
        lat.append(ms)
        top = [r["capability"] for r in res.get("results", [])[:3]]
        exp = c.get("capability")
        abstain = bool(res.get("abstained"))
        row = {
            "id": c["id"], "kind": c["kind"], "query": c["query"], "expected": exp,
            "resolved": None if abstain else res.get("resolved"), "top3": top,
            "scores": [r.get("score") for r in res.get("results", [])[:3]],
            "abstained": abstain, "reason": res.get("reason"), "latency_ms": round(ms, 3),
        }
        if c["kind"] == "abstain":
            row["ok"] = abstain
            row["hit1"] = row["hit3"] = False
        else:
            row["hit1"] = (not abstain) and top[:1] == [exp]
            row["hit3"] = (not abstain) and exp in top
            row["ok"] = row["hit1"]
        # how expectations: top implementation per family
        how_rows = []
        if c.get("how"):
            cap_for_how = res.get("resolved") if not abstain else None
            for fam, expected in c["how"].items():
                exp_tools = expected if isinstance(expected, list) else [expected]
                got = None
                if cap_for_how:
                    out = idx.how(cap_for_how, family=fam, hint=c["query"])
                    impl = (out or {}).get("top")
                    if impl:
                        got = impl.get("knob_family") or impl.get("tool")
                ok = bool(got and got in exp_tools)
                how_rows.append({"family": fam, "expected": exp_tools, "got": got, "ok": ok,
                                 "resolved_capability": cap_for_how})
        row["how"] = how_rows
        row["how_ok"] = all(h["ok"] for h in how_rows) if how_rows else None
        rows.append(row)

    ans = [r for r in rows if r["kind"] != "abstain"]
    ctrl = [r for r in rows if r["kind"] == "abstain"]
    how_all = [h for r in rows for h in r["how"]]
    how_bad = [{"id": r["id"], "query": r["query"], **h} for r in rows for h in r["how"] if not h["ok"]]
    e2e = [r for r in rows if r["how"] and r["kind"] != "abstain"]

    def agg(rs):
        n = len(rs)
        return {"n": n, "hit@1": _pct(sum(r["hit1"] for r in rs), n),
                "hit@3": _pct(sum(r["hit3"] for r in rs), n),
                "abstain": _pct(sum(r["abstained"] for r in rs), n)}

    fam_stats = {}
    for h in how_all:
        fs = fam_stats.setdefault(h["family"], {"n": 0, "ok": 0})
        fs["n"] += 1
        fs["ok"] += int(h["ok"])

    lat_sorted = sorted(lat)
    p90 = lat_sorted[min(len(lat_sorted) - 1, int(0.9 * len(lat_sorted)))] if lat_sorted else 0.0
    summary = {
        "schema": "runtime-capability-eval/1", "round": "2-R79",
        "index": idx.summary(),
        "index_build_ms": build_ms,
        "cases": {"total": len(rows), "answerable": len(ans), "controls": len(ctrl),
                  "by_kind": {k: sum(1 for r in rows if r["kind"] == k) for k in sorted({r["kind"] for r in rows})}},
        "hit1": _pct(sum(r["hit1"] for r in ans), len(ans)),
        "hit3": _pct(sum(r["hit3"] for r in ans), len(ans)),
        "abstain_rate": _pct(sum(r["abstained"] for r in ans), len(ans)),
        "by_kind": {k: agg([r for r in ans if r["kind"] == k]) for k in sorted({r["kind"] for r in ans})},
        "controls": {"n": len(ctrl), "correct_abstain": sum(r["abstained"] for r in ctrl),
                     "correct_abstain_pct": _pct(sum(r["abstained"] for r in ctrl), len(ctrl)),
                     "false_resolutions": [{"id": r["id"], "query": r["query"], "resolved": r["resolved"]}
                                           for r in ctrl if not r["abstained"]]},
        "how": {"checks": len(how_all), "ok": sum(h["ok"] for h in how_all),
                "accuracy_pct": _pct(sum(h["ok"] for h in how_all), len(how_all)),
                "by_family": {f: {"n": v["n"], "ok": v["ok"], "pct": _pct(v["ok"], v["n"])}
                              for f, v in sorted(fam_stats.items())},
                "failures": how_bad},
        "e2e": {"cases_with_how": len(e2e), "capability_hit_and_how_ok":
                sum(1 for r in e2e if r["hit1"] and r["how_ok"]),
                "pct": _pct(sum(1 for r in e2e if r["hit1"] and r["how_ok"]), len(e2e))},
        "latency_ms": {"median": round(statistics.median(lat), 3), "p90": round(p90, 3),
                       "max": round(max(lat), 3), "n": len(lat)},
        "misses": [{"id": r["id"], "kind": r["kind"], "query": r["query"], "expected": r["expected"],
                    "resolved": r["resolved"], "top3": r["top3"], "scores": r["scores"],
                    "abstained": r["abstained"], "reason": r["reason"]}
                   for r in ans if not r["hit1"]],
        "residue": sorted({r["expected"] for r in ans if not r["hit1"] and r["expected"]}),
    }
    result = {"summary": summary, "rows": rows}
    if write:
        os.makedirs(OUT_DIR, exist_ok=True)
        with open(RESULTS, "w") as fh:
            for r in rows:
                fh.write(json.dumps(r) + "\n")
        with open(SUMMARY, "w") as fh:
            json.dump(summary, fh, indent=1)
    return result


def text_report(result):
    s = result["summary"]
    lines = []
    lines.append(f"cases {s['cases']['total']}  answerable {s['cases']['answerable']}  controls {s['cases']['controls']}")
    lines.append(f"hit@1 {s['hit1']}%   hit@3 {s['hit3']}%   abstain {s['abstain_rate']}%")
    for k, v in s["by_kind"].items():
        lines.append(f"  {k:8s} n={v['n']:3d}  hit@1 {v['hit@1']}%  hit@3 {v['hit@3']}%  abstain {v['abstain']}%")
    c = s["controls"]
    lines.append(f"controls: {c['correct_abstain']}/{c['n']} abstained ({c['correct_abstain_pct']}%)"
                 + (f"; false resolutions: {c['false_resolutions']}" if c["false_resolutions"] else ""))
    h = s["how"]
    lines.append(f"how checks {h['ok']}/{h['checks']} ({h['accuracy_pct']}%)")
    for f, v in h["by_family"].items():
        lines.append(f"  {f:9s} {v['ok']}/{v['n']} ({v['pct']}%)")
    lines.append(f"e2e (capability hit + how ok) {s['e2e']['capability_hit_and_how_ok']}/{s['e2e']['cases_with_how']} ({s['e2e']['pct']}%)")
    lines.append(f"latency ms: median {s['latency_ms']['median']}  p90 {s['latency_ms']['p90']}  max {s['latency_ms']['max']}")
    if s["misses"]:
        lines.append("misses:")
        for m in s["misses"]:
            lines.append(f"  {m['id']} {m['query']!r}: expected {m['expected']} got {m['resolved'] or 'ABSTAIN'}"
                         + (f" ({m['reason']})" if m["reason"] else "") + f" top3={m['top3']}")
    if s["how"]["failures"]:
        lines.append("how failures:")
        for f in s["how"]["failures"]:
            lines.append(f"  {f['id']} {f['family']}: expected {f['expected']} got {f['got']} (cap {f['resolved_capability']})")
    return "\n".join(lines)


if __name__ == "__main__":
    write = "--write" in sys.argv
    r = run(write=write)
    print(text_report(r) if "--json" not in sys.argv else json.dumps(r["summary"], indent=1))
