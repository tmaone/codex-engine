import json, collections, statistics as st
D = "/Users/mds/codex-engine/docs/2-research/data/program-surface/"
for m in ["0.8B", "2B", "4B"]:
    rs = [json.loads(l) for l in open(D + f"EVAL-{m}.jsonl")]
    for r in rs:
        r["truncated"] = r.get("finish_reason") == "length"
    c = collections.Counter((r["kind"], r["window_truncated"]) for r in rs)
    inv_other = [r["id"] for r in rs if not r["valid_json"] and not r["truncated"]]
    srcs = collections.Counter((r["kind"], r["text_source"]) for r in rs)
    tok = [r.get("tokens_predicted") or 0 for r in rs]
    print(m, "n", len(rs), "win_trunc", dict(sorted(c.items())),
          "invalid", sum(1 for r in rs if not r["valid_json"]),
          "invalid_not_trunc", inv_other, "sources", dict(srcs),
          "tok median", st.median(tok), "tok max", max(tok))
