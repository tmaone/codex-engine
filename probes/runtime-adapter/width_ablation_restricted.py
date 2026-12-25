#!/usr/bin/env python3
"""Step R: restricted view of the width ablation — only the holdout cases whose gold
(program, operation) is still admitted by the narrowed candidate set, so the narrowing itself
does not make the case unanswerable.  Reads the narrow req/out files written by width_ablation.py."""
import json
import os
import sys

REPO = "/Users/mds/codex-engine"
sys.path.insert(0, os.path.join(REPO, "probes", "runtime"))
import runtime_eval as R  # noqa: E402
from retrieve import RuntimeIndex  # noqa: E402

WORK = os.path.join(REPO, "data", "adapt-rt", "eval")
OUT = os.path.join(REPO, "docs", "2-research", "data", "program-surface")


def main():
    idx = RuntimeIndex()
    rows = R.load_rows()
    reqs = {json.loads(l)["id"]: json.loads(l) for l in open(os.path.join(WORK, "req_narrow_holdout.jsonl"))}
    res = {}
    for tag in ("base", "adapt"):
        recs = {json.loads(l)["id"]: json.loads(l) for l in open(os.path.join(WORK, f"out_narrow_{tag}.jsonl"))}
        ans, unans = [], []
        for r in rows:
            rid = f"narrow:{r['id']}"
            q = reqs[rid]
            # allowed set from the schema emitted for this narrow request
            allowed = {}
            for br in q["schema"]["anyOf"]:
                props = br["properties"]
                if "program" in props:
                    p = props["program"]["const"]
                    allowed.setdefault(p, set())
                    if props["operation"].get("type") == "null":
                        allowed[p].add(None)
                    else:
                        allowed[p].add(props["operation"].get("const"))
                else:
                    allowed.setdefault("__error__", set())
            g = r["gold"]
            ok = False
            if g["status"] == "ok":
                gp, go = g["program"], g.get("operation")
                ok = gp in allowed and ((go is None and None in allowed[gp]) or go in allowed[gp])
            elif g["status"] == "unavailable":
                ok = True   # error branch is always in the schema; case is answerable as unavailable
            meta = {"run_id": rid, "case_id": r["id"], "config": "narrow", "host_key": r["host_key"],
                    "history": [], "retrieval_ms": 0.0, "schema_bytes": 0, "n_schema_branches": 0,
                    "candidates": sorted(p for p in allowed if p != "__error__"),
                    "n_allowed_labels": {p: sorted(x for x in v if x is not None) for p, v in allowed.items()
                                         if p != "__error__"}}
            s = R.score_one(meta, g, recs[rid], idx)
            (ans if ok else unans).append(s)
        res[tag] = {"n_gold_admitted": len(ans), "n_gold_lost": len(unans),
                    "all": {k: R.agg(ans + unans)[k] for k in ("e2e_acc_all", "e2e_acc_ok_subset", "program_acc", "operation_acc", "slot_acc_norm")},
                    "admitted_subset": {k: R.agg(ans)[k] for k in ("n", "e2e_acc_all", "e2e_acc_ok_subset", "program_acc", "operation_acc", "slot_acc_norm")},
                    "lost_subset": {k: R.agg(unans)[k] for k in ("n", "e2e_acc_all")} if unans else None}
    json.dump(res, open(os.path.join(OUT, "RTADAPT-width-ablation-restricted.json"), "w"), indent=1, ensure_ascii=False)
    print(json.dumps(res, indent=1))


if __name__ == "__main__":
    main()
