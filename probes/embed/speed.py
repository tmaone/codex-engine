#!/usr/bin/env python3
"""Speed probe: ms/unit on a 4000-entry slice for a model, at given threads."""
import json, os, sys, time
import numpy as np
HERE = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, HERE)
import corpus as C, models, run_bench

name = sys.argv[1]
n = int(sys.argv[2]) if len(sys.argv) > 2 else 4000
variant = run_bench.parse_variant(sys.argv[3] if len(sys.argv) > 3 else "C1,O2,D3,E0,K0")
units = C.load_units(); by = {u["uid"]: u for u in units}
sample = json.load(open(os.path.join(C.EMB_DIR, "sample.json")))["uids"]
import random
rnd = random.Random(1)
sub = rnd.sample(sample, min(n, len(sample)))
eu, texts = run_bench.build_entries(sub, by, variant)
lens = sorted(len(t) for t in texts)
m = models.build(name)
t0 = time.time(); M = m.embed_docs(texts); dt = time.time() - t0
print(f"{name}: n={len(texts)} {1000*dt/len(texts):.2f} ms/unit  p50_len={lens[len(lens)//2]} p95_len={lens[int(.95*len(lens))]} threads={models.THREADS}")
m.close()
