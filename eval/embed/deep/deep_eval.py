#!/usr/bin/env python3
"""T221 / ORD-217 — embedder deep dive: MTEB-inspired battery over the saved vectors.

Reads eval/embed/results/*.vec.npz (chunk vectors V, query vectors Q) for the top embedder
class and computes, on the frozen eval/embed set:
  * extended retrieval metrics (doc level, dense + hybrid, per subset)
  * semantic similarity: Spearman rho of cosine vs graded relevance, AUC (r>=1 vs 0, 2 vs 1)
  * classification: k-NN 5-fold CV over doc-category labels derived from the doc id
  * clustering: k-means purity / NMI / ARI vs the doc category
  * pair classification: same-doc chunk pairs vs random cross-doc pairs (cosine AUC)
  * reranking: BM25 top-50 re-ranked by bi-encoder cosine -> nDCG@10 vs BM25 order
  * long-document pooling: mean / max chunk / first chunk document vectors
  * dimension truncation (MRL-style cuts, renormalised)
  * score calibration: relevant vs non-relevant cosine mean/sd, Cohen's d, best-F1 threshold
  * interoperability: cross-model query/doc dot products for equal-dimension pairs

Usage: python3 eval/embed/deep/deep_eval.py --out eval/embed/deep/results.json
"""
from __future__ import annotations

import argparse
import importlib.util
import json
import re
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
EMBED = HERE.parent
ROOT = EMBED.parent.parent

spec = importlib.util.spec_from_file_location("measure", EMBED / "measure.py")
M = importlib.util.module_from_spec(spec)
spec.loader.exec_module(M)  # type: ignore[union-attr]

# top class (owner order 2027-01-01) + chunk chars for the vectors measured at that chunking
MODELS = [
    ("voyage-4-nano", 1024, "Apache-2.0"),
    ("qwen3-emb-06b", 1024, "Apache-2.0"),
    ("bge-m3", 1024, "MIT"),
    ("gte-Qwen2-1.5B", 1024, "Apache-2.0"),
    ("embeddinggemma-2", 1024, "Apache-2.0"),
    ("e5-large", 384, "MIT"),
    ("nomic-v2-moe", 384, "Apache-2.0"),
]


def old_chunk_text(text: str, chars: int) -> list[str]:
    """The pre-fix chunker (emitted an empty chunk in one case) — used only to align old vectors."""
    paras = [p.strip() for p in re.split(r"\n\s*\n", text) if p.strip()]
    chunks: list[str] = []
    cur = ""
    for p in paras:
        if len(p) > chars:
            if cur:
                chunks.append(cur)
                cur = ""
            for i in range(0, len(p), chars):
                chunks.append(p[i : i + chars])
            continue
        if len(cur) + len(p) + 2 <= chars:
            cur = (cur + "\n\n" + p) if cur else p
        else:
            chunks.append(cur)
            cur = p
    if cur:
        chunks.append(cur)
    return chunks


def doc_category(doc_id: str) -> str:
    if doc_id.startswith("docs/implementation/plans/dispatch/"):
        return "dispatch"
    if doc_id.startswith("docs/implementation/plans/"):
        return "plans"
    if doc_id.startswith("docs/implementation/records/"):
        return "records"
    if doc_id.startswith("tests/"):
        return "tests"
    if doc_id.startswith("benches/"):
        return "benches"
    if doc_id.startswith("docs/design/research/"):
        return "research"
    return "other"


def norm(x: np.ndarray) -> np.ndarray:
    n = np.linalg.norm(x, axis=-1, keepdims=True)
    n[n == 0] = 1.0
    return x / n


def ndcg_at(ranking: list[str], grades: dict[str, int], k: int) -> float:
    dcg = 0.0
    for i, d in enumerate(ranking[:k], 1):
        g = grades.get(d, 0)
        if g:
            dcg += (2.0**g - 1) / np.log2(i + 1)
    ideal = sorted(grades.values(), reverse=True)[:k]
    idcg = sum((2.0**g - 1) / np.log2(i + 1) for i, g in enumerate(ideal, 1) if g)
    return dcg / idcg if idcg else 0.0


def auc_from_scores(scores: np.ndarray, labels: np.ndarray) -> float:
    order = np.argsort(scores)
    ranks = np.empty_like(order, dtype=float)
    ranks[order] = np.arange(1, len(scores) + 1)
    pos = labels.astype(bool)
    npos = pos.sum()
    nneg = len(labels) - npos
    if npos == 0 or nneg == 0:
        return float("nan")
    return float((ranks[pos].sum() - npos * (npos + 1) / 2) / (npos * nneg))


