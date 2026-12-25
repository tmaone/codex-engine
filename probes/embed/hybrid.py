#!/usr/bin/env python3
"""Dense + sparse (TF-IDF) hybrid on the benchmark sample  (2-R47c follow-up).

Dense arm: bge-small-en-v1.5 index (idx/bge-small__main.npz).  Sparse arm: TF-IDF (unigram +
bigram, 8,192 features, L2-normalised) over the same unit texts — the same construction as the
incumbent fallback in probes/graph/embed.py.  Fusion: per-query min-max normalised key scores,
h = a*dense + (1-a)*sparse.  Writes data/emb/hybrid.json.
"""
from __future__ import annotations

import argparse
import collections
import importlib.util
import json
import os
import sys
import time

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import corpus as C  # noqa: E402
import score as S  # noqa: E402
import run_bench  # noqa: E402

spec = importlib.util.spec_from_file_location("graph_embed", os.path.join(HERE, "..", "graph", "embed.py"))
graph_embed = importlib.util.module_from_spec(spec)
spec.loader.exec_module(graph_embed)

IDX = os.path.join(C.EMB_DIR, "idx")


def fit_tfidf(texts, max_features=8192):
    toks = [graph_embed.tfidf_tokens(t) for t in texts]
    df = collections.Counter()
    for ts in toks:
        df.update(set(ts))
    top = sorted(df.items(), key=lambda kv: (-kv[1], kv[0]))[:max_features]
    vocab = {t: i for i, (t, _) in enumerate(sorted(top))}
    n = len(texts)
    idf = np.ones(len(vocab), dtype=np.float32)
    for t, i in vocab.items():
        idf[i] = float(np.log((1 + n) / (1 + df[t])) + 1.0)
    post_docs = collections.defaultdict(list)
    post_w = collections.defaultdict(list)
    for di, ts in enumerate(toks):
        cnt = collections.Counter(vocab[t] for t in ts if t in vocab)
        if not cnt:
            continue
        ws = {ti: c * idf[ti] for ti, c in cnt.items()}
        norm = np.sqrt(sum(w * w for w in ws.values())) or 1.0
        for ti, w in ws.items():
            post_docs[ti].append(di)
            post_w[ti].append(w / norm)
    post = {ti: (np.array(post_docs[ti], dtype=np.int32), np.array(post_w[ti], dtype=np.float32))
            for ti in post_docs}
    return vocab, idf, post, n


def sparse_query(q, vocab, idf, post, n, top=4000):
    toks = graph_embed.tfidf_tokens(q)
    cnt = collections.Counter(vocab[t] for t in toks if t in vocab)
    if not cnt:
        return np.zeros(n, dtype=np.float32)
    ws = {ti: c * idf[ti] for ti, c in cnt.items()}
    norm = np.sqrt(sum(w * w for w in ws.values())) or 1.0
    s = np.zeros(n, dtype=np.float32)
    for ti, w in ws.items():
        if ti in post:
            d, ww = post[ti]
            s[d] += (w / norm) * ww
    return s


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--retriever", default="bge-small")
    ap.add_argument("--tag", default="main")
    ap.add_argument("--variant", default="C0,O2,D2,E0,K0")
    ap.add_argument("--alphas", default="0.3,0.5,0.7")
    args = ap.parse_args()
    variant = run_bench.parse_variant(args.variant)
    units = C.load_units()
    by = {u["uid"]: u for u in units}
    sample = json.load(open(os.path.join(C.EMB_DIR, "sample.json")))
    eu, texts = run_bench.build_entries(sample["uids"], by, variant)
    d = np.load(os.path.join(IDX, f"{args.retriever}__{args.tag}.npz"), allow_pickle=True)
    assert list(d["entry_uids"]) == eu, "entry order mismatch"
    Md = d["vectors"]
    queries = S.load_queries(os.path.join(C.EMB_DIR, "qsents.jsonl"))
    qd = d["qvecs"]
    t0 = time.time()
    vocab, idf, post, n = fit_tfidf(texts)
    print(f"tfidf fit {time.time()-t0:.1f}s vocab={len(vocab)} postings={sum(len(v[0]) for v in post.values())}")
    # sparse scores for all queries: (n_q, n_entries)
    t0 = time.time()
    Ss_all = np.zeros((len(queries), n), dtype=np.float32)
    for qi, q in enumerate(queries):
        Ss_all[qi] = sparse_query(q["query"], vocab, idf, post, n)
    print(f"sparse scoring {time.time()-t0:.1f}s")
    alphas = [float(a) for a in args.alphas.split(",")]

    groups = collections.defaultdict(list)
    for qi, q in enumerate(queries):
        groups[(q["job"], tuple(sorted(q["_kinds"])), q["_key_type"])].append(qi)
    ranks = {f"alpha{a}": collections.defaultdict(dict) for a in alphas}
    ranks["dense"] = collections.defaultdict(dict)
    ranks["sparse"] = collections.defaultdict(dict)
    for (job, kinds, key_type), qidx in groups.items():
        rows = np.array([i for i, u in enumerate(eu) if by[u]["kind"] in kinds])
        uids_k = [eu[i] for i in rows]
        keys = [S.unit_key(by[u], key_type) for u in uids_k]
        knames = sorted(set(keys))
        kidx = {k: i for i, k in enumerate(knames)}
        col_kr = np.array([kidx[k] for k in keys])
        order = np.argsort(col_kr, kind="stable")
        starts = np.searchsorted(col_kr[order], np.arange(len(knames)))
        Sd = Md[rows][order] @ qd[np.array(qidx)].T  # (n_rows, n_q)
        Ss = Ss_all[np.array(qidx)][:, rows][:, order].T  # (n_rows, n_q)
        Kd = np.maximum.reduceat(Sd, starts, axis=0)
        Ks = np.maximum.reduceat(Ss, starts, axis=0)
        lo_d, ptp_d = Kd.min(0), np.ptp(Kd, axis=0) + 1e-9
        lo_s, ptp_s = Ks.min(0), np.ptp(Ks, axis=0) + 1e-9
        Kdn = (Kd - lo_d) / ptp_d
        Ksn = (Ks - lo_s) / ptp_s

        def ranks_for(K, name):
            for j, qi in enumerate(qidx):
                q = queries[qi]
                gold_rows = [kidx[g] for g in q["_gold"] if g in kidx]
                if not gold_rows:
                    ranks[name][job][q["qid"]] = np.inf
                    continue
                gs = K[gold_rows, j].max()
                ranks[name][job][q["qid"]] = float(1 + np.sum(K[:, j] > gs))
        ranks_for(Kd, "dense")
        ranks_for(Ks, "sparse")
        for a in alphas:
            ranks_for(a * Kdn + (1 - a) * Ksn, f"alpha{a}")
    out = {}
    for name, jobs in ranks.items():
        out[name] = {}
        for job, dct in jobs.items():
            out[name][job] = S.metrics_from_ranks(list(dct.values()))
    json.dump({"retriever": args.retriever, "variant": variant, "n_entries": n,
               "tfidf_features": len(vocab), "alphas": alphas, "results": out},
              open(os.path.join(C.EMB_DIR, "hybrid.json"), "w"), indent=1)
    for name in out:
        print(name, " ".join(f"{j}:r5={out[name][j]['recall@5']:.3f}/ndcg={out[name][j]['ndcg@10']:.3f}"
                             for j in S.JOBS if j in out[name]))


if __name__ == "__main__":
    main()
