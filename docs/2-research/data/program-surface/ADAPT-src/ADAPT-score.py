#!/usr/bin/env python3
"""ADAPT-E scorer — the 2-R26 scorer (score_lib.py, identical definitions) on the ADAPT eval sets,
with the 2-R26 closed-world gate applied in both pre-gate and post-gate form.

usage: ADAPT-score.py --run tag=FILE [tag=FILE ...] --set eval-hold [--out ADAPT-hold.json] [--paired A,B]
Each run FILE is a JSONL from ADAPT-run.py. Writes per-run metrics (all / by_kind / by_family), the
paired bootstrap on pooled recall (docs resampled, 10k, seed 1234) and the gate-drop counts.
"""
import argparse, importlib.util, json, os, random, statistics as st

HERE = os.path.dirname(os.path.abspath(__file__))
sp = importlib.util.spec_from_file_location("sl", os.path.join(HERE, "score_lib.py"))
sl = importlib.util.module_from_spec(sp); sp.loader.exec_module(sl)
ec = sl.ec


def gate(rec, win):
    """2-R26 gate (exp_a2_gate.py): drop option names whose tokens are not all in the window,
    dedupe by normalised name; subcommands likewise."""
    if not rec.get("valid_json"):
        return rec, 0
    d = json.loads(rec["text_out"])
    opts, seen, dropped = [], set(), 0
    for o in d.get("options", []):
        name = o.get("name", "") if isinstance(o, dict) else ""
        if not isinstance(name, str) or not name.strip():
            dropped += 1
            continue
        if not all(t in win for t in sl.tokens_of(name)):
            dropped += 1
            continue
        if sl.norm(name) in seen:
            dropped += 1
            continue
        seen.add(sl.norm(name))
        opts.append({"name": name})
    r2 = dict(rec)
    out = {"options": opts}
    if "summary" in d:
        out["summary"] = d.get("summary", "")
        out["subcommands"] = [s for s in d.get("subcommands", []) if isinstance(s, str) and s in win]
    r2["text_out"] = json.dumps(out)
    return r2, dropped


def metrics(scored):
    a = sl.agg(scored)
    keep = ["docs", "valid_pct", "truncated_pct", "recall_all_pct", "recall_long_pct", "recall_window_all_pct",
            "recall_all_macro_pct", "recall_long_macro_pct", "cand_total", "cand_long_total", "cand_window_total",
            "names_total", "tokens_total", "invented_names", "invented_pct", "invented_tokens", "invented_token_pct",
            "invented_docs_pct", "dash_retention_pct", "extra_over_regex", "listed_vs_unique", "latency_median_s",
            "latency_mean_s", "gen_tokens_median", "gen_tokens_total", "prompt_tps_median", "gen_tps_median",
            "empty_options_docs", "failure_classes"]
    return {k: a.get(k) for k in keep}


