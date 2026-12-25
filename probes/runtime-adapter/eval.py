#!/usr/bin/env python3
"""Step R (2-R38): runtime LoRA evaluation with the 2-R35 scorer.

  python3 probes/runtime-adapter/eval.py valid   --tag ck240 [--lora GGUF] [--limit 60]
  python3 probes/runtime-adapter/eval.py holdout --cfg grammar_n0 --tag adapt [--lora GGUF]
  python3 probes/runtime-adapter/eval.py holdout --cfg grammar_n0 --tag base            # no adapter
  python3 probes/runtime-adapter/eval.py latency --tag adapt [--lora GGUF]
  python3 probes/runtime-adapter/eval.py summarize

- `holdout` replays the *exact* baseline request files of 2-R35 (data/runtime/req_<cfg>.jsonl
  and meta_<cfg>.json: same prompts, same per-turn llguidance schemas) through the pinned
  engine, with or without EM_LORA, and scores with runtime_eval.score_one / agg unchanged.
- `valid` scores the generated validation set (200 rows, same short prompt format as training,
  per-turn schema from the shown candidates) with the same score_one (argv fragment checked).
- `latency` runs the 2-R37 turn replicas (data/knobs/turn-cases.jsonl) through turnbench in
  `cold` and `state1` modes, with and without the adapter.
"""
from __future__ import annotations

import argparse
import json
import os
import random
import shutil
import statistics
import subprocess
import sys
import time

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
sys.path.insert(0, os.path.join(REPO, "probes", "runtime"))
import runtime_eval as R  # noqa: E402
from retrieve import RuntimeIndex  # noqa: E402

BIN = R.BIN
RT_WORK = R.WORK                      # data/runtime (baseline request/meta files)
ADIR = os.path.join(REPO, "data", "adapt-rt")
WORK = os.path.join(ADIR, "eval")
OUT = os.path.join(REPO, "docs", "2-research", "data", "program-surface")
RES_JSONL = os.path.join(OUT, "RTADAPT-results.jsonl")
N_PREDICT = 96


def run_engine(req_path, out_path, lora=None, scale=1.0, fresh=True):
    if fresh and os.path.exists(out_path):
        os.remove(out_path)
    env = os.environ.copy()
    if lora:
        env["EM_LORA"] = lora
        env["EM_LORA_SCALE"] = str(scale)
    else:
        env.pop("EM_LORA", None)
    t0 = time.perf_counter()
    p = subprocess.run([BIN, "runtime", "-", req_path, out_path], env=env, capture_output=True, text=True)
    wall = time.perf_counter() - t0
    if p.returncode != 0:
        print(p.stderr[-3000:])
        raise SystemExit(f"engine failed rc={p.returncode}")
    recs = {}
    for line in open(out_path):
        r = json.loads(line)
        recs[r["id"]] = r
    return recs, wall


# --------------------------------------------------------------------------- generated valid set
def valid_gold(meta, idx):
    g = meta["gold_obj"]
    if meta["gold_status"] != "ok":
        return {"status": meta["gold_status"], "program": meta.get("program"),
                "operation": meta.get("label")}
    args = g.get("args") or {}
    op = g["operation"]
    argv = []
    if op is not None:
        props = idx.labels[(meta["host_key"], g["program"])][op]
        argv = [R.render(props, args.get("value"))]
    return {"status": "ok", "program": g["program"], "operation": op, "args": args,
            "argv_acceptable": argv, "alt": []}


