#!/usr/bin/env python3
"""probes/capabilities/capcensus_plan.py — the DEVELOPMENT + ENGINE census PLAN (2-R75, part 3).

Not a census: the candidate verb sets, each with its capability id, the counterpart tools, and
whether the counterpart is present in the captured dev / baseline card stores (ledger subjects).
Writes docs/2-research/data/program-surface/CAPCENSUS-plan-2R75.json (schema capcensus-plan/1).
"""
from __future__ import annotations

import json
import os
import re
import sqlite3
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import capcensus_src as S  # noqa: E402

REPO = os.path.dirname(os.path.dirname(os.path.abspath(HERE)))
OUT = os.path.join(REPO, "docs", "2-research", "data", "program-surface", "CAPCENSUS-plan-2R75.json")
DB = os.path.join(REPO, "data", "claims", "claims.db")


def names(c, source):
    out = set()
    for (s,) in c.execute("select distinct subject from claims where source_id=? and predicate='has_summary'", (source,)):
        p = s.split(":")
        if len(p) >= 3:
            out.add(p[2])
    return out


def main():
    c = sqlite3.connect(DB).cursor()
    dev, base = names(c, "cards-development"), names(c, "cards")
    dev_sub = {}
    for (s,) in c.execute("select subject from claims where source_id='cards-development' and predicate='has_subcommand'"):
        dev_sub[s.split(":")[2]] = dev_sub.get(s.split(":")[2], 0) + 1
    cli = open(os.path.join(REPO, "claims", "cli.py")).read()

    def tool_base(t):
        t = t.split()[0]
        return t

    dev_out = []
    for verb, cap, definition, tools in S.DEV_VERBS:
        present = [t for t in tools if tool_base(t) in dev]
        dev_out.append({"verb": verb, "capability": cap, "definition": definition, "tools": tools,
                        "tools_present_dev": present, "tools_present_baseline": [t for t in tools if tool_base(t) in base],
                        "subcommand_nodes_dev": sum(dev_sub.get(tool_base(t), 0) for t in tools)})
    eng_out = []
    for verb, cap, definition, tools in S.ENGINE_VERBS:
        implemented = all(("add_parser(\"%s\"" % t.split()[-1]) in cli for t in tools if t.startswith("claims/cli.py ")) \
            if any(t.startswith("claims/cli.py") for t in tools) else False
        eng_out.append({"verb": verb, "capability": cap, "definition": definition, "tools": tools,
                        "status": "implemented" if implemented else "planned"})
    union_nodes = sum(dev_sub.get(t, 0) for t in set(tool_base(t) for _, _, _, tools in S.DEV_VERBS for t in tools))
    doc = {"schema": "capcensus-plan/1", "round": "2-R75", "protocol": "34 (v0.1 §4.1 development/engine rows)",
           "generated_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
           "development": {"verbs": len(dev_out), "candidates": dev_out,
                           "distinct_tools_touched": len(set(tool_base(t) for _, _, _, tools in S.DEV_VERBS for t in tools)),
                           "distinct_subcommand_nodes_dev": union_nodes,
                           "universe_note": "cards-development 13,586 program records + 5,025 sub-command nodes; git 1,426 nodes",
                           "next": "builder: same extract() over data/cards-development + the dev subcommand nodes; confirm against dev docs; protocol 23 subcommands already built (2-R74)"},
           "engine": {"verbs": len(eng_out), "candidates": eng_out,
                      "universe_note": "claims/cli.py verbs (add, query, stats, validate), 39 claimlib predicates, 16 subject classes, protocol 24 graph query catalogue, protocol 31 §7 resolver rules",
                      "next": "one small JSON + claims once the graph query layer is exposed"}}
    with open(OUT, "w", encoding="utf-8") as fh:
        json.dump(doc, fh, indent=1, ensure_ascii=False)
    print(json.dumps({"out": os.path.relpath(OUT, REPO), "dev_verbs": len(dev_out),
                      "dev_tools_present": sum(len(x["tools_present_dev"]) for x in dev_out),
                      "dev_sub_nodes": sum(x["subcommand_nodes_dev"] for x in dev_out),
                      "engine_verbs": len(eng_out), "engine_implemented": sum(1 for x in eng_out if x["status"] == "implemented")}, indent=1))


if __name__ == "__main__":
    main()
