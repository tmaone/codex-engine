#!/usr/bin/env python3
"""Deep-research fan-out runner for round 17 (R-PROG-1 / R-PROG-2).

Drives the local web-search-plus CLI (search.py) and the DonSeTch CLI, both of
which accept --json, so every call is recorded without transcription:

  python3 PROG-fanout-run.py <ITEM> <angles.json>

angles.json: [{"angle": "A1-...", "query": "...", "donsetch_intent": "auto"}]

Records one JSON object per call to R-PROG-<n>-fanout.jsonl in this directory:
  {ts, item, angle, query, provider, mode, count, returned, elapsed_ms, error, urls}
"""
import datetime
import json
import os
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
WSP = os.path.expanduser("~/.hermes/plugins/web-search-plus")
ENV_FILE = os.path.expanduser("~/.hermes/.env")

PROVIDERS = ["brave", "exa", "parallel", "keenable", "tavily", "firecrawl"]


def env():
    e = dict(os.environ)
    try:
        for line in open(ENV_FILE):
            line = line.strip()
            if line and not line.startswith("#") and "=" in line:
                k, v = line.split("=", 1)
                e.setdefault(k.strip(), v.strip())
    except OSError:
        pass
    return e


E = env()


def urls_of(obj):
    """Best-effort URL extraction from either CLI's JSON envelope."""
    if isinstance(obj, dict):
        for key in ("results", "items", "organic"):
            v = obj.get(key)
            if isinstance(v, list):
                return [r.get("url") or r.get("link") or r.get("href") for r in v if isinstance(r, dict)]
        meta = obj.get("meta")
        if isinstance(meta, dict) and isinstance(meta.get("results"), list):
            return [r.get("url") for r in meta["results"] if isinstance(r, dict)]
    if isinstance(obj, list):
        return [r.get("url") for r in obj if isinstance(r, dict)]
    return []


def call_wsp(query, provider, mode, count):
    cmd = ["python3", "search.py", "--query", query, "--json", "--max-results", str(count)]
    if mode == "research":
        cmd += ["--mode", "research"]
    else:
        cmd += ["--provider", provider]
    t0 = time.time()
    p = subprocess.run(cmd, cwd=WSP, env=E, capture_output=True, text=True, timeout=300)
    el = int((time.time() - t0) * 1000)
    try:
        obj = json.loads(p.stdout)
    except Exception:
        return [], None, el, (p.stdout[-300:] + p.stderr[-300:]).strip()[:400]
    err = obj.get("error")
    if isinstance(err, dict):
        err = err.get("message") or str(err)
    return urls_of(obj), obj, el, err


def call_donsetch(query, intent, count):
    cmd = ["donsetch", "search", query, "--intent", intent, "--max-results", str(count), "--json"]
    t0 = time.time()
    p = subprocess.run(cmd, env=E, capture_output=True, text=True, timeout=300)
    el = int((time.time() - t0) * 1000)
    body = p.stdout
    i = body.find("{")
    try:
        obj = json.loads(body[i:]) if i >= 0 else {}
    except Exception:
        return [], el, (body[-300:] + p.stderr[-300:]).strip()[:400]
    if not obj.get("ok", True):
        return [], el, str(obj.get("error") or "not ok")[:400]
    return urls_of(obj), el, None


def main():
    item, angles_file = sys.argv[1], sys.argv[2]
    angles = json.load(open(angles_file))
    out = os.path.join(HERE, f"{item}-fanout.jsonl")
    f = open(out, "a")
    rows = 0
    for a in angles:
        q, ang = a["query"], a["angle"]
        plan = [("research-fused", "research", 20)]
        plan += [(p, "normal", 20) for p in PROVIDERS]
        plan += [("donsetch", "donsetch", 12)]
        for prov, mode, count in plan:
            if prov == "donsetch":
                urls, el, err = call_donsetch(q, a.get("donsetch_intent", "auto"), count)
            else:
                urls, obj, el, err = call_wsp(q, prov, mode, count)
            rec = {
                "ts": datetime.datetime.now().strftime("%Y-%m-%dT%H:%M:%S"),
                "item": item, "angle": ang, "query": q, "provider": prov, "mode": mode,
                "count": count, "returned": len([u for u in urls if u]), "elapsed_ms": el,
                "error": (err or None), "urls": [u for u in urls if u],
            }
            f.write(json.dumps(rec) + "\n")
            f.flush()
            rows += 1
            print(f"{ang} {prov:15s} n={rec['returned']:3d} {el:5d}ms err={rec['error']}", flush=True)
    print(f"wrote {rows} records to {out}")


if __name__ == "__main__":
    main()
