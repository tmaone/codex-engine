import json, sys, collections

B = "/Users/mds/.hermes/cache/scratch/closeout-P8/"

def load(f):
    return [json.loads(l) for l in open(B + f)]

# 1. compact: failures
rs = load("P8-0.8B-if_compact.jsonl")
tr = [r for r in rs if r.get("finish_reason") == "length"]
print("if_compact truncated ids:", [r["id"] for r in tr])
for r in tr:
    print("  ", r["id"], "tok", r["tokens_predicted"], "raw_head", r["raw"][:120].replace("\n", " "),
          "raw_tail", r["raw"][-60:])
print("if_compact objects dist:", collections.Counter(r.get("n_objects") for r in rs))
print("if_compact msgs with 8 objects:", sum(1 for r in rs if r.get("n_objects") == 8))

# 2. tight: role distribution, candidate saturation
rs = load("P8-0.8B-if_tight.jsonl")
roles = collections.Counter()
cand = collections.Counter()
lit_empty = 0
for r in rs:
    raw = r["raw"]
    try:
        d = json.loads(raw)
    except Exception:
        continue
    for o in d.get("objects", []):
        roles[o.get("role")] += 1
        cand[len(o.get("candidates", []))] += 1
    lit_empty += sum(1 for o in d.get("objects", []) if not (o.get("literal") or "").strip())
print("\nif_tight roles:", dict(roles), "candidate counts:", dict(cand), "empty literals:", lit_empty)
print("if_tight objects dist:", collections.Counter(r.get("n_objects") for r in rs))

# 3. flat: null patterns, false positives
rs = load("P8-0.8B-if_flat.jsonl")
print("\nif_flat filled_slots dist:", collections.Counter(tuple(r.get("filled_slots") or []) for r in rs).most_common(5))
print("if_flat n_constraint_emitted:", sum(1 for r in rs if "constraint" in (r.get("filled_slots") or [])))
gold_noc = sum(1 for r in rs if not r["gold"]["ckey"])
emit_when_none = sum(1 for r in rs if not r["gold"]["ckey"] and "constraint" in (r.get("filled_slots") or []))
print("  gold no constraint:", gold_noc, "emitted anyway:", emit_when_none)
print("if_flat mode dist:", collections.Counter(json.loads(r["raw"]).get("mode") for r in rs if r.get("parsed")))
# source wrong examples
wrong = [r for r in rs if r.get("field_ok") and r["field_ok"].get("source") is False][:6]
for r in wrong:
    print("  src wrong:", r["id"], "gold", r["gold"]["source"], "got", (r.get("slots") or {}).get("source_vals"),
          "| prompt:", r["prompt"][:90])

# 4. 2B flat null outputs
rs2 = load("P8-2B-if_flat.jsonl")
nulls = [r for r in rs2 if not r.get("non_empty")]
print("\n2B flat all-null ids:", [(r["id"], r["gold"]["intent"]) for r in nulls])
by08 = {r["id"]: r for r in load("P8-0.8B-if_flat.jsonl")}
for r in nulls[:8]:
    o = by08[r["id"]]
    print("  ", r["id"], "prompt:", r["prompt"][:80])
    print("     2B:", r["raw"][:130])
    print("     0.8B non_empty:", o.get("non_empty"), "raw:", o["raw"][:130])

# 5. 2B vs 0.8B exact match difference
print("\n2B exact", sum(1 for r in rs2 if r.get("schema_valid") and r.get("non_empty") and r.get("field_ok") and all(v for v in r["field_ok"].values() if v is not None)))
