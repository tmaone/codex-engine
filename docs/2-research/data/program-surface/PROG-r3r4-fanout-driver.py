#!/usr/bin/env python3
"""Deep-research fan-out driver for R-PROG-3 and R-PROG-4 (round 17).

Runs the README §2 recipe through the same CLI code path as the `web_search_plus` tool plugin
(search.py, web-search-plus) and the local `donsetch` binary, one JSON record per call appended to
data/program-surface/R-PROG-<n>-fanout.jsonl (same shape as data/R2-fanout.jsonl). Provider keys
come from ~/.hermes/.env and are never printed.

  python3 PROG-r3r4-fanout-driver.py R-PROG-3 [A1 ...]
"""
import json, os, re, statistics, subprocess, sys, time
from datetime import datetime, timezone
from urllib.parse import urlparse

HERE = os.path.dirname(os.path.abspath(__file__))
WSP = os.path.expanduser("~/.hermes/plugins/web-search-plus/search.py")
PROVIDERS = ["brave", "exa", "parallel", "keenable", "tavily", "firecrawl"]

ANGLES = {
    "R-PROG-3": [
        ("A1-forms", "command line help flag conventions --help -h -help --usage --help all variants Unix tools"),
        ("A2-standards", "GNU coding standards command line interface help output usage conventions getopt_long"),
        ("A3-ecosystems", "clap Rust CLI help flag usage template; Go flag package -help; Python argparse; picocli; busybox applet help"),
        ("A4-docsources", "Linux documentation /usr/share/doc /usr/share/info texinfo info pages documentation tree distribution"),
        ("A5-completions", "shell completion specifications bash-completion zsh fish carapace as documentation source of CLI options"),
        ("A6-coverage", "study how many command line tools have man pages coverage man page completeness Unix documentation measurement"),
        ("A7-detection", "CLI tools usage message printed to stderr exit code convention help output detection"),
        ("A8-render", "man page locale translation roff overstrike col -b mandoc -T utf8 rendering text"),
    ],
    "R-PROG-4": [
        ("B1-structure", "man page sections NAME SYNOPSIS DESCRIPTION OPTIONS ENVIRONMENT FILES EXIT STATUS EXAMPLES SEE ALSO conventions"),
        ("B2-mandoc", "mandoc -T tree AST mdoc macros .Fl .Ar .Op man page parser syntax tree"),
        ("B3-priorart", "man page to JSON converter parser tldr explainshell help2man docopt argbash existing tools"),
        ("B4-render", "groff man-db rendering pipeline roff tbl preprocessor overstrike nroff utf8 output"),
        ("B5-helpparse", "parse --help output into structured option list argparse click introspection usage string extraction"),
        ("B6-failures", "man page parsing challenges macros tables nested lists unicode line wrapping false options limitations"),
        ("B7-docbook", "DocBook refentry texinfo info page conversion to man page generator help2man sphinx-click"),
        ("B8-llm", "LLM extract command line tool specification options arguments from documentation man page help text"),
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
            if k and not os.environ.get(k):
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
        d = json.loads(s[s.find("{"):])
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
        extra["reported_provider"] = d["provider"]
    return urls, None, extra


def parse_ds(stdout):
    s = stdout.strip()
    try:
        d = json.loads(s[s.find("{"):])
    except Exception as e:  # noqa: BLE001
        return [], f"json parse: {e}", {}
    content = d.get("content") or ""
    urls = []
    for m in re.finditer(r"https?://[^\s·\)\]]+", content):
        u = m.group(0).rstrip(".,;)")
        if urlparse(u).netloc and u not in urls:
            urls.append(u)
    if d.get("ok") is False:
        return urls, f"ok=false: {str(d.get('error'))[:160]}", {}
    return urls, None, {}


def main():
    item = sys.argv[1]
    only = set(sys.argv[2:]) or None
    jsonl = os.path.join(HERE, f"{item}-fanout.jsonl")

    def log(angle, query, provider, mode, count, returned, elapsed, error, urls, extra=None):
        rec = {"ts": now(), "item": item, "angle": angle, "query": query, "provider": provider,
               "mode": mode, "count": count, "returned": returned, "elapsed_ms": elapsed,
               "error": error, "urls": urls}
        if extra:
            rec.update(extra)
        with open(jsonl, "a", encoding="utf-8") as f:
            f.write(json.dumps(rec, ensure_ascii=False) + "\n")

    for angle, query in ANGLES[item]:
        if only and angle.split("-")[0] not in only:
            continue
        out, err, rc, ms = run([sys.executable, WSP, "--query", query, "--mode", "research",
                                "--research-time-budget", "30", "--max-results", "20",
                                "--compact", "--json", "--no-cache"], timeout=140)
        urls, e, extra = parse_wsp(out)
        if rc != 0 and not e:
            e = f"rc={rc}: {err.strip()[:120]}"
        log(angle, query, "research", "research", 20, len(urls), ms, e, urls, extra)
        print(angle, "research", len(urls), ms, e or "", flush=True)
        for prov in PROVIDERS:
            out, err, rc, ms = run([sys.executable, WSP, "--query", query, "--provider", prov,
                                    "--max-results", "20", "--compact", "--json", "--no-cache"],
                                   timeout=60)
            urls, e, extra = parse_wsp(out)
            if rc != 0 and not e:
                e = f"rc={rc}: {err.strip()[:120]}"
            log(angle, query, prov, "normal", 20, len(urls), ms, e, urls, extra)
            print(angle, prov, len(urls), ms, e or "", flush=True)
        for intent in ("code",):
            out, err, rc, ms = run(["donsetch", "search", query, "--intent", intent,
                                    "--max-results", "12", "--json", "-q"], timeout=90)
            urls, e, extra = parse_ds(out)
            if rc != 0 and not e:
                e = f"rc={rc}: {err.strip()[:160]}"
            log(angle, query, "donsetch", f"intent={intent}", 12, len(urls), ms, e, urls, extra)
            print(angle, "donsetch", intent, len(urls), ms, e or "", flush=True)

    rows = []
    with open(jsonl, encoding="utf-8") as f:
        seen = set()
        for line in f:
            line = line.strip()
            if not line:
                continue
            r = json.loads(line)
            key = (r["angle"], r["query"], r["provider"], r.get("mode"))
            if key in seen:
                continue
            seen.add(key)
            rows.append(r)
    with open(jsonl, "w", encoding="utf-8") as f:
        for r in rows:
            f.write(json.dumps(r, ensure_ascii=False) + "\n")

    provs, allurls = {}, set()
    for r in rows:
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
        allurls.update(r.get("urls") or [])
    summary = {"item": item, "ts": now(), "queries": len(ANGLES[item]),
               "query_angles": {a: q for a, q in ANGLES[item]},
               "donsetch_searches": sum(1 for r in rows if r["provider"] == "donsetch"),
               "providers": {k: {"calls": v["calls"], "results": v["results"],
                                 "zero_result_calls": v["zero_result_calls"], "errors": v["errors"],
                                 "median_ms": int(statistics.median(v["latency"])) if v["latency"] else None}
                             for k, v in provs.items()},
               "calls": len(rows), "unique_urls": len(allurls),
               "method": "research=fused web_search_plus(mode=research); providers=per-provider loops; "
                         "donsetch=intent=code vertical"}
    with open(os.path.join(HERE, f"{item}-fanout-summary.json"), "w", encoding="utf-8") as f:
        json.dump(summary, f, indent=1)
    print(json.dumps(summary["providers"], indent=1))
    print("calls", summary["calls"], "unique_urls", summary["unique_urls"])


if __name__ == "__main__":
    main()
