#!/usr/bin/env python3
"""Scoring for the 2-R47 part-2 benchmark: recall@1/5/10, MRR@10, nDCG@10 with bootstrap CIs."""
from __future__ import annotations

import collections
import json
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import corpus as C  # noqa: E402

JOBS = ["J1", "J2", "J3", "J4", "J5"]
KIND_OF_PREFIX = {"program": "program", "option": "option", "doc": "doc", "config": "config",
                  "envvar": "envvar", "knob": "knob"}

KEY_SPEC = {
    # key_type: (kinds, key_fn)
    "prog": ({"program"}, lambda u: u["program"]),
    "pl": ({"option"}, lambda u: f'{u["program"]}\x00{u["label"]}'),
    "option_uid": ({"option"}, lambda u: u["uid"]),
    "doc_uid": ({"doc"}, lambda u: u["uid"]),
    "docname": ({"doc"}, lambda u: u["name"]),
    "config": ({"config"}, lambda u: u["uid"]),
    "envvar": ({"envvar"}, lambda u: u["uid"]),
}


def query_spec(gold: dict):
    """(kinds, key_type, gold_keys, label) for a query's gold dict."""
    if "programs" in gold:
        return {"program"}, "prog", set(gold["programs"]), "program"
    if "pl" in gold:
        return {"option"}, "pl", {f"{p}\x00{l}" for p, l in gold["pl"]}, "option"
    if "options" in gold:
        return {"option"}, "option_uid", set(gold["options"]), "option"
    if "docids" in gold:
        return {"doc"}, "doc_uid", {"doc:" + d for d in gold["docids"]}, "doc"
    if "docnames" in gold:
        return {"doc"}, "docname", set(gold["docnames"]), "doc-name"
    if "uids" in gold:
        ks = {KIND_OF_PREFIX[u.split(":", 1)[0]] for u in gold["uids"]}
        kt = "config" if ks == {"config"} else ("envvar" if ks == {"envvar"} else "option_uid")
        return ks, kt, set(gold["uids"]), "+".join(sorted(ks))
    raise ValueError(gold)


def load_queries(path: str, drop_j4c_pooling: bool = False):
    qs = [json.loads(l) for l in open(path)]
    out = []
    for q in qs:
        kinds, key_type, gold, label = query_spec(q["gold"])
        q = dict(q)
        q["_kinds"] = kinds
        q["_key_type"] = key_type
        q["_gold"] = gold
        q["_level"] = label
        out.append(q)
    return out


def unit_key(u: dict, key_type: str) -> str:
    return KEY_SPEC[key_type][1](u)


def bootstrap_ci(vals, n=1000, seed=47):
    vals = np.asarray(vals, dtype=np.float64)
    if len(vals) == 0:
        return [0.0, 0.0]
    rnd = np.random.default_rng(seed)
    idx = rnd.integers(0, len(vals), size=(n, len(vals)))
    m = vals[idx].mean(axis=1)
    return [round(float(np.percentile(m, 2.5)), 4), round(float(np.percentile(m, 97.5)), 4)]


def metrics_from_ranks(ranks):
    r = np.asarray(ranks, dtype=np.float64)
    hit = np.isfinite(r)
    r_safe = np.where(hit, r, 1e9)
    out = {
        "n": int(len(r)),
        "recall@1": round(float(np.mean(r_safe <= 1)), 4),
        "recall@5": round(float(np.mean(r_safe <= 5)), 4),
        "recall@10": round(float(np.mean(r_safe <= 10)), 4),
        "mrr@10": round(float(np.mean(np.where(r_safe <= 10, 1.0 / r_safe, 0.0))), 4),
        "ndcg@10": round(float(np.mean(np.where(r_safe <= 10, 1.0 / np.log2(r_safe + 1), 0.0))), 4),
    }
    out["ci95_recall@5"] = bootstrap_ci((r_safe <= 5).astype(float))
    out["ci95_ndcg@10"] = bootstrap_ci(np.where(r_safe <= 10, 1.0 / np.log2(r_safe + 1), 0.0))
    return out


