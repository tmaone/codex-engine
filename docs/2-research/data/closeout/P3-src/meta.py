
import json,glob
for f in sorted(glob.glob("/Users/mds/.hermes/cache/scratch/closeout-P3/meta-*.json")):
    d=json.load(open(f))
    print("==", d.get("id"), "| lic:", d.get("cardData",{}).get("license"), "| gated:", d.get("gated"), "| tags:", [t for t in d.get("tags",[]) if "license" in t])
    for s in d.get("siblings",[]):
        if s["rfilename"].startswith("onnx/") or s["rfilename"] in ("tokenizer.json","config.json","tokenizer_config.json"):
            print("   %-30s %8.1f MB" % (s["rfilename"], s.get("size",0)/1e6))
