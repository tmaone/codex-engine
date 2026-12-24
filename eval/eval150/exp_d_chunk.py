#!/usr/bin/env python3
"""Exp (d): chunking long docs — docs with >6000 chars are cut into 6000-char chunks (max 3),
each chunk run separately with P2, option names unioned.
usage: exp_d_chunk.py <port>"""
import importlib.util, json, os, sys

HERE = os.path.dirname(os.path.abspath(__file__))
sp = importlib.util.spec_from_file_location("g", os.path.join(HERE, "gen.py"))
g = importlib.util.module_from_spec(sp); sp.loader.exec_module(g)
import e150_common as ec

CHUNK, MAXC = 6000, 6
MIN_DOC = 12000   # only docs the 12k window actually cuts


def main():
    port = int(sys.argv[1])
    rows = [r for r in ec.load_set() if r["text_chars"] > MIN_DOC]
    out = ec.SURF + "EVAL150-2B-dchunk.jsonl"
    done = {json.loads(l)["id"] for l in open(out)} if os.path.exists(out) else set()
    gram = open(ec.SURF + "EVAL-schema-150.gbnf").read()
    sysmsg = g.preamble("P2")
    with open(out, "a") as f:
        for row in rows:
            if row["id"] in done:
                continue
            full, _ = ec.doc_text(row)
            chunks = [full[i:i + CHUNK] for i in range(0, min(len(full), CHUNK * MAXC), CHUNK)]
            names, subs, lat, gen, parts = [], [], 0.0, 0, []
            ok = True
            for ci, ch in enumerate(chunks):
                try:
                    r = g.gen(port, sysmsg, f"Program: {row['program']} (part {ci + 1} of {len(chunks)})\n\n{ch}", gram)
                except Exception as e:
                    ok = False; parts.append({"error": str(e)[:120]}); break
                lat += r["latency_s"] or 0; gen += r["tokens_predicted"] or 0
                parts.append({"chars": len(ch), "n_tok": r["tokens_predicted"], "s": r["latency_s"],
                              "stop": r["finish_reason"]})
                try:
                    d = json.loads(r["text_out"])
                except Exception:
                    ok = False; continue
                for o in d.get("options", []):
                    n = o.get("name") if isinstance(o, dict) else None
                    if isinstance(n, str) and n.strip() and n not in names:
                        names.append(n)
                for s in d.get("subcommands", []):
                    if isinstance(s, str) and s.strip() and s not in subs:
                        subs.append(s)
            rec = {"id": row["id"], "kind": row["kind"], "family": row["family"], "program": row["program"],
                   "model": "2B", "level": "dchunk", "n_chunks": len(chunks), "chunk_parts": parts,
                   "valid_json": ok, "finish_reason": "eos" if ok else "error",
                   "latency_s": round(lat, 2), "tokens_predicted": gen,
                   "text_out": json.dumps({"summary": "", "options": [{"name": n} for n in names], "subcommands": subs})}
            f.write(json.dumps(rec, ensure_ascii=False) + "\n"); f.flush()
            print("dchunk", row["id"], "chunks", len(chunks), "names", len(names), "s", rec["latency_s"], flush=True)
    print("DONE dchunk")


if __name__ == "__main__":
    main()
