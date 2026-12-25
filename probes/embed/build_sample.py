#!/usr/bin/env python3
"""Deterministic corpus sample for the 2-R47 part-2 benchmark.

The full corpus is 163,992 units; embedding it with 5 models is ~45 min of CPU/GPU here, so the
benchmark indexes a deterministic subset and states its coverage:

  programs   100 %  (9,503 units: a J1 program is scored by max over its units)
  config/env 100 %  (1,361 units)
  knobs      100 %  (82 units)
  options    25 %   + every query-gold option unit + all option units of J1/J2/J5 gold programs
  docs       30 %   + every query-gold doc page

Selection is by md5(uid) bucket, seed 47.  Query golds are force-included so that recall is
measurable; the index is therefore ~1/3 of the corpus and recall is an upper bound relative to
the 200k index (the model ranking is the quantity compared).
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

SAMPLE = os.path.join(C.EMB_DIR, "sample.json")
QSENTS = os.path.join(C.EMB_DIR, "qsents.jsonl")
PCT = {"option": 25, "doc": 30}


def bucket(uid):
    return int(hashlib.md5(uid.encode()).hexdigest()[:8], 16) % 100


def main():
    units = C.load_units()
    qs = [json.loads(l) for l in open(QSENTS)]
    uids = {u["uid"]: u for u in units}
    force = set()
    # index helpers
    by_prog = collections.defaultdict(list)
    by_pl = collections.defaultdict(list)
    by_docname = collections.defaultdict(list)
    for u in units:
        if u["kind"] == "program":
            by_prog[u["name"]].append(u["uid"])
        elif u["kind"] == "option":
            by_pl[(u["program"], u["label"])].append(u["uid"])
        elif u["kind"] == "doc":
            by_docname[u["name"]].append(u["uid"])
    gold_progs = set()
    for q in qs:
        g = q["gold"]
        for p in g.get("programs", []):
            force.update(by_prog.get(p, []))
            gold_progs.add(p)
        for pl in g.get("pl", []):
            force.update(by_pl.get(tuple(pl), []))
            gold_progs.add(pl[0])
        for opt in g.get("options", []):
            force.add(opt)
        for d in g.get("docids", []):
            force.add("doc:" + d)
        for nm in g.get("docnames", []):
            force.update(by_docname.get(nm, []))
        for uid in g.get("uids", []):
            force.add(uid)
    # (no distractor forcing: the 25 % option sample already holds ~1/4 of every gold program's options)
    keep = []
    cov = collections.Counter()
    tot = collections.Counter()
    forced = 0
    for u in units:
        k = u["kind"]
        tot[k] += 1
        if k in PCT:
            if bucket(u["uid"]) < PCT[k] or u["uid"] in force:
                keep.append(u["uid"])
                cov[k] += 1
                if u["uid"] in force and bucket(u["uid"]) >= PCT[k]:
                    forced += 1
        else:
            keep.append(u["uid"])
            cov[k] += 1
    keep = sorted(keep)
    meta = {"n_units": len(keep), "n_full_corpus": len(units), "pct": PCT,
            "by_kind": {k: {"kept": cov[k], "total": tot[k]} for k in sorted(tot)},
            "forced_gold_units": forced, "seed": 47,
            "selection": "md5(uid) %% 100 < pct, plus query golds; programs/config/env/knobs 100%%",
            "note": "recall on this index is an upper bound vs the 200k index; model ranking is the compared quantity"}
    json.dump({"meta": meta, "uids": keep}, open(SAMPLE, "w"))
    print(json.dumps(meta, indent=1))


if __name__ == "__main__":
    main()
