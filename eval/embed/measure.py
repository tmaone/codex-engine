#!/usr/bin/env python3
"""T216 / ORD-212 — embedder measurement harness (llama.cpp llama-server embeddings).

Runs one candidate model over the frozen set (eval/embed/corpus.jsonl + queries.jsonl):
  dense retrieval   recall@1/5/10/50, MRR, nDCG@10 (graded, gains 2^g-1), per subset
  hybrid (dense+BM25, RRF k=60)  the same metrics
  cost / latency    query embed p50/p95, per-doc embed ms, docs/s, index bytes, server RSS

The script starts llama-server on an ephemeral port with `--embeddings --pooling <p>`, embeds
every chunk of every document at the configured chunk size, embeds the queries (optionally with
the card's instruction prefix), and records everything into one JSON file.
"""
from __future__ import annotations

import argparse
import json
import math
import os
import re
import socket
import statistics
import subprocess
import sys
import time
import urllib.request
from collections import defaultdict
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
LLAMA_SERVER = os.environ.get("LLAMA_SERVER", "/opt/homebrew/bin/llama-server")

STOP = set(
    """a an and are as at be by for from has have in into is it its of on or that the their this to
    was were will with not no but if then than so as we you our us his her they them he she i
    can could should would may might must do does did done make made over under more most less""".split()
)


def free_port() -> int:
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


def chunk_text(text: str, chars: int) -> list[str]:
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
            if cur:
                chunks.append(cur)
            cur = p
    if cur:
        chunks.append(cur)
    return chunks


def tokenize_bm25(text: str) -> list[str]:
    return [w for w in re.findall(r"[a-z0-9_./-]+", text.lower()) if w not in STOP and len(w) > 1]


def bm25_scores(query: str, chunks: list[str], k1: float = 1.5, b: float = 0.75) -> list[float]:
    docs = [tokenize_bm25(c) for c in chunks]
    n = len(docs)
    avgdl = sum(len(d) for d in docs) / max(1, n)
    df: dict[str, int] = defaultdict(int)
    for d in docs:
        for t in set(d):
            df[t] += 1
    q = tokenize_bm25(query)
    scores = []
    for d in docs:
        dl = len(d)
        tf: dict[str, int] = defaultdict(int)
        for t in d:
            tf[t] += 1
        s = 0.0
        for t in q:
            if tf.get(t, 0) == 0:
                continue
            idf = math.log(1 + (n - df[t] + 0.5) / (df[t] + 0.5))
            s += idf * (tf[t] * (k1 + 1)) / (tf[t] + k1 * (1 - b + b * dl / avgdl))
        scores.append(s)
    return scores


def rrf_fuse(lists: list[list[int]], k: int = 60) -> list[int]:
    scores: dict[int, float] = defaultdict(float)
    for ranking in lists:
        for rank, idx in enumerate(ranking, 1):
            scores[idx] += 1.0 / (k + rank)
    return sorted(scores, key=lambda i: (-scores[i], i))


def cosine(a: list[float], b: list[float]) -> float:
    return sum(x * y for x, y in zip(a, b))


def normalise(v: list[float]) -> list[float]:
    n = math.sqrt(sum(x * x for x in v)) or 1.0
    return [x / n for x in v]


class BM25:
    """Inverted-index BM25 over the chunk list (built once, queried per query)."""

    def __init__(self, chunks: list[str], k1: float = 1.5, b: float = 0.75):
        self.k1, self.b = k1, b
        self.n = len(chunks)
        self.tokens = [tokenize_bm25(c) for c in chunks]
        self.dl = [len(t) for t in self.tokens]
        self.avgdl = sum(self.dl) / max(1, self.n)
        self.idf: dict[str, float] = {}
        self.postings: dict[str, list[tuple[int, int]]] = defaultdict(list)
        for idx, toks in enumerate(self.tokens):
            tf: dict[str, int] = defaultdict(int)
            for t in toks:
                tf[t] += 1
            for t, c in tf.items():
                self.postings[t].append((idx, c))
        for t, plist in self.postings.items():
            df = len(plist)
            self.idf[t] = math.log(1 + (self.n - df + 0.5) / (df + 0.5))

    def scores(self, query: str) -> list[float]:
        out = [0.0] * self.n
        k1, b, avgdl = self.k1, self.b, self.avgdl
        for t in set(tokenize_bm25(query)):
            if t not in self.postings:
                continue
            idf = self.idf[t]
            for idx, c in self.postings[t]:
                dl = self.dl[idx]
                out[idx] += idf * (c * (k1 + 1)) / (c + k1 * (1 - b + b * dl / avgdl))
        return out