def boot_diff(a_rows, b_rows, key="hits", den="n_cand", n=10000, seed=1234):
    """Paired doc-level bootstrap of the pooled-rate difference (b - a)."""
    rng = random.Random(seed)
    pairs = [(x, y) for x, y in zip(a_rows, b_rows)]
    k = len(pairs)
    def rate(rs):
        d = sum(r[den] or 0 for r in rs)
        return 100 * sum(r[key] or 0 for r in rs) / d if d else 0.0
    base = rate([p[1] for p in pairs]) - rate([p[0] for p in pairs])
    diffs = []
    for _ in range(n):
        s = [pairs[rng.randrange(k)] for _ in range(k)]
        diffs.append(rate([p[1] for p in s]) - rate([p[0] for p in s]))
    diffs.sort()
    return {"delta_pp": round(base, 1), "ci95": [round(diffs[int(.025 * n)], 1), round(diffs[int(.975 * n)], 1)]}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--run", action="append", required=True, help="tag=FILE")
    ap.add_argument("--set", required=True)
    ap.add_argument("--data", default=os.path.join(HERE, "data"))
    ap.add_argument("--out", default="")
    ap.add_argument("--paired", default="", help="tagA,tagB for the paired bootstrap on recall all/long")
    a = ap.parse_args()
    rows = {r["id"]: r for r in (json.loads(l) for l in open(os.path.join(a.data, f"{a.set}.jsonl")))}
    # pin the scorer's doc text to the exact text the model was shown
    ec._SNAP = {i: (r["text"], r["text_source"]) for i, r in rows.items()}
    sl.CACHE = {}
    summary = {"set": f"ADAPT-{a.set}", "n_docs": len(rows), "scorer": "score_lib.py (2-R26)",
               "runs": {}}
    per_doc = {}
    for spec in a.run:
        tag, f = spec.split("=", 1)
        recs = [json.loads(l) for l in open(f)]
        gated, dropped = [], 0
        for r in recs:
            if r["id"] not in rows:
                continue
            win, cand, cn = sl.doc_ctx(rows[r["id"]])
            r["text_source"] = rows[r["id"]]["text_source"]
            r["model"] = r.get("model") or tag
            r["window_truncated"] = rows[r["id"]]["text_chars"] > ec.WINDOW
            g, d = gate(r, win)
            dropped += d
            gated.append(g)
        pre = [sl.score_one(r, rows[r["id"]]) for r in recs if r["id"] in rows]
        post = [sl.score_one(r, rows[r["id"]]) for r in gated]
        per_doc[tag] = post
        entry = {"n": len(post), "gate_dropped_option_names": dropped,
                 "postgate": {"all": metrics(post),
                              "by_kind": {k: metrics([r for r in post if r["kind"] == k]) for k in ("man", "help", "sub")},
                              "by_len": {"le4k": metrics([r for r in post if rows[r["id"]]["window_chars"] <= 4000]),
                                         "gt4k": metrics([r for r in post if rows[r["id"]]["window_chars"] > 4000])},
                              "by_family": {k: metrics([r for r in post if r["family"] == k])
                                            for k in sorted({r["family"] for r in post})}},
                 "pregate": {"all": metrics(pre),
                             "by_kind": {k: metrics([r for r in pre if r["kind"] == k]) for k in ("man", "help", "sub")}}}
        summary["runs"][tag] = entry
        for phase in ("pregate", "postgate"):
            x = entry[phase]["all"]
            print(f"{tag:22s} {phase:8s} n={x['docs']:3d} valid={x['valid_pct']:5.1f} trunc={x['truncated_pct']:5.1f} "
                  f"rec={x['recall_all_pct']} long={x['recall_long_pct']} dash={x['dash_retention_pct']} "
                  f"inv={x['invented_pct']} lat={x['latency_median_s']} gen={x['gen_tokens_median']} "
                  f"ok={x['failure_classes']['ok']}")
        print(f"  {tag} gate dropped names: {dropped}; by_kind postgate rec: "
              + ", ".join(f"{k}={entry['postgate']['by_kind'][k]['recall_all_pct']}" for k in ("man", "help", "sub")))
    if a.paired:
        ta, tb = a.paired.split(",")
        A, B = per_doc[ta], per_doc[tb]
        A.sort(key=lambda r: r["id"]); B.sort(key=lambda r: r["id"])
        assert [r["id"] for r in A] == [r["id"] for r in B]
        summary["paired"] = {"a": ta, "b": tb,
                             "recall_all": boot_diff(A, B, "hits", "n_cand"),
                             "recall_long": boot_diff(A, B, "hits_long", "n_cand_long"),
                             "by_kind_recall_all": {k: boot_diff([r for r in A if r["kind"] == k],
                                                                  [r for r in B if r["kind"] == k])
                                                    for k in ("man", "help", "sub")}}
        print("paired", json.dumps(summary["paired"]))
    if a.out:
        json.dump(summary, open(a.out, "w"), indent=1)
        print("wrote", a.out)


if __name__ == "__main__":
    main()
