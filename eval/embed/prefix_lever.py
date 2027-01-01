#!/usr/bin/env python3
"""T216 / ORD-212 — the instruction-prefix lever: re-embed ONLY the queries without the card's
instruction prefix, reuse the saved corpus vectors, rescore dense + hybrid.

    prefix_lever.py --model qwen3-emb-06b --gguf <gguf> --pooling last \
        --out eval/embed/results/qwen3-emb-06b-noprefix.json
"""
from __future__ import annotations

import argparse
import json
import math
import socket
import subprocess
import sys
import time
import urllib.request
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from measure import (  # noqa: E402
    BM25, chunk_text, embed_batch, free_port, rrf_fuse, summarise, score_ranking, wait_health,
)

HERE = Path(__file__).resolve().parent
LLAMA_SERVER = "/opt/homebrew/bin/llama-server"


def rank_docs(order: list[int], owner_idx: list[int], doc_ids: list[str]) -> list[str]:
    seen: set[int] = set()
    ranking: list[str] = []
    for i in order:
        d = owner_idx[i]
        if d not in seen:
            seen.add(d)
            ranking.append(doc_ids[d])
            if len(ranking) >= 50:
                break
    return ranking


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--model", required=True)
    ap.add_argument("--gguf", required=True)
    ap.add_argument("--pooling", default="last")
    ap.add_argument("--out", required=True)
    args = ap.parse_args()
    npz_path = (HERE / "results" / f"{args.model}.vec.npz")
    if not npz_path.exists():
        print(f"missing {npz_path}", file=sys.stderr)
        return 1
    npz = np.load(npz_path, allow_pickle=True)
    V = npz["V"].astype(np.float32)
    owner_idx = [int(x) for x in npz["owner"]]
    doc_ids = [str(x) for x in npz["doc_ids"]]
    docs = [json.loads(l) for l in (HERE / "corpus.jsonl").read_text().splitlines() if l.strip()]
    chunks: list[str] = []
    for d in docs:
        chunks.extend(chunk_text(d["text"], 1024))
    queries = [json.loads(l) for l in (HERE / "queries.jsonl").read_text().splitlines() if l.strip()]

    port = free_port()
    log = open(f"/tmp/prefix-{args.model}-server.log", "w")
    proc = subprocess.Popen(
        [LLAMA_SERVER, "-m", args.gguf, "--embeddings", "--pooling", args.pooling,
         "-c", "8192", "-ngl", "99", "--port", str(port), "--host", "127.0.0.1",
         "-b", "2048", "-ub", "2048", "--no-warmup"],
        stdout=log, stderr=log,
    )
    try:
        wait_health(port, proc)
        url = f"http://127.0.0.1:{port}"
        Q = np.asarray([embed_batch(url, [q["query"]])[0] for q in queries], dtype=np.float32)
        S = Q @ V.T
        bm = BM25(chunks)
        drows, hrows = [], []
        for qi, q in enumerate(queries):
            order = list(np.argsort(-S[qi], kind="stable")[:600])
            drows.append(score_ranking(rank_docs(order, owner_idx, doc_ids), q["grades"]))
            bs = bm.scores(q["query"])
            bm_order = list(np.argsort(-np.asarray(bs), kind="stable")[:600])
            fused = rrf_fuse([order, bm_order])
            hrows.append(score_ranking(rank_docs(fused, owner_idx, doc_ids), q["grades"]))
        record = {"model": f"{args.model}-noprefix", "query_prefix": "",
                  "metrics": {"dense": summarise(drows), "hybrid_bm25_rrf60": summarise(hrows)}}
        Path(args.out).write_text(json.dumps(record, indent=2) + "\n")
        print(json.dumps(record))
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
