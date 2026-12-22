
import json, glob, os
for f in sorted(glob.glob("/Users/mds/.hermes/cache/scratch/closeout-P3/out/*rep2.json")):
    d = json.load(open(f))
    print(os.path.basename(f), "peak", d["rss_peak_mib"], "afterload", d["rss_afterload_mib"], "steady_med", d["steady"]["rss_median_mib"],
          "load", [round(x, 1) for x in d["host_load"]], {k: v["median"] for k, v in d["latency"].items()})
