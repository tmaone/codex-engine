#!/usr/bin/env python3
"""Index + score one embedder on the 2-R47 part-2 benchmark sample.

  python3 probes/embed/run_bench.py --model bge-small --variant C1,O2,D3,E0,K0 --tag main

Writes data/emb/idx/<model>__<tag>.npz (vectors + entry uids + query vectors) and
data/emb/idx/<model>__<tag>.json (scores, latency, build).
"""
from __future__ import annotations

import argparse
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

IDX = os.path.join(C.EMB_DIR, "idx")


def parse_variant(s: str) -> dict:
    parts = s.split(",")
    v = dict(C.DEFAULT_VARIANT)
    keys = {"C": "program", "O": "option", "D": "doc", "E": "config", "K": "knob"}
    for p in parts:
        p = p.strip()
        if not p:
            continue
        v[keys[p[0]]] = p
        if p[0] == "E":
            v["envvar"] = p
    return v


def build_entries(sample_uids, units_by_uid, variant):
    entry_uids, texts = [], []
    for uid in sample_uids:
        u = units_by_uid[uid]
        v = variant[u["kind"]]
        for t in C.variant_texts(u, v):
            entry_uids.append(uid)
            texts.append(C.clamp(t))
    return entry_uids, texts


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--model", required=True)
    ap.add_argument("--variant", default="C0,O2,D3,E0,K0")
    ap.add_argument("--tag", default="main")
    ap.add_argument("--limit", type=int, default=0)
    ap.add_argument("--sample", default="sample.json")
    ap.add_argument("--latency", action="store_true")
    ap.add_argument("--no-score", action="store_true")
    args = ap.parse_args()

    os.makedirs(IDX, exist_ok=True)
    units = C.load_units()
    units_by_uid = {u["uid"]: u for u in units}
    sample = json.load(open(os.path.join(C.EMB_DIR, args.sample)))
    sample_uids = sample["uids"]
    if args.limit:
        keep = set(sample_uids[:args.limit])
        # always keep gold-bearing kinds for scoring sanity
        sample_uids = [u for u in sample_uids if u in keep]
    variant = parse_variant(args.variant)
    entry_uids, texts = build_entries(sample_uids, units_by_uid, variant)
    queries = S.load_queries(os.path.join(C.EMB_DIR, "qsents.jsonl"))

    print(f"[{args.model}] loading model ...", flush=True)
    t0 = time.time()
    m = models.build(args.model)
    t_load = time.time() - t0
    print(f"[{args.model}] {m.name} {m.kind} dim={m.dim} load={t_load:.1f}s entries={len(texts)}", flush=True)

    t0 = time.time()
    M = m.embed_docs(texts)
    t_embed = time.time() - t0
    n = len(texts)
    ms_unit = 1000 * t_embed / max(1, n)
    print(f"[{args.model}] embedded {n} entries in {t_embed:.1f}s ({ms_unit:.2f} ms/unit)", flush=True)

    # queries (all, batched) + per-query latency on a spread of 40
    qtexts = [q["query"] for q in queries]
    Q = m.embed_queries(qtexts)
    lat = {}
    if args.latency:
        import statistics
        spread = queries[::max(1, len(queries) // 40)][:40]
        ts_embed, ts_search = [], []
        for q in spread:
            t1 = time.perf_counter()
            qv = m.embed_queries([q["query"]])[0]
            t2 = time.perf_counter()
            _ = M @ qv
            t3 = time.perf_counter()
            ts_embed.append(1000 * (t2 - t1))
            ts_search.append(1000 * (t3 - t2))
        lat = {"query_embed_ms_p50": round(statistics.median(ts_embed), 2),
               "query_embed_ms_p95": round(float(np.percentile(ts_embed, 95)), 2),
               "search_ms_p50": round(statistics.median(ts_search), 2),
               "end_to_end_ms_p50": round(statistics.median(ts_embed) + statistics.median(ts_search), 2),
               "search_index_entries": n, "dim": int(M.shape[1])}
        print(f"[{args.model}] latency {lat}", flush=True)

    # persist
    np.savez_compressed(os.path.join(IDX, f"{args.model}__{args.tag}.npz"),
                        vectors=M.astype(np.float32), entry_uids=np.array(entry_uids, dtype=object),
                        qids=np.array([q["qid"] for q in queries], dtype=object),
                        qvecs=Q.astype(np.float32))
    meta = {
        "model": args.model, "name": m.name, "kind": m.kind, "dim": int(M.shape[1]),
        "variant": variant, "tag": args.tag, "n_entries": n, "n_units": len(sample_uids),
        "ms_per_unit": round(ms_unit, 3), "seconds_embed": round(t_embed, 2),
        "seconds_load": round(t_load, 2),
        "hours_200k": round(ms_unit * 200000 / 3.6e6, 2),
        "index_fp32_bytes": int(M.shape[0] * M.shape[1] * 4),
        "index_int8_bytes": int(M.shape[0] * M.shape[1]),
        "model_size_bytes": int(m.size_bytes),
        "max_len_tokens": C.MAX_CHARS and getattr(m, "max_len", 256),
        "query_prefix": m.query_prefix, "doc_prefix": m.doc_prefix,
        "note": getattr(m, "note", ""),
        "latency": lat,
        "build_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
    }
    if not args.no_score:
        for q, v in zip(queries, Q):
            q["_qvec"] = v
        res = S.score_index(M, entry_uids, units_by_uid, queries, raw=True)
        meta["results"] = res
        print(f"[{args.model}] " + " ".join(
            f"{j}:r5={res[j]['overall']['recall@5']:.3f},ndcg={res[j]['overall']['ndcg@10']:.3f}"
            for j in S.JOBS if j in res), flush=True)
    json.dump(meta, open(os.path.join(IDX, f"{args.model}__{args.tag}.json"), "w"), indent=1)
    m.close()
    print(f"[{args.model}] done", flush=True)


if __name__ == "__main__":
    main()
