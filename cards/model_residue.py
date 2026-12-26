#!/usr/bin/env python3
"""cards/model_residue.py — stage 3 (model pass) at sample scale: 2B + JSON grammar on a
stratified card sample.  Not the full run (18 h at 8 s/doc); measures valid %, truncation %,
sentence-support gate %, latency, and extrapolates the full-run ETA.

Arms
  synth   description_synth: the 2-R30 D2-synth prompt (P2 role+task), full doc window (12,000
          chars), grammar {"description": jstr(0..7000)}, n_predict 2500, greedy.
  fields  usage / inputs / outputs / outcome text where the deterministic card is thin
          (0 options or < 100 description words): one JSON object with 4 string fields.

Scoring (same definitions as 2-R30 / eval/desc_lib.py)
  valid       json.loads of the grammar output has the expected keys and non-empty strings
  truncated   finish_reason == length at the n_predict cap
  support     sentence content-token overlap with the FULL document (strict: token in doc;
              loose: stem variant); sentence supported at >= 0.8
  gate        description_synth field gate: available_words >= 400 AND mean support >= 0.5
              (2-R30 §8.2); sentences below 0.6 dropped inside the field

Usage: python3 cards/model_residue.py --mode synth|fields|all --port 8092
       [--n 25] [--seed 20261225] [--out data/cards/_model_sample] [--max-docs N]
"""
from __future__ import annotations

import argparse
import json
import os
import random
import re
import statistics
import sys
import time
import urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(HERE)
sys.path.insert(0, os.path.join(REPO, "eval"))
import desc_lib as L  # noqa: E402

CARDS = os.path.join(REPO, "data", "cards")
DEFAULT_OUT = os.path.join(CARDS, "_model_sample")
WINDOW = 12000
N_PREDICT = 2500
MAX_CHARS = 7000

TEMPLATE = ("<|im_start|>system\n{system}<|im_end|>\n<|im_start|>user\n{user}<|im_end|>\n"
            "<|im_start|>assistant\n\u003cthink\u003e\n\n\u003c/think\u003e\n\n")

GRAMMAR_DESC = r'''
root ::= "{" ws "\"description\"" ws ":" ws jstr ws "}"
ws ::= [ \t\n]{0,8}
char ::= [^"\\\x7F\x00-\x1F] | "\\" (["\\/bfnrt] | "u" [0-9a-fA-F]{4})
jstr ::= "\"" char{0,7000} "\""
'''.strip()

GRAMMAR_FIELDS = r'''
root ::= "{" ws "\"usage\"" ws ":" ws jstr ws "," ws "\"inputs\"" ws ":" ws jstr ws "," ws "\"outputs\"" ws ":" ws jstr ws "," ws "\"outcome\"" ws ":" ws jstr ws "}"
ws ::= [ \t\n]{0,8}
char ::= [^"\\\x7F\x00-\x1F] | "\\" (["\\/bfnrt] | "u" [0-9a-fA-F]{4})
jstr ::= "\"" char{0,600} "\""
'''.strip()

SYNTH_SYSTEM = (
    "You are a principal-level computer systems engineer and principal researcher. You inspect "
    "program documentation and extract what it reveals. Write a description of the program as "
    "documented in the text.\nReturn one JSON object with one field: \"description\", 400 to 1000 "
    "words of plain prose saying what the program is and does as the documentation states: what "
    "it takes as input, what it produces as output, and its options and modes of operation. Use "
    "only facts stated in the text. Do not invent options, numbers or behaviour. Do not use "
    "marketing language. Output only the JSON.")

FIELDS_SYSTEM = (
    "You are a principal-level computer systems engineer and principal researcher. You inspect "
    "program documentation and extract what it reveals.\nReturn one JSON object with four fields, "
    "each one to three sentences of plain prose as the documentation states: \"usage\" (what the "
    "program is used for and how it is invoked), \"inputs\" (what it needs and what is assumed), "
    "\"outputs\" (what it produces), \"outcome\" (the expected result of running it). Use only "
    "facts stated in the text. Do not invent options, numbers or behaviour. Do not use marketing "
    "language. Output only the JSON.")


