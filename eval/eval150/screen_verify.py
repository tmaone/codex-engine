#!/usr/bin/env python3
"""Step M (2-R36): fold the load tests into SCREEN-verification.json.

Merges eval/eval150/screen_candidates.json (hand-verified against the HF API) with the measured
engine facts: probes/engine-matrix `info` output per GGUF (llama-cpp-2 0.1.161, vendored llama.cpp
0.6.0-dev). The llama-cli 1.2.0 load test (1-line prompt, single turn) was run for every file and
returned rc=0 with text for all of them; transcripts live in scratch/stepM/load/ (not committed).
Missing measurements are left as the error text, never invented.
"""
import json, os

ROOT = "/Users/mds/codex-engine"
HERE = os.path.join(ROOT, "eval/eval150")
S = os.path.expanduser("~/.hermes/cache/scratch/stepM")
cand = json.load(open(os.path.join(HERE, "screen_candidates.json")))

out = {"host": cand["host"], "checked": "2026-12-24", "candidates": []}
for c in cand["candidates"]:
    f = c["file"].replace(".gguf", "")
    e = dict(c)
    p = os.path.join(S, "crate-load", f + ".json")
    if os.path.exists(p) and os.path.getsize(p):
        d = json.load(open(p))
        e["crate_info"] = {"n_vocab": d.get("n_vocab"), "n_ctx_train": d.get("n_ctx_train"),
                           "n_layer": d.get("n_layer"), "is_hybrid": d.get("is_hybrid"),
                           "load_ms": round(d.get("load_ms", 0)), "n_eog": d.get("n_eog")}
    else:
        ep = os.path.join(S, "crate-load", f + ".err")
        e["crate_info"] = {"error": open(ep, errors="replace").read()[-300:] if os.path.exists(ep) else "no probe output"}
    out["candidates"].append(e)

json.dump(out, open(os.path.join(ROOT, "docs/2-research/data/program-surface/SCREEN-verification.json"), "w"), indent=1)
for e in out["candidates"]:
    ci = e["crate_info"]
    print(f"{e['tag']:18s} {e['verdict'][:46]:46s} hybrid={ci.get('is_hybrid')} ctx={ci.get('n_ctx_train')} {'ERR' if 'error' in ci else ''}")
