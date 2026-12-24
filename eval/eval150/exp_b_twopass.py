#!/usr/bin/env python3
"""Exp (b): name-first two-pass. Pass 1 lists option names only; pass 2 assigns kind per name
(flag|arg|optarg) with the name constrained to pass 1's list.
usage: exp_b_twopass.py <port> [ids-file]"""
import importlib.util, json, os, sys

HERE = os.path.dirname(os.path.abspath(__file__))
sp = importlib.util.spec_from_file_location("g", os.path.join(HERE, "gen.py"))
g = importlib.util.module_from_spec(sp); sp.loader.exec_module(g)
import e150_common as ec

G1 = ('root ::= "{" ws "\\"names\\"" ws ":" ws arr ws "}"\nws ::= [ \\t\\n]*\n'
      'char ::= [^"\\\\\\x7F\\x00-\\x1F] | "\\\\" (["\\\\/bfnrt] | "u" [0-9a-fA-F]{4})\n'
      'sstr ::= "\\"" char{1,48} "\\""\n'
      'arr ::= "[" ws ( sstr ( ws "," ws sstr ){0,99} )? ws "]"\n')
G2 = ('root ::= "{{" ws "\\"options\\"" ws ":" ws options ws "}}"\nws ::= [ \\t\\n]*\n'
      'char ::= [^"\\\\\\x7F\\x00-\\x1F] | "\\\\" (["\\\\/bfnrt] | "u" [0-9a-fA-F]{{4}})\n'
      'ostr ::= "\\"" ( {alts} ) "\\""\n'
      'kind ::= "\\"flag\\"" | "\\"arg\\"" | "\\"optarg\\""\n'
      'opt ::= "{{" ws "\\"name\\"" ws ":" ws ostr ws "," ws "\\"kind\\"" ws ":" ws kind ws "}}"\n'
      'options ::= "[" ws ( opt ( ws "," ws opt ){{0,99}} )? ws "]"\n')
U1 = "For this pass list only the option names: one JSON object {\"names\": [...]} with every command-line option name the text gives, copied exactly as printed. Output only the JSON."
U2 = ("For this pass, for each option name in the list below give its kind: \"flag\" (takes no argument), "
      "\"arg\" (requires an argument), or \"optarg\" (argument optional). Output {\"options\": [{\"name\": ..., \"kind\": ...}]} only.\n\nNames: ")


def main():
    port = int(sys.argv[1]); ids = set(json.load(open(HERE + "/exp20.json"))["ids"])
    rows = [r for r in ec.load_set() if r["id"] in ids]
    out = ec.SURF + "EVAL150-2B-btwopass.jsonl"
    done = {json.loads(l)["id"] for l in open(out)} if os.path.exists(out) else set()
    sysmsg = g.preamble("P2")
    with open(out, "a") as f:
        for row in rows:
            if row["id"] in done:
                continue
            full, _ = ec.doc_text(row)
            win = full[:ec.WINDOW]
            user = f"Program: {row['program']}\n\n{win}\n\n"
            rec = {"id": row["id"], "kind": row["kind"], "family": row["family"], "program": row["program"],
                   "model": "2B", "level": "btwopass"}
            try:
                r1 = g.gen(port, sysmsg, user + U1, G1, n_predict=1000)
                names = json.loads(r1["text_out"]).get("names", [])
                names = [n for n in names if isinstance(n, str) and n.strip()][:100]
                alts = " | ".join(g.gbnf_lit(n) for n in dict.fromkeys(names)) or '"--help"'
                r2 = g.gen(port, sysmsg, user + U2 + json.dumps(names), G2.format(alts=alts), n_predict=2500)
                d2 = json.loads(r2["text_out"])
                rec.update({"text_out": json.dumps({"summary": "", "options": d2.get("options", []), "subcommands": []}),
                            "text_out_pass1": r1["text_out"], "valid_json": True,
                            "finish_reason": r2["finish_reason"], "tokens_predicted": (r1["tokens_predicted"] or 0) + (r2["tokens_predicted"] or 0),
                            "tokens_predicted_p1": r1["tokens_predicted"], "tokens_predicted_p2": r2["tokens_predicted"],
                            "tokens_evaluated": r2["tokens_evaluated"], "latency_s": round(r1["latency_s"] + r2["latency_s"], 2),
                            "latency_p1": r1["latency_s"], "latency_p2": r2["latency_s"], "n_pass1_names": len(names)})
            except Exception as e:
                rec.update({"text_out": "", "valid_json": False, "finish_reason": "error", "latency_s": None,
                            "error": f"{type(e).__name__}: {e}"[:200]})
            f.write(json.dumps(rec, ensure_ascii=False) + "\n"); f.flush()
            print("btwopass", row["id"], rec["valid_json"], rec.get("latency_s"), "gen", rec.get("tokens_predicted"),
                  "names", rec.get("n_pass1_names"), flush=True)
    print("DONE btwopass")


if __name__ == "__main__":
    main()
