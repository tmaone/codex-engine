
import json, glob, os
base="/Users/mds/.hermes/cache/scratch/closeout-P3/out"
rows=[]
for f in sorted(glob.glob(base+"/*.json")):
    d=json.load(open(f))
    if "kind" not in d: continue
    lat={k:v["median"] for k,v in d.get("latency",{}).items()}
    rows.append((os.path.basename(f), d.get("quant"), d.get("provider_requested"), d.get("rss_preload_mib"), d.get("rss_afterload_mib"), d.get("rss_after_warmup_mib"), d.get("steady",{}).get("rss_median_mib"), d.get("rss_peak_mib"), d.get("load_s"), lat, d.get("steady",{}).get("inf_per_s"), d.get("session_providers"), d.get("profile_node_events_by_provider"), d.get("host_load"), d.get("error")))
for r in rows:
    print(r)
print()
for f in sorted(glob.glob(base+"/sess-*.json")):
    d=json.load(open(f)); print(os.path.basename(f), {k:d.get(k) for k in ["rss_base_mib","load_s","rss_afterload_mib","rss_after_run1_mib","run2_s","rss_after_run2_mib","ru_maxrss_mib"]})
