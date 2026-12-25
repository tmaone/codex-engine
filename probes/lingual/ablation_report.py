#!/usr/bin/env python3
"""probes/lingual/ablation_report.py — the 2-R44 ablation tables -> LINGUAL-ablation.json.

Reads data/lingual/ablation/score_{R,L}_{cond}.json (ablate.py) and writes
docs/2-research/data/program-surface/LINGUAL-ablation.json:
  * arm R (71 runtime cases) per condition: e2e / slot / program / operation, tokens, latency
  * arm L (42 authored cases) per condition: program / options exact / value / e2e, known vs diverse
  * B-vs-A per-case diff: fixes and regressions
  * C-vs-B: what the prompt richness does with vendored text
"""
from __future__ import annotations

import collections
import json
import os
import sys

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
WORK = os.path.join(REPO, "data", "lingual", "ablation")
OUT = os.path.join(REPO, "docs", "2-research", "data", "program-surface", "LINGUAL-ablation.json")


def load(arm, cond):
    p = os.path.join(WORK, f"score_{arm}_{cond}.json")
    if not os.path.exists(p):
        return None
    return json.load(open(p))


def diffs(a, b, key="e2e_correct"):
    def cid(r):
        return r.get("case_id") or r.get("case")
    fix, reg = [], []
    amap = {cid(r): r for r in a["records"]}
    for rb in b["records"]:
        ra = amap.get(cid(rb))
        if not ra:
            continue
        if rb[key] and not ra[key]:
            fix.append({"case": cid(rb), "cat": rb.get("cat") or rb.get("group"),
                        "gold": ra.get("gold_status") or ra.get("expected", {}).get("program"),
                        "pred_A": (ra.get("pred") or {}).get("program") if isinstance(ra.get("pred"), dict) else None,
                        "pred_B": (rb.get("pred") or {}).get("program") if isinstance(rb.get("pred"), dict) else None})
        elif ra[key] and not rb[key]:
            reg.append({"case": cid(rb), "cat": rb.get("cat") or rb.get("group"),
                        "gold": ra.get("gold_status") or ra.get("expected", {}).get("program"),
                        "pred_A": (ra.get("pred") or {}).get("program") if isinstance(ra.get("pred"), dict) else None,
                        "pred_B": (rb.get("pred") or {}).get("program") if isinstance(rb.get("pred"), dict) else None})
    return {"fixes": fix, "regressions": reg, "n_fix": len(fix), "n_reg": len(reg)}


def main():
    out = {"meta": {"schema": "LINGUAL-ablation-v1", "round": "2-R44",
                    "client": "Qwen3.5-2B-Q4_K_M (2-R35 harness, per-turn llguidance grammar, greedy)",
                    "arm_R": "RUNTIME-set.jsonl (71): A0 2-R35 text / A rebuilt card text / B vendored / C B + P0 prompt",
                    "arm_L": "LINGUAL-cases.json (42 of 44; 2 have no expected program): A rebuilt / B vendored / C B + P0"}}
    # arm R
    R = {}
    for cond in ("A0", "A", "B", "C"):
        d = load("R", cond)
        if not d:
            continue
        a = d["agg"]
        R[cond] = {"n": a["n"], "e2e_all": a["e2e_acc_all"], "e2e_ok_subset": a["e2e_acc_ok_subset"],
                   "slot_norm": a["slot_acc_norm"], "slot_exact": a["slot_acc_exact"],
                   "program_acc": a["program_acc"], "operation_acc": a["operation_acc"],
                   "valid_contract": a["valid_contract_rate"], "invalid_emission": a["invalid_emission_rate"],
                   "false_ok_on_unavail": a["false_ok_rate_on_unavail"],
                   "n_prompt_median": a["latency"]["n_prompt_median"], "n_out_median": a["latency"]["n_out_median"],
                   "total_ms_median": a["latency"]["total_ms_median"], "prompt_chars_median": a["latency"].get("prompt_chars_median"),
                   "n_vendored_labels": a.get("n_vendored_labels_total")}
    out["arm_R"] = R
    if load("R", "A") and load("R", "B"):
        out["arm_R_diff_A_to_B"] = diffs(load("R", "A"), load("R", "B"))
    if load("R", "A") and load("R", "C"):
        out["arm_R_diff_A_to_C"] = diffs(load("R", "A"), load("R", "C"))
    if load("R", "B") and load("R", "C"):
        out["arm_R_diff_B_to_C"] = diffs(load("R", "B"), load("R", "C"))
    # arm L
    L = {}
    for cond in ("A", "B", "C"):
        d = load("L", cond)
        if not d:
            continue
        L[cond] = d["agg"]
    out["arm_L"] = L
    if load("L", "A") and load("L", "B"):
        out["arm_L_diff_A_to_B"] = diffs(load("L", "A"), load("L", "B"), key="e2e")
        out["arm_L_diff_A_to_B_ident"] = diffs(load("L", "A"), load("L", "B"), key="e2e_ident")
        out["arm_L_option_recall"] = {
            "A": round(sum(r["options_subset"] for r in load("L", "A")["records"]) / max(1, len(load("L", "A")["records"])), 3),
            "B": round(sum(r["options_subset"] for r in load("L", "B")["records"]) / max(1, len(load("L", "B")["records"])), 3),
        }
    if load("L", "B") and load("L", "C"):
        out["arm_L_diff_B_to_C"] = diffs(load("L", "B"), load("L", "C"), key="e2e")
        out["arm_L_diff_B_to_C_ident"] = diffs(load("L", "B"), load("L", "C"), key="e2e_ident")
    json.dump(out, open(OUT, "w"), indent=1)
    print(json.dumps({k: v for k, v in out.items() if k in ("arm_R", "arm_L")}, indent=1))
    for k in out:
        if k.startswith("arm_") and k.endswith(("_to_B", "_to_C")):
            print(k, "fixes", out[k]["n_fix"], "regressions", out[k]["n_reg"])
    print("wrote", OUT)


if __name__ == "__main__":
    main()
