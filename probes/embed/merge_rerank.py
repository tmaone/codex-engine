#!/usr/bin/env python3
"""Merge the re-scored J3 rerank run (gold fix) into rerank.json."""
import json, os, sys
HERE = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, HERE)
import corpus as C
d = json.load(open(os.path.join(C.EMB_DIR, "rerank.json")))
j3 = json.load(open(os.path.join(C.EMB_DIR, "rerank_j3.json")))
d["baseline"]["J3"] = j3["baseline"]["J3"]
for rn in d["rerankers"]:
    if rn in j3["rerankers"]:
        d["rerankers"][rn]["by_job"]["J3"] = j3["rerankers"][rn]["by_job"]["J3"]
        d["rerankers"][rn]["n_pairs"] = 3600
        d["rerankers"][rn]["total_seconds"] = round(d["rerankers"][rn]["total_seconds"] + j3["rerankers"][rn]["total_seconds"], 1)
        d["rerankers"][rn]["ms_per_pair_wall"] = round(1000 * d["rerankers"][rn]["total_seconds"] / 3600, 1)
        d["rerankers"][rn]["pairs_per_s"] = round(3600 / d["rerankers"][rn]["total_seconds"], 1)
        nb = [d["baseline"][j]["ndcg@10"] for j in ("J1", "J2", "J3")]
        d["rerankers"][rn]["ndcg@10_all"] = round(sum(d["rerankers"][rn]["by_job"][j]["ndcg@10"] for j in ("J1", "J2", "J3")) / 3, 4)
d["baseline_ndcg@10_all"] = round(sum(d["baseline"][j]["ndcg@10"] for j in ("J1", "J2", "J3")) / 3, 4)
d["note"] = ("pools = key-level top-30 for J1/J2/J3, 40 queries per job (deterministic every-k-th); "
             "J3 re-run after the doc-gold prefix fix; jina-reranker-v3 run separately (rerank_jina.json): "
             "llama.cpp /v1/rerank scores are degenerate for the listwise model (sanity 4/6, nDCG 0.196)")
d["jina_reranker_v3"] = json.load(open(os.path.join(C.EMB_DIR, "rerank_jina.json")))["rerankers"].get("jina-reranker-v3")
json.dump(d, open(os.path.join(C.EMB_DIR, "rerank.json"), "w"), indent=1)
print(json.dumps({"baseline": d["baseline"], "baseline_all": d["baseline_ndcg@10_all"]}, indent=1))
for rn, r in d["rerankers"].items():
    print(rn, "ms/pair", r["ms_per_pair_wall"], "ndcg_all", r["ndcg@10_all"],
          {j: (v["ndcg@10"], v["delta_ndcg@10"], v["ms_per_pair_p50"]) for j, v in r["by_job"].items()})
