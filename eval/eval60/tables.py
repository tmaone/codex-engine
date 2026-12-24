import json
S = "/Users/mds/codex-engine/docs/2-research/data/program-surface/EVAL-summary.json"
d = json.load(open(S))["models"]
models = [m for m in ["0.8B", "2B", "4B"] if m in d]
K = ["man", "help", "sub"]

print("### Main table")
print("| Model | Kind | Docs | Valid JSON % | Truncated at cap % | Option recall (all) % | Option recall (long `--` only) % | Recall, strict whole-name % | Dash retention % | Invented names % | Latency median s |")
print("|---|---|---|---|---|---|---|---|---|---|---|")
for m in models:
    for row, k in [(d[m]["all"], "all")] + [(d[m]["by_kind"][k], k) for k in K]:
        if not row: continue
        print(f"| {m} | {k} | {row['docs']} | {row['valid_pct']} | {row['truncated_pct']} | "
              f"{row['recall_all_pct']} | {row['recall_long_pct']} | {row['recall_strict_all_pct']} | "
              f"{row['dash_retention_pct']} | {row['invented_pct']} | {row['latency_median_s']} |")
print()
print("### Counts")
print("| Model | Kind | Regex candidates | Model option tokens | Hits | Missed | Extra verified over regex | Dash dropped | Listed/unique |")
print("|---|---|---|---|---|---|---|---|---|")
for m in models:
    for row, k in [(d[m]["all"], "all")] + [(d[m]["by_kind"][k], k) for k in K]:
        if not row: continue
        print(f"| {m} | {k} | {row['cand_total']} | {row['tokens_total']} | {round(row['cand_total']*row['recall_all_pct']/100)} | "
              f"{row['cand_total']-round(row['cand_total']*row['recall_all_pct']/100)} | {row['extra_over_regex']} | "
              f"{row['dash_dropped_hits']} | {row['listed_vs_unique']} |")
print()
print("### Subcommands")
print("| Model | Subcommands returned | Verified in window % | (kind breakdown) |")
print("|---|---|---|---|")
for m in models:
    rows = [d[m]["by_kind"][k] for k in K]
    tot = sum(r["subs_total"] for r in rows)
    ver = sum(r["subs_verified"] for r in rows)
    print(f"| {m} | {tot} | {round(100*ver/tot,1) if tot else 0} | " +
          ", ".join(f"{k}: {r['subs_total']}" for k, r in zip(K, rows)) + " |")
print()
print("macro recall token:", {m: d[m]["all"]["recall_all_macro_pct"] for m in models})
print("summary median chars:", {m: d[m]["all"]["summary_valid_median_chars"] for m in models})
