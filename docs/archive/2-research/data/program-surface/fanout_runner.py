#!/usr/bin/env python3
"""Round-17 fan-out runner (R-PROG-8, R-PROG-10).

Runs the web-search-plus plugin CLI (keys loaded from ~/.hermes/.env by the caller)
for every angle x route and appends one JSON object per call to a jsonl file.
Shape matches docs/2-research/data/R2-fanout.jsonl:
  {ts, item, angle, query, provider, mode, count, returned, elapsed_ms, error, urls}

Usage: fanout_runner.py <item> <out.jsonl> <queries.json>
"""
import json, subprocess, sys, time, os, datetime, hashlib

PLUGIN = os.path.expanduser("~/.hermes/plugins/web-search-plus/search.py")
ROUTES = ["auto", "brave", "exa", "parallel", "keenable", "tavily", "firecrawl", "donsetch"]
COUNT = 20


def run(query, provider, count):
    cmd = [sys.executable, PLUGIN, "--query", query, "--provider", provider,
           "--max-results", str(count), "--json"]
    if provider == "auto":
        cmd.append("--auto")
    t0 = time.time()
    try:
        p = subprocess.run(cmd, capture_output=True, text=True, timeout=120)
        ms = int((time.time() - t0) * 1000)
        if p.returncode != 0:
            return [], ms, (p.stderr or p.stdout)[-300:].strip() or f"rc={p.returncode}"
        d = json.loads(p.stdout)
        urls = [r.get("url") for r in d.get("results", []) if r.get("url")]
        return urls, ms, None
    except Exception as e:  # noqa
        return [], int((time.time() - t0) * 1000), repr(e)[:300]


def main():
    item, out, qfile = sys.argv[1], sys.argv[2], sys.argv[3]
    queries = json.load(open(qfile))
    seen = set()
    if os.path.exists(out):
        for line in open(out):
            try:
                j = json.loads(line)
                seen.add((j["item"], j["angle"], j["provider"]))
            except Exception:
                pass
    with open(out, "a") as fh:
        for angle, q in queries:
            for prov in ROUTES:
                if (item, angle, prov) in seen:
                    continue
                urls, ms, err = run(q, prov, COUNT)
                rec = {"ts": datetime.datetime.now().isoformat(timespec="seconds"),
                       "item": item, "angle": angle, "query": q, "provider": prov,
                       "mode": "auto" if prov == "auto" else "provider",
                       "count": COUNT, "returned": len(urls), "elapsed_ms": ms,
                       "error": err, "urls": urls[:25]}
                fh.write(json.dumps(rec) + "\n")
                fh.flush()
                print(f"{item} {angle} {prov} {len(urls)} {ms}ms {err or ''}", flush=True)
                time.sleep(0.4)


if __name__ == "__main__":
    main()
