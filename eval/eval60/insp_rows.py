import json, sys
S = "/Users/mds/codex-engine/docs/2-research/data/program-surface/EVAL-summary.json"
m = sys.argv[1]
s = json.load(open(S))["models"][m]["docs"]
for r in s:
    print(f"{r['id']:8s} {r['kind']:4s} v={int(r['valid_json'])} t={int(r['truncated'])} listed={r['n_names_listed']:3d} "
          f"uniq={r['n_names']:3d} cand={r['n_cand']:3d} hit={r['hits']:3d} sub={r['n_cand_long']:2d} hitl={r['hits_long']:2d} inv={r['invented']:2d} "
          f"nodash={r['nodash_hits']:2d} subs={r['n_subs']:2d} s={r['latency_s']} sum={r['summary_chars']}")
print("invented:", [e for r in s for e in r["invented_examples"]][:20])
print("extra:", [e for r in s for e in r["extra_examples"]][:20])
print("nodash:", [e for r in s for e in r["nodash_examples"]][:20])
print("missing sample:", [e for r in s for e in r["missing_examples"]][:25])
