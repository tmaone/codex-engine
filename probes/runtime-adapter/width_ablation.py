#!/usr/bin/env python3
"""Step R (2-R38) diagnostic: the train/eval window mismatch, controlled.

The adapter was trained on prompts with k=5 cards, <=5 labels per card and no card descriptions
(median 745 tokens); the 2-R35 holdout prompts carry k=5 cards, up to 14 labels per card and the
card descriptions (median 1,959 tokens).  This script re-renders the *same 71 holdout cases*
at training width (retrieval k=5, m_labels=5, syn 60 / label-desc 45 / no card description,
the level-3 render of gen_data.py) with the per-turn grammar built from the narrowed candidates,
runs the pinned engine with and without the adapter, and scores with the same score_one/agg.

  python3 probes/runtime-adapter/width_ablation.py [--lora GGUF]
"""
from __future__ import annotations

import argparse
import json
import os
import subprocess
import sys
import time

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
sys.path.insert(0, os.path.join(REPO, "probes", "runtime"))
import runtime_eval as R  # noqa: E402
from retrieve import RuntimeIndex  # noqa: E402

OUT = os.path.join(REPO, "docs", "2-research", "data", "program-surface")
WORK = os.path.join(REPO, "data", "adapt-rt", "eval")
NARROW = {"syn": 60, "desc": 0, "ldesc": 45, "m": 5, "k": 5}


def card_block_narrow(c, effects, lv):
    lines = [f"### {c['program']} — {(c['synopsis'] or '')[:lv['syn']]}"]
    if effects:
        lines.append(f"effects: {', '.join(effects)}")
    desc = (c["description"] or "")[:lv["desc"]]
    if desc:
        lines.append(f"description: {desc}")
    lines.append("operations:")
    for l in c["labels"][: lv["m"]]:
        arg = ""
        if l["arity"] == "one":
            v = l["value"] or {}
            arg = f" <{v.get('name') or 'value'}>"
        elif l["arity"] == "optional":
            arg = " [<value>]"
        d = (l.get("description") or "")[: lv["ldesc"]]
        lines.append(f"- {l['label']}{arg} [{R.fmt_forms(l['forms'])}]: {d}")
    return "\n".join(lines)


