#!/usr/bin/env python3
"""R-IMPL-6 fan-out driver.

Runs the README §2 recipe through the same CLI code path as the
`web_search_plus` tool plugin (search.py, web-search-plus) and the local
`donsetch` binary, for each of the eight query angles, and appends one JSON
record per call to R6-fanout.jsonl.

Provider keys are read from ~/.hermes/.env by the shell wrapper that invokes
this script (set -a; . ~/.hermes/.env; set +a); nothing is printed.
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
JSONL = os.path.join(HERE, "R6-fanout.jsonl")
SUMMARY = os.path.join(HERE, "R6-fanout-summary.json")
WSP = os.path.expanduser("~/.hermes/plugins/web-search-plus/search.py")
ITEM = "R-IMPL-6"

ANGLES = [
    ("A1", "experience memory layer LLM agent CASCADE MemToolAgent Memp ExpeL practice makes perfect experience reuse"),
    ("A2", "procedural memory recipe induction skill library Voyager Reflexion automatic workflow memory AutoManual agent"),
    ("A3", "contextual bandit tool selection LLM agent LinUCB Thompson sampling ranking candidates"),
    ("A4", "cold start contextual bandit warm start prior deterministic policy sample complexity non-stationary change point"),
    ("A5", "accept rate prediction implicit feedback code assistant suggestion accept reject edit undo signals"),
    ("A6", "feedback loop popularity bias self-reinforcing recommendation overfitting small sample bandit deployment pitfalls"),
    ("A7", "off-policy evaluation replay safely inverse propensity scoring doubly robust contextual bandit estimators"),
    ("A8", "shadow mode champion challenger online evaluation guardrail regression calibration drift A/B test machine learning"),
]

PROVIDERS = ["brave", "exa", "parallel", "keenable", "tavily", "firecrawl"]


def load_host_env():
    """Load KEY=VALUE pairs from the Hermes .env into this process (values never printed)."""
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
    """Return (urls, error, extra) from a search.py --json payload."""
    s = stdout.strip()
    if not s:
        return [], "empty stdout", {}
    try:
        # search.py may print a leading log line; take the first '{'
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
    """Return (urls, error, extra) from a donsetch --json envelope."""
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


records = []


def log(angle, query, provider, mode, count, returned, elapsed, error, urls, extra=None):
    rec = {
        "ts": now(), "item": ITEM, "angle": angle, "query": query,
        "provider": provider, "mode": mode, "count": count,
        "returned": returned, "elapsed_ms": elapsed, "error": error, "urls": urls,
    }
    if extra:
        rec.update(extra)
    records.append(rec)
    with open(JSONL, "a", encoding="utf-8") as f:
        f.write(json.dumps(rec, ensure_ascii=False) + "\n")


def main():
    only = set(sys.argv[1:]) or None
    for angle, query in ANGLES:
        if only and angle not in only:
            continue
        # fused research mode
        out, err, rc, ms = run([sys.executable, WSP, "--query", query, "--mode", "research",
                                "--research-time-budget", "45", "--max-results", "20",
                                "--compact", "--json", "--no-cache"], timeout=150)
        urls, e, extra = parse_wsp(out)
        if rc != 0 and not e:
            e = f"rc={rc}: {err.strip()[:120]}"
        log(angle, query, "research", "research", 20, len(urls), ms, e, urls, extra)
        print(angle, "research", len(urls), ms, e or "", flush=True)
        # per-provider loops
        for prov in PROVIDERS:
            out, err, rc, ms = run([sys.executable, WSP, "--query", query, "--provider", prov,
                                    "--max-results", "20", "--compact", "--json", "--no-cache"],
                                   timeout=90)
            urls, e, extra = parse_wsp(out)
            if rc != 0 and not e:
                e = f"rc={rc}: {err.strip()[:120]}"
            log(angle, query, prov, "provider-links", 20, len(urls), ms, e, urls, extra)
            print(angle, prov, len(urls), ms, e or "", flush=True)
        # donsetch local verticals
        for intent in ("paper", "code"):
            out, err, rc, ms = run(["donsetch", "search", query, "--intent", intent,
                                    "--max-results", "12", "--json", "-q"], timeout=90)
            urls, e, extra = parse_ds(out)
            if rc != 0 and not e:
                e = f"rc={rc}: {err.strip()[:160]}"
            log(angle, query, "donsetch", f"intent={intent}", 12, len(urls), ms, e, urls, extra)
            print(angle, "donsetch", intent, len(urls), ms, e or "", flush=True)
    return records


def summarize(records):
    provs = {}
    allurls = set()
    for r in records:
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
    out = {}
    for k, v in provs.items():
        out[k] = {"calls": v["calls"], "results": v["results"],
                  "zero_result_calls": v["zero_result_calls"], "errors": v["errors"],
                  "median_ms": int(statistics.median(v["latency"])) if v["latency"] else None}
    summary = {
        "item": ITEM,
        "ts": "2026-12-22",
        "queries": len(ANGLES),
        "query_angles": {a: q for a, q in ANGLES},
        "donsetch_searches": sum(1 for r in records if r["provider"] == "donsetch"),
        "providers": out,
        "calls": len(records),
        "results_total": sum(r["returned"] for r in records),
        "unique_urls": len(allurls),
        "pages_read": None,
        "pages_read_urls": [],
        "note": ("Fan-out ran through the web-search-plus plugin CLI (search.py --mode research "
                 "--research-time-budget 45; --provider <p> --max-results 20 --compact --json "
                 "--no-cache) with provider keys loaded from ~/.hermes/.env in the driver's shell, "
                 "identical code path to the web_search_plus tool, plus the local donsetch binary "
                 "(--intent paper|code)."),
    }
    if allurls:
        summary["unique_domains"] = len({urlparse(u).netloc for u in allurls})
    with open(SUMMARY, "w", encoding="utf-8") as f:
        json.dump(summary, f, indent=1, ensure_ascii=False)
    return summary


if __name__ == "__main__":
    recs = main()
    # summarise over the whole jsonl (accumulated across runs)
    allrecs = []
    if os.path.exists(JSONL):
        with open(JSONL, encoding="utf-8") as f:
            for line in f:
                line = line.strip()
                if line:
                    allrecs.append(json.loads(line))
    s = summarize(allrecs)
    print(json.dumps({k: s[k] for k in ("calls", "results_total", "unique_urls", "providers")}, indent=1))
