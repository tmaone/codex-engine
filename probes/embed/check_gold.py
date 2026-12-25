#!/usr/bin/env python3
"""Verify every query gold maps to an existing corpus unit (unit-keyed golds only)."""
import collections, json, os, sys
HERE = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, HERE)
import corpus as C, score as S
units = C.load_units(); by = {u["uid"]: u for u in units}
qs = S.load_queries(os.path.join(C.EMB_DIR, "qsents.jsonl"))
progs = {u["name"] for u in units if u["kind"] == "program"}
pls = {(u["program"], u["label"]) for u in units if u["kind"] == "option"}
names = {u["name"] for u in units if u["kind"] == "doc"}
miss = collections.Counter(); tot = collections.Counter()
for q in qs:
    tot[q["job"]] += 1
    g = q["gold"]
    ok = True
    if "programs" in g:
        ok = any(p in progs for p in g["programs"])
    elif "pl" in g:
        ok = any((p, l) in pls for p, l in g["pl"])
    elif "options" in g or "uids" in g:
        ok = any(x in by for x in g.get("options", g.get("uids", [])))
    elif "docids" in g:
        ok = any("doc:" + d in by for d in g["docids"])
    elif "docnames" in g:
        ok = any(n in names for n in g["docnames"])
    if not ok:
        miss[(q["job"], q["source"])] += 1
print("missing gold:", dict(miss), "of", dict(tot))
for q in qs:
    if q["job"] == "J5":
        print("J5 sample:", q["qid"], q["query"], list(q["_gold"])[:2], list(q["_gold"])[0] in by)
        break
