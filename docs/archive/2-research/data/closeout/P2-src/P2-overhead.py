#!/usr/bin/env python3
"""P2 — whitespace overhead: token count of the model's raw (pretty-printed)
output vs the same JSON re-serialised compactly, tokenised by the same model.

Usage: python3 P2-overhead.py P2-0.8B-intentframe.jsonl P2-0.8B-contract.jsonl
(needs the 0.8B llama-server on :8087)
"""
import json
import statistics
import sys
import urllib.request


def tokenize(port, text):
    req = urllib.request.Request(f"http://127.0.0.1:{port}/tokenize",
                                data=json.dumps({"content": text, "add_special": False}).encode(),
                                headers={"Content-Type": "application/json"})
    with urllib.request.urlopen(req, timeout=30) as r:
        return len(json.loads(r.read())["tokens"])


def main():
    paths = sys.argv[1:]
    out = []
    for p in paths:
        rows = [json.loads(l) for l in open(p) if json.loads(l).get("parsed")]
        for r in rows:
            doc = json.loads(r["raw"])
            compact = json.dumps(doc, separators=(",", ":"), ensure_ascii=False)
            raw_t = tokenize(8087, r["raw"])
            cmp_t = tokenize(8087, compact)
            out.append({"id": r["id"], "target": r["target"], "raw_chars": len(r["raw"]),
                        "compact_chars": len(compact), "raw_tokens": raw_t, "compact_tokens": cmp_t,
                        "ratio": round(raw_t / max(cmp_t, 1), 2),
                        "tokens_predicted": r.get("tokens_predicted")})
    by = {}
    for o in out:
        by.setdefault(o["target"], []).append(o)
    res = {}
    for t, os_ in by.items():
        res[t] = {"n": len(os_),
                  "raw_tokens_median": statistics.median(o["raw_tokens"] for o in os_),
                  "compact_tokens_median": statistics.median(o["compact_tokens"] for o in os_),
                  "inflation_median": round(statistics.median(o["ratio"] for o in os_), 2),
                  "inflation_min": min(o["ratio"] for o in os_), "inflation_max": max(o["ratio"] for o in os_)}
    print(json.dumps({"summary": res, "rows": out}, indent=1))


if __name__ == "__main__":
    main()
