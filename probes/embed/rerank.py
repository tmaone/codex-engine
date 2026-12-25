#!/usr/bin/env python3
"""Reranker comparison on top-50 pools of the best retriever (2-R47 part 2).

  python3 probes/embed/rerank.py --retriever bge-small --tag main --variant C1,O2,D3,E0,K0

Pools: key-level top-50 for J1 (program), J2 (option), J3 (doc page), 100 queries per job
(deterministic every-k-th) to bound rerank time.  Rerankers: bge-reranker-v2-m3 ONNX int8
(control) and Qwen3-Reranker-0.6B GGUF Q8_0 (llama.cpp /v1/rerank).
Writes data/emb/rerank.json.
"""
from __future__ import annotations

import argparse
import collections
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
import run_bench  # noqa: E402

IDX = os.path.join(C.EMB_DIR, "idx")
PER_JOB = 100
K = 50


def ndcg10(order, gold):
    dcg = 0.0
    for i, k in enumerate(order[:10]):
        if k in gold:
            dcg += 1.0 / np.log2(i + 2)
    return dcg


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--retriever", default="bge-small")
    ap.add_argument("--tag", default="main")
    ap.add_argument("--variant", default="C1,O2,D3,E0,K0")
    ap.add_argument("--k", type=int, default=K)
    ap.add_argument("--jobs", default="J1,J2,J3")
    ap.add_argument("--per-job", type=int, default=PER_JOB)
    ap.add_argument("--rerankers", default="bge-reranker,qwen3-reranker")
    ap.add_argument("--out", default="rerank.json")
    args = ap.parse_args()

    variant = run_bench.parse_variant(args.variant)
    units = C.load_units()
    by = {u["uid"]: u for u in units}
    queries = S.load_queries(os.path.join(C.EMB_DIR, "qsents.jsonl"))
    d = np.load(os.path.join(IDX, f"{args.retriever}__{args.tag}.npz"), allow_pickle=True)
    M = d["vectors"]
    entry_uids = list(d["entry_uids"])
    qmap = {q["qid"]: v for q, v in zip(queries, d["qvecs"])}
    for q in queries:
        q["_qvec"] = qmap[q["qid"]]
    jobs = tuple(args.jobs.split(","))
    pools = S.topk_pools(M, entry_uids, by, queries, k=args.k, jobs=jobs)
    # deterministic subset
    sel = []
    byjob = collections.defaultdict(list)
    for q in queries:
        if q["qid"] in pools:
            byjob[q["job"]].append(q)
    for j in jobs:
        lst = byjob[j]
        step = max(1, len(lst) // args.per_job)
        sel.extend(lst[::step][:args.per_job])
    print(f"rerank {len(sel)} queries x {args.k} candidates = {len(sel)*args.k} pairs")

    # doc text per pool item = the indexed unit text of the winning variant
    text_of = {}

    def utext(uid):
        if uid not in text_of:
            text_of[uid] = C.clamp(C.variant_texts(by[uid], variant[by[uid]["kind"]])[0])
        return text_of[uid]

    out = {"retriever": args.retriever, "tag": args.tag, "variant": variant, "k": args.k,
           "per_job": args.per_job, "n_queries": len(sel), "rerankers": {}}
    base_stats = collections.defaultdict(lambda: {"n": 0, "ndcg": 0.0, "r1": 0, "r5": 0, "r10": 0,
                                                  "gold_in_pool": 0, "by_job": collections.defaultdict(list)})
    for q in sel:
        pool = pools[q["qid"]]
        gold = q["_gold"]
        order = [k for k, _, _ in pool]
        b = base_stats[q["job"]]
        b["n"] += 1
        b["ndcg"] += ndcg10(order, gold)
        b["r1"] += order[:1][0] in gold if order else 0
        b["r5"] += any(k in gold for k in order[:5])
        b["r10"] += any(k in gold for k in order[:10])
        b["gold_in_pool"] += any(k in gold for k in order)
        b["by_job"][q["job"]].append(ndcg10(order, gold))
    base = {}
    for j, b in base_stats.items():
        base[j] = {"n": b["n"], "ndcg@10": round(b["ndcg"] / b["n"], 4),
                   "recall@1": round(b["r1"] / b["n"], 4), "recall@5": round(b["r5"] / b["n"], 4),
                   "recall@10": round(b["r10"] / b["n"], 4),
                   "gold_in_pool": round(b["gold_in_pool"] / b["n"], 4)}
    out["baseline"] = base
    print("baseline", json.dumps(base))

    for rname in args.rerankers.split(","):
        rr = models.build(rname)
        # sanity: the correct passage must outrank an unrelated one on 6 fixed pairs
        san = [("count the number of lines in a file", "print newline, word and byte counts for each file", "compile a C source file with gcc"),
               ("show what a process has open", "list open files of a process", "sort lines of text"),
               ("change file permissions", "change file mode bits of a file or directory", "print the current date"),
               ("compress an archive", "create and manipulate tar archives", "show network interfaces"),
               ("show free disk space", "report file system space usage", "translate characters"),
               ("print the last lines of a file", "output the last part of files", "set the system hostname")]
        ok = 0
        for qq, good, bad in san:
            s = rr.score([(qq, good), (qq, bad)])
            ok += int(s[0] > s[1])
        sanity = {"n": len(san), "correct_ranked_above": ok}
        t_all = time.time()
        n_pairs = 0
        res = collections.defaultdict(lambda: collections.defaultdict(list))
        top1_change = 0
        for q in sel:
            pool = pools[q["qid"]]
            gold = q["_gold"]
            docs = [utext(uid) for _, _, uid in pool]
            pairs = [(q["query"], t) for t in docs]
            t0 = time.time()
            sc = rr.score(pairs)
            dt = time.time() - t0
            n_pairs += len(pairs)
            order_before = [k for k, _, _ in pool]
            order_after = [pool[i][0] for i in np.argsort(-sc, kind="stable")]
            res[q["job"]]["ndcg"].append(ndcg10(order_after, gold))
            res[q["job"]]["r1"].append(order_after[:1][0] in gold if order_after else 0)
            res[q["job"]]["r5"].append(any(k in gold for k in order_after[:5]))
            res[q["job"]]["r10"].append(any(k in gold for k in order_after[:10]))
            res[q["job"]]["ms"].append(1000 * dt / len(pairs))
            top1_change += int(order_before[:1] != order_after[:1])
        total_s = time.time() - t_all
        per_job = {}
        all_ndcg = []
        for j, v in res.items():
            per_job[j] = {"n": len(v["ndcg"]),
                          "ndcg@10": round(float(np.mean(v["ndcg"])), 4),
                          "recall@1": round(float(np.mean(v["r1"])), 4),
                          "recall@5": round(float(np.mean(v["r5"])), 4),
                          "recall@10": round(float(np.mean(v["r10"])), 4),
                          "delta_ndcg@10": round(float(np.mean(v["ndcg"])) - base[j]["ndcg@10"], 4),
                          "ms_per_pair_p50": round(float(np.median(v["ms"])), 1)}
            all_ndcg.extend(v["ndcg"])
        out["rerankers"][rname] = {
            "name": rr.name, "kind": rr.kind, "size_bytes": int(rr.size_bytes),
            "sanity": sanity, "valid": bool(ok >= 5),
            "n_pairs": n_pairs, "total_seconds": round(total_s, 1),
            "ms_per_pair_wall": round(1000 * total_s / max(1, n_pairs), 1),
            "pairs_per_s": round(n_pairs / max(total_s, 1e-9), 1),
            "top1_change_rate": round(top1_change / len(sel), 4),
            "ndcg@10_all": round(float(np.mean(all_ndcg)), 4),
            "by_job": per_job,
        }
        print(rname, json.dumps({k: v for k, v in out["rerankers"][rname].items() if k != "by_job"}))
        rr.close()
    json.dump(out, open(os.path.join(C.EMB_DIR, args.out), "w"), indent=1)


if __name__ == "__main__":
    main()
