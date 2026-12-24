#!/usr/bin/env python3
"""Exp (a1): closed-world name grammar — option names constrained to the doc's candidate list.
usage: exp_a_enum.py <port> [--ids-file exp20.json]"""
import importlib.util, json, os, re, sys

HERE = os.path.dirname(os.path.abspath(__file__))
sp = importlib.util.spec_from_file_location("g", os.path.join(HERE, "gen.py"))
g = importlib.util.module_from_spec(sp); sp.loader.exec_module(g)
import e150_common as ec

TMPL = ('root ::= "{{" ws "\\"summary\\"" ws ":" ws jstr ws "," ws "\\"options\\"" ws ":" ws options ws "," ws '
        '"\\"subcommands\\"" ws ":" ws subs ws "}}"\n'
        'ws ::= [ \\t\\n]*\n'
        'char ::= [^"\\\\\\x7F\\x00-\\x1F] | "\\\\" (["\\\\/bfnrt] | "u" [0-9a-fA-F]{{4}})\n'
        'jstr ::= "\\"" char{{0,600}} "\\""\n'
        'sstr ::= "\\"" char{{1,48}} "\\""\n'
        'ostr ::= "\\"" ( {alts} ) "\\""\n'
        'opt ::= "{{" ws "\\"name\\"" ws ":" ws ostr ws "}}"\n'
        'options ::= "[" ws ( opt ( ws "," ws opt ){{0,99}} )? ws "]"\n'
        'subs ::= "[" ws ( sstr ( ws "," ws sstr ){{0,79}} )? ws "]"\n')
NAME_OK = re.compile(r"^--?[A-Za-z0-9][-A-Za-z0-9_]*$|^-[A-Za-z?]$")


def main():
    port = int(sys.argv[1]); ids_path = sys.argv[2] if len(sys.argv) > 2 else HERE + "/exp20.json"
    ids = set(json.load(open(ids_path))["ids"])
    rows = [r for r in ec.load_set() if r["id"] in ids]
    out = ec.SURF + "EVAL150-2B-aenum.jsonl"
    done = {json.loads(l)["id"] for l in open(out)} if os.path.exists(out) else set()
    sysmsg = g.preamble("P2")
    with open(out, "a") as f:
        for row in rows:
            if row["id"] in done:
                continue
            full, src = ec.doc_text(row)
            win = full[:ec.WINDOW]
            cands = [c for c in ec.candidates(win) if NAME_OK.match(c)][:250]
            if not cands:
                cands = ["--help"]
            alts = " | ".join(g.gbnf_lit(c) for c in cands)
            gram = TMPL.format(alts=alts)
            user = f"Program: {row['program']}\n\n{win}"
            rec = {"id": row["id"], "kind": row["kind"], "family": row["family"], "program": row["program"],
                   "model": "2B", "level": "aenum", "n_candidates_enum": len(cands), "grammar_chars": len(gram)}
            try:
                r = g.gen(port, sysmsg, user, gram)
                rec.update(r)
                d = json.loads(r["text_out"])
                rec["valid_json"] = isinstance(d, dict) and isinstance(d.get("options"), list)
            except Exception as e:
                rec.update({"text_out": "", "valid_json": False, "finish_reason": "error", "latency_s": None,
                            "error": f"{type(e).__name__}: {e}"[:200]})
            f.write(json.dumps(rec, ensure_ascii=False) + "\n"); f.flush()
            print("aenum", row["id"], rec["valid_json"], rec.get("finish_reason"), rec.get("latency_s"),
                  "gen", rec.get("tokens_predicted"), "enum", len(cands), flush=True)
    print("DONE aenum")


if __name__ == "__main__":
    main()
