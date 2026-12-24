#!/usr/bin/env python3
"""2B characterisation sweep against one live llama-server.
usage: char_sweep.py <tag> <port> <chars,chars,...> [n_predict]
Records: prompt chars, prompt tokens, prompt t/s, ttft ms, gen t/s, gen tokens, RSS KB, wall s."""
import importlib.util, json, os, subprocess, sys, time
HERE = os.path.dirname(os.path.abspath(__file__))
sp = importlib.util.spec_from_file_location("g", os.path.join(HERE, "gen.py"))
g = importlib.util.module_from_spec(sp); sp.loader.exec_module(g)
import e150_common as ec

tag, port, chars = sys.argv[1], int(sys.argv[2]), [int(x) for x in sys.argv[3].split(",")]
npred = int(sys.argv[4]) if len(sys.argv) > 4 else 300
gram = open(ec.SURF + "EVAL-schema-150.gbnf").read()
sysmsg = g.preamble("P2")
rows = sorted(ec.load_set(), key=lambda r: -r["text_chars"])
full, _ = ec.doc_text(rows[0])
out = HERE + f"/char-{tag}.jsonl"


def rss(port):
    o = subprocess.run(["pgrep", "-f", f"llama-server.*--port {port}"], capture_output=True, text=True)
    tot = 0
    for pid in o.stdout.split():
        try:
            tot += int(subprocess.run(["ps", "-o", "rss=", "-p", pid], capture_output=True, text=True).stdout.strip())
        except Exception:
            pass
    return tot


with open(out, "w") as f:
    for nch in chars:
        text = (full * ((nch // max(1, len(full))) + 1))[:nch]
        r = g.gen(port, sysmsg, f"Program: x\n\n{text}", gram, n_predict=npred)
        t = r["timings"]
        rec = {"tag": tag, "chars": len(text), "pe_tokens": r["tokens_evaluated"], "gen": r["tokens_predicted"],
               "stop": r["finish_reason"], "prompt_tps": t.get("prompt_per_second"), "gen_tps": t.get("predicted_per_second"),
               "prompt_ms": t.get("prompt_ms"), "prompt_n": t.get("prompt_n"), "rss_kb": rss(port), "wall_s": r["latency_s"]}
        f.write(json.dumps(rec) + "\n")
        print(rec, flush=True)