def build_prompt_narrow(host, intent, cands, eff_by, hist, lv):
    parts = [f"Host: {R.HOST_LABEL.get(host, host)} [host key {host}]",
             "Session permissions: read and write inside the working directory, stdout; no network, "
             "no privilege escalation."]
    parts.append("Candidate cards for this host (only these programs and operations exist here):")
    for c in cands:
        parts.append(card_block_narrow(c, eff_by.get(c["program"], []), lv))
    if hist:
        parts.append("Earlier turns:")
        for h in hist:
            parts.append("User: " + h["intent"])
            parts.append("Assistant: " + json.dumps(h["assistant"], separators=(",", ":")))
    parts.append("Request: " + intent)
    user = "\n".join(parts)
    return ("<|im_start|>system\n" + R.SYSTEM + "<|im_end|>\n<|im_start|>user\n" + user +
            "<|im_end|>\n<|im_start|>assistant\n<think>\n\n</think>\n\n")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--lora", default=os.path.join(REPO, "data/adapt-rt/rt-lora-0000160-f16.gguf"))
    ap.add_argument("--sub", type=int, default=0, help="debug: limit to first N rows")
    a = ap.parse_args()
    idx = RuntimeIndex()
    rows = R.load_rows()
    if a.sub:
        rows = rows[: a.sub]
    eff = R.scan_effects(idx)
    os.makedirs(WORK, exist_ok=True)
    req_path = os.path.join(WORK, "req_narrow_holdout.jsonl")
    reqs, meta = [], []
    for r in rows:
        res = idx.retrieve(r["host_key"], r["intent"], k=NARROW["k"], m_labels=NARROW["m"],
                           label_lex_boost=R.LABEL_LEX_BOOST)
        cands = res["candidates"]
        hist = []
        eff_by = {c["program"]: eff.get((r["host_key"], c["program"]), []) for c in cands}
        prompt = build_prompt_narrow(r["host_key"], r["intent"], cands, eff_by, hist, NARROW)
        schema = R.build_schema(cands)
        rid = f"narrow:{r['id']}"
        reqs.append({"id": rid, "prompt": prompt, "schema": schema, "n_predict": R.N_PREDICT})
        meta.append({"run_id": rid, "case_id": r["id"], "config": "narrow_grammar_n0",
                     "host_key": r["host_key"], "cat": r["cat"], "intent": r["intent"],
                     "history": hist, "retrieval_ms": round(res["retrieval_ms"], 2),
                     "schema_bytes": len(json.dumps(schema)), "n_schema_branches": len(schema["anyOf"]),
                     "prompt_chars": len(prompt),
                     "candidates": [c["program"] for c in cands],
                     "n_allowed_labels": {c["program"]: [l["label"] for l in c["labels"][: NARROW["m"]]]
                                          for c in cands}})
        r["_narrow"] = {"prompt_tokens_hint": len(prompt)}
    with open(req_path, "w") as f:
        for q in reqs:
            f.write(json.dumps(q, ensure_ascii=False) + "\n")
    cases = {r["id"]: r for r in rows}
    out = {"set": "holdout71 narrowed to training width", "narrow": NARROW, "lora": a.lora,
           "prompt_chars_median": sorted(m["prompt_chars"] for m in meta)[len(meta) // 2], "runs": {}}
    for tag, lora in (("base", None), ("adapt", a.lora)):
        outp = os.path.join(WORK, f"out_narrow_{tag}.jsonl")
        if os.path.exists(outp):
            os.remove(outp)
        env = os.environ.copy()
        if lora:
            env["EM_LORA"] = lora
            env["EM_LORA_SCALE"] = "1.0"
        else:
            env.pop("EM_LORA", None)
        t0 = time.perf_counter()
        p = subprocess.run([R.BIN, "runtime", "-", req_path, outp], env=env, capture_output=True, text=True)
        if p.returncode != 0:
            print(p.stderr[-2000:])
            raise SystemExit("engine failed")
        wall = time.perf_counter() - t0
        recs = {json.loads(l)["id"]: json.loads(l) for l in open(outp)}
        scored = []
        for m in meta:
            rec = recs[m["run_id"]]
            case = cases[m["case_id"]]
            s = R.score_one(m, case["gold"], rec, idx)
            s.update({"cat": m["cat"], "host_key": m["host_key"], "tag": tag, "cfg": "narrow"})
            scored.append(s)
        agg = R.agg(scored)
        by_cat = {c: R.agg([s for s in scored if s["cat"] == c]) for c in sorted({s["cat"] for s in scored})}
        out["runs"][tag] = {"engine_wall_s": round(wall, 1), "n": len(scored), "agg": agg,
                            "by_cat": {c: {"n": v["n"], "e2e_all": v["e2e_acc_all"],
                                           "e2e_ok": v["e2e_acc_ok_subset"]} for c, v in by_cat.items()},
                            "errors": [{"case": s["case_id"], "cat": s["cat"], "gold": s["gold_status"],
                                        "pred": s["pred"]} for s in scored if not s["e2e_correct"]]}
        print(tag, json.dumps({"n": len(scored), "e2e_all": agg["e2e_acc_all"],
                               "e2e_ok": agg["e2e_acc_ok_subset"], "program": agg["program_acc"],
                               "operation": agg["operation_acc"], "slot": agg["slot_acc_norm"],
                               "illegal": agg["grammar_illegal_emissions"],
                               "n_prompt_median": agg["latency"]["n_prompt_median"],
                               "total_ms_median": agg["latency"]["total_ms_median"]}))
    with open(os.path.join(OUT, "RTADAPT-width-ablation.json"), "w") as f:
        json.dump(out, f, indent=1, ensure_ascii=False)
    print("wrote RTADAPT-width-ablation.json")


if __name__ == "__main__":
    main()
