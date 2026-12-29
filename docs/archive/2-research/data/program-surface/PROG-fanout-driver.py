#!/usr/bin/env python3
"""R-PROG-7 / R-PROG-9 fan-out driver.

Runs the README §2 recipe through the same CLI code path as the
`web_search_plus` tool plugin (search.py, web-search-plus) and the local
`donsetch` binary, for each query angle, and appends one JSON record per call
to <item>-fanout.jsonl. Provider keys are read from ~/.hermes/.env.

Usage: python3 PROG-fanout-driver.py R-PROG-7 [A1 A2 ...]
"""
import json
import os
import re
import statistics
import subprocess
import sys
import time
from datetime import datetime, timezone
from urllib.parse import urlparse

HERE = os.path.dirname(os.path.abspath(__file__))
WSP = os.path.expanduser("~/.hermes/plugins/web-search-plus/search.py")
PROVIDERS = ["brave", "exa", "parallel", "keenable", "tavily", "firecrawl"]

ANGLES = {
    "R-PROG-7": [
        ("A1", "LLM extract command line tool schema from man page help text function calling"),
        ("A2", "NL2Bash Bash command generation benchmark accuracy LLM tool documentation"),
        ("A3", "docstring to JSON schema LLM automatic tool schema generation from documentation"),
        ("A4", "LLM tool calling hallucinated parameters invented function schema accuracy study error"),
        ("A5", "quote then extract chunking long document structured extraction small LLM prompt few-shot section"),
        ("A6", "grammar constrained decoding JSON schema small language model accuracy valid output"),
        ("A7", "man page parser structured JSON mandoc mdoc macro .Fl .Ar options extraction"),
        ("A8", "OpenAPI specification generation from documentation LLM endpoint schema extraction"),
    ],
    "R-PROG-9": [
        ("B1", "local LLM inference cost per document on-device extraction tokens per second Apple silicon llama.cpp"),
        ("B2", "llama-server parallel slots continuous batching prompt cache system prompt reuse llama.cpp"),
        ("B3", "macOS launchd background job low priority battery power source pause process QoS"),
        ("B4", "incremental document indexing content hash change detection refresh pipeline version"),
        ("B5", "embedding vector storage size per document sqlite index footprint bytes per record"),
        ("B6", "graceful degradation fallback deterministic parser heuristic no LLM documentation extraction"),
        ("B7", "llama.cpp prompt caching context reuse --cache-reuse KV cache system prompt prefix performance"),
        ("B8", "man page corpus token count documentation index size embedded device storage budget"),
    ],
}


def load_host_env():
    p = os.path.expanduser("~/.hermes/.env")
    if not os.path.exists(p):
        return
    with open(p, encoding="utf-8", errors="ignore") as f:
        for line in f:
            line = line.strip()
            if not line or line.startswith("#") or "=" not in line:
                continue
            k, v = line.split("=", 1)
            k = k.strip().replace("export ", "").strip()
            v = v.strip().strip('"').strip("'")
            if k and k not in os.environ:
                os.environ[k] = v


load_host_env()


def now():
    return datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def run(cmd, timeout=120):
    t0 = time.time()
    try:
        p = subprocess.run(cmd, capture_output=True, text=True, timeout=timeout)
        return p.stdout, p.stderr, p.returncode, int((time.time() - t0) * 1000)
    except subprocess.TimeoutExpired:
        return "", "timeout", 124, int((time.time() - t0) * 1000)


def parse_wsp(stdout):
    s = stdout.strip()
    if not s:
        return [], "empty stdout", {}
    try:
        i = s.find("{")
        d = json.loads(s[i:])
    except Exception as e:  # noqa: BLE001
        return [], f"json parse: {e}", {}
    if isinstance(d, dict) and d.get("error"):
        return [], str(d.get("error"))[:200], {"error_type": d.get("error_type")}
    res = d.get("results") or []
    urls = [r.get("url") for r in res if isinstance(r, dict) and r.get("url")]
    extra = {}
    if d.get("fused_providers"):
        extra["fused_providers"] = d["fused_providers"]
    if d.get("provider"):
        extra["reported_provider"] = d.get("provider")
    if res and not urls:
        extra["note"] = "results present without url field"
    return urls, None, extra


