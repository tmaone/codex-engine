import json, glob, statistics, os
B = "/Users/mds/.hermes/cache/scratch/closeout-P8/"
for f in sorted(glob.glob(B + "P8-*B-*.jsonl")):
    if "smoke" in f:
        continue
    rs = [json.loads(l) for l in open(f)]
    ld = [r["loadavg"][0] for r in rs if r.get("loadavg")]
    lat = [r["latency_ms"] for r in rs if r.get("latency_ms")]
    tok = [r["tokens_predicted"] for r in rs if r.get("tokens_predicted")]
    print(os.path.basename(f), "n", len(rs),
          "load med %.2f (%.2f-%.2f)" % (statistics.median(ld), min(ld), max(ld)),
          "lat med", statistics.median(lat), "lat mean", round(statistics.mean(lat)),
          "tok mean", round(statistics.mean(tok), 1), "tok med", statistics.median(tok))
