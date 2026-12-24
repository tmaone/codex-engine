#!/usr/bin/env python3
"""Cap-doubling check: re-run the docs that hit the 3,500-token cap with n_predict 7000 (ctx 16384).
usage: cap_check.py <port>"""
import importlib.util, json, os, sys
HERE = os.path.dirname(os.path.abspath(__file__))
sp = importlib.util.spec_from_file_location("g", os.path.join(HERE, "gen.py"))
g = importlib.util.module_from_spec(sp); sp.loader.exec_module(g)
import e150_common as ec

CASES = [("man-06", "P1"), ("man-31", "P0")]
port = int(sys.argv[1])
rows = {r["id"]: r for r in ec.load_set()}
gram = open(ec.SURF + "EVAL-schema-150.gbnf").read()
out = HERE + "/cap7k.jsonl"
with open(out, "w") as f:
    for did, lv in CASES:
        row = rows[did]
        full, _ = ec.doc_text(row)
        r = g.gen(port, g.preamble(lv), f"Program: {row['program']}\n\n{full[:ec.WINDOW]}", gram, n_predict=7000)
        rec = {"id": did, "level": lv, "program": row["program"], "pe_tokens": r["tokens_evaluated"],
               "gen": r["tokens_predicted"], "stop": r["finish_reason"], "s": r["latency_s"],
               "n_names": r["text_out"].count('"name"'), "tail": r["text_out"][-120:]}
        f.write(json.dumps(rec) + "\n"); f.flush()
        print(rec["id"], lv, "pe", rec["pe_tokens"], "gen", rec["gen"], "stop", rec["stop"], "s", rec["s"], flush=True)
