#!/usr/bin/env python3
"""T221 / ORD-217 — input-diversity slices: retrieval restricted to document feature groups.

Slices: code_fence (``` in text), table (markdown table rows), long / short documents
(median-length split), and doc category (plans / records / tests / benches).

Usage: python3 eval/embed/deep/slice_eval.py --out eval/embed/deep/slice_results.json
"""
from __future__ import annotations

import argparse
import importlib.util
import json
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
EMBED = HERE.parent
sys.path.insert(0, str(EMBED))
sys.path.insert(0, str(HERE))
spec = importlib.util.spec_from_file_location("measure", EMBED / "measure.py")
M = importlib.util.module_from_spec(spec)
spec.loader.exec_module(M)  # type: ignore[union-attr]
spec2 = importlib.util.spec_from_file_location("deep_eval", HERE / "deep_eval.py")
D = importlib.util.module_from_spec(spec2)
spec2.loader.exec_module(D)  # type: ignore[union-attr]

MODELS = ["voyage-4-nano", "qwen3-emb-06b", "bge-m3", "gte-Qwen2-1.5B", "embeddinggemma-2", "e5-large", "nomic-v2-moe"]
CHARS = {m: 1024 for m in MODELS}
CHARS.update({"e5-large": 384, "nomic-v2-moe": 384})


def slice_masks(docs: list[dict]) -> dict[str, np.ndarray]:
    lens = np.array([len(d["text"]) for d in docs])
    med = float(np.median(lens))
    code = np.array(["```" in d["text"] for d in docs])
    table = np.array([("\n| " in d["text"]) or ("|---" in d["text"]) or ("\n|" in d["text"]) for d in docs])
    return {
        "code_fence": code,
        "table": table,
        "long_docs": lens >= med,
        "short_docs": lens < med,
        "plans": np.array([D.doc_category(d["id"]) == "plans" for d in docs]),
        "records": np.array([D.doc_category(d["id"]) == "records" for d in docs]),
        "tests": np.array([D.doc_category(d["id"]) == "tests" for d in docs]),
        "benches": np.array([D.doc_category(d["id"]) == "benches" for d in docs]),
    }


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", default=str(HERE / "slice_results.json"))
    args = ap.parse_args()
    docs = [json.loads(l) for l in (EMBED / "corpus.jsonl").read_text().splitlines() if l.strip()]
    queries = [json.loads(l) for l in (EMBED / "queries.jsonl").read_text().splitlines() if l.strip()]
    fixed_chunks = {c: [ch for d in docs for ch in M.chunk_text(d["text"], c)] for c in (384, 1024)}
    masks = slice_masks(docs)
    out = {name: {} for name in MODELS}

    for name in MODELS:
        V, _Q, owner_idx, vec_doc_ids, qids, _chunks = D.load_model(name, CHARS[name], docs, fixed_chunks)
        doc_index = {d["id"]: i for i, d in enumerate(docs)}
        remap = np.array([doc_index[d] for d in vec_doc_ids])
        owner = remap[owner_idx]
        Vn = D.norm(V)
        # query vectors: original saved Q in npz (order = queries order)
        npz = np.load(EMBED / "results" / f"{name}.vec.npz", allow_pickle=False)
        Qv = D.norm(npz["Q"].astype(np.float32))
        S = Qv @ Vn.T
        doc_ids = [d["id"] for d in docs]
        # doc scores (best chunk)
        dscore = np.full((len(queries), len(docs)), -2.0, dtype=np.float32)
        for ci in range(len(Vn)):
            d = int(owner[ci])
            dscore[:, d] = np.maximum(dscore[:, d], S[:, ci])
        for sname, mask in masks.items():
            r10, n10, nq = [], [], 0
            for qi, q in enumerate(queries):
                jud = {d for d, g in q["grades"].items() if g >= 1 and mask[doc_index[d]]}
                if not jud:
                    continue
                nq += 1
                cand = np.where(mask)[0]
                order = cand[np.argsort(-dscore[qi][cand])]
                ranking = [doc_ids[i] for i in order[:50]]
                r10.append(len(set(ranking[:10]) & jud) / len(jud))
                n10.append(D.ndcg_at(ranking, q["grades"], 10))
            out[name][sname] = {"n_queries": nq,
                                "recall@10": float(np.mean(r10)) if r10 else None,
                                "ndcg@10": float(np.mean(n10)) if n10 else None,
                                "n_docs": int(mask.sum())}
        print("done", name, flush=True)

    Path(args.out).write_text(json.dumps(out, indent=1))
    print("wrote", args.out)


if __name__ == "__main__":
    main()
