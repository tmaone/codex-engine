#!/usr/bin/env python3
"""probes/lingual/short_span_retry.py — 2-R69: one regeneration on the G-L2-only failures.

The produce is greedy (temperature 0, top_k 1, seed 42): a literal retry returns the same text.
This measures the 2-R44 loop's "one regeneration" on the short-span kinds with a second seed
(43, greedy otherwise) for the records that failed G-L2 only under ling-gate-v1.2, and writes
data/lingual/pilot/r69/<model>/retry.json.  It does not touch records.jsonl.
"""
from __future__ import annotations

import argparse
import json
import os
import sys
import time
import urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(os.path.dirname(HERE))
for _p in (os.path.join(REPO, "lingual"), os.path.join(REPO, "eval"), HERE):
    if _p not in sys.path:
        sys.path.insert(0, _p)
import gate as G          # noqa: E402
import short_span_pilot as S  # noqa: E402
import produce_pilot as PP    # noqa: E402


def llm_seed(prompt: str, n_predict: int, schema: dict, port: int, seed: int, timeout: int = 900,
             temperature: float = 0.0, top_k: int = 1):
    body = {"prompt": prompt, "n_predict": n_predict, "temperature": temperature, "top_k": top_k, "seed": seed,
            "cache_prompt": False, "stop": ["<|im_end|>"], "json_schema": schema}
    req = urllib.request.Request(f"http://127.0.0.1:{port}/completion", data=json.dumps(body).encode(),
                                 headers={"Content-Type": "application/json"})
    t0 = time.perf_counter()
    with urllib.request.urlopen(req, timeout=timeout) as r:
        d = json.load(r)
    tim = d.get("timings") or {}
    return d.get("content", ""), {"wall_s": round(time.perf_counter() - t0, 2),
                                  "n_prompt": d.get("tokens_evaluated"), "n_out": d.get("tokens_predicted"),
                                  "pred_per_s": round(tim.get("predicted_per_second", 0), 1) if tim else None}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--model", default="4b")
    ap.add_argument("--port", type=int, default=8096)
    ap.add_argument("--seed", type=int, default=43)
    ap.add_argument("--temperature", type=float, default=0.0)
    ap.add_argument("--top-k", type=int, default=1)
    ap.add_argument("--tag", default="")
    a = ap.parse_args()
    floors = G.load_floors()
    items = {x["item_id"]: x for x in S.load_sample()}
    rows = [json.loads(l) for l in open(os.path.join(S.R69_ROOT, a.model, "records.jsonl")) if l.strip()]
    idx = G.DuplicateIndex()
    for r in rows:
        idx.add(r["record_id"], r.get("text"))
    prompts = {k: S.load_prompt(k) for k in S.KINDS}
    recs = {}
    for r in rows:
        g = G.gate_record(r, floors=floors, peers=idx, variant=S.GATE_V12)["gate"]
        if g["pass"]:
            continue
        rules = {f.split()[0] for f in g["failures"]}
        if rules != {"G-L2"}:
            continue
        recs[r["pilot"]["item_id"]] = r
    print(f"{a.model}: {len(recs)} G-L2-only failures to regenerate (seed {a.seed})", flush=True)
    out = {"model": a.model, "seed": a.seed, "temperature": a.temperature, "top_k": a.top_k,
           "gate": S.GATE_V12, "n": len(recs), "flipped": 0, "rows": []}
    for i, (iid, r) in enumerate(recs.items(), 1):
        item = items[iid]
        pr = prompts[r["kind"]]
        system, user = S.build_prompt(item, pr)
        chat = PP.build_chat(system, user, PP.MODELS[a.model]["chat"])
        content, tim = llm_seed(chat, PP.N_PREDICT[r["kind"]], PP.schema_for(r["kind"]), a.port, a.seed,
                                temperature=a.temperature, top_k=a.top_k)
        d = PP.parse_json(content)
        r2 = json.loads(json.dumps(r))
        r2["text"] = (d or {}).get("text", "").strip() if d else ""
        r2["fields"] = item["fields"]
        g2 = G.gate_record(r2, floors=floors, peers=idx, variant=S.GATE_V12)["gate"]
        out["flipped"] += int(g2["pass"])
        out["rows"].append({"item_id": iid, "kind": r["kind"], "pass": g2["pass"],
                            "failures": g2["failures"], "text": r2["text"][:300], "timing": tim})
        print(f"{i}/{len(recs)} {r['kind']:<13} {iid[-40:]:<40} pass={int(g2['pass'])} {g2['failures'][:1]}",
              flush=True)
    p = os.path.join(S.R69_ROOT, a.model, f"retry{a.tag}.json")
    json.dump(out, open(p, "w"), indent=1)
    print(json.dumps({k: out[k] for k in ("model", "seed", "n", "flipped")}), "->", p)


if __name__ == "__main__":
    main()
