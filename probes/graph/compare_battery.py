#!/usr/bin/env python3
"""probes/graph/compare_battery.py — compare graph battery runs (F1 prototype vs full card store).

Reads three battery.json files (F1 + bge, F1 + tfidf, full store + tfidf), the F1 coverage.json and
the full-store graph_build.json, and writes a single JSON with counts, per-query answers and an
automated no-regression check on the 12 exact/resolver queries (the F1 hosts must give the same
answer; sets must be supersets).

Usage: python3 probes/graph/compare_battery.py --f1-bge A --f1-tfidf B --full C \
           --f1-coverage D --full-build E --out OUT.json
"""
from __future__ import annotations

import argparse
import json
import time

RESOLVER = ("Q2", "Q3", "Q4", "Q11", "Q12")


def load_battery(p):
    return {b["id"]: b for b in json.load(open(p, encoding="utf-8"))["battery"]}


def host_map(res):
    """Q2/Q3/Q4/Q11/Q12 result -> {host: 'fragment' or 'ERROR ...'}"""
    h = res.get("hosts", {})
    return {k: (v.get("argv_fragment") if v.get("ok") else "ERROR " + str(v.get("error"))) for k, v in h.items()}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--f1-bge", required=True)
    ap.add_argument("--f1-tfidf", required=True)
    ap.add_argument("--full", required=True)
    ap.add_argument("--f1-coverage", required=True)
    ap.add_argument("--full-build", required=True)
    ap.add_argument("--out", required=True)
    a = ap.parse_args()
    A, B, C = load_battery(a.f1_bge), load_battery(a.f1_tfidf), load_battery(a.full)
    cov1 = json.load(open(a.f1_coverage))
    build = json.load(open(a.full_build))

    out = {"generated_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
           "graph": {"f1": {"cards": 476, "programs": cov1["programs_by_family"],
                            "n_nodes": cov1["n_nodes"], "n_edges": cov1["n_edges"],
                            "n_operations": cov1["n_operations"],
                            "nodes_by_type": cov1["nodes_by_type"], "edges_by_type": cov1["edges_by_type"],
                            "options": cov1["nodes_by_type"].get("option"),
                            "zero_option_cards": cov1["zero_option_cards"]},
                     "full": build["graph"],
                     "full_wall_seconds": build.get("wall_seconds"),
                     "full_semantic": build.get("semantic"),
                     "full_db_bytes": build.get("db_bytes")},
           "queries": {}, "checks": {}}

    for qid in A:
        out["queries"][qid] = {
            "question": A[qid]["question"],
            "f1_bge": {"summary": A[qid]["summary"], "latency_ms": A[qid]["latency_ms_median"]},
            "f1_tfidf": {"summary": B[qid]["summary"], "latency_ms": B[qid]["latency_ms_median"]},
            "full_tfidf": {"summary": C[qid]["summary"], "latency_ms": C[qid]["latency_ms_median"]},
        }

    checks = out["checks"]
    # resolver queries: every F1 host keeps its answer
    for qid in RESOLVER:
        m1, m2 = host_map(A[qid]["result"]), host_map(C[qid]["result"])
        diff = {h: [v, m2.get(h)] for h, v in m1.items() if m2.get(h) != v}
        checks[qid] = {"f1_hosts": len(m1), "full_hosts": len(m2), "f1_answers_preserved": not diff,
                       "diffs": diff, "new_hosts": sorted(set(m2) - set(m1))}
    # Q10: two operations, each a host map
    r1, r2 = A["Q10"]["result"], C["Q10"]["result"]
    diff10 = {}
    for label, hm in r1.items():
        hm2 = r2.get(label, {})
        for h, v in hm.items():
            if hm2.get(h) != v:
                diff10[f"{label}/{h}"] = [v, hm2.get(h)]
    checks["Q10"] = {"f1_answers_preserved": not diff10, "diffs": diff10}
    # Q5: sort operations, per F1 host
    rows1 = {r["label"]: r["caps"] for r in A["Q5"]["result"]["rows"]}
    rows2 = {r["label"]: r["caps"] for r in C["Q5"]["result"]["rows"]}
    diff5 = {}
    for label, caps in rows1.items():
        for h, v in caps.items():
            if rows2.get(label, {}).get(h) != v:
                diff5[f"{label}/{h}"] = [v, rows2.get(label, {}).get(h)]
    checks["Q5"] = {"f1_labels": len(rows1), "full_labels": len(rows2),
                    "f1_answers_preserved": not diff5, "diffs": diff5}
    # Q1: programs with label verbose -> superset
    p1 = set(A["Q1"]["result"])
    p2 = set(C["Q1"]["result"])
    checks["Q1"] = {"f1_programs": len(p1), "full_programs": len(p2), "f1_subset_of_full": p1 <= p2,
                    "missing": sorted(p1 - p2)[:20]}
    # Q8: pattern result -> superset
    s1, s2 = set(A["Q8"]["result"]), set(C["Q8"]["result"])
    checks["Q8"] = {"f1_cards": len(s1), "full_cards": len(s2), "f1_subset_of_full": s1 <= s2,
                    "missing": sorted(s1 - s2)[:20]}
    # Q6/Q7: see_also neighbours keep resolution
    for qid in ("Q6", "Q7"):
        f1 = {(x["target"]): x["resolved"] for x in A[qid]["result"]}
        f2 = {(x["target"]): x["resolved"] for x in C[qid]["result"]}
        checks[qid] = {"f1": f1, "full": f2,
                       "no_resolved_lost": all(f2.get(t) for t, r in f1.items() if r)}
    # Q9: tar options on macOS identical?
    o1 = [x["label"] for x in A["Q9"]["result"]]
    o2 = [x["label"] for x in C["Q9"]["result"]]
    checks["Q9"] = {"f1_options": len(o1), "full_options": len(o2), "identical_labels": o1 == o2}
    # semantic: top-1 comparison (embedder differs between f1_bge and the tfidf pair)
    for qid in [k for k in A if k.startswith("S")]:
        t1 = A[qid]["result"][0]["ref"] if A[qid]["result"] else None
        t2 = B[qid]["result"][0]["ref"] if B[qid]["result"] else None
        t3 = C[qid]["result"][0]["ref"] if C[qid]["result"] else None
        checks[qid] = {"top1_f1_bge": t1, "top1_f1_tfidf": t2, "top1_full_tfidf": t3,
                       "same_f1_vs_full_tfidf": t2 == t3}
    with open(a.out, "w", encoding="utf-8") as f:
        json.dump(out, f, indent=1, ensure_ascii=False)
    print("wrote", a.out)
    print(json.dumps({k: (v.get("f1_answers_preserved") if isinstance(v, dict) else v) for k, v in checks.items()}, indent=1))


if __name__ == "__main__":
    main()
