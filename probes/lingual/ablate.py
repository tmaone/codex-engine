#!/usr/bin/env python3
"""probes/lingual/ablate.py — the 2-R44 ablation: does vendored text change the slot fill?

Two arms, same client model (Qwen3.5-2B Q4_K_M, pinned engine-matrix, greedy, per-turn grammar):

  R  71 runtime cases (RUNTIME-set.jsonl) through the 2-R35 harness (retrieval + candidates +
     per-turn llguidance grammar), conditions:
         A0 = the 2-R35 text (graph.db label description, the reproduced baseline)
         A  = the rebuilt card text for the same labels (today's deterministic text)
         B  = A with the ultra-vendored option.description / card.description where an asset exists
         C  = B with the P0-style minimal system prompt (prompt-richness ablation)
  L  44 authored cases (LINGUAL-cases.json): candidate cards = expected program + 3 distractors,
     answer {"program", "options", "value"}; conditions A (rebuilt card text), B (vendored), C (B + P0).

Usage: python3 probes/lingual/ablate.py build [R|L] ; run <arm> <cond> ; score <arm> <cond>
"""
from __future__ import annotations

import argparse
import glob
import hashlib
import json
import os
import re
import subprocess
import sys
import time

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
sys.path.insert(0, os.path.join(REPO, "probes", "runtime"))
sys.path.insert(0, os.path.join(REPO, "probes", "lingual"))
import runtime_eval as RE  # noqa: E402
from retrieve import RuntimeIndex, HOST_LABEL  # noqa: E402
import vendor as V  # noqa: E402

BIN = os.path.join(REPO, "probes", "engine-matrix", "target", "release", "engine-matrix")
WORK = os.path.join(REPO, "data", "lingual", "ablation")
CASE_FILE = os.path.join(REPO, "docs", "2-research", "data", "program-surface", "LINGUAL-cases.json")
REL = os.environ.get("LINGUAL_RELEASE", "2026-12-25.1")
SNAP = dict(V.SNAP, **{"alpine-3.24": "alpine-3.24-arm64-2026-12-23", "fedora-45": "fedora-45-arm64-2026-12-23"})
# 2-R60: resolve the store snapshot dirs (VM-first / latest date) through harvest/snapselect.py
import snapselect as _SS  # noqa: E402
SNAP = _SS.resolve_store_snaps(V.CARDS, SNAP)

ARM_L_SYS = ("You are a precise command-line assistant. You choose the program, the options and the value for "
             "the user's request on the named host, using only the candidate cards you are given. Copy option "
             "forms exactly as the card lists them; use null for a value the request does not name. Output only "
             'one JSON object: {"program": "...", "options": ["..."], "value": "..."} with value null when the '
             "request gives none.")
ARM_L_SYS_P0 = "Answer the user's request with one JSON object, using the candidate cards."

# --------------------------------------------------------------------------- assets
def load_assets():
    opt, knob, card = {}, {}, {}
    for p in glob.glob(os.path.join(REPO, "data", "lingual", "releases", REL, "records", "*.jsonl")):
        for l in open(p):
            r = json.loads(l)
            ok = r["gate"]["pass"] or r["gate"].get("v11_pass")
            if not ok:
                continue
            s = r["subject"]
            if s["type"] == "option":
                for f in r["fields"].get("forms", []):
                    opt[(s["host"], s["program"], f)] = r["text"]
            elif s["type"] == "knob":
                knob[("knob:" + r["record_id"].split("knob-")[-1].split("/")[0])] = r["text"]
                knob["record:" + r["record_id"]] = r["text"]
            elif s["type"] == "program":
                card[(s["host"], s["program"])] = r["text"]
    return opt, knob, card


def opt_text_for(opt, host, prog, forms):
    for f in forms:
        if (host, prog, f) in opt:
            return opt[(host, prog, f)]
    return None


# --------------------------------------------------------------------------- arm R
def card_store(host, name):
    p = os.path.join(V.CARDS, SNAP[host], name, "card.json")
    if not os.path.exists(p):
        return None
    c = json.load(open(p))
    forms = {}
    for o in c["options"]["value"]:
        for f in o["forms"]:
            forms[f["form"]] = o.get("description") or ""
    return {"description": " ".join((c["description"]["value"].get("text") or "").split()),
            "by_form": forms}


