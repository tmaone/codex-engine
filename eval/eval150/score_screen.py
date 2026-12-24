#!/usr/bin/env python3
"""Step M (2-R36) scorer: SCREEN-<tag>.jsonl -> the 2-R26 metric table, pre- and post-gate.

usage: score_screen.py [--write]        (--write stores SCREEN-summary.json)
Reads the 50-doc subset (2-R26 matched-50: man-00..16, help-00..16, sub-00..15) and, where the
run has 100 docs, the 100-doc row (man-00..33, help-00..32, sub-00..32). Scoring is
eval/eval150/score_lib.py unchanged; the post-gate column applies the 2-R26 §5(a2) closed-world
gate (drop an option name unless one of its option tokens is a substring of the 12k window the
model saw) to the parsed output and re-scores it.
"""
import copy, importlib.util, json, os, sys

HERE = os.path.dirname(os.path.abspath(__file__))
SURF = os.path.dirname(os.path.dirname(HERE)) + "/docs/2-research/data/program-surface/"


def load(name, path):
    sp = importlib.util.spec_from_file_location(name, path)
    m = importlib.util.module_from_spec(sp)
    sp.loader.exec_module(m)
    return m


ec = load("ec", os.path.join(HERE, "e150_common.py"))
sl = load("sl", os.path.join(HERE, "score_lib.py"))

IDS50 = [f"man-{i:02d}" for i in range(17)] + [f"help-{i:02d}" for i in range(17)] + [f"sub-{i:02d}" for i in range(16)]
IDS100 = [f"man-{i:02d}" for i in range(34)] + [f"help-{i:02d}" for i in range(33)] + [f"sub-{i:02d}" for i in range(33)]
# 12-doc sample (4 per kind) used only for models that loop to the 3,500-token cap
IDS12 = [f"man-{i:02d}" for i in range(4)] + [f"help-{i:02d}" for i in range(4)] + [f"sub-{i:02d}" for i in range(4)]
IDS6 = ["man-00", "man-01", "help-00", "help-01", "sub-00", "sub-01"]


def pin_snapshot():
    """score_lib/e150_common must read the pinned 150-doc texts, not the moving data tree."""
    snap = {}
    for l in open(SURF + "EVAL150-texts-snapshot.jsonl"):
        r = json.loads(l)
        snap[r["id"]] = (r["text"], r["text_source"])
    ec._SNAP = snap
    sl.ec._SNAP = snap
    sl.CACHE.clear()


def gate(rec, row):
    """Closed-world post-filter gate on option names (2-R26 §5 a2)."""
    win, _, _ = sl.doc_ctx(row)
    try:
        d = json.loads(rec["text_out"]) if rec.get("valid_json") else None
    except Exception:
        d = None
    if not isinstance(d, dict):
        return rec
    opts = []
    dropped = 0
    for o in d.get("options", []) or []:
        if not isinstance(o, dict):
            continue
        n = o.get("name", "")
        toks = sl.tokens_of(n)
        if any(t in win for t in toks):
            opts.append(o)
        else:
            dropped += 1
    out = copy.deepcopy(rec)
    d["options"] = opts
    out["text_out"] = json.dumps(d, ensure_ascii=False)
    out["gate_dropped"] = dropped
    return out


def run_rows(rows, recs):
    scored, scored_gate = [], []
    dropped = 0
    for r in rows:
        rec = recs.get(r["id"])
        if rec is None:
            continue
        a = sl.score_one(rec, r)
        b = sl.score_one(gate(rec, r), r)
        dropped += gate(rec, r).get("gate_dropped", 0)
        scored.append(a)
        scored_gate.append(b)
    return sl.agg(scored), sl.agg(scored_gate), dropped, scored


def fill_count(scored):
    return sum(1 for r in scored if r["n_listed"] == 100)


def main():
    write = "--write" in sys.argv
    pin_snapshot()
    rows = {r["id"]: r for r in ec.load_set()}
    cand = json.load(open(os.path.join(HERE, "screen_candidates.json")))
    metas = {}
    logdir = os.environ.get("SCREEN_LOGDIR", os.path.expanduser("~/.hermes/cache/scratch/stepM/runlog"))
    for f in os.listdir(logdir) if os.path.isdir(logdir) else []:
        if f.endswith(".meta.json"):
            m = json.load(open(os.path.join(logdir, f)))
            # keep the max peak RSS across slices of the same tag
            prev = metas.get(m["tag"])
            if prev is None or (m.get("peak_rss_mb") or 0) > (prev.get("peak_rss_mb") or 0):
                metas[m["tag"]] = m
    summary = {"windows": "12000 chars", "schema": "EVAL-schema-150.json (summary<=600, options<=100 x 48, subcommands<=80 x 48)",
               "engine": "llama-cpp-2 0.1.161 + llguidance 1.11.0, P2 preamble, greedy, n_predict 3500, ctx 8192",
               "subsets": {"50": "man-00..16, help-00..16, sub-00..15 (2-R26 matched-50)",
                           "100": "man-00..33, help-00..32, sub-00..32"},
               "models": {}}
    for c in cand["candidates"]:
        tag = c["tag"]
        p = SURF + f"SCREEN-{tag}.jsonl"
        if not os.path.exists(p):
            continue
        recs = {}
        for l in open(p):
            r = json.loads(l)
            recs[r["id"]] = r
        entry = {"repo": c["repo"], "params": c["params"], "licence": c["licence"], "template": c.get("tmpl"),
                 "meta": metas.get(tag, {})}
        for name, ids in (("50", IDS50), ("100", IDS100), ("12", IDS12), ("6", IDS6)):
            sub = [rows[i] for i in ids if i in rows and i in recs]
            if len(sub) < len(ids):
                continue
            agg, aggg, dropped, sc = run_rows(sub, recs)
            agg["gate_dropped_names"] = dropped
            agg["fill_at_100_docs"] = fill_count(sc)
            agg["gate"] = aggg
            entry[name] = agg
        summary["models"][tag] = entry

    if write:
        json.dump(summary, open(SURF + "SCREEN-summary.json", "w"), indent=1)

    def row(m, e):
        a = e.get(m)
        if not a:
            return
        g = a["gate"]
        mt = e.get("meta", {})
        print(f"{e['_tag']:18s} {m:>3s} n={a['docs']:3d} valid={a['valid_pct']:5.1f} trunc={a['truncated_pct']:4.1f} "
              f"rec={a['recall_all_pct']:5.1f}/{a['recall_long_pct']:5.1f} dash={a['dash_retention_pct']:5.1f} "
              f"inv={a['invented_pct']:5.1f} invT={a['invented_token_pct']:4.1f} | gate rec={g['recall_all_pct']:5.1f}/{g['recall_long_pct']:5.1f} "
              f"inv={g['invented_pct']:4.1f} ok={a['failure_classes']['ok']:3d} "
              f"lat_med={a['latency_median_s']:6.2f} gen_med={a['gen_tokens_median']:4d} tok/s={a['gen_tps_median']:5.1f} "
              f"rss={mt.get('peak_rss_mb')} listed/uniq={a['listed_vs_unique']}")

    print(f"{'model':18s} {'set':>3s}")
    for tag, e in summary["models"].items():
        e["_tag"] = tag
        for k in ("50", "100", "12", "6"):
            row(k, e)
    return summary


if __name__ == "__main__":
    main()
