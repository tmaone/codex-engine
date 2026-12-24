#!/usr/bin/env python3
"""desc_gate.py — sentence-support gate analysis for the generated descriptions (2-R30, protocol 23 §2.4).

For synth and compress: what survives the §2.4 gate at per-sentence support thresholds 0.8 / 0.7 /
0.6 / 0.5; what a field-level gate would keep; support vs amount of documented material.

usage: desc_gate.py --synth RUNS/synth.jsonl --compress RUNS/compress.jsonl -> DESC-gate.json
"""
import argparse, json, os, statistics, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import desc_lib as L
import desc_score as S


def spearman(a, b):
    def rank(v):
        order = sorted(range(len(v)), key=lambda i: v[i])
        r = [0.0] * len(v)
        i = 0
        while i < len(order):
            j = i
            while j + 1 < len(order) and v[order[j + 1]] == v[order[i]]:
                j += 1
            avg = (i + j) / 2.0 + 1
            for k in range(i, j + 1):
                r[order[k]] = avg
            i = j + 1
        return r
    ra, rb = rank(a), rank(b)
    n = len(a)
    ma, mb = sum(ra) / n, sum(rb) / n
    num = sum((x - ma) * (y - mb) for x, y in zip(ra, rb))
    da = sum((x - ma) ** 2 for x in ra) ** 0.5
    db = sum((y - mb) ** 2 for y in rb) ** 0.5
    return round(num / (da * db), 3) if da and db else None


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--synth", required=True)
    ap.add_argument("--compress", required=True)
    ap.add_argument("--out", default=L.SURF + "DESC-gate.json")
    args = ap.parse_args()
    sample = {r["id"]: r for r in json.load(open(L.SURF + "DESC-sample.json"))["docs"]}
    ex = {r["id"]: r for r in json.load(open(L.SURF + "DESC-extractive.json"))["docs"]}
    runs = {"synth": S.load_jsonl(args.synth), "compress": S.load_jsonl(args.compress)}
    per = {m: [] for m in runs}
    for m, rr in runs.items():
        for i, r in rr.items():
            if r.get("skipped") or not r.get("valid_json") or not r.get("description"):
                continue
            doc = sample[i]["text"]
            dtoks, dstems = L.token_sets(doc)
            sents = [s for s, _, _ in L.sentence_spans_text(r["description"])]
            rows = []
            for s in sents:
                sup = L.sentence_support(s, dtoks, dstems)
                if sup is None:
                    continue
                rows.append({"sup": sup["loose"], "words": len(s.split())})
            per[m].append({"id": i, "kind": sample[i]["kind"], "bucket": sample[i]["bucket"],
                           "available_words": ex[i]["available_words"], "n_options": sample[i]["n_options"],
                           "rows": rows, "words": sum(x["words"] for x in rows)})
    out = {"_note": "Sentence-support gate analysis (protocol 23 §2.4). A sentence is supported when at least the "
                    "threshold share of its content tokens occurs in the document; kept words = words of the "
                    "sentences that pass. Field-level gates count documents.", "methods": {}}
    for m, docs in per.items():
        if not docs:
            continue
        res = {"n_valid_docs": len(docs), "thresholds": {}}
        for t in (0.8, 0.7, 0.6, 0.5):
            kept = []
            for d in docs:
                kw = sum(x["words"] for x in d["rows"] if x["sup"] >= t)
                kept.append(kw)
            res["thresholds"][str(t)] = {
                "pct_sentences_kept": round(100 * sum(1 for d in docs for x in d["rows"] if x["sup"] >= t) /
                                            max(1, sum(len(d["rows"]) for d in docs)), 1),
                "kept_words_median": statistics.median(kept),
                "kept_words_mean": round(statistics.mean(kept), 1),
                "docs_keep_ge_200_words": sum(1 for k in kept if k >= 200),
                "docs_keep_ge_400_words": sum(1 for k in kept if k >= 400),
                "docs_keep_0_words": sum(1 for k in kept if k == 0),
            }
        res["field_level"] = {
            "docs_mean_support_ge_0_5": sum(1 for d in docs if d["rows"] and statistics.mean(x["sup"] for x in d["rows"]) >= 0.5),
            "docs_mean_support_ge_0_6": sum(1 for d in docs if d["rows"] and statistics.mean(x["sup"] for x in d["rows"]) >= 0.6),
            "docs_share_ge_0_6_at_least_half": sum(1 for d in docs if d["rows"] and sum(1 for x in d["rows"] if x["sup"] >= 0.6) / len(d["rows"]) >= 0.5),
            "docs_share_ge_0_6_at_least_half_and_avail_ge_400": sum(1 for d in docs if d["rows"] and d["available_words"] >= 400 and sum(1 for x in d["rows"] if x["sup"] >= 0.6) / len(d["rows"]) >= 0.5),
            "docs_mean_support_ge_0_5_and_avail_ge_400": sum(1 for d in docs if d["rows"] and d["available_words"] >= 400 and statistics.mean(x["sup"] for x in d["rows"]) >= 0.5),
        }
        res["spearman_mean_support_vs_available_words"] = spearman(
            [statistics.mean(x["sup"] for x in d["rows"]) for d in docs if d["rows"]],
            [d["available_words"] for d in docs if d["rows"]])
        res["spearman_mean_support_vs_doc_chars"] = spearman(
            [statistics.mean(x["sup"] for x in d["rows"]) for d in docs if d["rows"]],
            [sample[d["id"]]["text_chars"] for d in docs if d["rows"]])
        res["docs"] = [{"id": d["id"], "kind": d["kind"], "bucket": d["bucket"], "available_words": d["available_words"],
                        "words": d["words"], "mean_support": round(statistics.mean(x["sup"] for x in d["rows"]), 3),
                        "share_ge_0_6": round(sum(1 for x in d["rows"] if x["sup"] >= 0.6) / len(d["rows"]), 3),
                        "share_ge_0_8": round(sum(1 for x in d["rows"] if x["sup"] >= 0.8) / len(d["rows"]), 3)}
                       for d in docs if d["rows"]]
        out["methods"][m] = res
    json.dump(out, open(args.out, "w"), indent=1)
    for m, res in out["methods"].items():
        print("###", m, "n", res["n_valid_docs"])
        for t, v in res["thresholds"].items():
            print("  t=", t, json.dumps(v))
        print("  field:", json.dumps(res["field_level"]))
        print("  spearman sup~avail", res["spearman_mean_support_vs_available_words"],
              "sup~chars", res["spearman_mean_support_vs_doc_chars"])
    print("wrote", args.out)


if __name__ == "__main__":
    main()
