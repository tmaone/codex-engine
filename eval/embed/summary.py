#!/usr/bin/env python3
"""T216 / ORD-212 — aggregate eval/embed/results/*.json into the results table."""
from __future__ import annotations

import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
RES = HERE / "results"


def main() -> None:
    rows = []
    for path in sorted(RES.glob("*.json")):
        if path.name.endswith("-mrl.json") or "noprefix" in path.name:
            continue
        rec = json.loads(path.read_text())
        if "metrics" not in rec:
            continue
        dense = rec["metrics"]["dense"]
        hybrid = rec["metrics"].get("hybrid_bm25_rrf60", {})
        lat = rec.get("latency", {})
        cost = rec.get("cost", {})
        rows.append(
            {
                "model": rec.get("model"),
                "dims": rec.get("dims"),
                "chunks": rec.get("chunks"),
                "pooling": rec.get("pooling"),
                "prefix": "yes" if rec.get("query_prefix") else "no",
                "d_r1": dense.get("recall@1"),
                "d_r5": dense.get("recall@5"),
                "d_r10": dense.get("recall@10"),
                "d_r50": dense.get("recall@50"),
                "d_mrr": dense.get("mrr"),
                "d_ndcg": dense.get("ndcg@10"),
                "h_r5": hybrid.get("recall@5"),
                "h_r10": hybrid.get("recall@10"),
                "h_mrr": hybrid.get("mrr"),
                "h_ndcg": hybrid.get("ndcg@10"),
                "q_p50": lat.get("query_ms_p50"),
                "chunks_s": lat.get("docs_per_sec"),
                "rss": cost.get("server_rss_mb_peak"),
            }
        )
    hdr = ("model", "dims", "chunks", "pooling", "prefix", "d_r1", "d_r5", "d_r10", "d_r50",
           "d_mrr", "d_ndcg", "h_r5", "h_r10", "h_mrr", "h_ndcg", "q_p50", "chunks_s", "rss")
    print("| " + " | ".join(hdr) + " |")
    print("|" + "---|" * len(hdr))
    for r in rows:
        print("| " + " | ".join(str(r.get(h, "")) for h in hdr) + " |")


if __name__ == "__main__":
    main()
