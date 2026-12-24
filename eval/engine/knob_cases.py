#!/usr/bin/env python3
"""Build the Step K turn-benchmark case file (2-R37) from the F2 runtime requests.

One real prompt from `data/runtime/req_grammar_n0.jsonl` (the case whose prompt token count is
closest to the 2-R35 median of 1,959) is split at "Request: " into a shared card prefix and a
user suffix; the suffixes of 5 other real cases (their "Request: ..." tail, intent + prompt
footer) are attached to that same prefix. Schema = the source case's per-turn grammar schema.

Output: data/knobs/turn-cases.jsonl  (git-ignored)
"""
import json, os, sys

ROOT = "/Users/mds/codex-engine"
OUT = ROOT + "/data/knobs/turn-cases.jsonl"
SRC = ROOT + "/data/runtime/req_grammar_n0.jsonl"
COUNTS = ROOT + "/data/runtime/tok_counts.jsonl"


def main():
    reqs = [json.loads(l) for l in open(SRC)]
    # prompt token counts: from tok_counts.jsonl if present, else char/3.4 estimate
    counts = {}
    if os.path.exists(COUNTS):
        for l in open(COUNTS):
            r = json.loads(l)
            counts[r["id"]] = r
    # pick the case closest to 1959 tokens (2-R35 median). The card text tokenises at ~4.0
    # chars/token (measured: 6,505 prefix chars = 1,634 tokens on this model), so estimate by
    # chars/3.98; the binary re-tokenises and reports the exact count.
    best, best_d = None, 1e9
    for r in reqs:
        n = len(r["prompt"]) / 3.98
        d = abs(n - 1959)
        if d < best_d:
            best, best_d = r, d
    print("source", best["id"], "est prompt tokens", round(len(best["prompt"]) / 3.98))

    marker = "Request: "
    i = best["prompt"].rfind(marker)
    assert i > 0, "no Request: marker in source prompt"
    prefix = best["prompt"][:i]
    schema = best["schema"]

    cases = [{"id": best["id"] + ":turn0", "prefix": prefix, "suffix": best["prompt"][i:], "schema": schema, "n_predict": 40}]
    # 5 other real intents (their Request: tail) on the same card prefix
    used = {best["id"]}
    k = 0
    for r in reqs:
        if r["id"] in used:
            continue
        j = r["prompt"].rfind(marker)
        if j <= 0:
            continue
        tail = r["prompt"][j:]
        # keep the suffix short: the Request line + footer, drop long history blocks
        if "Request: " in tail[9:]:
            continue
        if any(tail == c["suffix"] for c in cases):
            continue
        cases.append({"id": r["id"] + ":suffix", "prefix": prefix, "suffix": tail, "schema": schema, "n_predict": 40})
        used.add(r["id"])
        k += 1
        if k >= 5:
            break
    os.makedirs(os.path.dirname(OUT), exist_ok=True)
    with open(OUT, "w") as f:
        for c in cases:
            f.write(json.dumps(c) + "\n")
    print("wrote", len(cases), "cases to", OUT, "prefix chars", len(prefix))


if __name__ == "__main__":
    main()