def embed_batch(url: str, texts: list[str]) -> list[list[float]]:
    """One request; on an HTTP error, fall back to halves (then single texts)."""
    try:
        payload = json.dumps({"input": texts}).encode()
        req = urllib.request.Request(
            url + "/v1/embeddings", data=payload, headers={"Content-Type": "application/json"}
        )
        with urllib.request.urlopen(req, timeout=600) as resp:
            data = json.loads(resp.read())
        items = sorted(data["data"], key=lambda d: d["index"])
        return [normalise(item["embedding"]) for item in items]
    except Exception:
        if len(texts) == 1:
            raise
        mid = len(texts) // 2
        return embed_batch(url, texts[:mid]) + embed_batch(url, texts[mid:])


def wait_health(port: int, proc: subprocess.Popen, timeout: float = 180.0) -> None:
    deadline = time.time() + timeout
    url = f"http://127.0.0.1:{port}/health"
    while time.time() < deadline:
        if proc.poll() is not None:
            raise RuntimeError(f"llama-server exited with {proc.returncode}")
        try:
            with urllib.request.urlopen(url, timeout=2) as r:
                if r.status == 200:
                    return
        except Exception:
            time.sleep(0.5)
    raise TimeoutError("llama-server did not become ready")


def rss_mb(pid: int) -> float:
    try:
        out = subprocess.check_output(["ps", "-o", "rss=", "-p", str(pid)], text=True).strip()
        return int(out) / 1024.0
    except Exception:
        return 0.0