def rebuilt_text_for(store, host, prog, forms):
    s = store.get((host, prog))
    if not s:
        return None
    for f in forms or []:
        if f in s["by_form"]:
            return s["by_form"][f]
    return None


def build_R(idx, cond, rows=None, eff=None):
    rows = rows or RE.load_rows()
    eff = eff or RE.scan_effects(idx)
    opt, knob, card = load_assets()
    store = {}
    reqs, meta = [], []
    for r in rows:
        hist = []
        res = idx.retrieve(r["host_key"], r["intent"], k=RE.K_PROGRAMS, m_labels=RE.M_LABELS,
                           label_lex_boost=RE.LABEL_LEX_BOOST)
        cands, blocked = [], []
        for c in res["candidates"]:
            e = eff.get((r["host_key"], c["program"]), [])
            if set(e) - RE.ALLOWED_EFFECTS:
                blocked.append(c["program"])
                continue
            c2 = dict(c)
            c2["labels"] = [dict(l) for l in c["labels"]]
            if cond != "A0":
                key = (r["host_key"], c2["program"])
                if key not in store:
                    store[key] = card_store(r["host_key"], c2["program"])
                st = store[key]
                for l in c2["labels"]:
                    t = None
                    if cond in ("B", "C"):
                        t = opt_text_for(opt, r["host_key"], c2["program"], l.get("forms") or [])
                    if t is None:
                        t = rebuilt_text_for(store, r["host_key"], c2["program"], l.get("forms") or [])
                    if t is not None:
                        l["description"] = t
                if cond in ("B", "C"):
                    t = card.get(key)
                    if t:
                        c2["description"] = t
                    elif st and st["description"]:
                        c2["description"] = st["description"]
                elif st and st["description"]:
                    c2["description"] = st["description"]
            cands.append(c2)
        eff_by = {c["program"]: eff.get((r["host_key"], c["program"]), []) for c in cands}
        if cond == "C":
            old = RE.SYSTEM
            RE.SYSTEM = ARM_L_SYS_P0
            prompt = RE.build_prompt(r["host_key"], r["intent"], cands, eff_by, hist)
            RE.SYSTEM = old
        else:
            prompt = RE.build_prompt(r["host_key"], r["intent"], cands, eff_by, hist)
        schema = RE.build_schema(cands)
        reqs.append({"id": f"{cond}:{r['id']}", "prompt": prompt, "schema": schema, "n_predict": RE.N_PREDICT})
        meta.append({"run_id": f"{cond}:{r['id']}", "case_id": r["id"], "config": cond, "cond": cond,
                     "host_key": r["host_key"], "cat": r["cat"], "intent": r["intent"], "history": hist,
                     "candidates": [c["program"] for c in cands],
                     "n_allowed_labels": {c["program"]: [l["label"] for l in c["labels"]] for c in cands},
                     "prompt_chars": len(prompt),
                     "n_vendored_labels": sum(1 for c in cands for l in c["labels"]
                                              if opt_text_for(opt, r["host_key"], c["program"], l.get("forms") or [])
                                              ) if cond in ("B", "C") else 0})
    os.makedirs(WORK, exist_ok=True)
    with open(os.path.join(WORK, f"req_R_{cond}.jsonl"), "w") as f:
        for q in reqs:
            f.write(json.dumps(q, ensure_ascii=False) + "\n")
    json.dump(meta, open(os.path.join(WORK, f"meta_R_{cond}.json"), "w"))
    print(json.dumps({"arm": "R", "cond": cond, "n": len(reqs), "prompt_chars_median":
                      sorted(m["prompt_chars"] for m in meta)[len(meta) // 2]}))


# --------------------------------------------------------------------------- arm L
def cards_for(host, name):
    snap = SNAP[host]
    p = os.path.join(V.CARDS, snap, name, "card.json")
    if not os.path.exists(p):
        return None
    return json.load(open(p))


def case_pool(cases):
    pool = {}
    for c in cases:
        exp = c.get("expected") or {}
        prog = exp.get("program")
        host = "macos-27.3" if c["host"] == "both" else c["host"]
        if prog:
            pool.setdefault(host, set()).add(prog)
    return pool


def l_candidates(c, cases):
    exp = c["expected"]
    gold = exp["program"]
    host = "macos-27.3" if c["host"] == "both" else c["host"]
    pool = sorted(case_pool(cases).get(host, set()) - {gold})
    h = int(hashlib.sha256(c["id"].encode()).hexdigest()[:8], 16)
    dis = []
    for k in range(min(3, len(pool))):
        dis.append(pool[(h + k * 7) % len(pool)])
    return host, [gold] + dis


def rank_options(card, intent, keep=10, must=()):
    words = set(w.lower() for w in intent.replace("/", " ").split() if len(w) > 2)
    opts = card["options"]["value"]
    def score(o):
        blob = " ".join([o.get("label", ""), o.get("description", "")] + [f["form"] for f in o["forms"]]).lower()
        return sum(1 for w in words if w in blob)
    ranked = sorted(opts, key=lambda o: -score(o))
    out, seen = [], set()
    for o in ranked:
        forms = [f["form"] for f in o["forms"]]
        if any(f in must for f in forms) or len(out) < keep:
            key = tuple(forms)
            if key in seen:
                continue
            seen.add(key)
            out.append(o)
    return out


def build_L(idx=None, cond="A", cases=None):
    cases = cases or json.load(open(CASE_FILE))["cases"]
    opt, knob, cardtxt = load_assets()
    reqs, meta = [], []
    for c in cases:
        exp = c["expected"]
        if not exp.get("program"):
            continue
        host, dis = l_candidates(c, cases)
        gold = exp["program"]
        must = exp.get("option_forms") or []
        blocks, allowed_forms, allowed_progs = [], [], []
        for name in dis:
            card = cards_for(host, name)
            if card is None:
                continue
            allowed_progs.append(name)
            syn = card["synopsis"]["value"]["text"]
            desc = " ".join(card["description"]["value"]["text"].split())
            if cond in ("B", "C") and (host, name) in cardtxt:
                desc = cardtxt[(host, name)]
            opts = rank_options(card, c["intent"], keep=10, must=must if name == gold else ())
            lines = [f"### {name} — {syn[:140]}", f"description: {desc[:1200]}", "options:"]
            for o in opts:
                forms = [f["form"] for f in o["forms"]]
                d = o.get("description", "")
                if cond in ("B", "C"):
                    t = opt_text_for(opt, host, name, forms)
                    if t:
                        d = t
                allowed_forms += forms
                lines.append(f"- {o.get('label')} [{', '.join(forms)}]: {d[:200]}")
            blocks.append("\n".join(lines))
        prompt = (f"Host: {HOST_LABEL.get(host, host)} [host key {host}]",
                  "Candidate cards for this host (only these programs and options exist here):",
                  "\n\n".join(blocks),
                  "Request: " + c["intent"])
        sysmsg = ARM_L_SYS_P0 if cond == "C" else ARM_L_SYS
        prompt = ("<|im_start|>system\n" + sysmsg + "<|im_end|>\n<|im_start|>user\n" + "\n".join(prompt) +
                  "<|im_end|>\n<|im_start|>assistant\n\n\n")
        forms_enum = sorted(set(allowed_forms + list(must)))
        schema = {"type": "object", "additionalProperties": False, "required": ["program", "options", "value"],
                  "properties": {"program": {"anyOf": [{"enum": allowed_progs}, {"type": "null"}]},
                                 "options": {"type": "array", "maxItems": 4,
                                             "items": {"enum": forms_enum}},
                                 "value": {"anyOf": [{"type": "string", "maxLength": 60},
                                                     {"type": "null"}]}}}
        reqs.append({"id": f"L{cond}:{c['id']}", "prompt": prompt, "schema": schema, "n_predict": 160})
        meta.append({"run_id": f"L{cond}:{c['id']}", "case_id": c["id"], "cond": cond, "host_key": host,
                     "candidates": allowed_progs, "prompt_chars": len(prompt),
                     "expected": {"program": gold, "option_forms": must, "value": exp.get("value")},
                     "group": c.get("group"), "system_knob": c.get("system_knob")})
    os.makedirs(WORK, exist_ok=True)
    with open(os.path.join(WORK, f"req_L_{cond}.jsonl"), "w") as f:
        for q in reqs:
            f.write(json.dumps(q, ensure_ascii=False) + "\n")
    json.dump(meta, open(os.path.join(WORK, f"meta_L_{cond}.json"), "w"))
    print(json.dumps({"arm": "L", "cond": cond, "n": len(reqs),
                      "prompt_chars_median": sorted(m["prompt_chars"] for m in meta)[len(meta) // 2]}))


# --------------------------------------------------------------------------- run / score
def run(arm, cond, model=None):
    rq = os.path.join(WORK, f"req_{arm}_{cond}.jsonl")
    outp = os.path.join(WORK, f"out_{arm}_{cond}.jsonl")
    if os.path.exists(outp):
        os.remove(outp)
    cmd = [BIN, "runtime", model or "-", rq, outp]
    t0 = time.perf_counter()
    p = subprocess.run(cmd, capture_output=True, text=True)
    wall = time.perf_counter() - t0
    if p.returncode != 0:
        print(p.stderr[-3000:])
        raise SystemExit("engine failed")
    n = sum(1 for _ in open(outp))
    print(json.dumps({"arm": arm, "cond": cond, "records": n, "engine_wall_s": round(wall, 1),
                      "s_per_case": round(wall / max(1, n), 2)}))
    json.dump({"wall_s": round(wall, 1), "n": n}, open(os.path.join(WORK, f"wall_{arm}_{cond}.json"), "w"))


def score_R(cond, idx):
    rows = {r["id"]: r for r in RE.load_rows()}
    meta = json.load(open(os.path.join(WORK, f"meta_R_{cond}.json")))
    recs = {json.loads(l)["id"]: json.loads(l) for l in open(os.path.join(WORK, f"out_R_{cond}.jsonl"))}
    scored = []
    for m in meta:
        rec = recs.get(m["run_id"])
        if rec is None:
            continue
        case = rows[m["case_id"]]
        m2 = dict(m)
        for k, dv in (("retrieval_ms", 0.0), ("schema_bytes", 0), ("n_schema_branches", 0),
                      ("retrieval_wall_ms", 0.0), ("embed_ms", 0.0), ("score_ms", 0.0)):
            m2.setdefault(k, dv)
        m2["_gap_evidence"] = (case["gap"] or {}).get("evidence") if (case["gap"] or {}).get("is_gap") else None
        s = RE.score_one(m2, case["gold"], rec, idx)
        s["host_key"] = m["host_key"]
        s["cat"] = m["cat"]
        s["prompt_chars"] = m.get("prompt_chars")
        s["n_vendored_labels"] = m.get("n_vendored_labels")
        scored.append(s)
    out = RE.agg(scored)
    out["latency"]["prompt_chars_median"] = sorted(s["prompt_chars"] for s in scored)[len(scored) // 2]
    out["n_vendored_labels_total"] = sum(s.get("n_vendored_labels") or 0 for s in scored)
    json.dump({"agg": out, "records": scored}, open(os.path.join(WORK, f"score_R_{cond}.json"), "w"))
    print(json.dumps({k: out[k] for k in ("n", "e2e_acc_all", "e2e_acc_ok_subset", "slot_acc_norm", "program_acc",
                                          "operation_acc", "valid_contract_rate", "invalid_emission_rate")}))
    print("  latency", {k: out["latency"][k] for k in ("total_ms_median", "n_prompt_median", "gen_tps_median",
                                                       "prompt_chars_median")})


def norm(s):
    return re.sub(r"\s+", " ", str(s or "")).strip().strip("'\"").casefold()


def forms_to_identities(host, prog, forms):
    """Collapse option forms to option identities (the set of forms of one option record)."""
    card = cards_for(host, prog)
    m = {}
    if card:
        for o in card["options"]["value"]:
            ids = tuple(sorted(f["form"] for f in o["forms"]))
            for f in o["forms"]:
                m[f["form"]] = ids
    return {m.get(f, ("?" + f,)) for f in forms}


PLACEHOLDER = ("…",)


def absent(v):
    return v is None or str(v).strip().strip("'\"").casefold() in ("", "null", "none", "-", "n/a")


def score_L(cond):
    meta = json.load(open(os.path.join(WORK, f"meta_L_{cond}.json")))
    recs = {json.loads(l)["id"]: json.loads(l) for l in open(os.path.join(WORK, f"out_L_{cond}.jsonl"))}
    rows = []
    for m in meta:
        rec = recs.get(m["run_id"])
        if rec is None:
            continue
        try:
            pred = json.loads(rec["text"])
        except Exception:
            pred = None
        e = m["expected"]
        host = m["host_key"]
        prog_ok = bool(pred and pred.get("program") == e["program"])
        exp_forms = set(e["option_forms"])
        got = set((pred or {}).get("options") or []) if pred else set()
        opt_sub = bool(exp_forms <= got) if pred else False
        opt_exact = bool(pred and got == exp_forms)
        # option identities: two forms of the same option count as the same resolution (K05 -O --remote-name)
        exp_id = forms_to_identities(host, e["program"], e["option_forms"]) if e["option_forms"] else set()
        got_id = forms_to_identities(host, e["program"], list(got)) if pred and got else set()
        opt_exact_id = bool(pred and got_id == exp_id)
        opt_sub_id = bool(pred and exp_id <= got_id)
        val_ok = bool(pred and norm(pred.get("value")) == norm(e["value"]) and not
                      (absent(pred.get("value")) and not absent(e["value"])))
        if absent(e["value"]):
            val_ok = bool(pred and absent(pred.get("value")))
        val_present = bool(pred and (absent(pred.get("value")) == absent(e["value"])))
        rows.append({"case": m["case_id"], "group": m.get("group"), "cond": cond, "host": host,
                     "expected": e, "pred": pred, "program_correct": prog_ok, "options_subset": opt_sub,
                     "options_exact": opt_exact, "options_subset_ident": opt_sub_id,
                     "options_exact_ident": opt_exact_id, "value_correct": val_ok,
                     "value_presence": val_present,
                     "e2e": bool(prog_ok and opt_exact and val_ok),
                     "e2e_ident": bool(prog_ok and opt_exact_id and val_present),
                     "n_prompt": rec.get("n_prompt"), "n_out": rec.get("n_out"),
                     "wall_ms": (rec.get("prefill_ms") or 0) + (rec.get("gen_ms") or 0),
                     "prompt_chars": m.get("prompt_chars"), "text": rec.get("text")})
    n = len(rows)

    def rate(key):
        return round(sum(r[key] for r in rows) / n, 3) if n else None

    agg = {"n": n, "program_acc": rate("program_correct"), "options_exact": rate("options_exact"),
           "options_subset": rate("options_subset"), "options_exact_ident": rate("options_exact_ident"),
           "options_subset_ident": rate("options_subset_ident"), "value_acc": rate("value_correct"),
           "value_presence": rate("value_presence"), "e2e": rate("e2e"), "e2e_ident": rate("e2e_ident"),
           "e2e_known": None, "e2e_diverse": None, "e2e_known_ident": None, "e2e_diverse_ident": None,
           "prompt_chars_median": sorted(r["prompt_chars"] for r in rows)[n // 2] if n else None,
           "n_prompt_median": sorted(r["n_prompt"] for r in rows if r["n_prompt"])[n // 2] if n else None,
           "wall_ms_median": sorted(r["wall_ms"] for r in rows)[n // 2] if n else None}
    for g in ("known", "diverse"):
        sub = [r for r in rows if r["group"] == g]
        if sub:
            agg[f"e2e_{g}"] = round(sum(r["e2e"] for r in sub) / len(sub), 3)
            agg[f"e2e_{g}_ident"] = round(sum(r["e2e_ident"] for r in sub) / len(sub), 3)
    json.dump({"agg": agg, "records": rows}, open(os.path.join(WORK, f"score_L_{cond}.json"), "w"))
    print(json.dumps(agg))


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("cmd", choices=["build", "run", "score"])
    ap.add_argument("arm", choices=["R", "L"])
    ap.add_argument("cond")
    ap.add_argument("--model", default="-")
    a = ap.parse_args()
    idx = RuntimeIndex() if a.arm == "R" else None
    if a.cmd == "build":
        if a.arm == "R":
            build_R(idx, a.cond)
        else:
            build_L(cond=a.cond)
    elif a.cmd == "run":
        run(a.arm, a.cond, a.model)
    else:
        if a.arm == "R":
            score_R(a.cond, idx)
        else:
            score_L(a.cond)
