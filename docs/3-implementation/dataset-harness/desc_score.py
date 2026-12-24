#!/usr/bin/env python3
"""desc_score.py — score the three description methods (2-R30 step 5).

Methods: floor / expanded (deterministic, from DESC-extractive.json), synth / compress (2B runs,
JSONL from desc_run.py). Metrics per doc and aggregated: word count, target compliance,
sentence support (content tokens in doc text), invented option names (closed world), invented
numbers, option coverage, input/output statements, fluency heuristics, latency and tokens.

usage: desc_score.py --synth RUNS/synth.jsonl --compress RUNS/compress.jsonl [--out DESC-score.json]
"""
import argparse, json, os, statistics, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import desc_lib as L
import desc_extract as X

SAMPLE = L.SURF + "DESC-sample.json"
EXTRACT = L.SURF + "DESC-extractive.json"


def load_jsonl(p):
    out = {}
    if p and os.path.exists(p):
        for l in open(p):
            try:
                r = json.loads(l)
            except Exception:
                continue
            out[r["id"]] = r
    return out


def score_generated(text, doc_text, doc_opts):
    """Sentence-support and closed-world checks for a generated description."""
    dtoks, dstems = L.token_sets(doc_text)
    low = doc_text.lower()
    sents = [s for s, _, _ in L.sentence_spans_text(text)]
    sup = []
    for s in sents:
        r = L.sentence_support(s, dtoks, dstems)
        sup.append({"text": s, "n_content": 0 if r is None else r["n"],
                    "strict": None if r is None else r["strict"], "loose": None if r is None else r["loose"]})
    checked = [x for x in sup if x["loose"] is not None]
    ok_loose = [x for x in checked if x["loose"] >= 0.8]
    ok_strict = [x for x in checked if x["strict"] >= 0.8]
    kept_words = sum(L.n_words(x["text"]) for x in checked if x["loose"] >= 0.8)
    out = {
        "n_sentences": len(sents), "n_sentences_checked": len(checked),
        "pct_sentences_supported_loose": round(100 * len(ok_loose) / len(checked), 1) if checked else None,
        "pct_sentences_supported_strict": round(100 * len(ok_strict) / len(checked), 1) if checked else None,
        "pct_sentences_supported_ge_0_6": round(100 * sum(1 for x in checked if x["loose"] >= 0.6) / len(checked), 1) if checked else None,
        "pct_sentences_supported_ge_0_5": round(100 * sum(1 for x in checked if x["loose"] >= 0.5) / len(checked), 1) if checked else None,
        "pct_sentences_unsupported": round(100 * (len(checked) - len(ok_loose)) / len(checked), 1) if checked else None,
        "mean_sentence_support_loose": round(100 * sum(x["loose"] for x in checked) / len(checked), 1) if checked else None,
        "words_after_support_gate": kept_words,
        "invented_options": L.invented_names(text, doc_opts, dtoks, doc_text),
        "invented_numbers": L.invented_numbers(text, dtoks, doc_text),
        "sents_unsupported": [x["text"][:160] for x in checked if x["loose"] < 0.8][:5],
    }
    out["n_invented_options"] = len(out["invented_options"])
    out["n_invented_numbers"] = len(out["invented_numbers"])
    return out


def method_metrics(text, rec, doc_text, doc_opts, target):
    w = L.n_words(text)
    io = L.io_statements(text)
    rep = L.repeat_stats(text)
    m = {"words": w, "chars": len(text), "within_400_1000": 400 <= w <= 1000,
         "target_words": target,
         "target_rel_err": round((w - target) / target, 3) if target else None,
         "target_within_20pct": (0.8 * target) <= w <= (1.2 * target) if target else None,
         "option_coverage": L.option_coverage(text, doc_opts),
         "io": io, "fluency": {**rep, "mean_sentence_len": L.mean_sentence_len(text)}}
    return m


