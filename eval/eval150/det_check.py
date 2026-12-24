#!/usr/bin/env python3
"""Determinism check: same prompt twice at temp 0 / seed 42 -> compare byte-identical output.
usage: det_check.py <port>"""
import hashlib, importlib.util, json, os, sys
HERE = os.path.dirname(os.path.abspath(__file__))
sp = importlib.util.spec_from_file_location("g", os.path.join(HERE, "gen.py"))
g = importlib.util.module_from_spec(sp); sp.loader.exec_module(g)
import e150_common as ec
port = int(sys.argv[1])
row = [r for r in ec.load_set() if r["id"] == "man-02"][0]
full, _ = ec.doc_text(row)
gram = open(ec.SURF + "EVAL-schema-150.gbnf").read()
outs = []
for i in range(2):
    r = g.gen(port, g.preamble("P2"), f"Program: {row['program']}\n\n{full[:ec.WINDOW]}", gram, n_predict=3500)
    outs.append(r)
a, b = outs[0]["text_out"], outs[1]["text_out"]
print("same_len", len(a) == len(b), "identical", a == b, "sha", hashlib.sha256(a.encode()).hexdigest()[:16],
      hashlib.sha256(b.encode()).hexdigest()[:16], "gen", outs[0]["tokens_predicted"], outs[1]["tokens_predicted"],
      "s", outs[0]["latency_s"], outs[1]["latency_s"])
