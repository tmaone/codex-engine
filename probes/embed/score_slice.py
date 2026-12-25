#!/usr/bin/env python3
"""Re-score existing main indexes on the 16k slice (so the Qwen3-Embedding-0.6B row, run on the
slice, is compared with every other model on the same units)."""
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

IDX = os.path.join(C.EMB_DIR, "idx")


def main():
    units = C.load_units()
    by = {u["uid"]: u for u in units}
    slice_uids = set(json.load(open(os.path.join(C.EMB_DIR, "slice.json")))["uids"])
    queries = S.load_queries(os.path.join(C.EMB_DIR, "qsents.jsonl"))
    qpos = {q["qid"]: i for i, q in enumerate(queries)}
    for f in sorted(glob.glob(os.path.join(IDX, "*__main.json"))):
        meta = json.load(open(f))
        model, tag = meta["model"], meta["tag"]
        npz = f.replace(".json", ".npz")
        d = np.load(npz, allow_pickle=True)
        M, eu, qids = d["vectors"], list(d["entry_uids"]), list(d["qids"])
        rows = np.array([i for i, u in enumerate(eu) if u in slice_uids])
        Q = d["qvecs"]
        for q, v in zip(queries, Q):
            q["_qvec"] = v
        res = S.score_index(M[rows], [eu[i] for i in rows], by, queries, raw=True)
        out = {"model": model, "tag": "slice", "slice": "slice.json", "n_entries": int(len(rows)),
               "variant": meta["variant"], "results": res,
               "source_file": os.path.basename(f)}
        json.dump(out, open(os.path.join(IDX, f"{model}__slice.json"), "w"), indent=1)
        print(model, "slice entries", len(rows), "J1 r5", res["J1"]["overall"]["recall@5"],
              "J2", res["J2"]["overall"]["recall@5"], "J3", res["J3"]["overall"]["recall@5"])


if __name__ == "__main__":
    main()