def score_ranking(ranking: list[str], grades: dict[str, int], k: int = 10) -> dict:
    top = ranking[:k]
    judged = {d for d, g in grades.items() if g >= 1}
    out = {}
    for kk in (1, 5, 10, 50):
        hit = len(set(ranking[:kk]) & judged)
        out[f"recall@{kk}"] = hit / max(1, len(judged))
    rr = 0.0
    for rank, d in enumerate(ranking, 1):
        if d in judged:
            rr = 1.0 / rank
            break
    out["mrr"] = rr
    # nDCG@10 (graded gains 2^g - 1)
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


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--model", required=True, help="label, e.g. qwen3-emb-06b")
    ap.add_argument("--gguf", required=True)
    ap.add_argument("--pooling", default="last", choices=["last", "mean", "cls", "none", "rank", "model"])
    ap.add_argument("--query-prefix", default="")
    ap.add_argument("--passage-prefix", default="")
    ap.add_argument("--chunk-chars", type=int, default=1024)
    ap.add_argument("--ngl", type=int, default=99)
    ap.add_argument("--ctx", type=int, default=8192)
    ap.add_argument("--mrl", type=int, default=0, help="truncate embeddings to this dim (0 = no)")
    ap.add_argument("--no-hybrid", action="store_true")
    ap.add_argument("--batch", type=int, default=8)
    ap.add_argument("--out", required=True)
    args = ap.parse_args()

    docs = [json.loads(l) for l in (HERE / "corpus.jsonl").read_text().splitlines() if l.strip()]
    queries = [json.loads(l) for l in (HERE / "queries.jsonl").read_text().splitlines() if l.strip()]
    chunks: list[str] = []
    owner: list[str] = []
    for d in docs:
        for c in chunk_text(d["text"], args.chunk_chars):
            chunks.append(c)
            owner.append(d["id"])
    print(f"[{args.model}] docs={len(docs)} chunks={len(chunks)} queries={len(queries)}", file=sys.stderr)

    port = free_port()
    log = open(f"/tmp/embed-{args.model}-server.log", "w")
    srv_cmd = [
        LLAMA_SERVER, "-m", args.gguf, "--embeddings",
        "-c", str(args.ctx), "-ngl", str(args.ngl), "--port", str(port),
        "--host", "127.0.0.1", "-b", "2048", "-ub", "2048", "--no-warmup",
    ]
    if args.pooling != "model":
        srv_cmd[3:3] = ["--pooling", args.pooling]
    proc = subprocess.Popen(srv_cmd, stdout=log, stderr=log)
    try:
        wait_health(port, proc)
        url = f"http://127.0.0.1:{port}"
        # corpus embed
        t0 = time.time()
        vectors: list[list[float]] = []
        for i in range(0, len(chunks), args.batch):
            batch = chunks[i : i + args.batch]
            if args.passage_prefix:
                batch = [args.passage_prefix + text for text in batch]
            vectors.extend(embed_batch(url, batch))
        embed_secs = time.time() - t0
        if args.mrl:
            vectors = [normalise(v[: args.mrl]) for v in vectors]
        # queries: time each
        q_lat: list[float] = []
        q_vecs: list[list[float]] = []
        for q in queries:
            text = (args.query_prefix + q["query"]) if args.query_prefix else q["query"]
            ts = time.time()
            v = embed_batch(url, [text])[0]
            q_lat.append((time.time() - ts) * 1000.0)
            if args.mrl:
                v = normalise(v[: args.mrl])
            q_vecs.append(v)
        peak_rss = rss_mb(proc.pid)

        V = np.asarray(vectors, dtype=np.float32)  # (chunks, dims), normalised
        Q = np.asarray(q_vecs, dtype=np.float32)
        dims = len(q_vecs[0])
        S = Q @ V.T
        bm = None if args.no_hybrid else BM25(chunks)
        # doc of chunk index, as ints for collapse
        doc_ids = sorted({d for d in owner})
        doc_index = {d: i for i, d in enumerate(doc_ids)}
        owner_idx = [doc_index[d] for d in owner]

        # save the vectors (float16) so levers can be recomputed without re-embedding
        try:
            np.savez_compressed(
                Path(args.out).with_suffix(".vec.npz"),
                V=V.astype(np.float16), Q=Q.astype(np.float16),
                owner=np.asarray(owner_idx, dtype=np.int32),
                doc_ids=np.asarray(doc_ids), qids=np.asarray([q["id"] for q in queries]),
            )
        except Exception as exc:  # a missing sidecar is not fatal
            print(f"warn: could not save vectors: {exc}", file=sys.stderr)

        dense_rows, hybrid_rows = [], []
        for qi, q in enumerate(queries):
            sims = S[qi]
            order = list(np.argsort(-sims, kind="stable")[:600])
            seen: set[int] = set()
            ranking: list[str] = []
            for i in order:
                d = owner_idx[i]
                if d not in seen:
                    seen.add(d)
                    ranking.append(doc_ids[d])
                    if len(ranking) >= 50:
                        break
            dense_rows.append(score_ranking(ranking, q["grades"]))
            if bm is not None:
                bs = bm.scores(q["query"])
                bm_order = list(np.argsort(-np.asarray(bs), kind="stable")[:600])
                fused = rrf_fuse([order, bm_order])
                seen = set()
                hranking: list[str] = []
                for i in fused:
                    d = owner_idx[i]
                    if d not in seen:
                        seen.add(d)
                        hranking.append(doc_ids[d])
                        if len(hranking) >= 50:
                            break
                hybrid_rows.append(score_ranking(hranking, q["grades"]))
        # MRL lever: truncate the vectors to 256/512/1024 dims, renormalise, rescore (no re-embed)
        mrl = {}
        for cut in (256, 512, 1024):
            if cut >= dims:
                continue
            Vc = V[:, :cut]
            Vc = Vc / (np.linalg.norm(Vc, axis=1, keepdims=True) + 1e-9)
            Qc = Q[:, :cut]
            Qc = Qc / (np.linalg.norm(Qc, axis=1, keepdims=True) + 1e-9)
            Sc = Qc @ Vc.T
            rows = []
            for qi, q in enumerate(queries):
                order = list(np.argsort(-Sc[qi], kind="stable")[:600])
                seen = set()
                ranking = []
                for i in order:
                    d = owner_idx[i]
                    if d not in seen:
                        seen.add(d)
                        ranking.append(doc_ids[d])
                        if len(ranking) >= 50:
                            break
                rows.append(score_ranking(ranking, q["grades"]))
            mrl[str(cut)] = summarise(rows)
        subsets = sorted({q["subset"] for q in queries})
        per_subset = {}
        for s in subsets:
            idx = [i for i, q in enumerate(queries) if q["subset"] == s]
            per_subset[s] = {
                "n": len(idx),
                "dense": summarise([dense_rows[i] for i in idx]),
                **({"hybrid": summarise([hybrid_rows[i] for i in idx])} if hybrid_rows else {}),
            }
        dims = len(q_vecs[0])
        record = {
            "model": args.model,
            "gguf": args.gguf,
            "pooling": args.pooling,
            "query_prefix": args.query_prefix,
            "chunk_chars": args.chunk_chars,
            "mrl_dims": args.mrl or dims,
            "dims": dims,
            "docs": len(docs),
            "chunks": len(chunks),
            "queries": len(queries),
            "host": {"cpu": "Apple M1", "cores": 8, "ram_mb": 16384, "os": "macOS 26.1 aarch64"},
            "engine": f"llama-server {LLAMA_SERVER}",
            "metrics": {
                "dense": summarise(dense_rows),
                **({"hybrid_bm25_rrf60": summarise(hybrid_rows)} if hybrid_rows else {}),
                **({"mrl": mrl} if mrl else {}),
                "per_subset": per_subset,
            },
            "latency": {
                "query_ms_p50": round(statistics.median(q_lat), 2),
                "query_ms_p95": round(sorted(q_lat)[max(0, int(0.95 * len(q_lat)) - 1)], 2),
                "corpus_embed_secs": round(embed_secs, 1),
                "docs_per_sec": round(len(chunks) / embed_secs, 2),
                "ms_per_chunk": round(embed_secs * 1000.0 / len(chunks), 2),
            },
            "cost": {
                "index_bytes_fp32": dims * len(chunks) * 4,
                "server_rss_mb_peak": round(peak_rss, 1),
            },
        }
        Path(args.out).write_text(json.dumps(record, indent=2) + "\n")
        print(json.dumps({"model": args.model, "metrics": record["metrics"]["dense"],
                          "hybrid": record["metrics"].get("hybrid_bm25_rrf60"),
                          "latency": record["latency"], "cost": record["cost"]}))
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
