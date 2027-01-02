#!/usr/bin/env python3
"""T218 / ORD-214 — the reranker harness: stage-1 candidates from the frozen embedder vectors,
reranked through llama-server `--reranking` (/v1/rerank), metrics + latency recorded.

  rerank_eval.py --name qwen3-reranker-0.6b --gguf <gguf> --sources qwen3,bge[,hybrid] --out ...

Stage-1 sources (eval/embed/results/<name>.vec.npz, the ORD-212 frozen set):
  qwen3  = Qwen3-Embedding 0.6B dense (the ORD-212 pick, card instruction prefix in Q)
  bge    = bge-small-en-v1.5 dense (the incumbent)
  hybrid = qwen3 dense + BM25 RRF(60) over the same 1024-char chunks
Candidates: the source's top-50 documents; the document's best chunk text (truncated to
--doc-chars) is the passage the reranker sees. Metrics are document-level (grades from
eval/embed/queries.jsonl): recall@1/5/10, MRR, nDCG@10 — before (stage-1) and after rerank.
"""
from __future__ import annotations

import argparse
import json
import math
import os
import socket
import statistics
import subprocess
import sys
import threading
import time
import urllib.request
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
EMBED = HERE.parent / "embed"
sys.path.insert(0, str(EMBED))
from measure import BM25, chunk_text, rrf_fuse  # noqa: E402

LLAMA_SERVER = os.environ.get("LLAMA_SERVER", "/opt/homebrew/bin/llama-server")

SOURCES = {
    "qwen3": EMBED / "results" / "qwen3-emb-06b.vec.npz",
    "bge": EMBED / "results" / "bge-small-incumbent.vec.npz",
}


def free_port() -> int:
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


def wait_health(port: int, proc: subprocess.Popen, timeout: float = 180.0) -> None:
    deadline = time.time() + timeout
    while time.time() < deadline:
        if proc.poll() is not None:
            raise RuntimeError(f"llama-server exited {proc.returncode}")
        try:
            with urllib.request.urlopen(f"http://127.0.0.1:{port}/health", timeout=2) as r:
                if r.status == 200:
                    return
        except Exception:
            time.sleep(0.5)
    raise TimeoutError("llama-server not ready")


def score_ranking(ranking: list[str], grades: dict[str, int], k: int = 10) -> dict:
    top = ranking[:k]
    judged = {d for d, g in grades.items() if g >= 1}
    out = {}
    for kk in (1, 5, 10):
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
    keys = ["recall@1", "recall@5", "recall@10", "mrr", "ndcg@10"]
    return {k: round(sum(r[k] for r in rows) / max(1, len(rows)), 4) for k in keys}


def collapse(order: list[int], owner_idx: list[int], doc_ids: list[str], k: int = 50):
    seen: set[int] = set()
    docs: list[str] = []
    chunk_of: dict[str, int] = {}
    for i in order:
        d = owner_idx[int(i)]
        if d not in seen:
            seen.add(d)
            docs.append(doc_ids[d])
            chunk_of[doc_ids[d]] = int(i)
            if len(docs) >= k:
                break
    return docs, chunk_of


def rss_mb(pid: int) -> float:
    try:
        out = subprocess.check_output(["ps", "-o", "rss=", "-p", str(pid)], text=True).strip()
        return int(out) / 1024.0
    except Exception:
        return 0.0


