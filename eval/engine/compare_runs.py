#!/usr/bin/env python3
"""Token/output parity between llguidance and GBNF runs and against the incumbent server rows."""
import json, os

SURF = "/Users/mds/codex-engine/docs/2-research/data/program-surface/"


def load(p):
    return {json.loads(l)["id"]: json.loads(l) for l in open(p)}


llg = load(SURF + "ENGINE-eval-llg.jsonl")
gb = load(SURF + "ENGINE-eval-gbnf.jsonl")
ref = load(SURF + "EVAL150-2B-P2.jsonl")
ids = sorted(set(llg) & set(gb))
same_text = 0
same_valid = 0
same_nout = 0
diffs = []
for i in ids:
    if llg[i]["text_out"] == gb[i]["text_out"]:
        same_text += 1
    else:
        diffs.append({"id": i, "llg_n": llg[i]["tokens_predicted"], "gbnf_n": gb[i]["tokens_predicted"]})
    if llg[i]["valid_json"] == gb[i]["valid_json"]:
        same_valid += 1
    if llg[i]["tokens_predicted"] == gb[i]["tokens_predicted"]:
        same_nout += 1
ref_same = sum(1 for i in ids if i in ref and llg[i]["text_out"] == ref[i]["text_out"])
ref_llg_diff = [{"id": i, "llg_n": llg[i]["tokens_predicted"], "ref_n": ref[i]["tokens_predicted"]}
                for i in ids if i in ref and llg[i]["text_out"] != ref[i]["text_out"]]
out = {
    "ids": len(ids),
    "llg_vs_gbnf_identical_text": same_text,
    "llg_vs_gbnf_same_token_count": same_nout,
    "llg_vs_gbnf_same_validity": same_valid,
    "llg_vs_gbnf_text_diffs": diffs,
    "llg_vs_incumbent_server_identical_text": ref_same,
    "llg_vs_incumbent_server_text_diffs": ref_llg_diff[:20],
    "llg_vs_incumbent_server_text_diff_count": len(ref_llg_diff),
    "gbnf_vs_incumbent_server_identical_text": sum(1 for i in ids if i in ref and gb[i]["text_out"] == ref[i]["text_out"]),
}
json.dump(out, open(SURF + "ENGINE-eval-parity.json", "w"), indent=1)
print(json.dumps({k: v for k, v in out.items() if not isinstance(v, list)}, indent=1))
print("diffs llg/gbnf:", len(diffs), diffs[:5])