def post(port, body, timeout=900):
    req = urllib.request.Request(f"http://127.0.0.1:{port}/completion", data=json.dumps(body).encode(),
                                 headers={"Content-Type": "application/json"})
    t0 = time.time()
    with urllib.request.urlopen(req, timeout=timeout) as r:
        return json.loads(r.read()), time.time() - t0


def call(port, system, user, grammar, n_predict=N_PREDICT):
    prompt = TEMPLATE.format(system=system, user=user)
    resp, secs = post(port, {"prompt": prompt, "grammar": grammar, "n_predict": n_predict,
                             "temperature": 0.0, "seed": 42, "top_k": 1, "cache_prompt": False})
    tim = resp.get("timings") or {}
    return {"text_out": resp.get("content", ""),
            "finish_reason": "length" if resp.get("stop_type") == "limit" else str(resp.get("stop_type")),
            "tokens_predicted": resp.get("tokens_predicted"), "tokens_evaluated": resp.get("tokens_evaluated"),
            "prompt_ms": round(tim.get("prompt_ms", 0), 1) if tim else None,
            "gen_ms": round(tim.get("predicted_ms", 0), 1) if tim else None,
            "latency_s": round(secs, 2), "prompt_chars": len(prompt)}


# --------------------------------------------------------------------------- sample
def snapshot_roots():
    """{snapshot: dir} — the canonical snapshot of every family (2-R60: VM/host first)."""
    import sys
    if os.path.join(REPO, "harvest") not in sys.path:
        sys.path.insert(0, os.path.join(REPO, "harvest"))
    import snapselect
    roots = {}
    for c in snapselect.select(roots=[os.path.join(REPO, "data", "programs"),
                                      os.path.join(REPO, "data", "container-extension")]):
        roots[c["snapshot"]] = c["dir"]
    return roots


def resolve_doc(root: str, name: str, file: str):
    """Locate a card provenance source file on disk.

    Card provenance records man pages relative to the program dir (programs/<name>/man/...)
    and snapshot-level sources relative to the snapshot dir (os/man/..., completions/...);
    after a .so follow the path is snapshot-relative too.  Try both, in that order.
    """
    for cand in (os.path.join(root, "programs", name, file), os.path.join(root, file)):
        if os.path.isfile(cand):
            return cand
    return None


def doc_source(card):
    """Primary document of the card: first man/help source in field provenance."""
    cands = []
    for field in ("description", "options", "synopsis", "usage", "references"):
        for s in (card.get(field, {}).get("provenance", {}) or {}).get("sources", []):
            if s.get("kind") in ("man", "help"):
                cands.append((field, s))
    # prefer the description source, then options
    for pref in ("description", "options", "synopsis", "usage", "references"):
        for f, s in cands:
            if f == pref and s.get("kind") in ("man", "help"):
                return s
    return cands[0][1] if cands else None


def build_sample(n_per_family: int, seed: int, out_dir: str, log=print):
    roots = snapshot_roots()
    rng = random.Random(seed)
    items = []
    for snap, root in roots.items():
        d = os.path.join(CARDS, snap)
        if not os.path.isdir(d):
            continue
        names = sorted(x for x in os.listdir(d) if os.path.isfile(os.path.join(d, x, "card.json")))
        pick = rng.sample(names, min(n_per_family, len(names)))
        for name in sorted(pick):
            card = json.load(open(os.path.join(d, name, "card.json")))
            src = doc_source(card)
            text = ""
            how = None
            if src and src.get("file"):
                full = resolve_doc(root, name, src["file"])
                if full:
                    rel = os.path.relpath(full, REPO).replace("\\", "/")
                    text, how = L.doc_text(src["kind"], rel)
            dv = card["description"]["value"]
            items.append({
                "snapshot": snap, "family": snap.split("-")[0], "name": name,
                "doc_kind": (src or {}).get("kind"), "doc_file": (src or {}).get("file"),
                "doc_chars": len(text), "doc_read": how, "window_chars": min(len(text), WINDOW),
                "window_truncated": len(text) > WINDOW,
                "available_words": dv.get("available_words", 0), "desc_words": dv.get("words", 0),
                "n_options": len(card["options"]["value"]), "n_positionals": len(card["positionals"]["value"]),
                "short_of_target": dv.get("short_of_target"),
                "text": text[:WINDOW],
                "doc_sha16": (src or {}).get("sha256", "")[:16],
            })
        log(f"sample {snap}: {len(pick)} of {len(names)}")
    os.makedirs(out_dir, exist_ok=True)
    with open(os.path.join(out_dir, "sample.json"), "w", encoding="utf-8") as f:
        json.dump({"seed": seed, "n_per_family": n_per_family, "window": WINDOW, "items": items}, f, ensure_ascii=False)
    return items


