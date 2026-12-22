#!/usr/bin/env python3
"""Dedupe R6-fanout.jsonl (one record per angle/provider/mode, preferring the
successful call) and rebuild R6-fanout-summary.json."""
import json
import os
import re
import statistics
from collections import Counter
from urllib.parse import urlparse

HERE = "/Users/mds/codex-engine/docs/20-implementation/research/data"
JSONL = os.path.join(HERE, "R6-fanout.jsonl")
SUMMARY = os.path.join(HERE, "R6-fanout-summary.json")

best = {}
order = []
with open(JSONL, encoding="utf-8") as f:
    for line in f:
        line = line.strip()
        if not line:
            continue
        r = json.loads(line)
        key = (r["angle"], r["provider"], r["mode"])
        if key not in best:
            best[key] = r
            order.append(key)
        else:
            cur = best[key]
            if (cur.get("error") and not r.get("error")) or (cur.get("returned", 0) == 0 < r.get("returned", 0)):
                best[key] = r

recs = [best[k] for k in order]
with open(JSONL, "w", encoding="utf-8") as f:
    for r in recs:
        f.write(json.dumps(r, ensure_ascii=False) + "\n")

provs = {}
allurls = set()
for r in recs:
    p = provs.setdefault(r["provider"], {"calls": 0, "results": 0, "zero_result_calls": 0,
                                         "errors": 0, "latency": []})
    p["calls"] += 1
    p["results"] += r["returned"]
    if r["returned"] == 0:
        p["zero_result_calls"] += 1
    if r["error"]:
        p["errors"] += 1
    if r["elapsed_ms"] is not None:
        p["latency"].append(r["elapsed_ms"])
    allurls.update(r["urls"])

prov_out = {k: {"calls": v["calls"], "results": v["results"],
                "zero_result_calls": v["zero_result_calls"], "errors": v["errors"],
                "median_ms": int(statistics.median(v["latency"])) if v["latency"] else None}
            for k, v in provs.items()}

summary = {
    "item": "R-IMPL-6",
    "ts": "2026-12-22",
    "queries": 8,
    "query_angles": {r["angle"]: r["query"] for r in recs},
    "donsetch_searches": sum(1 for r in recs if r["provider"] == "donsetch"),
    "providers": prov_out,
    "calls": len(recs),
    "results_total": sum(r["returned"] for r in recs),
    "unique_urls": len(allurls),
    "unique_domains": len({urlparse(u).netloc for u in allurls}),
    "pages_read": None,
    "pages_read_urls": [],
    "arxiv_ids_in_results": len({m.group(1) for u in allurls
                                 for m in [re.search(r"arxiv\.org/(?:abs|html|pdf)/(\d{4}\.\d{4,5})", u)] if m}),
    "note": ("Fan-out ran through the web-search-plus plugin CLI (search.py --mode research "
             "--research-time-budget 45; --provider <p> --max-results 20 --compact --json "
             "--no-cache), the same code path and provider keys as the web_search_plus tool, "
             "plus the local donsetch binary (--intent paper|code). An earlier background "
             "invocation lost the provider keys and its empty records were dropped before this "
             "roll-up; every record here is a foreground call. Duplicate retries were collapsed "
             "to one record per (angle, provider, mode)."),
}
with open(SUMMARY, "w", encoding="utf-8") as f:
    json.dump(summary, f, indent=1, ensure_ascii=False)

print(json.dumps({k: summary[k] for k in ("calls", "results_total", "unique_urls", "unique_domains",
                                          "arxiv_ids_in_results", "providers")}, indent=1))
dom = Counter(urlparse(u).netloc for u in allurls)
print("top domains:", dom.most_common(15))
