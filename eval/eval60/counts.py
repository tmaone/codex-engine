import json, collections, sys
p = sys.argv[1]
rs = [json.loads(l) for l in open(p)]
print(len(rs), collections.Counter(r["kind"] for r in rs))
print("ids:", [r["id"] for r in rs][:40])
print("dup ids:", [k for k, v in collections.Counter(r["id"] for r in rs).items() if v > 1])