def load_sample(out_dir):
    return json.load(open(os.path.join(out_dir, "sample.json")))["items"]


# --------------------------------------------------------------------------- scoring
def score_text(text, doc_tokens, doc_stem):
    sents = [s.strip() for s in re.split(r"(?<=[.!?])\s+", text or "") if s.strip()]
    vals, sup = [], []
    for s in sents:
        r = L.sentence_support(s, doc_tokens, doc_stem)
        if r is None:
            continue
        vals.append(r["strict"])
        sup.append((s, r["strict"]))
    if not vals:
        return {"n_sentences": len(sents), "mean_support": 0.0, "sentences_ge_08": 0.0,
                "sentences_ge_06": 0.0, "words_after_06_gate": 0}
    return {"n_sentences": len(sents), "mean_support": round(sum(vals) / len(vals), 3),
            "sentences_ge_08": round(sum(1 for v in vals if v >= 0.8) / len(vals), 3),
            "sentences_ge_06": round(sum(1 for v in vals if v >= 0.6) / len(vals), 3),
            "words_after_06_gate": sum(len(s.split()) for s, v in sup if v >= 0.6)}


def done_ids(path):
    s = set()
    if os.path.exists(path):
        for l in open(path):
            try:
                r = json.loads(l)
                s.add(r["id"])
            except Exception:
                pass
    return s


# --------------------------------------------------------------------------- arms
def run_synth(args, items):
    out_path = os.path.join(args.out, "runs_synth.jsonl")
    done = done_ids(out_path)
    n = 0
    with open(out_path, "a") as f:
        for it in items:
            if it["name"] + "|" + it["snapshot"] in done or n >= args.max_docs:
                continue
            doc_tokens, doc_stem = L.token_sets(it["text"])
            user = f"Program: {it['name']}\n\n{it['text']}"
            rec = {"id": it["name"] + "|" + it["snapshot"], "mode": "synth", "prompt_id": "D2-synth",
                   "grammar_id": "DESC-jstr-7000", "family": it["family"], "snapshot": it["snapshot"],
                   "name": it["name"], "doc_kind": it["doc_kind"], "doc_chars": it["doc_chars"],
                   "window_chars": it["window_chars"], "available_words": it["available_words"],
                   "desc_words_det": it["desc_words"], "n_options": it["n_options"]}
            try:
                out = call(args.port, SYNTH_SYSTEM, user, GRAMMAR_DESC, args.n_predict)
                rec.update(out)
                try:
                    d = json.loads(rec["text_out"])
                    rec["valid_json"] = isinstance(d, dict) and isinstance(d.get("description"), str) and len(d["description"]) > 0
                    rec["description"] = d.get("description", "") if rec["valid_json"] else ""
                except Exception as e:
                    rec["valid_json"] = False
                    rec["description"] = ""
                    rec["parse_error"] = str(e)[:120]
            except Exception as e:
                rec.update({"text_out": "", "description": "", "valid_json": False, "finish_reason": "error",
                            "latency_s": None, "error": f"{type(e).__name__}: {e}"[:200]})
            desc = rec.get("description", "")
            rec["words"] = len(desc.split())
            rec["truncated"] = rec.get("finish_reason") == "length"
            if desc:
                sc = score_text(desc, doc_tokens, doc_stem)
                rec.update(sc)
                rec["support_gate_passed"] = bool(it["available_words"] >= 400 and sc["mean_support"] >= 0.5)
                rec["eligible"] = bool(it["available_words"] >= 400)
                opts = set()
                for m in L.OPT_RE.finditer(it["text"]):
                    opts.add(m.group(1))
                inv = L.invented_names(desc, opts, doc_tokens, it["text"])
                rec["invented_options"] = len(inv)
            f.write(json.dumps(rec, ensure_ascii=False) + "\n")
            f.flush()
            n += 1
            print(f"synth {it['family']:12s} {it['name'][:22]:22s} valid={rec.get('valid_json')} trunc={rec['truncated']} "
                  f"words={rec['words']:4d} s={rec.get('latency_s')} sup={rec.get('mean_support')} {time.strftime('%H:%M:%S')}", flush=True)
    print("DONE synth", n, time.strftime("%H:%M:%S"))


