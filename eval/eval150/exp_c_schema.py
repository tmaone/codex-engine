#!/usr/bin/env python3
"""Exp (c): schema variants on 20 docs x 2B x P2.
  kind  : options require {name, kind} with kind enum flag|arg|optarg (same bounds as 150 schema)
  tight : kind + tighter bounds (summary 300, options 40 x name 32, subcommands 40 x 32)
usage: exp_c_schema.py <port> kind|tight"""
import importlib.util, json, os, sys

HERE = os.path.dirname(os.path.abspath(__file__))
sp = importlib.util.spec_from_file_location("g", os.path.join(HERE, "gen.py"))
g = importlib.util.module_from_spec(sp); sp.loader.exec_module(g)
import e150_common as ec

HEAD = ('root ::= "{{" ws "\\"summary\\"" ws ":" ws jstr ws "," ws "\\"options\\"" ws ":" ws options ws "," ws '
        '"\\"subcommands\\"" ws ":" ws subs ws "}}"\nws ::= [ \\t\\n]*\n'
        'char ::= [^"\\\\\\x7F\\x00-\\x1F] | "\\\\" (["\\\\/bfnrt] | "u" [0-9a-fA-F]{{4}})\n'
        'jstr ::= "\\"" char{{0,{jlen}}} "\\""\nsstr ::= "\\"" char{{1,{nlen}}} "\\""\n'
        'kind ::= "\\"flag\\"" | "\\"arg\\"" | "\\"optarg\\""\n'
        'opt ::= "{{" ws "\\"name\\"" ws ":" ws sstr ws "," ws "\\"kind\\"" ws ":" ws kind ws "}}"\n'
        'options ::= "[" ws ( opt ( ws "," ws opt ){{0,{omax}}} )? ws "]"\n'
        'subs ::= "[" ws ( sstr ( ws "," ws sstr ){{0,{smax}}} )? ws "]"\n')
VAR = {"kind": dict(jlen=600, nlen=48, omax=99, smax=79),
       "tight": dict(jlen=300, nlen=32, omax=39, smax=39)}
KSENT = (' For each option also give "kind": "flag" (takes no argument), "arg" (requires an argument) '
         'or "optarg" (argument optional).')


def main():
    port, var = int(sys.argv[1]), sys.argv[2]
    ids = set(json.load(open(HERE + "/exp20.json"))["ids"])
    rows = [r for r in ec.load_set() if r["id"] in ids]
    out = ec.SURF + f"EVAL150-2B-c{var}.jsonl"
    done = {json.loads(l)["id"] for l in open(out)} if os.path.exists(out) else set()
    gram = HEAD.format(**VAR[var])
    sysmsg = g.preamble("P2") + KSENT
    with open(out, "a") as f:
        for row in rows:
            if row["id"] in done:
                continue
            full, _ = ec.doc_text(row)
            win = full[:ec.WINDOW]
            rec = {"id": row["id"], "kind": row["kind"], "family": row["family"], "program": row["program"],
                   "model": "2B", "level": f"c-{var}"}
            try:
                r = g.gen(port, sysmsg, f"Program: {row['program']}\n\n{win}", gram)
                rec.update(r)
                d = json.loads(r["text_out"])
                rec["valid_json"] = isinstance(d, dict) and isinstance(d.get("options"), list)
                rec["kind_counts"] = {}
                for o in d.get("options", []):
                    if isinstance(o, dict):
                        k = o.get("kind")
                        rec["kind_counts"][k] = rec["kind_counts"].get(k, 0) + 1
            except Exception as e:
                rec.update({"text_out": "", "valid_json": False, "finish_reason": "error", "latency_s": None,
                            "error": f"{type(e).__name__}: {e}"[:200]})
            f.write(json.dumps(rec, ensure_ascii=False) + "\n"); f.flush()
            print("c-" + var, row["id"], rec["valid_json"], rec.get("finish_reason"), rec.get("latency_s"),
                  "gen", rec.get("tokens_predicted"), flush=True)
    print("DONE c-" + var)


if __name__ == "__main__":
    main()
