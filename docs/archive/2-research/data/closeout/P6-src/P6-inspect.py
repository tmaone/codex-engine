import json, sys
from collections import Counter

d = json.load(open(sys.argv[1]))
rows = d["rows"]
print("n", d["n"], "exact", d["exact"], "valid", d["valid"])
print("fields", d["field_accuracy"])
by_t = {}
for r in rows:
    b = by_t.setdefault(r["template"], [0, 0])
    b[0] += 1
    b[1] += 1 if r["exact"] else 0
print("per-template exact:", {k: f"{v[1]}/{v[0]}" for k, v in sorted(by_t.items())})
print("misses:")
for r in rows:
    if not r["exact"]:
        bad = [f for f in r["gold"] if (r["parsed"] or {}).get(f) != r["gold"][f]]
        print(" ", r["id"], r["template"], "bad fields:", bad)
        print("    gold:", json.dumps(r["gold"]))
        print("    got :", json.dumps(r["parsed"]))
        print("    prompt:", r["prompt"])
