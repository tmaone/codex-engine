#!/usr/bin/env python3
"""Emit the markdown tables for report section 14 from the JSON deliverables."""
import json, os, sys
HERE = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, HERE)
import corpus as C
R = json.load(open(os.path.join(C.D, "EMB-results.json")))
L = json.load(open(os.path.join(C.D, "EMB-latency.json")))
B = json.load(open(os.path.join(C.D, "EMB-build.json")))
ORDER = ["bge-small", "embeddinggemma", "granite-97m", "gte-modernbert", "harrier-270m", "jina-v5-nano", "qwen3-emb"]
print("SAMPLE", R["sample"]["n_units"], "SLICE", R["slice"]["n_units"])
print()
print("| Model (engine, dim) | J1 prog r@5 / nDCG | J2 opt r@5 / nDCG | J3 doc r@5 / nDCG | J4 cfg r@5 / nDCG | J5 host r@5 / nDCG | r@1 J1/J3 |")
print("|---|---|---|---|---|---|---|")
for m in ORDER:
    x = R["models"].get(m)
    if not x or not x.get("full"):
        continue
    res = x["full"]["results"]
    cells = []
    for j in ("J1", "J2", "J3", "J4", "J5"):
        o = res[j]["overall"]
        cells.append(f"{o['recall@5']:.3f} / {o['ndcg@10']:.3f}")
    print(f"| {x['display']} ({x['engine']}, {x['dim']}) | " + " | ".join(cells) + f" | {res['J1']['overall']['recall@1']:.3f} / {res['J3']['overall']['recall@1']:.3f} |")
print()
print("| Model | J1 | J2 | J3 | J4 | J5 |")
print("|---|---|---|---|---|---|")
for m in ORDER:
    x = R["models"].get(m)
    if not x or not x.get("slice"):
        continue
    res = x["slice"]["results"]
    cells = [f"{res[j]['overall']['recall@5']:.3f}/{res[j]['overall']['ndcg@10']:.3f}" for j in ("J1","J2","J3","J4","J5")]
    print(f"| {x['display']} | " + " | ".join(cells) + " |")
print()
print("| Model | engine | dim | model MB | ms/unit | h/200k | 1024-char idx int8 @200k | q embed p50 | search p50 | e2e p50 | run | licence |")
print("|---|---|---|---|---|---|---|---|---|---|---|---|")
for m in ORDER:
    b = B["embedders"].get(m); l = L["embedders"].get(m); x = R["models"].get(m)
    if not b:
        continue
    print(f"| {b['display']} | {b['engine']} | {b['dim']} | {b['model_size_bytes']/1e6:.0f} | {b['ms_per_unit']} | {b['hours_200k_units']} | "
          f"{b['index_int8_bytes_at_200k']/1e6:.0f} MB | {l.get('query_embed_ms_p50')} ms | {l.get('search_ms_p50')} ms | {l.get('end_to_end_ms_p50')} ms | {b['run_on']} | {x['licence']} |")
print()
V = R["variant_sweep"]
for model, kinds in V.items():
    for kind, vars in kinds.items():
        for var, d in vars.items():
            print(f"variant {model} {kind} {var} r@1 {d['metrics']['recall@1']} r@5 {d['metrics']['recall@5']} ndcg {d['metrics']['ndcg@10']} ms/u {d['ms_per_unit']}")
print()
H = R.get("hybrid_dense_tfidf", {}).get("results", {})
for k, v in H.items():
    print("hybrid", k, " ".join(f"{j}:{v[j]['recall@5']}/{v[j]['ndcg@10']}" for j in ("J1","J2","J3","J4","J5")))
print()
RR = R.get("rerank", {})
print("rerank baseline", {j: (v["ndcg@10"], v["recall@1"], v["gold_in_pool"]) for j, v in RR.get("baseline", {}).items()})
for rn, r in RR.get("rerankers", {}).items():
    print(rn, r["ms_per_pair_wall"], {j: (v["ndcg@10"], v["delta_ndcg@10"], v["ms_per_pair_p50"], v["recall@1"]) for j, v in r["by_job"].items()})
