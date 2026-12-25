#!/usr/bin/env python3
"""Held-out variant choice for programs: per-source J1 metrics for C0-C3 (bge-small).

EMB-bmark.json: the unit-variant choice is made on RUNTIME/LINGUAL only, then frozen.
G1/G1h queries are generated from the card's synopsis, so choosing C3 (synopsis only) on G1
would be circular; this script reports the per-source breakdown.
"""
import collections, json, os, sys
import numpy as np
HERE = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, HERE)
import corpus as C, score as S, models, variant_sweep as V, run_bench

units = C.load_units(); by = {u["uid"]: u for u in units}
queries = S.load_queries(os.path.join(C.EMB_DIR, "qsents.jsonl"))
q1 = [q for q in queries if q["job"] == "J1" and q["_key_type"] == "prog"]
# same probe as variant_sweep
import hashlib
gold_progs = {p for q in queries for p in q["gold"].get("programs", [])}
pool = sorted([u["uid"] for u in units if u["kind"] == "program"], key=V.bucket)
uids = sorted((set(pool[:3000]) | {u["uid"] for u in units if u["kind"] == "program" and u["name"] in gold_progs}) & set(by))
m = models.build("bge-small")
qv = m.embed_queries([q["query"] for q in q1])
for q, v in zip(q1, qv):
    q["_qvec"] = v
out = {}
for var in ("C0", "C1", "C2", "C3"):
    eu, texts = [], []
    for uid in uids:
        for t in C.variant_texts(by[uid], var):
            eu.append(uid); texts.append(C.clamp(t))
    M = m.embed_docs(texts)
    res = S.score_index(M, eu, by, q1, raw=False)["J1"]
    out[var] = {"overall": res["overall"], "by_source": res["by_source"]}
    print(var, "overall", res["overall"]["recall@5"], res["overall"]["ndcg@10"],
          "| " + " ".join(f"{k}:{v['recall@5']:.3f}/{v['ndcg@10']:.3f}" for k, v in res["by_source"].items()))
# held-out score: RUNTIME + LINGUAL only
for var, d in out.items():
    bs = d["by_source"]
    n = sum(bs[k]["n"] for k in ("RUNTIME", "LINGUAL") if k in bs)
    r5 = sum(bs[k]["recall@5"] * bs[k]["n"] for k in ("RUNTIME", "LINGUAL") if k in bs) / n
    nd = sum(bs[k]["ndcg@10"] * bs[k]["n"] for k in ("RUNTIME", "LINGUAL") if k in bs) / n
    d["heldout_runtime_lingual"] = {"n": n, "recall@5": round(r5, 4), "ndcg@10": round(nd, 4)}
    print(var, "heldout RUNTIME+LINGUAL", d["heldout_runtime_lingual"])
json.dump(out, open(os.path.join(C.EMB_DIR, "variants_program_by_source.json"), "w"), indent=1)
m.close()