def post_rerank(url: str, query: str, docs: list[str], timeout: float = 900):
    payload = json.dumps({"model": "rerank", "query": query, "documents": docs}).encode()
    req = urllib.request.Request(
        url + "/v1/rerank", data=payload, headers={"Content-Type": "application/json"}
    )
    with urllib.request.urlopen(req, timeout=timeout) as resp:
        return json.loads(resp.read())


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--name", required=True)
    ap.add_argument("--gguf", required=True)
    ap.add_argument("--sources", default="qwen3,bge")
    ap.add_argument("--top", type=int, default=50)
    ap.add_argument("--doc-chars", type=int, default=512)
    ap.add_argument("--workers", type=int, default=4)
    ap.add_argument("--np", dest="slots", type=int, default=4)
    ap.add_argument("--ctx", type=int, default=32768)
    ap.add_argument("--out", required=True)
    args = ap.parse_args()

    docs_raw = [json.loads(l) for l in (EMBED / "corpus.jsonl").read_text().splitlines() if l.strip()]
    queries = [json.loads(l) for l in (EMBED / "queries.jsonl").read_text().splitlines() if l.strip()]
    chunks: list[str] = []
    owner_ids: list[str] = []
    for d in docs_raw:
        for c in chunk_text(d["text"], 1024):
            chunks.append(c)
            owner_ids.append(d["id"])
    print(f"[{args.name}] docs={len(docs_raw)} chunks={len(chunks)} queries={len(queries)}",
          file=sys.stderr)

    source_names = [s.strip() for s in args.sources.split(",") if s.strip()]
    # chunk-index alignment: the saved vec.npz were embedded when chunk_text emitted one
    # empty chunk (doc 399 / D0296, old index 1710, old count 6, now 5), so old indices
    # >= 1711 are shifted. Map old indices to the current 2790-chunk list before ranking.
    align_src = SOURCES["qwen3"] if source_names and source_names[0] == "hybrid" else SOURCES[source_names[0]]
    align_npz = np.load(align_src, allow_pickle=True)
    al_owner = [int(x) for x in align_npz["owner"]]
    al_old_count = [0] * len(docs_raw)
    al_first_old: dict[int, int] = {}
    for i, o in enumerate(al_owner):
        al_old_count[o] += 1
        al_first_old.setdefault(o, i)
    al_new_counts = [len(chunk_text(d["text"], 1024)) for d in docs_raw]
    al_new_start = [0] * len(docs_raw)
    acc = 0
    for di in range(len(docs_raw)):
        al_new_start[di] = acc
        acc += al_new_counts[di]
    assert acc == len(chunks), (acc, len(chunks))
    al_new_owner: list[int] = []
    for di in range(len(docs_raw)):
        al_new_owner.extend([di] * al_new_counts[di])

    def remap(i: int) -> int:
        di = al_owner[i]
        p = i - al_first_old[di]
        nn = al_new_counts[di]
        if al_old_count[di] == nn + 1:
            p = p - 1 if p >= 1 else 0
        p = max(0, min(p, nn - 1))
        return al_new_start[di] + p

    # build candidate lists per source: list of ([doc ids], {doc: chunk idx})
    per_source: dict[str, list[tuple[list[str], dict[str, int]]]] = {}
    for s in source_names:
        if s == "hybrid":
            continue
        npz = np.load(SOURCES[s], allow_pickle=True)
        V = npz["V"].astype(np.float32)
        Q = npz["Q"].astype(np.float32)
        owner_idx = [int(x) for x in npz["owner"]]
        doc_ids = [str(x) for x in npz["doc_ids"]]
        S = Q @ V.T
        lists = []
        for qi in range(len(queries)):
            order = list(np.argsort(-S[qi], kind="stable")[:800])
            docs_k, cof = collapse(order, owner_idx, doc_ids, args.top)
            lists.append((docs_k, {d: remap(i) for d, i in cof.items()}))
        per_source[s] = lists
        print(f"[{args.name}] source {s}: stage-1 done", file=sys.stderr)
    if "hybrid" in source_names:
        npz = np.load(SOURCES["qwen3"], allow_pickle=True)
        V = npz["V"].astype(np.float32)
        Q = npz["Q"].astype(np.float32)
        owner_idx = [int(x) for x in npz["owner"]]
        doc_ids = [str(x) for x in npz["doc_ids"]]
        S = Q @ V.T
        bm = BM25(chunks)
        lists = []
        for qi, q in enumerate(queries):
            order = [remap(int(i)) for i in np.argsort(-S[qi], kind="stable")[:800]]
            bs = bm.scores(q["query"])
            bm_order = list(np.argsort(-np.asarray(bs), kind="stable")[:800])
            lists.append(collapse(rrf_fuse([order, bm_order]), al_new_owner, doc_ids, args.top))
        per_source["hybrid"] = lists
        print(f"[{args.name}] source hybrid: stage-1 done", file=sys.stderr)

    port = free_port()
    log = open(f"/tmp/rerank-{args.name}-server.log", "w")
    proc = subprocess.Popen(
        [LLAMA_SERVER, "-m", args.gguf, "--reranking", "-c", str(args.ctx), "-ngl", "99",
         "-np", str(args.slots), "--port", str(port), "--host", "127.0.0.1", "--no-warmup"],
        stdout=log, stderr=log,
    )
    try:
        wait_health(port, proc)
        url = f"http://127.0.0.1:{port}"
        lock = threading.Lock()
        results = {}

        def run_source(sname: str) -> None:
            lists = per_source[sname]
            stage1_rows, reranked_rows = [], []
            lat: list[float] = []

            def handle(qi: int):
                q = queries[qi]
                cand_docs, chunk_of = lists[qi]
                texts = [chunks[chunk_of[d]][: args.doc_chars] for d in cand_docs]
                t0 = time.time()
                r = post_rerank(url, q["query"], texts)
                dt = (time.time() - t0) * 1000.0
                scores = {cand_docs[it["index"]]: it["relevance_score"] for it in r["results"]}
                reranked = sorted(cand_docs, key=lambda d: (-scores.get(d, 0.0), cand_docs.index(d)))
                return qi, dt, reranked, cand_docs, scores

            with ThreadPoolExecutor(max_workers=args.workers) as pool:
                out = list(pool.map(handle, range(len(queries))))
            out.sort()
            for qi, dt, reranked, cand_docs, _scores in out:
                q = queries[qi]
                lat.append(dt)
                stage1_rows.append(score_ranking(cand_docs, q["grades"]))
                reranked_rows.append(score_ranking(reranked, q["grades"]))
            results[sname] = {
                "stage1": summarise(stage1_rows),
                "reranked": summarise(reranked_rows),
                "latency": {
                    "rerank_ms_p50": round(statistics.median(lat), 1),
                    "rerank_ms_p95": round(sorted(lat)[max(0, int(0.95 * len(lat)) - 1)], 1),
                    "docs": len(queries) * args.top,
                    "ms_per_query_50docs": round(sum(lat) / len(lat), 1),
                    "docs_per_sec": round(len(queries) * args.top / (sum(lat) / 1000.0), 1),
                },
            }
            print(f"[{args.name}] source {sname}: {results[sname]}", file=sys.stderr)

        for s in source_names:
            run_source(s)
        peak_rss = rss_mb(proc.pid)
        record = {
            "reranker": args.name,
            "gguf": args.gguf,
            "top": args.top,
            "doc_chars": args.doc_chars,
            "workers": args.workers,
            "sources": results,
            "server_rss_mb_peak": round(peak_rss, 1),
            "engine": f"llama-server {LLAMA_SERVER} --reranking -c {args.ctx} -ngl 99 -np {args.slots}",
            "set": "eval/embed/MANIFEST.json (531 docs, 212 queries)",
            "host": {"cpu": "Apple M1", "cores": 8, "ram_mb": 16384, "os": "macOS 26.1 aarch64"},
        }
        Path(args.out).write_text(json.dumps(record, indent=2) + "\n")
        print(json.dumps({k: {"stage1": v["stage1"], "reranked": v["reranked"]}
                          for k, v in results.items()}))
        return 0
    finally:
        proc.terminate()
        try:
            proc.wait(timeout=10)
        except Exception:
            proc.kill()
        log.close()


if __name__ == "__main__":
    raise SystemExit(main())
