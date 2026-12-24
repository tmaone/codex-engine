#!/usr/bin/env python3
"""Deferred-hook measurements for F2: H-tok (token cost of the emitted call / of the flag),
H-spec (prompt-lookup headroom from the offline n-gram cover), H-grammar and H-history status.

  python3 probes/runtime/hooks.py           # writes RUNTIME-hooks.json
"""
from __future__ import annotations

import json
import os
import statistics
import subprocess
import sys

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
OUT_DIR = os.path.join(REPO, "docs", "2-research", "data", "program-surface")
WORK = os.path.join(REPO, "data", "runtime")
BIN = os.path.join(REPO, "probes", "engine-matrix", "target", "release", "engine-matrix")
RESULTS = os.path.join(OUT_DIR, "RUNTIME-results.jsonl")
SUMMARY = os.path.join(OUT_DIR, "RUNTIME-summary.json")
GCHECK = os.path.join(OUT_DIR, "RUNTIME-grammar-check.json")


def main():
    recs = {}
    for l in open(RESULTS):
        r = json.loads(l)
        recs[r["run_id"]] = r
    rows = [json.loads(l) for l in open(os.path.join(OUT_DIR, "RUNTIME-set.jsonl"))]
    gold = {r["id"]: r["gold"] for r in rows}
    strings = []
    for rid, r in recs.items():
        if r["config"] != "grammar_n0":
            continue
        g = gold[r["case_id"]]
        frag = r.get("argv_fragment") or ""
        op = (r.get("pred") or {}).get("operation") or ""
        prog = (r.get("pred") or {}).get("program") or ""
        forms = " ".join(g.get("forms") or [])
        for kind, s in (("json", r["text"].strip()), ("frag", frag), ("op", op), ("prog", prog), ("forms", forms)):
            strings.append({"id": f"{rid}:{kind}", "list": [s]})
    os.makedirs(WORK, exist_ok=True)
    inp = os.path.join(WORK, "tok_strings.jsonl")
    outp = os.path.join(WORK, "tok_counts.jsonl")
    with open(inp, "w") as f:
        for s in strings:
            f.write(json.dumps(s) + "\n")
    if os.path.exists(outp):
        os.remove(outp)
    p = subprocess.run([BIN, "tokcount", "-", inp, outp], capture_output=True, text=True)
    if p.returncode != 0:
        print(p.stderr[-2000:])
        raise SystemExit("tokcount failed")
    counts = {}
    for l in open(outp):
        o = json.loads(l)
        counts[o["id"]] = list(o["counts"].values())[0] if o["counts"] else 0
    tot = {"json": [], "frag": [], "op": [], "prog": [], "forms": []}
    for rid, n in counts.items():
        kind = rid.rsplit(":", 1)[-1]
        tot[kind].append(n)
    htok = {
        "note": "token counts with the 2B tokenizer (llama.cpp vocab), grammar_n0 runs, n=71",
        "emitted_json_tokens": {"median": statistics.median(tot["json"]), "sum": sum(tot["json"])},
        "argv_fragment_tokens": {"median": statistics.median(tot["frag"]), "sum": sum(tot["frag"])},
        "operation_label_tokens": {"median": statistics.median(tot["op"]), "sum": sum(tot["op"])},
        "program_tokens": {"median": statistics.median(tot["prog"]), "sum": sum(tot["prog"])},
        "all_forms_string_tokens": {"median": statistics.median(tot["forms"]), "sum": sum(tot["forms"])},
        "json_envelope_over_fragment_ratio": round(sum(tot["json"]) / max(1, sum(tot["frag"])) - 1, 2),
    }
    summ = json.load(open(SUMMARY))
    g0 = summ["by_config"]["grammar_n0"]
    hooks = {
        "H_grammar": {
            "status": "measured",
            "compile_ms_median": g0["latency"]["compile_ms_median"],
            "compile_ms_p90": g0["latency"]["compile_ms_p90"],
            "compile_ms_max": g0["latency"]["compile_ms_max"],
            "first_mask_ms_median": g0["latency"]["first_mask_ms_median"],
            "schema_bytes_median": statistics.median([r["schema_bytes"] for r in recs.values() if r["config"] == "grammar_n0"]),
            "branches_median": statistics.median([r["n_schema_branches"] for r in recs.values() if r["config"] == "grammar_n0"]),
            "grammar_illegal_emissions": g0["grammar_illegal_emissions"],
            "by_construction_checks": json.load(open(GCHECK)),
        },
        "H_history": {
            "status": "measured (gold prior turns in prompt, N=0 vs N=3)",
            "comparison": summ["history_comparison"],
        },
        "H_spec": {
            "status": "degraded - engine has no prompt-lookup/draft API (llama-cpp-2 0.1.161 exposes "
                      "only same-model MTP, which needs an MTP draft head absent from the 2B Q4_K_M GGUF); "
                      "measured offline prompt-lookup headroom instead",
            "lookup_headroom_grammar_n0": g0["spec_headroom"],
        },
        "H_tok": {"status": "measured", **htok},
    }
    json.dump(hooks, open(os.path.join(OUT_DIR, "RUNTIME-hooks.json"), "w"), indent=1)
    print(json.dumps({"H_tok": htok, "H_spec": hooks["H_spec"]["lookup_headroom_grammar_n0"],
                      "H_grammar": {k: hooks["H_grammar"][k] for k in
                                    ("compile_ms_median", "first_mask_ms_median", "schema_bytes_median",
                                     "branches_median", "grammar_illegal_emissions")}}, indent=1))


if __name__ == "__main__":
    main()