def run_fields(args, items):
    out_path = os.path.join(args.out, "runs_fields.jsonl")
    done = done_ids(out_path)
    thin = [it for it in items if it["n_options"] == 0 or it["desc_words"] < 100]
    # at most 5 per family
    per = {}
    pick = []
    for it in thin:
        if per.get(it["family"], 0) < args.fields_per_family:
            pick.append(it)
            per[it["family"]] = per.get(it["family"], 0) + 1
    n = 0
    with open(out_path, "a") as f:
        for it in pick:
            if it["name"] + "|" + it["snapshot"] in done or n >= args.max_docs:
                continue
            doc_tokens, doc_stem = L.token_sets(it["text"])
            user = f"Program: {it['name']}\n\n{it['text']}"
            rec = {"id": it["name"] + "|" + it["snapshot"], "mode": "fields", "prompt_id": "D3-fields",
                   "grammar_id": "FIELDS-4x600", "family": it["family"], "snapshot": it["snapshot"],
                   "name": it["name"], "doc_kind": it["doc_kind"], "doc_chars": it["doc_chars"],
                   "available_words": it["available_words"], "desc_words_det": it["desc_words"],
                   "n_options": it["n_options"]}
            try:
                out = call(args.port, FIELDS_SYSTEM, user, GRAMMAR_FIELDS, 1600)
                rec.update(out)
                try:
                    d = json.loads(rec["text_out"])
                    keys = ("usage", "inputs", "outputs", "outcome")
                    rec["valid_json"] = isinstance(d, dict) and all(isinstance(d.get(k), str) and d[k].strip() for k in keys)
                    rec["fields"] = {k: d.get(k, "") for k in keys} if isinstance(d, dict) else {}
                except Exception as e:
                    rec["valid_json"] = False
                    rec["fields"] = {}
                    rec["parse_error"] = str(e)[:120]
            except Exception as e:
                rec.update({"text_out": "", "valid_json": False, "finish_reason": "error", "latency_s": None,
                            "error": f"{type(e).__name__}: {e}"[:200], "fields": {}})
            rec["truncated"] = rec.get("finish_reason") == "length"
            alltxt = " ".join(rec.get("fields", {}).values())
            rec["words"] = len(alltxt.split())
            if alltxt:
                sc = score_text(alltxt, doc_tokens, doc_stem)
                rec.update(sc)
                rec["support_gate_passed"] = bool(sc["mean_support"] >= 0.5)
            f.write(json.dumps(rec, ensure_ascii=False) + "\n")
            f.flush()
            n += 1
            print(f"fields {it['family']:12s} {it['name'][:22]:22s} valid={rec.get('valid_json')} trunc={rec['truncated']} "
                  f"words={rec['words']:4d} s={rec.get('latency_s')} sup={rec.get('mean_support')} {time.strftime('%H:%M:%S')}", flush=True)
    print("DONE fields", n, time.strftime("%H:%M:%S"))


