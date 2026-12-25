#!/usr/bin/env python3
"""Materialise data/graph/graph.db from data/graph/cards and build the semantic index.

Usage: python3 probes/graph/build_graph.py [--no-semantic] [--embedder auto|onnx|tfidf]
Outputs: data/graph/graph.db (nodes, edges, units, meta), data/graph/graph_build.json
"""
from __future__ import annotations

import argparse
import json
import os
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import graph  # noqa: E402


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--no-semantic", action="store_true")
    ap.add_argument("--embedder", default="auto", choices=["auto", "onnx", "tfidf"])
    ap.add_argument("--db", default=graph.DB_PATH)
    ap.add_argument("--cards", default=graph.CARDS_DIR,
                    help="card store to build from (default data/graph/cards; use data/cards for the full store)")
    args = ap.parse_args()
    t0 = time.perf_counter()
    stats = graph.build(args.db, cards_dir=args.cards)
    out = {"graph": stats, "wall_seconds": round(time.perf_counter() - t0, 2),
           "cards_dir": args.cards}
    if not args.no_semantic:
        t1 = time.perf_counter()
        out["semantic"] = graph.index_semantic(args.db, cards_dir=args.cards, prefer=args.embedder)
        out["semantic_wall_seconds"] = round(time.perf_counter() - t1, 2)
    out["db_bytes"] = os.path.getsize(args.db)
    gdir = os.path.dirname(os.path.abspath(args.db))
    os.makedirs(gdir, exist_ok=True)
    with open(os.path.join(gdir, "graph_build.json"), "w") as f:
        json.dump(out, f, indent=1)
    print("wrote", args.db, f"{out['db_bytes']/1e6:.1f} MB in {out['wall_seconds']}s + semantic {out.get('semantic_wall_seconds', 0)}s")


if __name__ == "__main__":
    main()
