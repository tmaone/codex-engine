#!/usr/bin/env python3
"""Exp (a2): closed-world post-filter gate — drop every returned option name whose tokens are not
present in the window the model saw; drop subcommands likewise. Derived from the P2 run (no model calls).
Writes EVAL150-2B-p2gate.jsonl."""
import importlib.util, json, os

HERE = os.path.dirname(os.path.abspath(__file__))
sp = importlib.util.spec_from_file_location("sl", os.path.join(HERE, "score_lib.py"))
sl = importlib.util.module_from_spec(sp); sp.loader.exec_module(sl)
ec = sl.ec

rows = {r["id"]: r for r in ec.load_set()}
src = ec.SURF + "EVAL150-2B-P2.jsonl"
out = ec.SURF + "EVAL150-2B-p2gate.jsonl"
n_drop_n = n_drop_s = 0
with open(out, "w") as f:
    for l in open(src):
        r = json.loads(l)
        win, _, _ = sl.doc_ctx(rows[r["id"]])
        if not r.get("valid_json"):
            f.write(json.dumps(r) + "\n"); continue
        d = json.loads(r["text_out"])
        opts, seen = [], set()
        for o in d.get("options", []):
            name = o.get("name", "") if isinstance(o, dict) else ""
            if not isinstance(name, str) or not name.strip():
                continue
            if not all(t in win for t in sl.tokens_of(name)):
                n_drop_n += 1; continue
            if sl.norm(name) in seen:
                n_drop_n += 1; continue
            seen.add(sl.norm(name)); opts.append({"name": name})
        subs = []
        for s in d.get("subcommands", []):
            if isinstance(s, str) and s in win and s not in subs:
                subs.append(s)
            else:
                n_drop_s += 1
        r2 = dict(r)
        r2["text_out"] = json.dumps({"summary": d.get("summary", ""), "options": opts, "subcommands": subs})
        r2["gate_dropped_names"] = sum(1 for o in d.get("options", [])) - len(opts)
        f.write(json.dumps(r2) + "\n")
print("wrote", out, "dropped names", n_drop_n, "subs", n_drop_s)
