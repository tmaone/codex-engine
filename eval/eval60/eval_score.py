#!/usr/bin/env python3
"""Score EVAL-<model>.jsonl against the regex candidates of the same decoded text.

Two recall bases: 'strict' (whole returned name, dashes stripped) per the agreed metric,
and 'token' (option tokens extracted from each name with the same OPT_RE, so a combined
name like '-a, --all' counts for both). Verification (invented) is token-wise too.
"""
import json, os, statistics as st, sys, importlib.util
HERE = os.path.dirname(os.path.abspath(__file__))
_sp = importlib.util.spec_from_file_location("ec", os.path.join(HERE, "eval_common.py"))
ec = importlib.util.module_from_spec(_sp); _sp.loader.exec_module(ec)
DASH = "-−–—"

def norm(s):
    s = (s or "").strip()
    while s and s[0] in DASH:
        s = s[1:]
    return s.strip().lower()

def tokens_of(name):
    ts = ec.OPT_RE.findall(name)
    return ts if ts else ([name.strip()] if name.strip() else [])

def score_model(model, path):
    rows = {r["id"]: r for r in ec.load_set()}
    out = []
    for r in (json.loads(l) for l in open(path)):
        row = rows[r["id"]]
        full, _ = ec.doc_text(row)
        win = full[:ec.WINDOW]
        cand = ec.candidates(full)
        clong = [c for c in cand if c.startswith("--")]
        cn, cln = {norm(c) for c in cand}, {norm(c) for c in clong}
        try:
            d = json.loads(r["text_out"]) if r.get("valid_json") else None
        except Exception:
            d = None
        raw_names = [o.get("name", "") for o in (d or {}).get("options", []) if isinstance(o, dict)]
        names = list(dict.fromkeys(n for n in raw_names if isinstance(n, str) and n.strip()))
        subs = list(dict.fromkeys(s for s in (d or {}).get("subcommands", []) if isinstance(s, str) and s.strip()))
        strict = {norm(n) for n in names if norm(n)}
        toks = list(dict.fromkeys(t for n in names for t in tokens_of(n)))
        tok = {norm(t) for t in toks if norm(t)}
        verified = [n for n in names if any(t in win for t in tokens_of(n))]
        invented = [n for n in names if n not in verified]
        inv_toks = [t for t in toks if t not in win]
        labeled = [(n, t) for n in names for t in tokens_of(n)]      # name -> option token
        nodash = [n for n, t in labeled if t[0] not in DASH and norm(t) in cn]
        labeled_dash = [(n, t) for n, t in labeled if norm(t) in cn]
        extra = [t for t in toks if norm(t) not in cn and t in win]
        out.append({
            "id": r["id"], "kind": r["kind"], "model": model, "valid_json": bool(r.get("valid_json")),
            "truncated": r.get("finish_reason") == "length", "text_source": r.get("text_source"),
            "latency_s": r.get("latency_s"), "n_cand": len(cand), "n_cand_long": len(clong),
            "n_names": len(names), "n_listed": len(raw_names), "n_tok": len(toks),
            "n_subs": len(subs), "subs_verified": sum(1 for s in subs if s in win),
            "hit_strict": len(strict & cn), "hit_long_strict": len(strict & cln),
            "hits": len(tok & cn), "hits_long": len(tok & cln),
            "labeled_hits": len(labeled_dash), "nodash_hits": len(nodash),
            "verified": len(verified), "invented": len(invented), "invented_tokens": len(inv_toks),
            "extra_verified": len(extra),
            "invented_examples": invented[:4], "inv_tok_examples": inv_toks[:4], "extra_examples": extra[:4],
            "missing_examples": [c for c in cand if norm(c) not in tok][:4],
            "nodash_examples": [t for n, t in labeled if t[0] not in DASH][:4],
            "n_options_regex_stored": row["n_options_regex"],
            "summary_chars": len((d or {}).get("summary", "") or ""),
        })
    return out

def agg(rs):
    n = len(rs)
    if not n: return {}
    s = lambda k: sum(r[k] for r in rs)
    cand, candl = s("n_cand"), s("n_cand_long")
    nt = s("n_tok"); names = s("n_names")
    lat = [r["latency_s"] for r in rs if r["latency_s"] is not None]
    return {
        "docs": n,
        "valid_pct": round(100 * s("valid_json") / n, 1),
        "truncated_pct": round(100 * s("truncated") / n, 1),
        "recall_all_pct": round(100 * s("hits") / cand, 1) if cand else None,
        "recall_all_macro_pct": round(100 * st.mean([r["hits"] / r["n_cand"] if r["n_cand"] else 1 for r in rs]), 1),
        "recall_long_pct": round(100 * s("hits_long") / candl, 1) if candl else None,
        "recall_long_macro_pct": round(100 * st.mean([(r["hits_long"] / r["n_cand_long"]) if r["n_cand_long"] else 1 for r in rs]), 1),
        "recall_strict_all_pct": round(100 * s("hit_strict") / cand, 1) if cand else None,
        "recall_strict_long_pct": round(100 * s("hit_long_strict") / candl, 1) if candl else None,
        "cand_total": cand, "cand_long_total": candl, "names_total": names, "tokens_total": nt,
        "names_verified_pct": round(100 * (names - s("invented")) / names, 1) if names else None,
        "invented_names": s("invented"), "invented_pct": round(100 * s("invented") / names, 1) if names else None,
        "invented_tokens": s("invented_tokens"),
        "invented_token_pct": round(100 * s("invented_tokens") / nt, 1) if nt else None,
        "dash_retention_pct": round(100 * (nt - s("nodash_hits")) / nt, 1) if nt else None,
        "dash_dropped_hits": s("nodash_hits"),
        "extra_over_regex": s("extra_verified"),
        "listed_vs_unique": round(s("n_listed") / names, 2) if names else None,
        "subs_total": s("n_subs"), "subs_verified": s("subs_verified"),
        "latency_median_s": round(st.median(lat), 2) if lat else None,
        "latency_mean_s": round(st.mean(lat), 2) if lat else None,
        "summary_valid_median_chars": int(st.median([r["summary_chars"] for r in rs if r["valid_json"]])) if any(r["valid_json"] for r in rs) else 0,
    }

def main():
    models = sys.argv[1:] or ["0.8B"]
    summary = {"models": {}, "set": "docs/2-research/data/program-surface/EVAL-set.jsonl"}
    for m in models:
        p = ec.SURF + f"EVAL-{m}.jsonl"
        if not os.path.exists(p):
            print("missing", p); continue
        recs = score_model(m, p)
        kinds = {k: agg([r for r in recs if r["kind"] == k]) for k in ["man", "help", "sub"]}
        p4 = ec.SURF + "EVAL-4B.jsonl"
        ids4 = set()
        if os.path.exists(p4):
            ids4 = {json.loads(l)["id"] for l in open(p4)}
        sub = [r for r in recs if r["id"] in ids4]
        summary["models"][m] = {"all": agg(recs), "by_kind": kinds, "docs": recs,
                                "matched30": agg(sub) if sub else {},
                                "matched30_by_kind": {k: agg([r for r in sub if r["kind"] == k]) for k in ["man", "help", "sub"]}}
        print(m, "matched30", json.dumps(summary["models"][m]["matched30"]))
        print(m, json.dumps(summary["models"][m]["all"]))
        for k, v in kinds.items():
            print("  ", k, json.dumps(v))
    json.dump(summary, open(ec.SURF + "EVAL-summary.json", "w"), indent=1)

if __name__ == "__main__":
    main()