def agg(rows, method):
    """Aggregate a list of per-doc metric dicts for one method."""
    r = [x for x in rows if x.get(method) and not x[method].get("skipped")]
    if not r:
        return None
    ms = [x[method] for x in r]
    ws = sorted(m["words"] for m in ms)
    out = {"n": len(ms), "words_mean": round(statistics.mean(ws), 1), "words_median": ws[len(ws) // 2],
           "words_p10": ws[int(0.1 * len(ws))], "words_p90": ws[int(0.9 * len(ws))],
           "words_min": ws[0], "words_max": ws[-1],
           "n_within_400_1000": sum(1 for w in ws if 400 <= w <= 1000),
           "n_lt_400": sum(1 for w in ws if w < 400), "n_gt_1000": sum(1 for w in ws if w > 1000),
           "n_target_within_20pct": sum(1 for m in ms if m.get("target_within_20pct")),
           "mean_abs_target_rel_err": round(statistics.mean(abs(m["target_rel_err"]) for m in ms if m.get("target_rel_err") is not None), 3),
           "valid_n": sum(1 for m in ms if m.get("valid_json")),
           "truncated_n": sum(1 for m in ms if m.get("truncated")),
           "latency_s_median": round(statistics.median(m["latency_s"] for m in ms if m.get("latency_s") is not None), 2) if any(m.get("latency_s") is not None for m in ms) else None,
           "latency_s_mean": round(statistics.mean(m["latency_s"] for m in ms if m.get("latency_s") is not None), 2) if any(m.get("latency_s") is not None for m in ms) else None,
           "gen_tokens_median": round(statistics.median(m["tokens_predicted"] for m in ms if m.get("tokens_predicted") is not None), 1) if any(m.get("tokens_predicted") is not None for m in ms) else None,
           "gen_tokens_mean": round(statistics.mean(m["tokens_predicted"] for m in ms if m.get("tokens_predicted") is not None), 1) if any(m.get("tokens_predicted") is not None for m in ms) else None,
           "prompt_tokens_median": round(statistics.median(m["tokens_evaluated"] for m in ms if m.get("tokens_evaluated") is not None), 1) if any(m.get("tokens_evaluated") is not None for m in ms) else None}
    cov = [m["option_coverage"] for m in ms if m.get("option_coverage") is not None]
    out["n_docs_with_options"] = len(cov)
    out["option_coverage_mean"] = round(statistics.mean(cov), 3) if cov else None
    out["option_coverage_median"] = round(statistics.median(cov), 3) if cov else None
    out["has_input"] = sum(1 for m in ms if m["io"]["has_input"])
    out["has_output"] = sum(1 for m in ms if m["io"]["has_output"])
    out["has_both"] = sum(1 for m in ms if m["io"]["has_input"] and m["io"]["has_output"])
    if any("pct_sentences_supported_loose" in m and m["pct_sentences_supported_loose"] is not None for m in ms):
        v = [m for m in ms if m.get("pct_sentences_supported_loose") is not None]
        out["pct_sentences_supported_loose_mean"] = round(statistics.mean(x["pct_sentences_supported_loose"] for x in v), 1)
        out["pct_sentences_supported_strict_mean"] = round(statistics.mean(x["pct_sentences_supported_strict"] for x in v), 1)
        out["pct_sentences_unsupported_mean"] = round(statistics.mean(x["pct_sentences_unsupported"] for x in v), 1)
        out["mean_sentence_support_loose"] = round(statistics.mean(x["mean_sentence_support_loose"] for x in v), 1)
        out["pct_sentences_supported_ge_0_6_mean"] = round(statistics.mean(x["pct_sentences_supported_ge_0_6"] for x in v), 1)
        out["pct_sentences_supported_ge_0_5_mean"] = round(statistics.mean(x["pct_sentences_supported_ge_0_5"] for x in v), 1)
        out["n_docs_with_any_unsupported"] = sum(1 for x in v if x["pct_sentences_unsupported"] > 0)
        out["words_median_after_gate"] = round(statistics.median(x["words_after_support_gate"] for x in v), 1)
        out["invented_options_total"] = sum(x["n_invented_options"] for x in v)
        out["invented_options_docs"] = sum(1 for x in v if x["n_invented_options"] > 0)
        out["invented_numbers_total"] = sum(x["n_invented_numbers"] for x in v)
        out["invented_numbers_docs"] = sum(1 for x in v if x["n_invented_numbers"] > 0)
    rep = [m["fluency"]["rep5_rate"] for m in ms if m["fluency"]["rep5_rate"] is not None]
    msl = [m["fluency"]["mean_sentence_len"] for m in ms if m["fluency"]["mean_sentence_len"] is not None]
    out["rep5_rate_mean"] = round(statistics.mean(rep), 4) if rep else None
    out["mean_sentence_len_mean"] = round(statistics.mean(msl), 1) if msl else None
    return out


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--synth", default="")
    ap.add_argument("--compress", default="")
    ap.add_argument("--out", default=L.SURF + "DESC-score.json")
    args = ap.parse_args()
    sample = json.load(open(SAMPLE))
    extract = json.load(open(EXTRACT))
    synth = load_jsonl(args.synth)
    comp = load_jsonl(args.compress)
    ex = {r["id"]: r for r in extract["docs"]}
    rows = []
    for rec in sample["docs"]:
        e = ex[rec["id"]]
        doc_text = rec["text"]
        opts = L.option_names(doc_text)
        target = e["complexity"]["target_words"]
        row = {"id": rec["id"], "kind": rec["kind"], "family": rec["family"], "program": rec["program"],
               "bucket": rec["bucket"], "text_chars": rec["text_chars"], "window_chars": rec["window_chars"],
               "n_options": rec["n_options"], "target_words": target, "complexity": e["complexity"],
               "available_words": e["available_words"],
               "floor": {**method_metrics(e["floor"]["text"], rec, doc_text, opts, target), "method": e["floor"]["method"]},
               "expanded": {**method_metrics(e["expanded"]["text"], rec, doc_text, opts, target),
                            "method": e["expanded"]["method"], "reached_target": e["expanded"]["reached_target"]}}
        for name, run in (("synth", synth.get(rec["id"])), ("compress", comp.get(rec["id"]))):
            if not run:
                row[name] = None
                continue
            if run.get("skipped"):
                row[name] = {"skipped": True, "method": name}
                continue
            desc = run.get("description", "")
            m = {"method": name, "valid_json": run.get("valid_json"),
                 "truncated": run.get("finish_reason") == "length",
                 "finish_reason": run.get("finish_reason"),
                 "latency_s": run.get("latency_s"), "tokens_predicted": run.get("tokens_predicted"),
                 "tokens_evaluated": run.get("tokens_evaluated"), "prompt_chars": run.get("prompt_chars"),
                 "prompt_id": run.get("prompt_id"), "grammar_id": run.get("grammar_id")}
            m.update(method_metrics(desc, rec, doc_text, opts, target))
            m.update(score_generated(desc, doc_text, opts))
            m["text"] = desc
            m["cap_hit"] = len(desc) >= 6950
            row[name] = m
        rows.append(row)
        s = row["synth"] or {}
        c = row["compress"] or {}
        print(f'{row["id"]:8} f={row["floor"]["words"]:4} e={row["expanded"]["words"]:4} '
              f's={s.get("words","-"):>5} sup={s.get("pct_sentences_supported_loose","-")} '
              f'c={c.get("words","-"):>5} sup={c.get("pct_sentences_supported_loose","-")} '
              f'tgt={target}', flush=True)

    methods = ["floor", "expanded", "synth", "compress"]
    table = {"all": {m: agg(rows, m) for m in methods}}
    for k in ("man", "help", "sub"):
        table[k] = {m: agg([r for r in rows if r["kind"] == k], m) for m in methods}
    for b in ("thin", "normal", "long"):
        table[b] = {m: agg([r for r in rows if r["bucket"] == b], m) for m in methods}
    payload = {"_note": "Three-method comparison for the description field (2-R30). floor/expanded are "
                        "deterministic verbatim extracts (support trivially 100%: every sentence is a doc slice). "
                        "synth = 2B on the first 12,000 chars; compress = 2B on the extractive floor text only. "
                        "Support: sentence content tokens (lowercased words >= 4 chars minus stopwords) found in "
                        "the document token set (loose also accepts stem forms); a sentence is supported at >= 0.8. "
                        "The support gate drops sentences below 0.8; words_after_support_gate is what remains. "
                        "invented_options = option-like tokens absent from the document text; invented_numbers = "
                        "numeric tokens absent from the document text. target_words = length rule of DESC-extractive.json.",
                "sample": "DESC-sample.json", "runs": {"synth": args.synth, "compress": args.compress},
                "aggregate": table, "docs": rows}
    with open(args.out, "w", encoding="utf-8") as f:
        json.dump(payload, f, ensure_ascii=False, indent=1)
    print("wrote", args.out)
    for m in methods:
        a = table["all"][m]
        if a:
            keys = ("n", "words_median", "n_within_400_1000", "valid_n", "truncated_n",
                    "latency_s_median", "gen_tokens_median", "option_coverage_mean",
                    "pct_sentences_supported_loose_mean", "pct_sentences_supported_ge_0_6_mean",
                    "invented_options_total", "invented_numbers_total", "has_both")
            print(m, json.dumps({k: a.get(k, "-") for k in keys}, default=str))


if __name__ == "__main__":
    main()
