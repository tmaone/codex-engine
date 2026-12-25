#!/usr/bin/env python3
"""Re-score saved indexes after a gold/spec fix (no re-embedding).

For every idx/<model>__main.npz: rewrite <model>__main.json results and <model>__slice.json.
For every idx/<model>__slice.npz without a main run: rewrite its own json results.
"""
from __future__ import annotations

import glob
import json
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import corpus as C  # noqa: E402
import score as S  # noqa: E402
import score_slice  # noqa: E402

IDX = os.path.join(C.EMB_DIR, "idx")


def rescore(npz, entries_filter=None):
    d = np.load(npz, allow_pickle=True)
    M, eu, qids, Q = d["vectors"], list(d["entry_uids"]), list(d["qids"]), d["qvecs"]
    units = C.load_units()
    by = {u["uid"]: u for u in units}
    queries = S.load_queries(os.path.join(C.EMB_DIR, "qsents.jsonl"))
    for q, v in zip(queries, Q):
        q["_qvec"] = v
    if entries_filter is not None:
        rows = np.array([i for i, u in enumerate(eu) if u in entries_filter])
        return S.score_index(M[rows], [eu[i] for i in rows], by, queries, raw=True), int(len(rows))
    return S.score_index(M, eu, by, queries, raw=True), int(len(eu))


def main():
    slice_uids = set(json.load(open(os.path.join(C.EMB_DIR, "slice.json")))["uids"])
    for f in sorted(glob.glob(os.path.join(IDX, "*__main.json"))):
        meta = json.load(open(f))
        model = meta["model"]
        res, n = rescore(f.replace(".json", ".npz"))
        meta["results"] = res
        json.dump(meta, open(f, "w"), indent=1)
        res_s, ns = rescore(os.path.join(IDX, f"{model}__main.npz"), slice_uids)
        json.dump({"model": model, "tag": "slice", "slice": "slice.json", "n_entries": ns,
                   "variant": meta["variant"], "results": res_s,
                   "source_file": f"{model}__main.json"}, open(os.path.join(IDX, f"{model}__slice.json"), "w"), indent=1)
        print("rescored", model, "main", n, "slice", ns,
              "J3 r5", res["J3"]["overall"]["recall@5"], "slice J3", res_s["J3"]["overall"]["recall@5"])
    for f in sorted(glob.glob(os.path.join(IDX, "*__slice.json"))):
        meta = json.load(open(f))
        model = meta["model"]
        if os.path.exists(os.path.join(IDX, f"{model}__main.json")):
            continue
        npz = f.replace(".json", ".npz")
        if not os.path.exists(npz):
            continue
        res, n = rescore(npz)
        meta["results"] = res
        json.dump(meta, open(f, "w"), indent=1)
        print("rescored", model, "slice-only", n, "J3 r5", res["J3"]["overall"]["recall@5"])


if __name__ == "__main__":
    main()
