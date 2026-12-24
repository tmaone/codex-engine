#!/usr/bin/env python3
"""Markdown tables from EVAL150-summary.json + scored experiment files.
usage: report_tables.py [section ...]  sections: main kind delta cross tax exp (default all)"""
import glob, importlib.util, json, os, sys
HERE = os.path.dirname(os.path.abspath(__file__))
sp = importlib.util.spec_from_file_location("sl", os.path.join(HERE, "score_lib.py"))
sl = importlib.util.module_from_spec(sp); sp.loader.exec_module(sl)
ec = sl.ec
S = json.load(open(ec.SURF + "EVAL150-summary.json"))["runs"]
ROWS = {r["id"]: r for r in ec.load_set()}


def pct(x):
    return "—" if x is None else f"{x:.1f}"


def main_rows(tag):
    a = S[tag]["all"]
    return (f"| {tag} | {a['docs']} | {pct(a['valid_pct'])} | {pct(a['truncated_pct'])} | {pct(a['recall_all_pct'])} | "
            f"{pct(a['recall_long_pct'])} | {pct(a['dash_retention_pct'])} | {pct(a['invented_pct'])} | "
            f"{pct(a['invented_token_pct'])} | {a['latency_median_s']} | {a['gen_tokens_median']} |")


def sec_main():
    print("| Run | Docs | valid % | trunc % | recall all % | recall long % | dash % | invented names % | invented tokens % | median s | gen tok med |")
    print("|---|---|---|---|---|---|---|---|---|---|---|")
    for t in ["2B-P0", "2B-P1", "2B-P2", "2B-P3"]:
        if t in S:
            print(main_rows(t))


def sec_kind():
    print("| Run | Kind | Docs | valid % | trunc % | recall all % | recall long % | dash % | invented names % | median s | gen tok med |")
    print("|---|---|---|---|---|---|---|---|---|---|---|")
    for t in ["2B-P0", "2B-P1", "2B-P2", "2B-P3"]:
        if t not in S:
            continue
        for k in ("man", "help", "sub"):
            a = S[t]["by_kind"][k]
            print(f"| {t} | {k} | {a['docs']} | {pct(a['valid_pct'])} | {pct(a['truncated_pct'])} | {pct(a['recall_all_pct'])} | "
                  f"{pct(a['recall_long_pct'])} | {pct(a['dash_retention_pct'])} | {pct(a['invented_pct'])} | "
                  f"{a['latency_median_s']} | {a['gen_tokens_median']} |")


def sec_delta():
    print("| Level | Δvalid | Δtrunc | Δrecall all | Δrecall long | Δdash | Δinvented names | Δmedian s |")
    print("|---|---|---|---|---|---|---|---|")
    base = S["2B-P0"]["all"]
    for t in ["2B-P1", "2B-P2", "2B-P3"]:
        a = S[t]["all"]
        d = lambda k: f"{a[k] - base[k]:+.1f}" if (a[k] is not None and base[k] is not None) else "—"
        print(f"| {t} − P0 | {d('valid_pct')} | {d('truncated_pct')} | {d('recall_all_pct')} | {d('recall_long_pct')} | "
              f"{d('dash_retention_pct')} | {d('invented_pct')} | {d('latency_median_s')} |")


def sec_cross():
    print("| Run | Docs | valid % | trunc % | recall all % | recall long % | dash % | invented names % | invented tokens % | median s | gen tok med |")
    print("|---|---|---|---|---|---|---|---|---|---|---|")
    for t in ["0.8B-P2", "2B-P2", "4B-P2"]:
        if t in S:
            print(main_rows(t))
    if "4B-P2" in S:
        ids4 = set(ROWS) and set(json.loads(l)["id"] for l in open(ec.SURF + "EVAL150-4B-P2.jsonl"))
        print()
        for t in ["0.8B-P2", "2B-P2", "4B-P2"]:
            if t not in S:
                continue
            rs = [json.loads(l) for l in open(ec.SURF + f"EVAL150-scored-{t}.jsonl") if json.loads(l)["id"] in ids4]
            a = sl.agg(rs)
            print(f"| {t} matched-50 | {a['docs']} | {pct(a['valid_pct'])} | {pct(a['truncated_pct'])} | {pct(a['recall_all_pct'])} | "
                  f"{pct(a['recall_long_pct'])} | {pct(a['dash_retention_pct'])} | {pct(a['invented_pct'])} | "
                  f"{pct(a['invented_token_pct'])} | {a['latency_median_s']} | {a['gen_tokens_median']} |")


def sec_tax():
    keys = ["ok", "truncated_cap", "invalid_json", "error", "duplicate_fill", "repetition_names",
            "invented_names", "dash_dropped", "empty_options"]
    print("| Run | Docs | " + " | ".join(keys) + " |")
    print("|---|---|" + "---|" * len(keys))
    for t, v in S.items():
        a = v["all"]
        print(f"| {t} | {a['docs']} | " + " | ".join(str(a["failure_classes"][k]) for k in keys) + " |")


def sec_exp():
    print("| Experiment | Docs | valid % | recall all % | recall long % | invented names % | invented tokens % | median s | gen tok (med/total) |")
    print("|---|---|---|---|---|---|---|---|---|")
    base_p2 = [json.loads(l) for l in open(ec.SURF + "EVAL150-scored-2B-P2.jsonl")]
    tags = [t for t in S if t.split("-", 1)[1].startswith(("aenum", "p2gate", "btwopass", "ckind", "ctight", "dchunk"))]
    for t in sorted(tags):
        rs = [json.loads(l) for l in open(ec.SURF + f"EVAL150-scored-{t}.jsonl")]
        exp_ids = set(r["id"] for r in rs)
        base = [r for r in base_p2 if r["id"] in exp_ids]
        for label, rr in ((t, rs), ("  └ same docs: 2B-P2", base)):
            a = sl.agg(rr)
            print(f"| {label} | {a['docs']} | {pct(a['valid_pct'])} | {pct(a['recall_all_pct'])} | {pct(a['recall_long_pct'])} | "
                  f"{pct(a['invented_pct'])} | {pct(a['invented_token_pct'])} | {a['latency_median_s']} | "
                  f"{a['gen_tokens_median']}/{a['gen_tokens_total']} |")


if __name__ == "__main__":
    want = sys.argv[1:] or ["main", "kind", "delta", "cross", "tax", "exp"]
    for w in want:
        globals()["sec_" + w]()
        print()
