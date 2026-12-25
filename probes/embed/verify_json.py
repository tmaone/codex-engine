#!/usr/bin/env python3
import json, os
D = "/Users/mds/codex-engine/docs/2-research/data/program-surface"
r = json.load(open(os.path.join(D, "EMB-results.json")))
print("results keys:", sorted(r.keys()))
print("n models:", list(r["models"]), "variant_sweep keys:", list(r["variant_sweep"]), "hybrid:", list(r.get("hybrid_dense_tfidf", {}).get("results", {})))
print("rerank baseline:", bool(r.get("rerank", {}).get("baseline")), "verdict keys:", list(r.get("verdict", {})))
print("ultra measured:", r["ultra"]["measured"])
b = json.load(open(os.path.join(D, "EMB-build.json"))); l = json.load(open(os.path.join(D, "EMB-latency.json")))
print("build models:", list(b["embedders"]), "latency models:", list(l["embedders"]))
