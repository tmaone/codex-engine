#!/usr/bin/env python3
"""Timing probe: (a) prompt-eval t/s for a prompt of ~N chars, (b) gen t/s for M tokens.
usage: bench_tps.py <port> <prompt_chars> <n_predict>"""
import json, sys, time, urllib.request
import importlib.util, os
HERE = os.path.dirname(os.path.abspath(__file__))
sp = importlib.util.spec_from_file_location("ec", os.path.join(HERE, "e150_common.py"))
ec = importlib.util.module_from_spec(sp); sp.loader.exec_module(ec)
port, nchars, npred = int(sys.argv[1]), int(sys.argv[2]), int(sys.argv[3])
grammar = open(ec.SURF + "EVAL-schema-150.gbnf").read()
rows = sorted(ec.load_set(), key=lambda r: -r["text_chars"])
full, _ = ec.doc_text(rows[0])
text = full[:nchars]
prompt = ("<|im_start|>system\nExtract the options from this documentation into the JSON schema.\n"
          "<|im_end|>\n<|im_start|>user\nProgram: x\n\n" + text + "<|im_end|>\n"
          "<|im_start|>assistant\n<think>\n\n</think>\n\n")
t0 = time.time()
req = urllib.request.Request(f"http://127.0.0.1:{port}/completion",
                             data=json.dumps({"prompt": prompt, "grammar": grammar, "n_predict": npred,
                                              "temperature": 0.0, "seed": 42, "top_k": 1,
                                              "cache_prompt": False}).encode(),
                             headers={"Content-Type": "application/json"})
with urllib.request.urlopen(req, timeout=900) as r:
    d = json.loads(r.read())
tm = d.get("timings") or {}
print(f"chars={len(text)} pe_tokens={d.get('tokens_evaluated')} gen={d.get('tokens_predicted')} "
      f"wall={time.time()-t0:.1f}s prompt_tps={tm.get('prompt_per_second'):.0f} gen_tps={tm.get('predicted_per_second'):.1f} "
      f"ttft_ms={tm.get('prompt_ms',0):.0f} stop={d.get('stop_type')}")
