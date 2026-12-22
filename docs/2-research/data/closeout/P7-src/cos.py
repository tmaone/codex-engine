#!/usr/bin/env python3
import json, math, sys
S = "/Users/mds/.hermes/cache/scratch/closeout-P7"
def vec(p):
    t = open(p).read()
    return [float(x) for x in t.split("embedding 0:", 1)[1].split()]
res = {}
for doc in ("short", "long"):
    a = vec(f"{S}/emb-embeddinggemma-2-{doc}-ngl999.out")
    b = vec(f"{S}/emb-embeddinggemma-2-{doc}-ngl0.out")
    dot = sum(x * y for x, y in zip(a, b))
    na = math.sqrt(sum(x * x for x in a)); nb = math.sqrt(sum(x * x for x in b))
    res[doc] = {"dim": len(a), "cosine_metal_vs_cpu": round(dot / (na * nb), 6), "abs_diff_max": round(max(abs(x - y) for x, y in zip(a, b)), 6)}
print(json.dumps(res))
open(S + "/embed-cosine.json", "w").write(json.dumps(res, indent=1))
