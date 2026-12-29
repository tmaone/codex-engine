import json, collections

B = "/Users/mds/.hermes/cache/scratch/closeout-P8/"


def load(f):
    return [json.loads(l) for l in open(B + f)]


for tag, f in [("0.8B", "P8-0.8B-if_flat.jsonl"), ("2B", "P8-2B-if_flat.jsonl"), ("4B", "P8-4B-if_flat.jsonl")]:
    rs = load(f)
    nulls = [(r["id"], r["gold"]["intent"]) for r in rs if not r.get("non_empty")]
    sub_total = sub_ok = 0
    nonnull = 0
    for r in rs:
        raw = r["raw"]
        try:
            d = json.loads(raw)
        except Exception:
            continue
        vals = [d.get("source"), d.get("destination"), d.get("pattern")]
        con = d.get("constraint")
        if isinstance(con, dict):
            vals.append(con.get("value"))
        for v in vals:
            if isinstance(v, str) and v.strip():
                nonnull += 1
                sub_total += 1
                if v in r["prompt"]:
                    sub_ok += 1
    print(tag, "all-null", len(nulls), nulls[:10],
          "| non-null string values", sub_total, "exact prompt substring", sub_ok,
          "= %.1f%%" % (100 * sub_ok / sub_total))

# constraint emitted when gold has none, per model
for tag, f in [("0.8B", "P8-0.8B-if_flat.jsonl"), ("2B", "P8-2B-if_flat.jsonl"), ("4B", "P8-4B-if_flat.jsonl")]:
    rs = load(f)
    fp = sum(1 for r in rs if not r["gold"]["ckey"] and "constraint" in (r.get("filled_slots") or []))
    tot = sum(1 for r in rs if not r["gold"]["ckey"])
    fn = sum(1 for r in rs if r["gold"]["ckey"] and "constraint" not in (r.get("filled_slots") or []))
    totc = sum(1 for r in rs if r["gold"]["ckey"])
    print(tag, "constraint FP %d/%d" % (fp, tot), "constraint missed %d/%d" % (fn, totc))
