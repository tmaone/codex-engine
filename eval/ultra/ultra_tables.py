#!/usr/bin/env python3
"""2-R42: the 2-R26 matched-50 comparison table — 2B (2-R36), 4B (2-R36), ultra (this round).

Scores the three raw runs with eval/eval150/score_lib.py on the same 50 ids (man-00..16,
help-00..16, sub-00..15) and the 2-R26 §5(a2) closed-world gate, and adds per-kind rows and the
failure-class table.  Writes ULTRA-tables.json and prints markdown.

usage: ultra_tables.py [--write]
"""
import importlib.util, json, os, sys

HERE = os.path.dirname(os.path.abspath(__file__))
E150 = os.path.join(os.path.dirname(HERE), "eval150")
SURF = os.path.dirname(os.path.dirname(HERE)) + "/docs/2-research/data/program-surface/"


def load(name, path):
    sp = importlib.util.spec_from_file_location(name, path)
    m = importlib.util.module_from_spec(sp)
    sp.loader.exec_module(m)
    return m


ec = load("ec", os.path.join(E150, "e150_common.py"))
sl = load("sl", os.path.join(E150, "score_lib.py"))
sc = load("sc", os.path.join(HERE, "ultra_score.py"))

IDS50 = sc.IDS50
RUNS = {"2B": "SCREEN-2B.jsonl", "4B": "SCREEN-4B.jsonl", "Qwen4-35B-A3B-IQ2_S": "ULTRA-Qwen4-35B-A3B-IQ2_S.jsonl"}
IDS25 = sc.IDS25


def main():
    write = "--write" in sys.argv
    sc.pin_snapshot()
    rows = {r["id"]: r for r in ec.load_set()}
    out = {"subset50": IDS50, "subset25": IDS25, "models": {}, "by_kind": {}, "taxonomy": {}}
    for tag, fn in RUNS.items():
        recs = {}
        for l in open(SURF + fn):
            r = json.loads(l)
            recs[r["id"]] = r
        sub = [rows[i] for i in IDS50 if i in rows and i in recs]
        a, g, d, scored = sc.run_rows(sub, recs)
        a["gate"] = g
        a["gate_dropped_names"] = d
        a["fill_at_100_docs"] = sum(1 for r in scored if r["n_listed"] == 100)
        out["models"][tag] = a
        out["taxonomy"][tag] = a["failure_classes"]
        out["by_kind"][tag] = {}
        for k in ("man", "help", "sub"):
            rs = [r for r in sub if r["kind"] == k]
            ak, gk, dk, _ = sc.run_rows(rs, recs)
            ak["gate"] = gk
            out["by_kind"][tag][k] = ak
        # 25-doc slice (first 9 man / 8 help / 8 sub) for the task's 25/25 shape
        sub25 = [rows[i] for i in IDS25 if i in rows and i in recs]
        if len(sub25) == len(IDS25):
            a2, g2, d2, _ = sc.run_rows(sub25, recs)
            a2["gate"] = g2
            out["models"][tag]["slice25"] = a2
    if write:
        json.dump(out, open(SURF + "ULTRA-tables.json", "w"), indent=1)

    hdr = ("| Model | Docs | valid % | trunc % | recall all % | recall long % | dash % | invented names % (n) | "
           "invented tok % | after gate inv names/tok % | after gate recall all % | after gate recall long % | "
           "median s | gen tok med | gen tok/s | same-25 recall all/long % | ok docs |")
    print(hdr)
    print("|" + "---|" * 17)
    for tag, a in out["models"].items():
        g = a["gate"]
        s25 = a.get("slice25")
        s25s = f"{s25['recall_all_pct']:.1f}/{s25['recall_long_pct']:.1f}" if s25 else "—"
        print(f"| {tag} | {a['docs']} | {a['valid_pct']:.1f} | {a['truncated_pct']:.1f} | {a['recall_all_pct']:.1f} | "
              f"{a['recall_long_pct']:.1f} | {a['dash_retention_pct']:.1f} | {a['invented_pct']:.1f} ({a['invented_names']}) | "
              f"{a['invented_token_pct']:.1f} | {g['invented_pct']:.1f}/{g['invented_token_pct']:.1f} | "
              f"{g['recall_all_pct']:.1f} | {g['recall_long_pct']:.1f} | {a['latency_median_s']:.2f} | "
              f"{a['gen_tokens_median']} | {a['gen_tps_median']:.1f} | {s25s} | {a['failure_classes']['ok']} |")
    print()
    print("| Model | kind | Docs | valid % | trunc % | recall all % | recall long % | dash % | invented names % | median s | gen tok med | ok |")
    print("|" + "---|" * 12)
    for tag, kk in out["by_kind"].items():
        for k, a in kk.items():
            print(f"| {tag} | {k} | {a['docs']} | {a['valid_pct']:.1f} | {a['truncated_pct']:.1f} | {a['recall_all_pct']:.1f} | "
                  f"{a['recall_long_pct']:.1f} | {a['dash_retention_pct']:.1f} | {a['invented_pct']:.1f} | "
                  f"{a['latency_median_s']:.2f} | {a['gen_tokens_median']} | {a['failure_classes']['ok']} |")
    print()
    for tag, t in out["taxonomy"].items():
        print(tag, json.dumps(t))
    print()
    for tag, a in out["models"].items():
        print(tag, "gate dropped", a["gate_dropped_names"], "fill@100", a["fill_at_100_docs"],
              "listed/uniq", a["listed_vs_unique"], "extra_over_regex", a["extra_over_regex"],
              "subs", f"{a['subs_verified']}/{a['subs_total']}", "empty_options_docs", a["empty_options_docs"])


if __name__ == "__main__":
    main()
