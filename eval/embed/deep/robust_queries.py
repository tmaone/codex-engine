#!/usr/bin/env python3
"""T221 / ORD-217 — query robustness + multilingual probes for the top embedder class.

For each model: re-embed perturbed variants of the 212 frozen queries and the 32 new
multilingual queries (`eval/embed/deep/queries-multilingual.jsonl`) and score dense doc-level
retrieval against the model's cached chunk vectors (`eval/embed/results/<name>.vec.npz`).

Usage: python3 eval/embed/deep/robust_queries.py [--models a,b] --out eval/embed/deep/robust_results.json
"""
from __future__ import annotations

import argparse
import importlib.util
import json
import re
import subprocess
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
EMBED = HERE.parent
ROOT = EMBED.parent.parent
sys.path.insert(0, str(EMBED))
sys.path.insert(0, str(HERE))

spec = importlib.util.spec_from_file_location("measure", EMBED / "measure.py")
M = importlib.util.module_from_spec(spec)
spec.loader.exec_module(M)  # type: ignore[union-attr]
spec2 = importlib.util.spec_from_file_location("deep_eval", HERE / "deep_eval.py")
D = importlib.util.module_from_spec(spec2)
spec2.loader.exec_module(D)  # type: ignore[union-attr]

INSTR = "Instruct: Given a web search query, retrieve relevant passages that answer the query\nQuery: "
MODELS = [
    # name, gguf, pooling, query_prefix, chunk_chars, ctx
    ("voyage-4-nano", "/Volumes/ext/models/embedder-eval/voyage-4-nano-Q8_0.gguf", "mean", "", 1024, 8192),
    ("qwen3-emb-06b", "data/emb/models/qwen3-emb-06b/Qwen3-Embedding-0.6B-Q8_0.gguf", "last", INSTR, 1024, 8192),
    ("bge-m3", "/Volumes/ext/models/embedder-eval/bge-m3-q8_0.gguf", "model", "", 1024, 8192),
    ("gte-Qwen2-1.5B", "/Volumes/ext/models/embedder-eval/gte-Qwen2-1.5B-q8_0.gguf", "last", INSTR, 1024, 8192),
    ("embeddinggemma-2", "/Volumes/ext/models/embedder-eval/embeddinggemma-2-Q8_0.gguf", "mean", "", 1024, 8192),
    ("e5-large", "/Volumes/ext/models/embedder-eval/e5-large-q8_0.gguf", "model", "query: ", 384, 512),
    ("nomic-v2-moe", "/Volumes/ext/models/embedder-eval/nomic-v2-moe-q8_0.gguf", "model", "", 384, 512),
]


def perturb(kind: str, q: str) -> str:
    if kind == "lower":
        return q.lower()
    if kind == "upper":
        return q.upper()
    if kind == "nopunct":
        return re.sub(r"[\"`'.,:;!?()\[\]{}]", "", q)
    if kind == "typo":
        out = []
        for w in q.split(" "):
            if len(w) >= 6:
                i = sum(map(ord, w)) % (len(w) - 1)
                w = w[:i] + w[i + 1] + w[i] + w[i + 2 :]
            out.append(w)
        return " ".join(out)
    if kind == "junk":
        return q + " zzzq xyzzy randomnoise"
    if kind == "trunc40":
        return q[:40]
    raise ValueError(kind)


