#!/usr/bin/env python3
"""probes/graph/export_ops.py — package the 2-R41 graph numbers: OPS-graph.json + OPS-queries.json.

Reads data/graph/{battery,graph_build,coverage}.json and the 2-R40 battery
(docs/2-research/data/program-surface/CARDS-graph.json), writes:
  docs/2-research/data/program-surface/OPS-graph.json     nodes/edges by type, build cost
  docs/2-research/data/program-surface/OPS-queries.json   Q13–Q17 answers + Q1–Q12 regression check

Usage: python3 probes/graph/export_ops.py [--graph data/graph]
"""
from __future__ import annotations

import argparse
import json
import os
import time

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(os.path.dirname(HERE))
DATA = os.path.join(REPO, "docs", "2-research", "data", "program-surface")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--graph", default=os.path.join(REPO, "data", "graph"))
    a = ap.parse_args()
    bat = json.load(open(os.path.join(a.graph, "battery.json"), encoding="utf-8"))
    build = json.load(open(os.path.join(a.graph, "graph_build.json"), encoding="utf-8"))
    cov = json.load(open(os.path.join(a.graph, "coverage.json"), encoding="utf-8"))
    prior = json.load(open(os.path.join(DATA, "CARDS-graph.json"), encoding="utf-8"))
    cur = {b["id"]: b for b in bat["battery"]}

    graph = {"generated_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
             "graph": build["graph"], "wall_seconds": build.get("wall_seconds"),
             "semantic": build.get("semantic"), "db_bytes": build.get("db_bytes"),
             "coverage": {k: cov.get(k) for k in ("n_nodes", "n_edges", "n_operations",
                                                  "operations_by_hosts_resolved",
                                                  "operations_cross_class", "sees_also_resolved",
                                                  "programs_by_family")},
             "cards": {"cards": cov.get("cards"), "gates_pass": cov.get("gates_pass"),
                       "card_build_ms": cov.get("card_build_ms")}}
    regress = {}
    for q in ["Q%d" % i for i in range(1, 13)]:
        old = (prior["queries"].get(q) or {}).get("full_tfidf", {}).get("summary")
        new = cur[q]["summary"]
        regress[q] = {"identical_to_2_R40": old == new, "summary": new[:400]}
    queries = {"generated_at": graph["generated_at"],
               "note": "Q13–Q17 are new in 2-R41 (protocol 23 §2.14/§2.15, protocol 24 config/envvar nodes); "
                       "Q1–Q12 are the 2-R40 battery over the same store, re-run to show no regression",
               "new_queries": {}, "regression_Q1_Q12_identical": all(v["identical_to_2_R40"] for v in regress.values()),
               "regression": regress}
    for q in ("Q13", "Q14", "Q15", "Q16", "Q17"):
        b = cur[q]
        queries["new_queries"][q] = {"question": b["question"], "answer": b["result"],
                                     "summary": b["summary"], "latency_ms_median": b["latency_ms_median"],
                                     "n": len(b["result"]) if isinstance(b["result"], list) else None}
    with open(os.path.join(DATA, "OPS-graph.json"), "w", encoding="utf-8") as f:
        json.dump(graph, f, ensure_ascii=False, indent=1)
    with open(os.path.join(DATA, "OPS-queries.json"), "w", encoding="utf-8") as f:
        json.dump(queries, f, ensure_ascii=False, indent=1)
    print("wrote OPS-graph.json and OPS-queries.json; Q1-Q12 identical to 2-R40:",
          queries["regression_Q1_Q12_identical"])
    for q, v in queries["new_queries"].items():
        print(" ", q, v["latency_ms_median"], "ms |", v["summary"][:160])


if __name__ == "__main__":
    main()
