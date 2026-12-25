#!/usr/bin/env python3
"""15k slice of the benchmark sample for the expensive STANDARD-tier model (Qwen3-Embedding-0.6B).

Contains every query-gold unit (so recall stays measurable), all programs / config / env / knobs
(the J1, J4-G4c pool), plus a deterministic md5 sample of options and docs.  Other models are
re-scored on the same slice so the Qwen3 row is directly comparable.
"""
from __future__ import annotations

import collections
import hashlib
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import corpus as C  # noqa: E402

SLICE = os.path.join(C.EMB_DIR, "slice.json")


def bucket(uid):
    return int(hashlib.md5(("slice" + uid).encode()).hexdigest()[:8], 16) % 1000


def main():
    units = C.load_units()
    sample = set(json.load(open(os.path.join(C.EMB_DIR, "sample.json")))["uids"])
    qs = [json.loads(l) for l in open(os.path.join(C.EMB_DIR, "qsents.jsonl"))]
    by_pl, by_doc = collections.defaultdict(list), collections.defaultdict(list)
    for u in units:
        if u["kind"] == "option":
            by_pl[(u["program"], u["label"])].append(u["uid"])
        elif u["kind"] == "doc":
            by_doc[u["name"]].append(u["uid"])
    gold = {"option": set(), "doc": set(), "program": set(), "other": set()}
    for q in qs:
        g = q["gold"]
        for p in g.get("programs", []):
            gold["program"].add(p)
        for pl in g.get("pl", []):
            gold["option"].update(by_pl.get(tuple(pl), []))
        for o in g.get("options", []):
            gold["option"].add(o)
        for d in g.get("docids", []):
            gold["doc"].add("doc:" + d)
        for nm in g.get("docnames", []):
            gold["doc"].update(by_doc.get(nm, []))
        for uid in g.get("uids", []):
            gold["other"].add(uid)
    sel = []
    for u in units:
        if u["uid"] not in sample:
            continue
        k = u["kind"]
        if k in ("program", "config", "envvar", "knob"):
            sel.append(u["uid"])
        elif k == "option":
            if u["uid"] in gold["option"] or bucket(u["uid"]) < 75:  # 7.5 %
                sel.append(u["uid"])
        elif k == "doc":
            if u["uid"] in gold["doc"] or bucket(u["uid"]) < 33:  # 3.3 %
                sel.append(u["uid"])
    sel = sorted(set(sel))
    meta = {"n_units": len(sel), "by_kind": dict(collections.Counter(
        next(x for x in units if x["uid"] == uid)["kind"] for uid in sel))}
    json.dump({"meta": meta, "uids": sel}, open(SLICE, "w"))
    print(json.dumps(meta))


if __name__ == "__main__":
    main()