def score_index(M: np.ndarray, entry_uids: list[str], units_by_uid: dict, queries: list[dict],
                raw: bool = False):
    """M: (n_entries, dim) L2-normalised, aligned to entry_uids (a uid may have >1 entry, C2);\"\"\"
    returns {job: {"overall":..., "by_source":..., "by_level":...}}."""
    res = {}
    # group queries by (job, kinds, key_type)
    groups = collections.defaultdict(list)
    for q in queries:
        groups[(q["job"], tuple(sorted(q["_kinds"])), q["_key_type"])].append(q)
    ranks_by_job = collections.defaultdict(dict)  # job -> qid -> rank
    for (job, kinds, key_type), qlist in groups.items():
        rows = np.array([i for i, u in enumerate(entry_uids) if units_by_uid[u]["kind"] in kinds])
        if len(rows) == 0:
            continue
        u_ids_k = [entry_uids[i] for i in rows]
        Mk = M[rows]
        keys = [unit_key(units_by_uid[u], key_type) for u in u_ids_k]
        # group columns by key
        by_key = collections.defaultdict(list)
        for j, k in enumerate(keys):
            by_key[k].append(j)
        knames = sorted(by_key)
        kidx = {k: i for i, k in enumerate(knames)}
        # map col -> key-row for reduceat: sort cols by key row
        col_keyrow = np.array([kidx[k] for k in keys], dtype=np.int64)
        order = np.argsort(col_keyrow, kind="stable")
        sorted_keyrow = col_keyrow[order]
        starts = np.searchsorted(sorted_keyrow, np.arange(len(knames)))
        qv = np.array([q["_qvec"] for q in qlist], dtype=np.float32)  # (n_q, dim)
        S = (Mk[order] @ qv.T)  # (n_units_k, n_q)
        K = np.maximum.reduceat(S, starts, axis=0)  # (n_keys, n_q)
        for qi, q in enumerate(qlist):
            ks = K[:, qi]
            gold = q["_gold"]
            best = np.inf
            gold_rows = [kidx[g] for g in gold if g in kidx]
            if gold_rows:
                gscore = ks[gold_rows].max()
                # rank = 1 + number of keys scoring strictly above (ties broken by count)
                rank = 1 + int(np.sum(ks > gscore))
                best = float(rank)
            ranks_by_job[job][q["qid"]] = (q, best)
    for job in JOBS:
        items = list(ranks_by_job[job].values())
        if not items:
            continue
        ranks = [r for _, r in items]
        d = {"overall": metrics_from_ranks(ranks)}
        by_src = collections.defaultdict(list)
        by_lvl = collections.defaultdict(list)
        for q, r in items:
            by_src[q["source"]].append(r)
            by_lvl[q["_level"]].append(r)
        d["by_source"] = {k: metrics_from_ranks(v) for k, v in sorted(by_src.items())}
        d["by_level"] = {k: metrics_from_ranks(v) for k, v in sorted(by_lvl.items())}
        d["by_family"] = {}
        fams = collections.defaultdict(list)
        for q, r in items:
            fams[q.get("family") or "none"].append(r)
        for k, v in sorted(fams.items()):
            d["by_family"][k] = {"n": len(v), "recall@5": round(float(np.mean(np.where(np.isfinite(v), np.asarray(v) <= 5, False))), 4)}
        if raw:
            d["ranks"] = {qid: (None if not np.isfinite(r) else int(r)) for qid, (_, r) in ranks_by_job[job].items()}
        res[job] = d
    return res


def topk_pools(M: np.ndarray, entry_uids: list[str], units_by_uid: dict, queries: list[dict],
               k: int = 50, jobs=("J1", "J2", "J3")):
    """Key-level top-k pools per query: [(key, score, unit_uid)] for reranking."""
    out = {}
    groups = collections.defaultdict(list)
    for q in queries:
        if q["job"] in jobs and "programs" in q["gold"] or (q["job"] in jobs and q["gold"].keys() & {"pl", "docids", "docnames"}):
            groups[(q["job"], tuple(sorted(q["_kinds"])), q["_key_type"])].append(q)
    for (job, kinds, key_type), qlist in groups.items():
        rows = np.array([i for i, u in enumerate(entry_uids) if units_by_uid[u]["kind"] in kinds])
        u_ids_k = [entry_uids[i] for i in rows]
        Mk = M[rows]
        keys = [unit_key(units_by_uid[u], key_type) for u in u_ids_k]
        knames = sorted(set(keys))
        kidx = {kk: i for i, kk in enumerate(knames)}
        S = Mk @ np.array([q["_qvec"] for q in qlist], dtype=np.float32).T
        # argmax unit per key per query
        col_keyrow = np.array([kidx[kk] for kk in keys])
        for qi, q in enumerate(qlist):
            s = S[:, qi]
            order = np.argsort(-s)
            seen, pool = set(), []
            for j in order:
                kr = int(col_keyrow[j])
                if kr in seen:
                    continue
                seen.add(kr)
                pool.append((knames[kr], float(s[j]), u_ids_k[j]))
                if len(pool) >= k:
                    break
            out[q["qid"]] = pool
    return out
