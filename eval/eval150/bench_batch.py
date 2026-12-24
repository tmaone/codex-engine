#!/usr/bin/env python3
"""Throughput probe: send N identical /completion requests concurrently, report wall time.
usage: bench_batch.py <port> <n> <n_predict>"""
import json, sys, time, urllib.request, concurrent.futures as cf

port, n, npred = int(sys.argv[1]), int(sys.argv[2]), int(sys.argv[3])
grammar = open("/Users/mds/codex-engine/docs/2-research/data/program-surface/EVAL-schema-150.gbnf").read()
prompt = ("<|im_start|>system\nExtract the options.\n<|im_end|>\n<|im_start|>user\n"
          "Program: mtr\n\n" + open("/Users/mds/codex-engine/docs/2-research/data/program-surface/EVAL-set-150.jsonl").read()[:1]
          + " ".join(["-a, --address ADDRESS; "] * 400) + "\n<|im_end|>\n<|im_start|>assistant\n<think>\n\n</think>\n\n")


def one(i):
    t0 = time.time()
    req = urllib.request.Request(f"http://127.0.0.1:{port}/completion",
                                 data=json.dumps({"prompt": prompt, "grammar": grammar, "n_predict": npred,
                                                  "temperature": 0.0, "seed": 42, "top_k": 1,
                                                  "cache_prompt": False}).encode(),
                                 headers={"Content-Type": "application/json"})
    with urllib.request.urlopen(req, timeout=900) as r:
        d = json.loads(r.read())
    return time.time() - t0, d.get("tokens_predicted"), (d.get("timings") or {}).get("predicted_per_second")


t0 = time.time()
with cf.ThreadPoolExecutor(n) as ex:
    res = list(ex.map(one, range(n)))
wall = time.time() - t0
print(f"n={n} npredict={npred} wall={wall:.1f}s per_req={[round(r[0],1) for r in res]} "
      f"gen={[r[1] for r in res]} gps={[round(r[2] or 0) for r in res]} agg_gps={sum(r[1] or 0 for r in res)/wall:.1f}")
