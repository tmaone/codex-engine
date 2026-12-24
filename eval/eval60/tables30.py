import json
S = "/Users/mds/codex-engine/docs/2-research/data/program-surface/EVAL-summary.json"
d = json.load(open(S))["models"]
K = ["man", "help", "sub"]
print("| Model | Docs | Valid % | Trunc % | Recall all % | Recall long % | Dash ret % | Invented % | Median s |")
print("|---|---|---|---|---|---|---|---|---|")
for m in ["0.8B", "2B", "4B"]:
    for lbl, row in [("all 60" if m != "4B" else "all 30", d[m]["all"])] + \
                    [(f"{k} ({d[m]['matched30_by_kind'][k]['docs']})", d[m]["matched30_by_kind"][k]) for k in K]:
        print(f"| {m} | {row['docs']} | {row['valid_pct']} | {row['truncated_pct']} | {row['recall_all_pct']} | "
              f"{row['recall_long_pct']} | {row['dash_retention_pct']} | {row['invented_pct']} | {row['latency_median_s']} |")
print()
print("matched30:", {m: (d[m]["matched30"]["valid_pct"], d[m]["matched30"]["recall_all_pct"],
                          d[m]["matched30"]["recall_long_pct"], d[m]["matched30"]["invented_pct"],
                          d[m]["matched30"]["subs_total"]) for m in ["0.8B", "2B", "4B"]})
print("subs by kind:", {m: {k: (d[m]["by_kind"][k]["subs_total"], d[m]["by_kind"][k]["subs_verified"]) for k in K}
                        for m in ["0.8B", "2B", "4B"]})
print("extra:", {m: d[m]["all"]["extra_over_regex"] for m in ["0.8B", "2B", "4B"]})
print("dash dropped:", {m: d[m]["all"]["dash_dropped_hits"] for m in ["0.8B", "2B", "4B"]})
