#!/usr/bin/env python3
"""Step M (2-R36): markdown tables from SCREEN-verification.json + SCREEN-summary.json.

usage: screen_tables.py [verification|metrics|d171]
Prints the tables used in docs/2-research/2-R36-model-screen.md so numbers are never hand-copied.
"""
import json, os, sys

SURF = "/Users/mds/codex-engine/docs/2-research/data/program-surface/"
V = json.load(open(SURF + "SCREEN-verification.json"))


def gb(b):
    return f"{b / 1e9:.2f} GB" if b >= 1e9 else f"{b / 1e6:.0f} MB"


def bn(p):
    return f"{p / 1e9:.2f}B"


def verification():
    print("| Candidate | HF repo (GGUF repo) | Params | Arch (crate `info`) | Ctx | Licence | Q4_K_M | llama-cli 1.2.0 | llama-cpp-2 0.1.161 | Verdict |")
    print("|---|---|---|---|---|---|---|---|---|---|")
    for c in V["candidates"]:
        ci = c.get("crate_info", {})
        arch = c["arch"].split(" (")[0]
        extra = []
        if ci.get("is_hybrid") is not None:
            extra.append("hybrid" if ci["is_hybrid"] else "dense")
        if ci.get("n_layer"):
            extra.append(f"{ci['n_layer']} layers")
        if ci.get("n_vocab"):
            extra.append(f"vocab {ci['n_vocab']:,}")
        archcell = f"{arch} ({', '.join(extra)})" if extra else arch
        lic = c["licence"]
        print(f"| {c['tag']} | {c['repo']} ({c['gguf_repo']}) | {bn(c['params'])} | {archcell} | {c['ctx_train']:,} | {lic} | "
              f"{gb(c['gguf_bytes'])} | {c['llama_cli_120']} | {c['crate_0161']} | {c['verdict']} |")


def row(e, tag, name):
    a = e.get(name)
    if not a:
        return None
    g = a["gate"]
    mt = e.get("meta", {})
    f = a["failure_classes"]
    return (f"| {tag} | {a['docs']} | {a['valid_pct']:.1f} | {a['truncated_pct']:.1f} | "
            f"{a['recall_all_pct']:.1f} | {a['recall_long_pct']:.1f} | {a['dash_retention_pct']:.1f} | "
            f"{a['invented_pct']:.1f} ({a['invented_names']}) | {a['invented_token_pct']:.1f} | "
            f"{g['invented_pct']:.1f}/{g['invented_token_pct']:.1f} | {g['recall_all_pct']:.1f} | "
            f"{g['recall_long_pct']:.1f} | {a['latency_median_s']:.2f} | {a['gen_tokens_median']} | "
            f"{a['gen_tps_median']} | {mt.get('peak_rss_mb')} | {f['ok']} |")


def metrics(subset="50"):
    S = json.load(open(SURF + "SCREEN-summary.json"))
    hdr = ("| Model | Docs | valid % | trunc % | recall all % | recall long % | dash % | invented names % (n) | invented tok % | "
           "after gate inv names/tok % | after gate recall all % | after gate recall long % | median s | gen tok med | gen tok/s | RSS MB | ok docs |")
    print(hdr)
    print("|---" * 17 + "|")
    for tag, e in S["models"].items():
        r = row(e, tag, subset)
        if r:
            print(r)
    print()
    print("| Model | duplicate_fill | repetition | invented_names | dash_dropped | empty_options | fill@100 | listed/unique | dropped by gate (invented+dupes) |")
    print("|---" * 9 + "|")
    for tag, e in S["models"].items():
        a = e.get(subset)
        if not a:
            continue
        f = a["failure_classes"]
        print(f"| {tag} | {f['duplicate_fill']} | {f['repetition_names']} | {f['invented_names']} | {f['dash_dropped']} | "
              f"{f['empty_options']} | {a.get('fill_at_100_docs')} | {a['listed_vs_unique']} | {a.get('gate_dropped_names')} |")


if __name__ == "__main__":
    what = sys.argv[1] if len(sys.argv) > 1 else "metrics"
    if what == "verification":
        verification()
    elif what == "metrics":
        metrics(sys.argv[2] if len(sys.argv) > 2 else "50")
    elif what == "metrics100":
        metrics("100")
