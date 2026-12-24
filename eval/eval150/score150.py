#!/usr/bin/env python3
"""Aggregate scored runs. usage: score150.py [tag=file ...]
Default: every EVAL150-{model}-{level}.jsonl in the program-surface data dir.
Writes EVAL150-scored-<tag>.jsonl and EVAL150-summary.json."""
import glob, importlib.util, json, os, sys

HERE = os.path.dirname(os.path.abspath(__file__))
sp = importlib.util.spec_from_file_location("sl", os.path.join(HERE, "score_lib.py"))
sl = importlib.util.module_from_spec(sp); sp.loader.exec_module(sl)
ec = sl.ec


def main():
    args = sys.argv[1:]
    pairs = []
    if args:
        for a in args:
            tag, f = a.split("=", 1)
            pairs.append((tag, f))
    else:
        for f in sorted(glob.glob(ec.SURF + "EVAL150-*.jsonl")):
            b = os.path.basename(f)[len("EVAL150-"):-len(".jsonl")]
            if b.startswith("scored") or "-exp" in b:
                continue
            pairs.append((b, f))
    rows = {r["id"]: r for r in ec.load_set()}
    summary = {"set": "docs/2-research/data/program-surface/EVAL-set-150.jsonl", "runs": {}}
    for tag, f in pairs:
        recs = [json.loads(l) for l in open(f)]
        scored = [sl.score_one(r, rows[r["id"]]) for r in recs if r["id"] in rows]
        with open(ec.SURF + f"EVAL150-scored-{tag}.jsonl", "w") as o:
            for r in scored:
                o.write(json.dumps(r, ensure_ascii=False) + "\n")
        summary["runs"][tag] = {
            "all": sl.agg(scored),
            "by_kind": {k: sl.agg([r for r in scored if r["kind"] == k]) for k in ("man", "help", "sub")},
        }
        a = summary["runs"][tag]["all"]
        f1 = lambda v: "  -  " if v is None else f"{v:5.1f}"
        print(f"{tag:18s} n={a['docs']:3d} valid={f1(a['valid_pct'])} trunc={f1(a['truncated_pct'])} "
              f"rec={f1(a['recall_all_pct'])} long={f1(a['recall_long_pct'])} dash={f1(a['dash_retention_pct'])} "
              f"inv={f1(a['invented_pct'])} lat={a['latency_median_s']} gen={a['gen_tokens_median']} "
              f"ok={a['failure_classes']['ok']}")
    json.dump(summary, open(ec.SURF + "EVAL150-summary.json", "w"), indent=1)
    print("wrote EVAL150-summary.json")


if __name__ == "__main__":
    main()
