#!/usr/bin/env python3
"""Extra analyses for the reports: dchunk scored against the union of chunks, chunk ceiling,
subset comparisons, loop-mode examples. Prints JSON-ready lines."""
import importlib.util, json, os, statistics as st, sys
HERE = os.path.dirname(os.path.abspath(__file__))
sp = importlib.util.spec_from_file_location("sl", os.path.join(HERE, "score_lib.py"))
sl = importlib.util.module_from_spec(sp); sp.loader.exec_module(sl)
ec = sl.ec
ROWS = {r["id"]: r for r in ec.load_set()}

# --- dchunk: verify names against the concatenated chunks the run actually saw
recs = [json.loads(l) for l in open(ec.SURF + "EVAL150-2B-dchunk.jsonl")]
tot = dict(cand=0, cand_long=0, cand_win=0, hits=0, hits_long=0, names=0, invented=0)
for r in recs:
    row = ROWS[r["id"]]
    full, _ = ec.doc_text(row)
    seen = full[:6000 * 6]
    cand = ec.candidates(full)
    clong = [c for c in cand if c.startswith("--")]
    win = set(ec.candidates(full[:12000]))
    d = json.loads(r["text_out"])
    names = [o["name"] for o in d["options"]]
    toks = list(dict.fromkeys(t for n in names for t in sl.tokens_of(n)))
    tok = {sl.norm(t) for t in toks}
    tot["cand"] += len(cand); tot["cand_long"] += len(clong); tot["cand_win"] += len(win)
    tot["hits"] += len(tok & {sl.norm(c) for c in cand})
    tot["hits_long"] += len(tok & {sl.norm(c) for c in clong})
    tot["names"] += len(names)
    tot["invented"] += sum(1 for n in names if not all(t in seen for t in sl.tokens_of(n)))
print("dchunk vs full doc:", json.dumps({k: tot[k] for k in tot}),
      "recall_all=%.1f long=%.1f invented=%.1f%% window_ceiling=%.1f%%" % (
          100 * tot["hits"] / tot["cand"], 100 * tot["hits_long"] / tot["cand_long"],
          100 * tot["invented"] / tot["names"], 100 * tot["cand_win"] / tot["cand"]))

# --- baseline P2 on the same 9 docs: window ceiling and recall of the visible candidates
ids = {r["id"] for r in recs}
p2 = [json.loads(l) for l in open(ec.SURF + "EVAL150-scored-2B-P2.jsonl") if json.loads(l)["id"] in ids]
a = sl.agg(p2)
print("P2 on those 9 docs:", {k: a[k] for k in ("valid_pct", "recall_all_pct", "recall_long_pct",
                                                "recall_window_all_pct", "invented_pct", "latency_median_s")})
print("ceiling on those 9: %.1f%%" % (100 * a["cand_window_total"] / a["cand_total"]))

# --- 2B P2 recall against the 12k-window-visible candidates (all 150)
p2 = [json.loads(l) for l in open(ec.SURF + "EVAL150-scored-2B-P2.jsonl")]
a = sl.agg(p2)
print("P2 window-visible recall %.1f%% (pooled all %.1f%%), ceiling %.1f%%" % (
    a["recall_window_all_pct"], a["recall_all_pct"], 100 * a["cand_window_total"] / a["cand_total"]))

# --- 20-doc experiment subset composition
ids20 = set(json.load(open(HERE + "/exp20.json"))["ids"])
print("exp20:", len(ids20), "cand", sum(len(sl.doc_ctx(ROWS[i])[1]) for i in ids20),
      "chars", sum(ROWS[i]["text_chars"] for i in ids20))

# --- duplicate fill / loop examples across the 4 levels
for lv in ("P0", "P1", "P2", "P3"):
    rs = [json.loads(l) for l in open(ec.SURF + f"EVAL150-scored-2B-{lv}.jsonl")]
    d = [r for r in rs if r["n_names"] and r["n_listed"] / max(1, r["n_names"]) > 1.3]
    print(lv, "dup-fill docs", len(d), [ (r["id"], r["n_listed"], r["n_names"]) for r in d][:5],
          "max listed", max(r["n_listed"] for r in rs))
