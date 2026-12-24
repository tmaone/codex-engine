#!/usr/bin/env python3
"""Write the single-case CPU turn file: first turn case, n_predict=8 (CPU runs are slow)."""
import json, sys, os

ROOT = "/Users/mds/codex-engine"
CASES = ROOT + "/data/knobs/turn-cases.jsonl"
OUT = ROOT + "/data/knobs/turn-case1.jsonl"

r = json.loads(open(CASES).readline())
r["n_predict"] = 8
open(OUT, "w").write(json.dumps(r) + "\n")
print("wrote", OUT)