# --------------------------------------------------------------------------- summary
def summarize(out_dir):
    summary = {}
    for mode, fn in (("synth", "runs_synth.jsonl"), ("fields", "runs_fields.jsonl")):
        p = os.path.join(out_dir, fn)
        if not os.path.exists(p):
            continue
        rows = [json.loads(l) for l in open(p)]
        if not rows:
            continue
        fam = {}
        for r in rows:
            fam.setdefault(r["family"], []).append(r)
        def agg(rs):
            lat = [r["latency_s"] for r in rs if r.get("latency_s") is not None]
            words = [r.get("words", 0) for r in rs]
            return {
                "n": len(rs),
                "valid": sum(1 for r in rs if r.get("valid_json")),
                "valid_pct": round(100 * sum(1 for r in rs if r.get("valid_json")) / len(rs), 1),
                "truncated": sum(1 for r in rs if r.get("truncated")),
                "truncated_pct": round(100 * sum(1 for r in rs if r.get("truncated")) / len(rs), 1),
                "latency_median_s": round(statistics.median(lat), 2) if lat else None,
                "latency_mean_s": round(statistics.mean(lat), 2) if lat else None,
                "latency_p90_s": round(sorted(lat)[int(0.9 * (len(lat) - 1))], 2) if lat else None,
                "words_median": statistics.median(words) if words else 0,
                "mean_support_median": statistics.median([r.get("mean_support", 0) for r in rs if r.get("valid_json")]) if any(r.get("valid_json") for r in rs) else None,
                "sentences_ge_08_mean": round(statistics.mean([r.get("sentences_ge_08", 0) for r in rs if r.get("valid_json")]), 3) if any(r.get("valid_json") for r in rs) else None,
                "support_gate_passed": sum(1 for r in rs if r.get("support_gate_passed")),
                "eligible_available_ge_400": sum(1 for r in rs if r.get("available_words", 0) >= 400),
                "invented_options_total": sum(r.get("invented_options", 0) for r in rs),
                "words_after_06_gate_median": statistics.median([r.get("words_after_06_gate", 0) for r in rs if r.get("valid_json")]) if any(r.get("valid_json") for r in rs) else None,
            }
        summary[mode] = {"all": agg(rows), "by_family": {f: agg(rs) for f, rs in sorted(fam.items())},
                         "eligible_only": agg([r for r in rows if r.get("available_words", 0) >= 400])}
        # ETA: full corpus per family and 9,503 cards at the measured latency
        lat_med = summary[mode]["all"]["latency_median_s"] or 0
        lat_mean = summary[mode]["all"]["latency_mean_s"] or 0
        summary[mode]["eta"] = {"median_s_per_card": lat_med,
                                "mean_s_per_card": lat_mean,
                                "full_9503_cards_hours": round(lat_med * 9503 / 3600, 1),
                                "full_9503_cards_hours_mean": round(lat_mean * 9503 / 3600, 1),
                                "full_at_8s_hours": round(8 * 9503 / 3600, 1),
                                "eligible_2516_cards_hours_mean": round(lat_mean * 2516 / 3600, 1)}
    with open(os.path.join(out_dir, "summary.json"), "w", encoding="utf-8") as f:
        json.dump(summary, f, indent=1, ensure_ascii=False)
    return summary


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--mode", required=True, choices=["synth", "fields", "all", "sample", "summary"])
    ap.add_argument("--port", type=int, default=8092)
    ap.add_argument("--out", default=DEFAULT_OUT)
    ap.add_argument("--n", type=int, default=25)
    ap.add_argument("--seed", type=int, default=20261225)
    ap.add_argument("--max-docs", type=int, default=10000)
    ap.add_argument("--fields-per-family", type=int, default=5)
    ap.add_argument("--n-predict", type=int, default=N_PREDICT)
    ap.add_argument("--regen-sample", action="store_true")
    args = ap.parse_args()
    sp = os.path.join(args.out, "sample.json")
    if args.mode == "sample" or args.regen_sample or not os.path.exists(sp):
        items = build_sample(args.n, args.seed, args.out)
    else:
        items = load_sample(args.out)
    if args.mode in ("synth", "all"):
        run_synth(args, items)
    if args.mode in ("fields", "all"):
        run_fields(args, items)
    if args.mode in ("synth", "fields", "all", "summary"):
        s = summarize(args.out)
        print(json.dumps(s, indent=1)[:3000])


if __name__ == "__main__":
    main()
