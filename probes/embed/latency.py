#!/usr/bin/env python3
"""Quiet latency pass for one model: query embed p50/p95, search over the saved index, e2e.

  python3 probes/embed/latency.py --model bge-small --tag main
Writes the `latency` block into data/emb/idx/<model>__<tag>.json.
"""
import argparse, json, os, statistics, sys, time
import numpy as np
HERE = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, HERE)
import corpus as C, score as S, models

IDX = os.path.join(C.EMB_DIR, "idx")
ap = argparse.ArgumentParser()
ap.add_argument("--model", required=True)
ap.add_argument("--tag", default="main")
a = ap.parse_args()
meta = json.load(open(os.path.join(IDX, f"{a.model}__{a.tag}.json")))
d = np.load(os.path.join(IDX, f"{a.model}__{a.tag}.npz"), allow_pickle=True)
M = d["vectors"]
queries = S.load_queries(os.path.join(C.EMB_DIR, "qsents.jsonl"))
spread = queries[::max(1, len(queries) // 40)][:40]
m = models.build(a.model)
te, ts = [], []
for q in spread:
    t1 = time.perf_counter(); qv = m.embed_queries([q["query"]])[0]; t2 = time.perf_counter()
    _ = M @ qv; t3 = time.perf_counter()
    te.append(1000 * (t2 - t1)); ts.append(1000 * (t3 - t2))
lat = {"query_embed_ms_p50": round(statistics.median(te), 2),
       "query_embed_ms_p95": round(float(np.percentile(te, 95)), 2),
       "search_ms_p50": round(statistics.median(ts), 2),
       "end_to_end_ms_p50": round(statistics.median(te) + statistics.median(ts), 2),
       "search_index_entries": int(M.shape[0]), "dim": int(M.shape[1]),
       "note": "quiet machine, one query per call, warm"}
meta["latency"] = lat
json.dump(meta, open(os.path.join(IDX, f"{a.model}__{a.tag}.json"), "w"), indent=1)
print(a.model, a.tag, lat)
m.close()
