#!/usr/bin/env python3
"""Score ENGINE-eval-{llg,gbnf}.jsonl with the eval150 score_lib definitions and compare to
the incumbent llama-server 2B-P2 run on the same doc ids."""
import importlib.util, json, os, statistics as st

HERE = "/Users/mds/codex-engine/"
SURF = HERE + "docs/2-research/data/program-surface/"
sp = importlib.util.spec_from_file_location("sl", HERE + "eval/eval150/score_lib.py")
sl = importlib.util.module_from_spec(sp); sp.loader.exec_module(sl)
ec = sl.ec

rows = {json.loads(l)["id"]: json.loads(l) for l in open(SURF + "EVAL-set-150.jsonl")}

# Pinned decoded texts used for generation (the data tree moved since the eval set was built).
_snap = {}
for l in open(SURF + "EVAL150-texts-snapshot.jsonl"):
    r = json.loads(l)
    _snap[r["id"]] = (r["text"], r.get("text_source", ""))
ec._SNAP = _snap


def load(path):
    return [json.loads(l) for l in open(path)]


def score(recs):
    out = []
    for r in recs:
        row = rows[r["id"]]
        r = dict(r)
        try:
            json.loads(r.get("text_out") or "")
            r["valid_json"] = True
        except Exception:
            r["valid_json"] = False
        out.append(sl.score_one(r, row))
    return out


def summarize(recs):
    a = sl.agg(recs)
    keep = ["docs", "valid_pct", "truncated_pct", "recall_all_pct", "recall_long_pct",
            "recall_window_all_pct", "invented_pct", "invented_names", "dash_retention_pct",
            "listed_vs_unique", "gen_tokens_median", "prompt_tps_median", "gen_tps_median",
            "latency_median_s", "failure_classes"]
    s = {k: a.get(k) for k in keep}
    gen = [r["tokens_predicted"] for r in recs if r.get("tokens_predicted")]
    lat = [r["latency_s"] for r in recs if r.get("latency_s") is not None]
    samp = [r.get("timings", {}).get("sample_mean_ms") for r in recs if r.get("timings", {}).get("sample_mean_ms") is not None]
    smed = [r.get("timings", {}).get("sample_median_ms") for r in recs if r.get("timings", {}).get("sample_median_ms") is not None]
    s["gen_tokens_total"] = sum(gen)
    s["latency_mean_s"] = round(st.mean(lat), 2) if lat else None
    s["token_weighted_gen_tps"] = round(sum(gen) / (sum(lat) or 1), 1)
    s["sample_mean_ms_median"] = round(st.median(samp), 2) if samp else None
    s["sample_median_ms_median"] = round(st.median(smed), 2) if smed else None
    return s


def main():
    mode = os.environ.get("ENGINE_STAGE", "final")
    llg_path = SURF + "ENGINE-eval-llg.jsonl"
    gbnf_path = SURF + "ENGINE-eval-gbnf.jsonl"
    res = {"stage": mode}
    if os.path.exists(llg_path):
        llg = load(llg_path)
        sl_ = score(llg)
        res["llguidance"] = {"n": len(llg), "summary": summarize(sl_),
                             "by_kind": {k: summarize([r for r in sl_ if r["kind"] == k]) for k in ["man", "help", "sub"]}}
    if os.path.exists(gbnf_path) and os.path.getsize(gbnf_path) > 0:
        gb = load(gbnf_path)
        sg = score(gb)
        res["gbnf"] = {"n": len(gb), "summary": summarize(sg),
                       "by_kind": {k: summarize([r for r in sg if r["kind"] == k]) for k in ["man", "help", "sub"]}}
    # incumbent server reference rows on the same ids
    ref_path = SURF + "EVAL150-2B-P2.jsonl"
    if os.path.exists(ref_path):
        ids = set()
        for k in ["llguidance", "gbnf"]:
            pass
        llg_ids = {r["id"] for r in load(llg_path)} if os.path.exists(llg_path) else set()
        gb_ids = {r["id"] for r in load(gbnf_path)} if os.path.exists(gbnf_path) and os.path.getsize(gbnf_path) > 0 else set()
        ids = llg_ids | gb_ids
        ref = [r for r in load(ref_path) if r["id"] in ids]
        if ref:
            res["incumbent_server_2B_P2_same_ids"] = {"n": len(ref), "summary": summarize(score(ref))}
    json.dump(res, open(SURF + "ENGINE-eval-summary.json", "w"), indent=1)
    for k, v in res.items():
        if isinstance(v, dict) and "summary" in v:
            print(k, json.dumps(v["summary"]))


if __name__ == "__main__":
    main()
