"""Scoring + failure taxonomy for the 150-doc eval (same definitions as 2-R25 §2.3)."""
import importlib.util, json, os, statistics as st
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sp = importlib.util.spec_from_file_location("ec", os.path.join(HERE, "e150_common.py"))
ec = importlib.util.module_from_spec(sp); sp.loader.exec_module(ec)
DASH = "-−–—"
CACHE = {}


def norm(s):
    s = (s or "").strip()
    while s and s[0] in DASH:
        s = s[1:]
    return s.strip().lower()


def tokens_of(name):
    ts = ec.OPT_RE.findall(name)
    return ts if ts else ([name.strip()] if name.strip() else [])


def doc_ctx(row):
    if row["id"] not in CACHE:
        full, _ = ec.doc_text(row)
        win = full[:ec.WINDOW]
        cand = ec.candidates(full)
        CACHE[row["id"]] = (win, cand, {norm(c) for c in cand})
    return CACHE[row["id"]]


def score_one(rec, row):
    win, cand, cn = doc_ctx(row)
    cw = set(ec.candidates(win))
    clong = [c for c in cand if c.startswith("--")]
    cln = {norm(c) for c in clong}
    try:
        d = json.loads(rec["text_out"]) if rec.get("valid_json") else None
    except Exception:
        d = None
    raw_names = [o.get("name", "") for o in (d or {}).get("options", []) if isinstance(o, dict)]
    names = list(dict.fromkeys(n for n in raw_names if isinstance(n, str) and n.strip()))
    subs = list(dict.fromkeys(s for s in (d or {}).get("subcommands", []) if isinstance(s, str) and s.strip()))
    while len(names) > 120:                       # guard against runaway lists
        names = names[:120]
    strict = {norm(n) for n in names if norm(n)}
    toks = list(dict.fromkeys(t for n in names for t in tokens_of(n)))
    tok = {norm(t) for t in toks if norm(t)}
    verified = [n for n in names if any(t in win for t in tokens_of(n))]
    invented = [n for n in names if n not in verified]
    inv_toks = [t for t in toks if t not in win]
    labeled = [(n, t) for n in names for t in tokens_of(n)]
    nodash = [t for n, t in labeled if t[0] not in DASH and norm(t) in cn]
    extra = [t for t in toks if norm(t) not in cn and t in win]
    # loop / duplication signals
    rep_prefix = sum(1 for n in names if len(set(tokens_of(n))) <= max(1, len(tokens_of(n)) // 3)
                     and len(tokens_of(n)) >= 3)
    longest = max([len(n) for n in names], default=0)
    return {
        "id": rec["id"], "kind": rec["kind"], "family": row["family"], "model": rec["model"],
        "level": rec.get("level"), "valid_json": bool(rec.get("valid_json")),
        "truncated": rec.get("finish_reason") == "length",
        "finish_reason": rec.get("finish_reason"), "latency_s": rec.get("latency_s"),
        "tokens_predicted": rec.get("tokens_predicted"), "tokens_evaluated": rec.get("tokens_evaluated"),
        "window_chars": rec.get("window_chars"), "window_truncated": rec.get("window_truncated"),
        "text_source": rec.get("text_source"),
        "timings": rec.get("timings") or {},
        "n_cand": len(cand), "n_cand_long": len(clong), "n_cand_win": len(cw),
        "n_names": len(names), "n_listed": len(raw_names), "n_tok": len(toks), "n_subs": len(subs),
        "subs_verified": sum(1 for s in subs if s in win),
        "hit_strict": len(strict & cn), "hit_long_strict": len(strict & cln),
        "hits": len(tok & cn), "hits_long": len(tok & cln),
        "hits_win": len(tok & {norm(c) for c in cw}),
        "labeled_hits": len(labeled and [(n, t) for n, t in labeled if norm(t) in cn]),
        "nodash_hits": len(nodash), "verified": len(verified), "invented": len(invented),
        "invented_tokens": len(inv_toks), "extra_verified": len(extra),
        "invented_examples": invented[:3], "missing_examples": [c for c in cand if norm(c) not in tok][:3],
        "summary_chars": len((d or {}).get("summary", "") or ""),
        "rep_names": rep_prefix, "longest_name": longest,
        "empty_options_on_doc": bool(d is not None and not names and len(cand) > 0),
    }


def agg(rs):
    n = len(rs)
    if not n:
        return {}
    s = lambda k: sum(r[k] or 0 for r in rs)
    cand, candl, cwin = s("n_cand"), s("n_cand_long"), s("n_cand_win")
    nt, names = s("n_tok"), s("n_names")
    lat = [r["latency_s"] for r in rs if r["latency_s"] is not None]
    gen = [r["tokens_predicted"] for r in rs if r["tokens_predicted"]]
    pps = [r["timings"].get("prompt_per_second") for r in rs if r["timings"].get("prompt_per_second")]
    gps = [r["timings"].get("predicted_per_second") for r in rs if r["timings"].get("predicted_per_second")]
    return {
        "docs": n,
        "valid_pct": round(100 * s("valid_json") / n, 1),
        "truncated_pct": round(100 * s("truncated") / n, 1),
        "recall_all_pct": round(100 * s("hits") / cand, 1) if cand else None,
        "recall_long_pct": round(100 * s("hits_long") / candl, 1) if candl else None,
        "recall_strict_all_pct": round(100 * s("hit_strict") / cand, 1) if cand else None,
        "recall_strict_long_pct": round(100 * s("hit_long_strict") / candl, 1) if candl else None,
        "recall_window_all_pct": round(100 * s("hits_win") / cwin, 1) if cwin else None,
        "recall_all_macro_pct": round(100 * st.mean([r["hits"] / r["n_cand"] if r["n_cand"] else 1 for r in rs]), 1),
        "recall_long_macro_pct": round(100 * st.mean([(r["hits_long"] / r["n_cand_long"]) if r["n_cand_long"] else 1 for r in rs]), 1),
        "cand_total": cand, "cand_long_total": candl, "cand_window_total": cwin,
        "names_total": names, "tokens_total": nt,
        "invented_names": s("invented"),
        "invented_pct": round(100 * s("invented") / names, 1) if names else None,
        "invented_tokens": s("invented_tokens"),
        "invented_token_pct": round(100 * s("invented_tokens") / nt, 1) if nt else None,
        "invented_docs_pct": round(100 * sum(1 for r in rs if r["invented"] > 0) / n, 1),
        "dash_retention_pct": round(100 * (nt - s("nodash_hits")) / nt, 1) if nt else None,
        "extra_over_regex": s("extra_verified"),
        "listed_vs_unique": round(s("n_listed") / names, 2) if names else None,
        "subs_total": s("n_subs"), "subs_verified": s("subs_verified"),
        "latency_median_s": round(st.median(lat), 2) if lat else None,
        "latency_mean_s": round(st.mean(lat), 2) if lat else None,
        "gen_tokens_median": int(st.median(gen)) if gen else None,
        "gen_tokens_total": sum(gen) if gen else 0,
        "prompt_tps_median": round(st.median(pps), 1) if pps else None,
        "gen_tps_median": round(st.median(gps), 1) if gps else None,
        "summary_valid_median_chars": int(st.median([r["summary_chars"] for r in rs if r["valid_json"]])) if any(r["valid_json"] for r in rs) else 0,
        "empty_options_docs": sum(1 for r in rs if r["empty_options_on_doc"]),
        "failure_classes": taxonomy(rs),
    }


def taxonomy(rs):
    """Non-exclusive failure classes, counted per document."""
    t = {"ok": 0, "truncated_cap": 0, "invalid_json": 0, "error": 0, "duplicate_fill": 0,
         "repetition_names": 0, "invented_names": 0, "dash_dropped": 0, "empty_options": 0,
         "over_cap_names": 0}
    for r in rs:
        bad = False
        if r["finish_reason"] == "error":
            t["error"] += 1; bad = True
        if not r["valid_json"]:
            t["invalid_json"] += 1; bad = True
        if r["truncated"]:
            t["truncated_cap"] += 1; bad = True
        if r["n_names"] and r["n_listed"] / max(1, r["n_names"]) > 1.3:
            t["duplicate_fill"] += 1; bad = True
        if r["rep_names"] > 0 or r["longest_name"] > 60:
            t["repetition_names"] += 1; bad = True
        if r["invented"] > 0:
            t["invented_names"] += 1; bad = True
        if r["nodash_hits"] > 0:
            t["dash_dropped"] += 1; bad = True
        if r["empty_options_on_doc"]:
            t["empty_options"] += 1; bad = True
        if not bad:
            t["ok"] += 1
    return t
