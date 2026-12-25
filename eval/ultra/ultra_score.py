#!/usr/bin/env python3
"""2-R42 scorer: ULTRA-<tag>.jsonl -> the 2-R26 metric table, pre- and post-gate.

Same definitions as eval/eval150/score_screen.py: score_lib.py unchanged; the post-gate
column applies the 2-R26 §5(a2) closed-world gate (drop an option name unless one of its
option tokens is a substring of the 12k window the model saw) to the parsed output and
re-scores it. Subset: the 2-R26 matched-50 (man-00..16, help-00..16, sub-00..15) when the
run covers it, plus whatever ids the run holds.

usage: ultra_score.py [--tag TAG] [--write]
"""
import copy, importlib.util, json, os, sys

HERE = os.path.dirname(os.path.abspath(__file__))
E150 = os.path.join(os.path.dirname(HERE), "eval150")
SURF = os.path.dirname(os.path.dirname(HERE)) + "/docs/2-research/data/program-surface/"


def load(name, path):
    sp = importlib.util.spec_from_file_location(name, path)
    m = importlib.util.module_from_spec(sp)
    sp.loader.exec_module(m)
    return m


ec = load("ec", os.path.join(E150, "e150_common.py"))
sl = load("sl", os.path.join(E150, "score_lib.py"))

IDS50 = [f"man-{i:02d}" for i in range(17)] + [f"help-{i:02d}" for i in range(17)] + [f"sub-{i:02d}" for i in range(16)]
IDS25 = [f"man-{i:02d}" for i in range(9)] + [f"help-{i:02d}" for i in range(8)] + [f"sub-{i:02d}" for i in range(8)]


def pin_snapshot():
    snap = {}
    for l in open(SURF + "EVAL150-texts-snapshot.jsonl"):
        r = json.loads(l)
        snap[r["id"]] = (r["text"], r["text_source"])
    ec._SNAP = snap
    sl.ec._SNAP = snap
    sl.CACHE.clear()


def gate(rec, row):
    win, _, _ = sl.doc_ctx(row)
    try:
        d = json.loads(rec["text_out"]) if rec.get("valid_json") else None
    except Exception:
        d = None
    if not isinstance(d, dict):
        return rec
    opts, dropped = [], 0
    for o in d.get("options", []) or []:
        if not isinstance(o, dict):
            continue
        n = o.get("name", "")
        if any(t in win for t in sl.tokens_of(n)):
            opts.append(o)
        else:
            dropped += 1
    out = copy.deepcopy(rec)
    d["options"] = opts
    out["text_out"] = json.dumps(d, ensure_ascii=False)
    out["gate_dropped"] = dropped
    return out


def run_rows(rows, recs):
    scored, scored_gate, dropped = [], [], 0
    for r in rows:
        rec = recs.get(r["id"])
        if rec is None:
            continue
        a = sl.score_one(rec, r)
        g = gate(rec, r)
        b = sl.score_one(g, r)
        dropped += g.get("gate_dropped", 0)
        scored.append(a)
        scored_gate.append(b)
    return sl.agg(scored), sl.agg(scored_gate), dropped, scored


def main():
    tag = "Qwen4-35B-A3B-IQ2_S"
    write = "--write" in sys.argv
    if "--tag" in sys.argv:
        tag = sys.argv[sys.argv.index("--tag") + 1]
    pin_snapshot()
    rows = {r["id"]: r for r in ec.load_set()}
    p = SURF + f"ULTRA-{tag}.jsonl"
    recs = {}
    for l in open(p):
        r = json.loads(l)
        recs[r["id"]] = r
    entry = {"tag": tag, "model": recs[next(iter(recs))].get("model"), "n_records": len(recs)}
    for name, ids in (("50", IDS50), ("25", IDS25)):
        sub = [rows[i] for i in ids if i in rows and i in recs]
        if not sub:
            continue
        agg, aggg, dropped, sc = run_rows(sub, recs)
        agg["gate_dropped_names"] = dropped
        agg["fill_at_100_docs"] = sum(1 for r in sc if r["n_listed"] == 100)
        agg["gate"] = aggg
        agg["ids"] = [r["id"] for r in sub]
        entry[name] = agg
    # all records present, by kind
    sub = [rows[i] for i in recs if i in rows]
    agg, aggg, dropped, sc = run_rows(sub, recs)
    agg["gate_dropped_names"] = dropped
    agg["gate"] = aggg
    entry["all"] = agg
    kinds = {}
    for k in ("man", "help", "sub"):
        rs = [r for r in sub if r["kind"] == k]
        if rs:
            a, g, d, _ = run_rows(rs, recs)
            a["gate"] = g
            a["gate_dropped_names"] = d
            kinds[k] = a
    entry["by_kind"] = kinds
    if write:
        json.dump(entry, open(SURF + f"ULTRA-summary.json", "w"), indent=1)
    for name in ("50", "25", "all"):
        a = entry.get(name)
        if not a:
            continue
        g = a["gate"]
        print(f"{tag:22s} {name:>3s} n={a['docs']:3d} valid={a['valid_pct']:5.1f} trunc={a['truncated_pct']:4.1f} "
              f"rec={a['recall_all_pct']:5.1f}/{a['recall_long_pct']:5.1f} dash={a['dash_retention_pct']:5.1f} "
              f"inv={a['invented_pct']:5.1f} invT={a['invented_token_pct']:4.1f} | gate rec={g['recall_all_pct']:5.1f}/{g['recall_long_pct']:5.1f} "
              f"inv={g['invented_pct']:4.1f} ok={a['failure_classes']['ok']:3d} "
              f"lat_med={a['latency_median_s']:7.2f} gen_med={a['gen_tokens_median']} tok/s={a['gen_tps_median']} "
              f"prompt_tps={a['prompt_tps_median']} listed/uniq={a['listed_vs_unique']} dropped={a['gate_dropped_names']}")
    print(json.dumps({k: entry[k]["failure_classes"] for k in entry if isinstance(entry.get(k), dict) and "failure_classes" in entry[k]}, indent=0)[:1500])


if __name__ == "__main__":
    main()
