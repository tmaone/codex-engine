#!/usr/bin/env python3
"""Unit-text variant sweep (EMB-bmark.json unit_variants) on a per-kind probe slice.

For each unit kind the probe slice holds every query gold of that kind plus a deterministic
md5 sample; each variant is embedded with the sweep models and scored on the kind's job.
  program  C0 C1 C2 C3   -> J1
  option   O0 O1 O2 O3   -> J2 (+J5 for the top two)
  doc      D0 D1 D2 D3 D4-> J3
  config   E0 E1         -> J4 (G4a/G4b)
Writes data/emb/variants.json.
"""
from __future__ import annotations

import argparse
import collections
import hashlib
import json
import os
import sys
import time

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import corpus as C  # noqa: E402
import score as S  # noqa: E402
import models  # noqa: E402

PROBE = {"program": 3000, "option": 8000, "doc": 4000}


def bucket(uid):
    return int(hashlib.md5(("probe" + uid).encode()).hexdigest()[:8], 16) % 1000


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--models", default="bge-small,granite-97m")
    ap.add_argument("--only", default="", help="comma list of variants to test, e.g. C0,C1,O2,D3,E0")
    ap.add_argument("--out", default="variants.json")
    args = ap.parse_args()
    only = {v.strip() for v in args.only.split(",") if v.strip()}
    units = C.load_units()
    by = {u["uid"]: u for u in units}
    queries = S.load_queries(os.path.join(C.EMB_DIR, "qsents.jsonl"))
    # gold uids per kind
    gold_uids = collections.defaultdict(set)
    haddr = collections.defaultdict(set)
    by_pl = collections.defaultdict(list)
    by_docname = collections.defaultdict(list)
    for u in units:
        if u["kind"] == "option":
            by_pl[(u["program"], u["label"])].append(u["uid"])
        elif u["kind"] == "doc":
            by_docname[u["name"]].append(u["uid"])
    for q in queries:
        g = q["gold"]
        for p in g.get("programs", []):
            gold_uids["program"].add(p)
        for pl in g.get("pl", []):
            gold_uids["option"].update(by_pl.get(tuple(pl), []))
        for o in g.get("options", []):
            gold_uids["option"].add(o)
        for d in g.get("docids", []):
            gold_uids["doc"].add("doc:" + d)
        for nm in g.get("docnames", []):
            gold_uids["doc"].update(by_docname.get(nm, []))
        for uid in g.get("uids", []):
            gold_uids[uid.split(":", 1)[0]].add(uid)
    probes = {}
    for kind, n in PROBE.items():
        pool = [u["uid"] for u in units if u["kind"] == kind]
        pool.sort(key=bucket)
        sel = set(pool[:n]) | (gold_uids[kind] if kind != "program" else set())
        if kind == "program":
            # gold_uids["program"] holds names: add every family unit of those programs
            sel |= {u["uid"] for u in units if u["kind"] == "program" and u["name"] in gold_uids["program"]}
        probes[kind] = sorted(sel & set(by))
        print(kind, "probe", len(sel), "of", len(pool))
    probes["config"] = [u["uid"] for u in units if u["kind"] == "config"]
    probes["envvar"] = [u["uid"] for u in units if u["kind"] == "envvar"]

    VAR = {"program": C.PROGRAM_VARIANTS, "option": C.OPTION_VARIANTS, "doc": C.DOC_VARIANTS,
           "config": C.CONFIG_VARIANTS}
    JOBSRC = {"program": None, "option": {"J2"}, "doc": {"J3"}, "config": {"J4"}}
    out = {}
    for mname in args.models.split(","):
        m = models.build(mname)
        out[mname] = {}
        print(f"== {m.name}", flush=True)
        for kind, variants in VAR.items():
            out[mname][kind] = {}
            # queries to score
            if kind == "config":
                ql = [q for q in queries if q["job"] == "J4" and q["source"] in ("G4a", "G4b")]
                uids = probes["config"] + probes["envvar"]
            else:
                js = JOBSRC[kind] or {"J1"}
                ql = [q for q in queries if q["job"] in js and kind in q["_kinds"]]
                if kind == "program":
                    ql = [q for q in ql if q["_key_type"] == "prog"]
                uids = probes[kind]
            qv = m.embed_queries([q["query"] for q in ql])
            for q, v in zip(ql, qv):
                q["_qvec"] = v
            for var in variants:
                if only and var not in only:
                    continue
                if kind == "program" and var == "C2":
                    entries, texts = [], []
                    eu = []
                    for uid in uids:
                        for t in C.variant_texts(by[uid], var):
                            eu.append(uid)
                            texts.append(C.clamp(t))
                else:
                    eu, texts = [], []
                    for uid in uids:
                        vs = C.variant_texts(by[uid], var)
                        eu.append(uid)
                        texts.append(C.clamp(vs[0]))
                t0 = time.time()
                M = m.embed_docs(texts)
                dt = time.time() - t0
                res = S.score_index(M, eu, by, ql, raw=False)
                job = next(iter(res))
                met = res[job]["overall"]
                out[mname][kind][var] = {"job": job, "n_entries": len(texts),
                                         "ms_per_unit": round(1000 * dt / max(1, len(texts)), 2),
                                         "metrics": met}
                print(f"  {kind:8s} {var:3s} n={len(texts):6d} ms/u={1000*dt/max(1,len(texts)):5.1f} "
                      f"r1={met['recall@1']:.3f} r5={met['recall@5']:.3f} ndcg10={met['ndcg@10']:.3f}", flush=True)
        m.close()
    json.dump(out, open(os.path.join(C.EMB_DIR, args.out), "w"), indent=1)
    print("wrote", args.out)


if __name__ == "__main__":
    main()