def cmd_valid(a):
    idx = RuntimeIndex()
    rows = [json.loads(l) for l in open(os.path.join(ADIR, "valid_meta.jsonl"))]
    if a.limit and a.limit < len(rows):
        # deterministic stratified subset by class
        rng = random.Random(7)
        by = {}
        for r in rows:
            by.setdefault(r["cls"], []).append(r)
        per = max(1, a.limit // len(by))
        pick = []
        for c, rs in by.items():
            rng.shuffle(rs)
            pick += rs[:per]
        rng.shuffle(pick)
        rows = pick[: a.limit]
    os.makedirs(WORK, exist_ok=True)
    req_path = os.path.join(WORK, f"req_valid_{a.tag}.jsonl")
    out_path = os.path.join(WORK, f"out_valid_{a.tag}.jsonl")
    with open(req_path, "w") as f:
        for r in rows:
            schema = R.build_schema(r["cands"]) if a.grammar else None
            f.write(json.dumps({"id": r["id"], "prompt": r["prompt"], "schema": schema,
                                "n_predict": N_PREDICT}, ensure_ascii=False) + "\n")
    recs, wall = run_engine(req_path, out_path, a.lora, a.scale)
    rq_by_id = {}
    for line in open(req_path):
        q = json.loads(line)
        rq_by_id[q["id"]] = q
    scored = []
    for r in rows:
        rec = recs.get(r["id"])
        if rec is None:
            continue
        gold = valid_gold(r, idx)
        q = rq_by_id[r["id"]]
        sch = q["schema"]
        meta = {"run_id": r["id"], "case_id": r["id"], "config": a.tag, "host_key": r["host_key"],
                "cat": r["cls"], "intent": r["intent"], "history": r["history"],
                "retrieval_ms": 0.0, "schema_bytes": len(json.dumps(sch)) if sch else 0,
                "n_schema_branches": len(sch["anyOf"]) if sch else 0,
                "candidates": [c["program"] for c in r["cands"]],
                "n_allowed_labels": {c["program"]: [l["label"] for l in c["labels"]] for c in r["cands"]},
                "_gap_evidence": None}
        s = R.score_one(meta, gold, rec, idx)
        s["host_key"] = r["host_key"]
        s["cat"] = r["cls"]
        s["retrieval_ms"] = 0.0
        s["candidates"] = meta["candidates"]
        s["history_n"] = len(r["history"])
        s["tag"] = a.tag
        s["gold_status"] = r["gold_status"]
        scored.append(s)
    agg = R.agg(scored)
    by_cat = {c: R.agg([s for s in scored if s["cat"] == c]) for c in sorted({s["cat"] for s in scored})}
    res = {"tag": a.tag, "set": "valid", "n": len(scored), "grammar": a.grammar, "lora": a.lora,
           "lora_scale": a.scale, "engine_wall_s": round(wall, 1), "agg": agg, "by_cat": by_cat,
           "errors": [{"case": s["case_id"], "cat": s["cat"], "gold": s["gold_status"],
                       "pred": s["pred"], "text": s["text"]} for s in scored if not s["e2e_correct"]]}
    name = f"RTADAPT-valid-{a.tag}.json" if a.save else None
    if name:
        json.dump(res, open(os.path.join(OUT, name), "w"), indent=1, ensure_ascii=False)
    print(json.dumps({"tag": a.tag, "n": len(scored), "e2e_all": agg["e2e_acc_all"],
                      "e2e_ok": agg["e2e_acc_ok_subset"], "program": agg["program_acc"],
                      "operation": agg["operation_acc"], "slot": agg["slot_acc_norm"],
                      "false_ok": agg["false_ok_rate_on_unavail"],
                      "grammar_illegal": agg["grammar_illegal_emissions"],
                      "by_cat_e2e": {c: v["e2e_acc_all"] for c, v in by_cat.items()}}))


# --------------------------------------------------------------------------- 71-case holdout
def cmd_holdout(a):
    cfg = a.cfg
    idx = RuntimeIndex()
    rows = {r["id"]: r for r in R.load_rows()}
    meta = json.load(open(os.path.join(RT_WORK, f"meta_{cfg}.json")))
    req_path = os.path.join(RT_WORK, f"req_{cfg}.jsonl")
    out_path = os.path.join(RT_WORK, f"out_{a.tag}_{cfg}.jsonl")
    if a.rescore:
        # replay by scoring an existing output file; never launches the engine
        recs = {}
        for line in open(out_path):
            r = json.loads(line)
            recs[r["id"]] = r
        wall = 0.0
    else:
        recs, wall = run_engine(req_path, out_path, a.lora, a.scale, fresh=True)
    scored = []
    for m in meta:
        rec = recs.get(m["run_id"])
        if rec is None:
            print("MISSING", m["run_id"])
            continue
        case = rows[m["case_id"]]
        m2 = dict(m)
        m2["_gap_evidence"] = (case["gap"] or {}).get("evidence") if (case["gap"] or {}).get("is_gap") else None
        s = R.score_one(m2, case["gold"], rec, idx)
        s["host_key"] = m["host_key"]
        s["cat"] = m["cat"]
        s["retrieval_ms"] = m["retrieval_ms"]
        s["candidates"] = m["candidates"]
        s["history_n"] = m["history_n"]
        s["tag"] = a.tag
        s["cfg"] = cfg
        scored.append(s)
    agg = R.agg(scored)
    by_cat = {c: R.agg([s for s in scored if s["cat"] == c]) for c in sorted({s["cat"] for s in scored})}
    res = {"tag": a.tag, "cfg": cfg, "set": "holdout71", "n": len(scored), "lora": a.lora,
           "lora_scale": a.scale, "engine_wall_s": round(wall, 1), "agg": agg, "by_cat": by_cat,
           "errors": [{"case": s["case_id"], "cat": s["cat"], "gold": s["gold_status"],
                       "pred": s["pred"], "text": s["text"], "gold_txt": None}
                      for s in scored if not s["e2e_correct"]]}
    with open(os.path.join(OUT, f"RTADAPT-holdout-{a.tag}-{cfg}.json"), "w") as f:
        json.dump(res, f, indent=1, ensure_ascii=False)
    with open(RES_JSONL, "a") as f:
        for s in scored:
            s["tag"] = a.tag
            f.write(json.dumps(s, ensure_ascii=False) + "\n")
    print(json.dumps({"tag": a.tag, "cfg": cfg, "n": len(scored), "e2e_all": agg["e2e_acc_all"],
                      "e2e_ok": agg["e2e_acc_ok_subset"], "program": agg["program_acc"],
                      "operation": agg["operation_acc"], "slot": agg["slot_acc_norm"],
                      "false_ok": agg["false_ok_rate_on_unavail"],
                      "unavail_emitted": agg["unavailable_emitted_rate"],
                      "grammar_illegal": agg["grammar_illegal_emissions"],
                      "total_ms_median": agg["latency"]["total_ms_median"],
                      "prefill_ms_median": agg["latency"]["prefill_ms_median"],
                      "gen_ms_median": agg["latency"]["gen_ms_median"],
                      "by_cat_e2e": {c: v["e2e_acc_all"] for c, v in by_cat.items()}}))


# --------------------------------------------------------------------------- latency (2-R37 turnbench)
def cmd_latency(a):
    cases = os.path.join(REPO, "data", "knobs", "turn-cases.jsonl")
    os.makedirs(WORK, exist_ok=True)
    out = {}
    for mode in ("cold", "state1"):
        for lora_name, lora in (("base", None), ("adapt", a.lora)):
            op = os.path.join(WORK, f"tb_{a.tag}_{mode}_{lora_name}.json")
            if os.path.exists(op):
                os.remove(op)
            env = os.environ.copy()
            env["EM_TB_MODE"] = mode
            if lora:
                env["EM_LORA"] = lora
                env["EM_LORA_SCALE"] = str(a.scale)
            else:
                env.pop("EM_LORA", None)
            p = subprocess.run([BIN, "turnbench", "-", cases, op], env=env, capture_output=True, text=True)
            if p.returncode != 0:
                print(p.stderr[-2000:])
                raise SystemExit("turnbench failed")
            rec = json.loads(open(op).read().strip().splitlines()[-1])
            cs = rec["cases"]
            tot = [c.get("total_ms") or (c.get("prefill_ms", 0) + c.get("gen_ms", 0) + c.get("compile_ms", 0) +
                                         c.get("restore_ms", 0)) for c in cs]
            out[f"{mode}_{lora_name}"] = {
                "mode": mode, "lora": lora,
                "turn_total_ms_median": round(statistics.median(tot), 1),
                "prefill_ms_median": round(statistics.median([c.get("prefill_ms", 0) for c in cs]), 1),
                "gen_ms_median": round(statistics.median([c.get("gen_ms", 0) for c in cs]), 1),
                "restore_ms_median": round(statistics.median([c.get("restore_ms", 0) for c in cs]), 1),
                "n_out_median": statistics.median([c.get("n_out", 0) for c in cs]),
                "n_cases": len(cs), "prefix_prefill_ms": rec.get("prefix_prefill_ms"),
                "state_save_ms": rec.get("state_save_ms"), "state_bytes": rec.get("state_bytes"),
                "rss_kb": rec.get("rss_kb"), "texts": [c.get("text_hash") for c in cs],
                "errors": [c.get("error") for c in cs if c.get("error")],
                "raw": op}
    res = {"tag": a.tag, "lora": a.lora, "cases": "data/knobs/turn-cases.jsonl (2-R37 replicas)",
           "results": out}
    json.dump(res, open(os.path.join(OUT, f"RTADAPT-latency-{a.tag}.json"), "w"), indent=1)
    print(json.dumps({k: {kk: v[kk] for kk in ("turn_total_ms_median", "prefill_ms_median", "gen_ms_median")}
                      for k, v in out.items()}, indent=1))


# --------------------------------------------------------------------------- summary
def cmd_summarize(a):
    files = sorted(f for f in os.listdir(OUT) if f.startswith("RTADAPT-holdout-") and f.endswith(".json"))
    out = {}
    for f in files:
        r = json.load(open(os.path.join(OUT, f)))
        a_ = r["agg"]
        out[f.replace("RTADAPT-holdout-", "").replace(".json", "")] = {
            "n": a_["n"], "e2e_all": a_["e2e_acc_all"], "e2e_ok": a_["e2e_acc_ok_subset"],
            "program": a_["program_acc"], "operation": a_["operation_acc"],
            "slot_norm": a_["slot_acc_norm"], "false_ok": a_["false_ok_rate_on_unavail"],
            "unavail_emitted": a_["unavailable_emitted_rate"],
            "invalid": a_["invalid_emission_rate"], "grammar_illegal": a_["grammar_illegal_emissions"],
            "truncated": a_["truncated_by_cap"], "gap_rescue": a_["gap_rescue"],
            "latency_total_ms": a_["latency"]["total_ms_median"],
            "latency_prefill_ms": a_["latency"]["prefill_ms_median"],
            "latency_gen_ms": a_["latency"]["gen_ms_median"],
            "by_cat_e2e": {c: v["e2e_acc_all"] for c, v in r["by_cat"].items()},
            "by_cat_e2e_ok": {c: v["e2e_acc_ok_subset"] for c, v in r["by_cat"].items()},
        }
    json.dump(out, open(os.path.join(OUT, "RTADAPT-holdout-summary.json"), "w"), indent=1)
    print(json.dumps(out, indent=1))


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest="cmd", required=True)
    pv = sub.add_parser("valid")
    pv.add_argument("--tag", required=True)
    pv.add_argument("--lora", default=None)
    pv.add_argument("--scale", type=float, default=1.0)
    pv.add_argument("--limit", type=int, default=0)
    pv.add_argument("--no-grammar", dest="grammar", action="store_false")
    pv.add_argument("--save", action="store_true")
    pv.set_defaults(func=cmd_valid)
    ph = sub.add_parser("holdout")
    ph.add_argument("--cfg", required=True, choices=["grammar_n0", "json_n0"])
    ph.add_argument("--tag", required=True)
    ph.add_argument("--lora", default=None)
    ph.add_argument("--scale", type=float, default=1.0)
    ph.add_argument("--rescore", action="store_true")
    ph.set_defaults(func=cmd_holdout)
    pl = sub.add_parser("latency")
    pl.add_argument("--tag", required=True)
    pl.add_argument("--lora", required=True)
    pl.add_argument("--scale", type=float, default=1.0)
    pl.set_defaults(func=cmd_latency)
    ps = sub.add_parser("summarize")
    ps.set_defaults(func=cmd_summarize)
    a = ap.parse_args()
    a.func(a)
