#!/usr/bin/env python3
"""Score the Step K (2-R37) quality runs with the eval150 score_lib definitions and write
docs/2-research/data/program-surface/KNOB-quality.json.

Inputs: data/knobs/raw/q-*.jsonl (20-doc EVAL-set-150 slice, llguidance grammar, P2 preamble).
Output per run: docs / valid / recall_all / recall_long / invented / dash_retention / gen tokens /
prompt_tps / gen_tps / latency medians, plus doc-level equality of text_out against q-base.
"""
import importlib.util, json, os, statistics as st

HERE = "/Users/mds/codex-engine"
SURF = HERE + "/docs/2-research/data/program-surface/"
RAW = HERE + "/data/knobs/raw/"
sp = importlib.util.spec_from_file_location("sl", HERE + "/eval/eval150/score_lib.py")
sl = importlib.util.module_from_spec(sp); sp.loader.exec_module(sl)
ec = sl.ec
rows = {json.loads(l)["id"]: json.loads(l) for l in open(SURF + "EVAL-set-150.jsonl")}
_snap = {}
for l in open(SURF + "EVAL150-texts-snapshot.jsonl"):
    r = json.loads(l)
    _snap[r["id"]] = (r["text"], r.get("text_source", ""))
ec._SNAP = _snap


def load(p):
    return [json.loads(l) for l in open(p) if l.strip()]


def summarize(recs):
    out = []
    for r in recs:
        row = rows[r["id"]]
        rr = dict(r)
        try:
            json.loads(rr.get("text_out") or "")
            rr["valid_json"] = True
        except Exception:
            rr["valid_json"] = False
        out.append(sl.score_one(rr, row))
    a = sl.agg(out)
    keep = ["docs", "valid_pct", "truncated_pct", "recall_all_pct", "recall_long_pct",
            "recall_window_all_pct", "invented_pct", "invented_names", "dash_retention_pct",
            "listed_vs_unique", "gen_tokens_median", "latency_median_s"]
    s = {k: a.get(k) for k in keep}
    s["valid_count"] = sum(1 for r in out if r.get("valid_json"))
    return s, out


def main():
    files = sorted(f for f in os.listdir(RAW) if f.startswith("q-") and f.endswith(".jsonl"))
    base_texts = {}
    res = {"set": "EVAL-set-150 20-doc slice (man-00..09, help-00..05, sub-00..03)",
           "engine": "llama-cpp-2 0.1.161 + llguidance 1.11.0, llg mode, P2, greedy",
           "note": "quality only; per-doc timings in the eval records are not used (Metal async boundary) - latency is in KNOB-turnbench.json",
           "runs": {}}
    if "q-base.jsonl" in files:
        base_texts = {r["id"]: r.get("text_out", "") for r in load(RAW + "q-base.jsonl")}
    for f in files:
        name = f[:-6]
        recs = load(RAW + f)
        s, out = summarize(recs)
        if name == "q-base":
            s["same_text_docs"] = s["docs"]
        elif base_texts:
            same = sum(1 for r in recs if base_texts.get(r["id"]) == r.get("text_out", ""))
            s["same_text_docs"] = same
            # per-doc token multiset Jaccard is in score_lib; report recall delta on differing docs
            s["diff_docs"] = [r["id"] for r in recs if base_texts.get(r["id"]) != r.get("text_out", "")]
        res["runs"][name] = s
        print(f"{name:22s} docs={s['docs']} valid={s['valid_pct']} recall_all={s['recall_all_pct']} "
              f"recall_long={s['recall_long_pct']} invented={s['invented_pct']} same_text={s.get('same_text_docs')}")
    outp = SURF + "KNOB-quality.json"
    json.dump(res, open(outp, "w"), indent=1)
    print("wrote", outp)


if __name__ == "__main__":
    main()
