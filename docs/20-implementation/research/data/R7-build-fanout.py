import json, statistics, glob, os, datetime

# Regenerate the intermediate parts first:
#   for a in A1 A2 A3 A4 A5 A6 A7 A8; do python3 R7-parts-$a.py > R7-fanout-part-$a.jsonl; done
HERE = os.path.dirname(os.path.abspath(__file__))
rows = []
for p in sorted(glob.glob(os.path.join(HERE, "R7-fanout-part-*.jsonl"))):
    with open(p) as f:
        for line in f:
            line = line.strip()
            if line:
                rows.append(json.loads(line))

out = os.path.join(HERE, "R7-fanout.jsonl")
with open(out, "w") as f:
    for r in rows:
        f.write(json.dumps(r) + "\n")

prov = {}
urls = set()
all_urls = set()
for r in rows:
    p = prov.setdefault(r["provider"], {"calls": 0, "results": 0, "zero_result_calls": 0,
                                        "errors": 0, "ms": [], "requested": 0})
    p["calls"] += 1
    p["results"] += r["returned"]
    p["requested"] += r["count"]
    if r["returned"] == 0:
        p["zero_result_calls"] += 1
    if r.get("error"):
        p["errors"] += 1
    if r.get("elapsed_ms"):
        p["ms"].append(r["elapsed_ms"])
    for u in r.get("urls", []):
        urls.add(u)
        all_urls.add(u)

for p in prov.values():
    p["median_ms"] = int(statistics.median(p.pop("ms"))) if p.get("ms") else None

summary = {
  "item": "R-IMPL-7",
  "ts": datetime.date.today().isoformat(),
  "queries": len({r["query"] for r in rows}),
  "query_angles": {
    "A1": "GDPR Article 17 right to erasure EDPB guidelines machine unlearning deletion of derived data",
    "A2": "Forgetful but Faithful auditable personal memory agent deletion audit trail provenance arxiv 2025 2026",
    "A3": "text embedding inversion vec2text verbatim reconstruction membership inference attack embeddings",
    "A4": "Qdrant delete points segment merge optimizer tombstone pgvector VACUUM dead tuples Milvus delete durability",
    "A5": "data deletion propagation derived artifacts efficiently unlearning distilled models LoRA adapter KV cache provenance erasure",
    "A6": "cryptographic erasure crypto-shredding key deletion GDPR verifiable deletion receipt Merkle append-only transparency log",
    "A7": "ROME MEMIT knowledge editing limitations does not unlearn knowledge removal LLM model editing evaluated as unlearning",
    "A8": "tantivy delete documents merge policy garbage collection sqlite FTS5 secure_delete vacuum WAL deleted content recoverable",
  },
  "donsetch_searches": sum(1 for r in rows if r["provider"] == "donsetch"),
  "providers": prov,
  "calls_total": len(rows),
  "unique_urls": len(urls),
  "recording_note": "per-provider calls record returned counts and a head-N URL sample (urls_recorded field); the fused research call and every donsetch search record all URLs. unique_urls is therefore a lower bound on the true union.",
  "pages_read": None,
}
with open(os.path.join(HERE, "R7-fanout-summary.json"), "w") as f:
    json.dump(summary, f, indent=1)
print(json.dumps({"rows": len(rows), "unique_urls": len(urls),
                  "providers": {k: (v["calls"], v["results"], v["median_ms"]) for k, v in prov.items()}}))