def dense_metrics_fn(Qv: np.ndarray, Vn: np.ndarray, owner: np.ndarray, doc_ids: list[str],
                     qlist: list[dict]) -> dict:
    Qn = D.norm(Qv)
    S = Qn @ Vn.T
    r10, n10, per = [], [], {}
    for qi, q in enumerate(qlist):
        order = np.argsort(-S[qi], kind="stable")
        ranking, seen = [], set()
        for idx in order:
            d = int(owner[idx])
            if d not in seen:
                seen.add(d)
                ranking.append(doc_ids[d])
                if len(ranking) == 50:
                    break
        judged = {d for d, g in q["grades"].items() if g >= 1}
        r = len(set(ranking[:10]) & judged) / max(1, len(judged))
        n = D.ndcg_at(ranking, q["grades"], 10)
        r10.append(r)
        n10.append(n)
        if "lang" in q:
            per.setdefault(q["lang"], []).append((r, n))
    out = {"recall@10": float(np.mean(r10)), "ndcg@10": float(np.mean(n10))}
    if per:
        out["per_lang"] = {k: {"recall@10": float(np.mean([x[0] for x in v])),
                               "ndcg@10": float(np.mean([x[1] for x in v])),
                               "n": len(v)} for k, v in per.items()}
    return out


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", default=str(HERE / "robust_results.json"))
    ap.add_argument("--models", default="")
    ap.add_argument("--skip-multilingual", action="store_true")
    args = ap.parse_args()

    docs = [json.loads(l) for l in (EMBED / "corpus.jsonl").read_text().splitlines() if l.strip()]
    queries = [json.loads(l) for l in (EMBED / "queries.jsonl").read_text().splitlines() if l.strip()]
    ml = [json.loads(l) for l in (HERE / "queries-multilingual.jsonl").read_text().splitlines() if l.strip()]
    fixed_chunks = {c: [ch for d in docs for ch in M.chunk_text(d["text"], c)] for c in (384, 1024)}

    out_path = Path(args.out)
    results = json.loads(out_path.read_text()) if out_path.exists() else {}
    names = [m[0] for m in MODELS]
    if args.models:
        wanted = set(args.models.split(","))
        names = [n for n in names if n in wanted]

    for name, gguf, pooling, qp, chars, ctx in MODELS:
        if name not in names:
            continue
        V, _Qorig, owner_idx, vec_doc_ids, _qids, _chunks = D.load_model(name, chars, docs, fixed_chunks)
        doc_index = {d["id"]: i for i, d in enumerate(docs)}
        remap = np.array([doc_index[d] for d in vec_doc_ids])
        owner = remap[owner_idx]
        doc_ids = [d["id"] for d in docs]
        Vn = D.norm(V)
        gguf_path = Path(gguf) if not str(gguf).startswith("data/") else (ROOT / gguf)

        port = M.free_port()
        log = open(f"/tmp/embed-deep-{name}-server.log", "w")
        cmd = [M.LLAMA_SERVER, "-m", str(gguf_path), "--embeddings", "-c", str(ctx), "-ngl", "99",
               "--port", str(port), "--host", "127.0.0.1", "-b", "2048", "-ub", "2048", "--no-warmup"]
        if pooling != "model":
            cmd[3:3] = ["--pooling", pooling]
        proc = subprocess.Popen(cmd, stdout=log, stderr=log)
        try:
            M.wait_health(port, proc)
            url = f"http://127.0.0.1:{port}"
            res: dict = {}
            for kind in ("lower", "upper", "nopunct", "typo", "junk", "trunc40"):
                texts = [qp + perturb(kind, q["query"]) for q in queries]
                Qv = np.asarray([M.embed_batch(url, [t])[0] for t in texts], dtype=np.float32)
                res[kind] = dense_metrics_fn(Qv, Vn, owner, doc_ids, queries)
            Qo = np.asarray([M.embed_batch(url, [qp + q["query"]])[0] for q in queries], dtype=np.float32)
            res["original"] = dense_metrics_fn(Qo, Vn, owner, doc_ids, queries)
            if not args.skip_multilingual:
                Qm = np.asarray([M.embed_batch(url, [qp + q["query"]])[0] for q in ml], dtype=np.float32)
                res["multilingual"] = dense_metrics_fn(Qm, Vn, owner, doc_ids, ml)
            results[name] = res
            print("done", name, {k: round(v["recall@10"], 4) for k, v in res.items()
                                 if isinstance(v, dict) and "recall@10" in v}, flush=True)
        finally:
            proc.terminate()
            try:
                proc.wait(timeout=10)
            except Exception:
                proc.kill()

    out_path.write_text(json.dumps(results, indent=1))
    print("wrote", out_path)


if __name__ == "__main__":
    main()