def parse_ds(stdout):
    s = stdout.strip()
    try:
        i = s.find("{")
        d = json.loads(s[i:])
    except Exception as e:  # noqa: BLE001
        return [], f"json parse: {e}", {}
    content = d.get("content") or ""
    urls = []
    for m in re.finditer(r"https?://[^\s·\)\]]+", content):
        u = m.group(0).rstrip(".,;)")
        if urlparse(u).netloc and u not in urls:
            urls.append(u)
    extra = {}
    if d.get("ok") is False:
        return urls, f"ok=false: {str(d.get('error'))[:160]}", extra
    return urls, None, extra


def main():
    item = sys.argv[1]
    only = set(sys.argv[2:]) or None
    jsonl = os.path.join(HERE, f"{item}-fanout.jsonl")
    angles = ANGLES[item]

    def log(angle, query, provider, mode, count, returned, elapsed, error, urls, extra=None):
        rec = {"ts": now(), "item": item, "angle": angle, "query": query, "provider": provider,
               "mode": mode, "count": count, "returned": returned, "elapsed_ms": elapsed,
               "error": error, "urls": urls}
        if extra:
            rec.update(extra)
        with open(jsonl, "a", encoding="utf-8") as f:
            f.write(json.dumps(rec, ensure_ascii=False) + "\n")

    for angle, query in angles:
        if only and angle not in only:
            continue
        out, err, rc, ms = run([sys.executable, WSP, "--query", query, "--mode", "research",
                                "--research-time-budget", "45", "--max-results", "20",
                                "--compact", "--json", "--no-cache"], timeout=150)
        urls, e, extra = parse_wsp(out)
        if rc != 0 and not e:
            e = f"rc={rc}: {err.strip()[:120]}"
        log(angle, query, "research", "research", 20, len(urls), ms, e, urls, extra)
        print(angle, "research", len(urls), ms, e or "", flush=True)
        for prov in PROVIDERS:
            out, err, rc, ms = run([sys.executable, WSP, "--query", query, "--provider", prov,
                                    "--max-results", "20", "--compact", "--json", "--no-cache"],
                                   timeout=90)
            urls, e, extra = parse_wsp(out)
            if rc != 0 and not e:
                e = f"rc={rc}: {err.strip()[:120]}"
            log(angle, query, prov, "provider-links", 20, len(urls), ms, e, urls, extra)
            print(angle, prov, len(urls), ms, e or "", flush=True)
        for intent in ("paper", "code"):
            out, err, rc, ms = run(["donsetch", "search", query, "--intent", intent,
                                    "--max-results", "12", "--json", "-q"], timeout=90)
            urls, e, extra = parse_ds(out)
            if rc != 0 and not e:
                e = f"rc={rc}: {err.strip()[:160]}"
            log(angle, query, "donsetch", f"intent={intent}", 12, len(urls), ms, e, urls, extra)
            print(angle, "donsetch", intent, len(urls), ms, e or "", flush=True)

    # roll-up
    recs = []
    if os.path.exists(jsonl):
        with open(jsonl, encoding="utf-8") as f:
            for line in f:
                if line.strip():
                    recs.append(json.loads(line))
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
        for u in r["urls"]:
            allurls.add(u)
    out = {k: {"calls": v["calls"], "results": v["results"], "zero_result_calls": v["zero_result_calls"],
               "errors": v["errors"],
               "median_ms": int(statistics.median(v["latency"])) if v["latency"] else None}
           for k, v in provs.items()}
    summary = {"item": item, "ts": now(), "queries": len(angles),
               "query_angles": {a: q for a, q in angles},
               "donsetch_searches": sum(1 for r in recs if r["provider"] == "donsetch"),
               "providers": out, "calls": len(recs),
               "results_total": sum(r["returned"] for r in recs),
               "unique_urls": len(allurls), "unique_domains": len({urlparse(u).netloc for u in allurls}),
               "pages_read": None, "pages_read_urls": [],
               "note": ("Fan-out through the web-search-plus plugin CLI (search.py --mode research "
                        "--research-time-budget 45; --provider <p> --max-results 20 --compact --json "
                        "--no-cache) with keys from ~/.hermes/.env, plus donsetch (--intent paper|code).")}
    with open(os.path.join(HERE, f"{item}-fanout-summary.json"), "w", encoding="utf-8") as f:
        json.dump(summary, f, indent=1, ensure_ascii=False)
    print(json.dumps({k: summary[k] for k in ("calls", "results_total", "unique_urls", "providers")}, indent=1))


if __name__ == "__main__":
    main()