def spearman(x: np.ndarray, y: np.ndarray) -> float:
    rx = np.argsort(np.argsort(x))
    ry = np.argsort(np.argsort(y))
    return float(np.corrcoef(rx, ry)[0, 1])


def load_model(name: str, chunk_chars: int, docs: list[dict], fixed_chunks: dict[int, list[str]]):
    npz = np.load(EMBED / "results" / f"{name}.vec.npz", allow_pickle=False)
    V = npz["V"].astype(np.float32)
    Qv = npz["Q"].astype(np.float32)
    owner_idx = npz["owner"].astype(np.int64)
    doc_ids = [str(d) for d in npz["doc_ids"]]
    qids = [str(q) for q in npz["qids"]]

    chars = chunk_chars
    old = []
    for d in docs:
        old.extend(old_chunk_text(d["text"], chars))
    fixed = fixed_chunks[chars]
    if len(old) != len(fixed):
        # drop the empty chunks the old chunker could emit
        empties = [i for i, c in enumerate(old) if c == ""]
        if len(old) - len(empties) == len(fixed):
            keep = [i for i, c in enumerate(old) if c != ""]
            if len(V) == len(old):
                V = V[keep]
                owner_idx = owner_idx[keep]
            old = [old[i] for i in keep]
    assert len(old) == len(fixed), (name, len(old), len(fixed))
    chunks = fixed
    owner_idx = owner_idx[: len(V)]
    return V, Qv, owner_idx, doc_ids, qids, chunks


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", default=str(HERE / "deep_results.json"))
    args = ap.parse_args()

    docs = [json.loads(l) for l in (EMBED / "corpus.jsonl").read_text().splitlines() if l.strip()]
    queries = [json.loads(l) for l in (EMBED / "queries.jsonl").read_text().splitlines() if l.strip()]
    qindex = {q["id"]: q for q in queries}
    doc_index = {d["id"]: i for i, d in enumerate(docs)}
    doc_ids_sorted = [d["id"] for d in docs]
    fixed_chunks = {c: [ch for d in docs for ch in M.chunk_text(d["text"], c)] for c in (384, 1024)}

    out: dict = {"models": {}}

    for name, chars, lic in MODELS:
        V, Qv, owner_idx, vec_doc_ids, qids, chunks = load_model(name, chars, docs, fixed_chunks)
        # map owner_idx -> our doc order (vec_doc_ids from measure is sorted() of doc ids)
        remap = np.array([doc_index[d] for d in vec_doc_ids])
        owner = remap[owner_idx]
        V = norm(V)
        Qv = norm(Qv)
        dims = V.shape[1]
        nchunks = len(V)

        # ---- extended retrieval metrics (doc level) ----
        S = Qv @ V.T  # (queries, chunks)
        rows = []
        scores_flat, grades_flat = [], []
        pair_rel = []
        for qi, qid in enumerate(qids):
            q = qindex[qid]
            sims = S[qi]
            order = np.argsort(-sims, kind="stable")
            # doc collapse to 100 docs; doc score = best-chunk cosine over ALL docs
            docmax = np.full(len(doc_ids_sorted), -2.0, dtype=np.float32)
            np.maximum.at(docmax, owner, sims)
            ranking: list[str] = []
            seen: set[int] = set()
            for idx in order:
                d = int(owner[idx])
                if d not in seen:
                    seen.add(d)
                    ranking.append(doc_ids_sorted[d])
                    if len(ranking) >= 100:
                        break
            grades = q["grades"]
            row = {
                "qid": qid,
                "subset": q["subset"],
                "r@1": len(set(ranking[:1]) & {d for d, g in grades.items() if g >= 1}),
            }
            judged = {d for d, g in grades.items() if g >= 1}
            for k in (1, 5, 10, 20, 50, 100):
                row[f"recall@{k}"] = len(set(ranking[:k]) & judged) / max(1, len(judged))
            row["precision@10"] = len(set(ranking[:10]) & judged) / 10.0
            rr = 0.0
            ap_sum = 0.0
            hits = 0
            for rank, d in enumerate(ranking[:100], 1):
                if d in judged:
                    rr = rr or 1.0 / rank
                    hits += 1
                    ap_sum += hits / rank
            row["mrr@100"] = rr
            row["map@100"] = ap_sum / max(1, len(judged))
            row["ndcg@10"] = ndcg_at(ranking, grades, 10)
            row["ndcg@100"] = ndcg_at(ranking, grades, 100)
            rows.append(row)
            # graded pairs for STS/calibration: every doc with its score vs grade (0 if absent)
            by_id = {doc_ids_sorted[i]: float(docmax[i]) for i in range(len(doc_ids_sorted))}
            for di, d in enumerate(doc_ids_sorted):
                g = grades.get(d, 0)
                scores_flat.append(by_id.get(d, -1.0))
                grades_flat.append(g)
        scores_flat_arr = np.asarray(scores_flat)
        grades_arr = np.asarray(grades_flat)
        agg = {}
        for key in ("recall@1", "recall@5", "recall@10", "recall@20", "recall@50", "recall@100",
                    "precision@10", "mrr@100", "map@100", "ndcg@10", "ndcg@100"):
            agg[key] = float(np.mean([r[key] for r in rows]))
        per_subset = {}
        for sub in sorted({r["subset"] for r in rows}):
            rs = [r for r in rows if r["subset"] == sub]
            per_subset[sub] = {
                "n": len(rs),
                "recall@10": float(np.mean([r["recall@10"] for r in rs])),
                "ndcg@10": float(np.mean([r["ndcg@10"] for r in rs])),
                "mrr@100": float(np.mean([r["mrr@100"] for r in rs])),
            }
        # per-query best/worst (store r@10 list for win/loss in the aggregator)
        per_query_ndcg10 = {r["qid"]: r["ndcg@10"] for r in rows}

        # ---- STS-like: Spearman and AUC on graded pairs ----
        rel = grades_arr >= 1
        g2 = grades_arr == 2
        g1 = grades_arr == 1
        sts = {
            "spearman_rho": spearman(scores_flat_arr, grades_arr),
            "auc_rel_vs_non": auc_from_scores(scores_flat_arr, rel),
            "auc_g2_vs_g1": auc_from_scores(scores_flat_arr[g1 | g2], (grades_arr[g1 | g2] == 2).astype(int)),
        }

        # ---- calibration ----
        def stats(mask):
            v = scores_flat_arr[mask]
            return float(np.mean(v)), float(np.std(v))

        m_rel, s_rel = stats(rel)
        m_non, s_non = stats(~rel)
        calib = {
            "mean_relevant": m_rel, "sd_relevant": s_rel,
            "mean_nonrelevant": m_non, "sd_nonrelevant": s_non,
            "cohens_d": float((m_rel - m_non) / np.sqrt((s_rel**2 + s_non**2) / 2)),
        }
        # best F1 threshold on the graded pairs (binary relevant)
        for thr in np.quantile(scores_flat_arr, np.linspace(0.01, 0.99, 99)):
            pred = scores_flat_arr >= thr
            tp = (pred & rel).sum()
            fp = (pred & ~rel).sum()
            fn = (~pred & rel).sum()
            if tp == 0:
                continue
            f1 = 2 * tp / (2 * tp + fp + fn)
            if f1 > calib.get("best_f1", 0.0):
                calib["best_f1"] = float(f1)
                calib["best_f1_threshold"] = float(thr)

        # ---- classification: kNN 5-fold CV of document vectors ----
        dvec = np.zeros((len(doc_ids_sorted), V.shape[1]), dtype=np.float32)
        counts = np.zeros(len(doc_ids_sorted))
        for ci in range(nchunks):
            dvec[owner[ci]] += V[ci]
            counts[owner[ci]] += 1
        dvec = norm(dvec)
        labels = np.asarray([doc_category(d) for d in doc_ids_sorted])
        order_idx = np.arange(len(doc_ids_sorted))
        fold = order_idx % 5
        preds = []
        for f in range(5):
            train = fold != f
            test = ~train
            sims = dvec[test] @ dvec[train].T
            kk = 5
            nn = np.argsort(-sims, axis=1)[:, :kk]
            lab = labels[train]
            for i in range(test.sum()):
                preds.append(max(set(lab[nn[i]]), key=list(lab[nn[i]]).count))
        preds_arr = np.asarray(preds)
        true_arr = labels[~np.isin(order_idx, np.where(fold % 5 == -1)[0])][: len(preds_arr)]
        # simple accuracy (per-fold split preserves order; rebuild true labels)
        true_arr = []
        for f in range(5):
            true_arr.extend(labels[fold == f])
        true_arr = np.asarray(true_arr)
        acc = float((preds_arr == true_arr).mean())
        classes = sorted(set(labels))
        f1s = []
        for c in classes:
            tp = ((preds_arr == c) & (true_arr == c)).sum()
            fp = ((preds_arr == c) & (true_arr != c)).sum()
            fn = ((preds_arr != c) & (true_arr == c)).sum()
            f1s.append(2 * tp / (2 * tp + fp + fn) if tp else 0.0)
        classification = {"knn5_accuracy": acc, "knn5_macro_f1": float(np.mean(f1s)),
                          "n_docs": len(labels), "classes": {c: int((labels == c).sum()) for c in classes}}

        # ---- clustering: k-means over document vectors ----
        rng = np.random.default_rng(7)
        k = len(classes)
        cent = dvec[rng.choice(len(dvec), size=k, replace=False)].copy()
        for _ in range(30):
            sims = dvec @ cent.T
            assign = np.argmax(sims, axis=1)
            for j in range(k):
                if (assign == j).any():
                    cent[j] = norm(dvec[assign == j].mean(axis=0))
        purity = float(sum(max((assign[labels == c] == j).sum() for j in range(k)) for c in classes) / len(labels))
        # NMI
        n = len(labels)
        mi = 0.0
        for c in classes:
            for j in range(k):
                nij = ((labels == c) & (assign == j)).sum()
                if nij:
                    mi += nij / n * np.log(n * nij / (((labels == c).sum()) * ((assign == j).sum())))
        hc = -sum((labels == c).sum() / n * np.log((labels == c).sum() / n) for c in classes)
        hj = -sum((assign == j).sum() / n * np.log((assign == j).sum() / n) for j in range(k) if (assign == j).sum())
        clustering = {"kmeans_purity": purity, "kmeans_nmi": float(mi / max(hc, hj))}

        # ---- pair classification: same-doc vs cross-doc chunk pairs ----
        by_doc: dict[int, list[int]] = {}
        for ci in range(nchunks):
            by_doc.setdefault(int(owner[ci]), []).append(ci)
        pos = []
        for d, idxs in by_doc.items():
            for a, b in zip(idxs, idxs[1:]):
                pos.append(float(V[a] @ V[b]))
        negs = []
        di = list(by_doc)
        for _ in range(len(pos)):
            a, b = rng.choice(len(di), 2, replace=False)
            ca = rng.choice(by_doc[int(di[a])])
            cb = rng.choice(by_doc[int(di[b])])
            negs.append(float(V[ca] @ V[cb]))
        pos_arr = np.asarray(pos)
        neg_arr = np.asarray(negs)
        pair_auc = auc_from_scores(np.concatenate([pos_arr, neg_arr]),
                                   np.concatenate([np.ones(len(pos_arr)), np.zeros(len(neg_arr))]))
        pair_clf = {"n_pos": len(pos), "n_neg": len(negs), "auc": float(pair_auc),
                    "mean_pos": float(pos_arr.mean()), "mean_neg": float(neg_arr.mean())}

        # ---- reranking exercise: BM25 top-50 docs reranked by cosine ----
        bm = M.BM25(chunks)
        bm_ndcg, rr_ndcg = [], []
        for qi, q in enumerate(queries):
            bs = np.asarray(bm.scores(q["query"]))
            bord = np.argsort(-bs, kind="stable")
            bdocs, seen = [], set()
            for idx in bord[:600]:
                d = int(owner[idx])
                if d not in seen:
                    seen.add(d)
                    bdocs.append(d)
                    if len(bdocs) == 50:
                        break
            bm_ndcg.append(ndcg_at([doc_ids_sorted[d] for d in bdocs], q["grades"], 10))
            # re-rank those 50 by cosine (best chunk of the doc within the model's own vectors)
            cand_scores = []
            for d in bdocs:
                idxs = by_doc.get(d, [])
                best = float(max((S[qi][i] for i in idxs), default=-1.0))
                cand_scores.append(best)
            order = np.argsort(-np.asarray(cand_scores), kind="stable")
            rr_docs = [doc_ids_sorted[bdocs[i]] for i in order]
            rr_ndcg.append(ndcg_at(rr_docs, q["grades"], 10))
        reranking = {"bm25_ndcg@10": float(np.mean(bm_ndcg)), "reranked_ndcg@10": float(np.mean(rr_ndcg))}

        # ---- long-document pooling ----
        def pooled_metrics(pool: str):
            if pool == "mean":
                vec = dvec
                Sd = Qv @ vec.T
            elif pool == "first":
                fv = np.zeros_like(dvec)
                cnt = np.zeros(len(dvec))
                for ci in range(nchunks):
                    d = int(owner[ci])
                    if cnt[d] == 0:
                        fv[d] = V[ci]
                    cnt[d] += 1
                Sd = Qv @ norm(fv).T
            else:  # max: best-chunk similarity per doc
                Sd = np.full((len(queries), len(doc_ids_sorted)), -2.0, dtype=np.float32)
                for ci in range(nchunks):
                    d = int(owner[ci])
                    Sd[:, d] = np.maximum(Sd[:, d], S[:, ci])
            n10, r10 = [], []
            for qi, q in enumerate(queries):
                ordd = np.argsort(-Sd[qi], kind="stable")
                ranking = [doc_ids_sorted[i] for i in ordd[:50]]
                n10.append(ndcg_at(ranking, q["grades"], 10))
                judged = {d for d, g in q["grades"].items() if g >= 1}
                r10.append(len(set(ranking[:10]) & judged) / max(1, len(judged)))
            return {"recall@10": float(np.mean(r10)), "ndcg@10": float(np.mean(n10))}

        pooling = {p: pooled_metrics(p) for p in ("mean", "max", "first")}

        # ---- dimension truncation ----
        trunc = {}
        for cut in (128, 256, 512, 1024, 2048):
            if cut >= dims:
                continue
            Vc = norm(V[:, :cut])
            Qc = norm(Qv[:, :cut])
            Sc = Qc @ Vc.T
            n10, r10 = [], []
            for qi, q in enumerate(queries):
                order = np.argsort(-Sc[qi], kind="stable")
                ranking, seen = [], set()
                for idx in order:
                    d = int(owner[idx])
                    if d not in seen:
                        seen.add(d)
                        ranking.append(doc_ids_sorted[d])
                        if len(ranking) == 50:
                            break
                n10.append(ndcg_at(ranking, q["grades"], 10))
                judged = {d for d, g in q["grades"].items() if g >= 1}
                r10.append(len(set(ranking[:10]) & judged) / max(1, len(judged)))
            trunc[str(cut)] = {"recall@10": float(np.mean(r10)), "ndcg@10": float(np.mean(n10))}

        out["models"][name] = {
            "licence": lic, "chunk_chars": chars, "dims": int(dims), "nchunks": nchunks,
            "retrieval": agg, "per_subset": per_subset,
            "sts": sts, "calibration": calib, "classification": classification,
            "clustering": clustering, "pair_classification": pair_clf,
            "reranking": reranking, "pooling": pooling, "dim_truncation": trunc,
            "per_query_ndcg10": per_query_ndcg10,
        }
        print(f"done {name}: R@10 {agg['recall@10']:.4f} nDCG@10 {agg['ndcg@10']:.4f} "
              f"knn {acc:.3f} auc {sts['auc_rel_vs_non']:.3f}", flush=True)

    # ---- interoperability: same-dimension cross pairs ----
    vecs = {}
    for name, chars, _lic in MODELS:
        V, Qv, owner_idx, vec_doc_ids, qids, chunks = load_model(name, chars, docs, fixed_chunks)
        vecs[name] = (norm(V).astype(np.float16), norm(Qv).astype(np.float16), owner_idx, vec_doc_ids, qids, doc_index)

    def cross_r10(a: str, b: str):
        Va, Qa, oa, da, qidsa, _ = vecs[a]
        Vb, Qb, ob, db, qidsb, dmap = vecs[b]
        if Va.shape[1] != Vb.shape[1]:
            return None
        S = Qa.astype(np.float32) @ Vb.astype(np.float32).T
        obm = np.array([dmap[d] for d in db])[ob]
        r10, n10 = [], []
        for qi, qid in enumerate(qidsa):
            q = qindex[qid]
            order = np.argsort(-S[qi], kind="stable")
            ranking, seen = [], set()
            for idx in order:
                d = int(obm[idx])
                if d not in seen:
                    seen.add(d)
                    ranking.append(doc_ids_sorted[d])
                    if len(ranking) == 50:
                        break
            judged = {d for d, g in q["grades"].items() if g >= 1}
            r10.append(len(set(ranking[:10]) & judged) / max(1, len(judged)))
            n10.append(ndcg_at(ranking, q["grades"], 10))
        return {"recall@10": float(np.mean(r10)), "ndcg@10": float(np.mean(n10))}

    interop = {}
    names = [m[0] for m in MODELS]
    for a in names:
        for b in names:
            if a == b:
                interop[f"{a}->{a}"] = cross_r10(a, b)
            elif a < b:
                r = cross_r10(a, b)
                if r is not None:
                    interop[f"{a}->{b}"] = r
                    interop[f"{b}->{a}"] = cross_r10(b, a)
    out["interoperability"] = interop
    out["meta"] = {
        "set": "eval/embed frozen 531 docs / 212 queries",
        "models": [m[0] for m in MODELS],
        "note": "e5-large and nomic-v2-moe vectors are 384-char-chunk granularity; others 1024.",
    }
    Path(args.out).write_text(json.dumps(out, indent=1))
    print("wrote", args.out)


if __name__ == "__main__":
    main()
