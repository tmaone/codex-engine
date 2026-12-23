#!/usr/bin/env python3
"""Roll-up of a fan-out JSONL into the README §2.4 summary shape."""
import collections
import json
import os
import statistics
import sys

HERE = os.path.dirname(os.path.abspath(__file__))


def summarize(item):
    path = os.path.join(HERE, f"{item}-fanout.jsonl")
    recs = [json.loads(l) for l in open(path) if l.strip()]
    prov = collections.defaultdict(lambda: {"calls": 0, "results": 0, "zero_result_calls": 0,
                                            "errors": 0, "lat": []})
    urls = set()
    queries = set()
    angles = set()
    for r in recs:
        p = prov[r["provider"]]
        p["calls"] += 1
        p["results"] += r["returned"]
        if r["returned"] == 0:
            p["zero_result_calls"] += 1
        if r.get("error"):
            p["errors"] += 1
        p["lat"].append(r.get("elapsed_ms") or 0)
        urls.update(r["urls"])
        queries.add(r["query"])
        angles.add(r["angle"])
    out = {"item": item, "queries": len(queries), "angles": len(angles), "calls": len(recs),
           "results": sum(r["returned"] for r in recs), "unique_urls": len(urls),
           "providers": {}, "ts": recs[-1]["ts"] if recs else None}
    for k, v in prov.items():
        out["providers"][k] = {"calls": v["calls"], "results": v["results"],
                               "zero_result_calls": v["zero_result_calls"], "errors": v["errors"],
                               "median_ms": int(statistics.median(v["lat"])) if v["lat"] else 0}
    json.dump(out, open(os.path.join(HERE, f"{item}-fanout-summary.json"), "w"), indent=1)
    return out


if __name__ == "__main__":
    for it in sys.argv[1:]:
        s = summarize(it)
        print(json.dumps(s, indent=1))
