#!/usr/bin/env python3
"""T216 / ORD-212 — offline levers from a saved vectors sidecar (results/<model>.vec.npz).

MRL: truncate the stored vectors to 256/512/1024 dims (and full), renormalise, rescore dense.
No model is loaded; the sidecar is what measure.py saved (float16, normalised).
"""
from __future__ import annotations

import argparse
import json
import math
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent


def score_ranking(ranking: list[str], grades: dict[str, int], k: int = 10) -> dict:
    top = ranking[:k]
    judged = {d for d, g in grades.items() if g >= 1}
    out = {}
    for kk in (1, 5, 10, 50):
        out[f"recall@{kk}"] = len(set(ranking[:kk]) & judged) / max(1, len(judged))
    rr = 0.0
    for rank, d in enumerate(ranking, 1):
        if d in judged:
            rr = 1.0 / rank
            break
    out["mrr"] = rr
    dcg = 0.0
    for rank, d in enumerate(top, 1):
        g = grades.get(d, 0)
        if g:
            dcg += (2**g - 1) / math.log2(rank + 1)
    ideals = sorted((2**g - 1 for g in grades.values() if g >= 1), reverse=True)[:k]
    idcg = sum(v / math.log2(rank + 1) for rank, v in enumerate(ideals, 1)) or 1.0
    out["ndcg@10"] = dcg / idcg
    return out


def summarise(rows: list[dict]) -> dict:
    keys = ["recall@1", "recall@5", "recall@10", "recall@50", "mrr", "ndcg@10"]
    return {k: round(sum(r[k] for r in rows) / max(1, len(rows)), 4) for k in keys}


def rank_for(Srow: np.ndarray, owner_idx: list[int], doc_ids: list[str]) -> list[str]:
    order = np.argsort(-Srow, kind="stable")[:600]
    seen: set[int] = set()
    ranking: list[str] = []
    for i in order:
        d = owner_idx[int(i)]
        if d not in seen:
            seen.add(d)
            ranking.append(doc_ids[d])
            if len(ranking) >= 50:
                break
    return ranking


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("vec", help="results/<model>.vec.npz")
    ap.add_argument("--out", default="")
    args = ap.parse_args()
    npz = np.load(args.vec, allow_pickle=True)
    V = npz["V"].astype(np.float32)
    Q = npz["Q"].astype(np.float32)
    owner_idx = [int(x) for x in npz["owner"]]
    doc_ids = [str(x) for x in npz["doc_ids"]]
    qids = [str(x) for x in npz["qids"]]
    queries = {q["id"]: q for q in
               (json.loads(l) for l in (HERE / "queries.jsonl").read_text().splitlines() if l.strip())}
    qs = [queries[i] for i in qids]
    full = V.shape[1]
    out = {"vec": args.vec, "dims_full": full, "dense_by_dims": {}}
    for cut in sorted({256, 512, 1024, full}):
        if cut > full:
            continue
        Vc = V[:, :cut] / (np.linalg.norm(V[:, :cut], axis=1, keepdims=True) + 1e-9)
        Qc = Q[:, :cut] / (np.linalg.norm(Q[:, :cut], axis=1, keepdims=True) + 1e-9)
        S = Qc @ Vc.T
        rows = [score_ranking(rank_for(S[qi], owner_idx, doc_ids), q["grades"]) for qi, q in enumerate(qs)]
        out["dense_by_dims"][str(cut)] = summarise(rows)
    if args.out:
        Path(args.out).write_text(json.dumps(out, indent=2) + "\n")
    print(json.dumps(out))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
