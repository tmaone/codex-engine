#!/usr/bin/env python3
"""Runtime intent -> slot evaluation (step F2) on the F1 graph with the pinned engine.

  python3 probes/runtime/runtime_eval.py build            # write requests + schemas per config
  python3 probes/runtime/runtime_eval.py run <config>     # run the engine and score
  python3 probes/runtime/runtime_eval.py summarize        # aggregate -> RUNTIME-summary.json
  python3 probes/runtime/runtime_eval.py grammacheck      # by-construction checks

Configs: grammar_n0 (per-turn llguidance grammar, no history), json_n0 (unconstrained JSON,
no history), grammar_n3 / json_n3 (last-3-turns history on the history cases only).

Engine: probes/engine-matrix/target/release/engine-matrix `runtime` subcommand (llama-cpp-2
0.1.161 + llguidance 1.11.0, 2B Q4_K_M, Metal, greedy) and `grammacheck`.
"""
from __future__ import annotations

import json
import os
import statistics
import subprocess
import sys
import time

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(REPO, "probes", "graph"))
from retrieve import RuntimeIndex, HOST_LABEL  # noqa: E402

BIN = os.path.join(REPO, "probes", "engine-matrix", "target", "release", "engine-matrix")
OUT_DIR = os.path.join(REPO, "docs", "2-research", "data", "program-surface")
SET_PATH = os.path.join(OUT_DIR, "RUNTIME-set.jsonl")
WORK = os.path.join(REPO, "data", "runtime")           # git-ignored scratch for the engine I/O
RESULTS = os.path.join(OUT_DIR, "RUNTIME-results.jsonl")
SUMMARY = os.path.join(OUT_DIR, "RUNTIME-summary.json")
REQ_ARCHIVE = os.path.join(OUT_DIR, "RUNTIME-requests.jsonl")   # prompts + schemas, compacted
GCHECK = os.path.join(OUT_DIR, "RUNTIME-grammar-check.json")

K_PROGRAMS = 5
M_LABELS = 14
LABEL_LEX_BOOST = 0.08
N_PREDICT = 96
ALLOWED_EFFECTS = {"stdout", "fs-read", "fs-write"}

SYSTEM = (
    "You are a precise command-line assistant. You plan one command for one host, using only the "
    "candidate cards you are given. Choose the program, the operation and its arguments for the "
    "user's request. An operation is one of the operation labels listed under the chosen program; "
    "choose an operation only when the request asks for the behaviour that label names, otherwise "
    "use operation null for the program's default behaviour. Put an "
    "option's argument in args.value, the paths or operands the request names in args.files, and a "
    "regular expression or glob in args.pattern; omit what the request does not give. If the "
    "behaviour the request needs is not listed for this host, return the unavailable error. If the "
    "request is too ambiguous to map to one program and operation, return the unavailable error "
    "with a reason. Do not invent programs, labels or values. Output only one JSON object, either "
    '{"program": ..., "operation": ..., "args": {...}} or '
    '{"error": "unavailable", "reason": ...}.'
)

CONFIGS = {
    "grammar_n0": {"grammar": True, "history": 0},
    "json_n0": {"grammar": False, "history": 0},
    "grammar_n3": {"grammar": True, "history": 3, "only_history": True},
    "json_n3": {"grammar": False, "history": 3, "only_history": True},
}


# --------------------------------------------------------------------------- prompt
def fmt_forms(forms):
    return ", ".join(forms)


def card_block(c, effects):
    lines = [f"### {c['program']} — {c['synopsis'][:140]}"]
    if effects:
        lines.append(f"effects: {', '.join(effects)}")
    desc = c["description"][:240]
    if desc:
        lines.append(f"description: {desc}")
    lines.append("operations:")
    for l in c["labels"]:
        arg = ""
        if l["arity"] == "one":
            v = l["value"] or {}
            arg = f" <{v.get('name') or 'value'}>"
        elif l["arity"] == "optional":
            arg = " [<value>]"
        d = l["description"][:150]
        lines.append(f"- {l['label']}{arg} [{fmt_forms(l['forms'])}]: {d}")
    return "\n".join(lines)


def build_prompt(host, intent, cands, effects_by_prog, history_turns):
    parts = [f"Host: {HOST_LABEL.get(host, host)} [host key {host}]",
             "Session permissions: read and write inside the working directory, stdout; no network, "
             "no privilege escalation."]
    parts.append("Candidate cards for this host (only these programs and operations exist here):")
    for c in cands:
        parts.append(card_block(c, effects_by_prog.get(c["program"], [])))
    if history_turns:
        parts.append("Earlier turns:")
        for h in history_turns:
            parts.append("User: " + h["intent"])
            parts.append("Assistant: " + json.dumps(h["assistant"], separators=(",", ":")))
    parts.append("Request: " + intent)
    user = "\n".join(parts)
    return ("<|im_start|>system\n" + SYSTEM + "<|im_end|>\n<|im_start|>user\n" + user +
            "<|im_end|>\n<|im_start|>assistant\n<think>\n\n</think>\n\n")


# --------------------------------------------------------------------------- grammar (H-grammar)
def args_schema(l):
    # property order matters: llguidance emits object properties in declaration order, so the
    # slot the model fills first (value) is declared first; files/pattern may follow.
    props = {}
    required = []
    if l["arity"] in ("one", "optional"):
        enum = (l["value"] or {}).get("enum_values")
        props["value"] = {"type": "string", "enum": enum} if enum else {"type": "string", "maxLength": 60}
        if l["arity"] == "one":
            required.append("value")
    props["files"] = {"type": "array", "items": {"type": "string", "maxLength": 80}, "maxItems": 3}
    props["pattern"] = {"type": "string", "maxLength": 80}
    return {"type": "object", "additionalProperties": False, "properties": props, "required": required}


DEFAULT_BRANCH_ARGS = {"type": "object", "additionalProperties": False, "required": [],
                       "properties": {"files": {"type": "array", "items": {"type": "string", "maxLength": 80},
                                                "maxItems": 3},
                                      "pattern": {"type": "string", "maxLength": 80}}}


def build_schema(cands):
    branches = []
    for c in cands:
        # default behaviour: program with no operation
        branches.append({
            "type": "object", "additionalProperties": False, "required": ["program", "operation", "args"],
            "properties": {"program": {"const": c["program"]}, "operation": {"type": "null"},
                           "args": DEFAULT_BRANCH_ARGS}})
        for l in c["labels"]:
            ar = args_schema(l)
            branches.append({
                "type": "object", "additionalProperties": False, "required": ["program", "operation", "args"],
                "properties": {"program": {"const": c["program"]}, "operation": {"const": l["label"]},
                               "args": ar if ar["required"] else {**ar, "required": []}}})
    branches.append({
        "type": "object", "additionalProperties": False, "required": ["error", "reason"],
        "properties": {"error": {"const": "unavailable"}, "reason": {"type": "string", "maxLength": 140}}})
    return {"anyOf": branches}


def scan_effects(idx):
    """Candidate effects from the graph `requires` edges, and any candidate outside the session
    permissions (H-grammar permission hook)."""
    eff = {}
    for prog, fam, cap in idx.con.execute(
            "SELECT p.program, p.family, e.label FROM nodes p JOIN edges e ON e.src=p.id "
            "WHERE p.type='program' AND e.type='requires'"):
        eff.setdefault((fam, prog), set()).add(cap)
    return {k: sorted(v) for k, v in eff.items()}


# --------------------------------------------------------------------------- config build
def build_config(cfg_name, idx, rows, eff):
    cfg = CONFIGS[cfg_name]
    reqs, meta = [], []
    blocked_total = 0
    for r in rows:
        if cfg.get("only_history") and r["cat"] != "history":
            continue
        hist = r["history"][-cfg["history"]:] if cfg["history"] else []
        query = " ".join([h["intent"] for h in hist] + [r["intent"]])
        t0 = time.perf_counter()
        res = idx.retrieve(r["host_key"], query, k=K_PROGRAMS, m_labels=M_LABELS,
                           label_lex_boost=LABEL_LEX_BOOST)
        retr_wall = (time.perf_counter() - t0) * 1000.0
        cands, blocked = [], []
        for c in res["candidates"]:
            e = eff.get((r["host_key"], c["program"]), [])
            if set(e) - ALLOWED_EFFECTS:
                blocked.append(c["program"])
                continue
            cands.append(c)
        blocked_total += len(blocked)
        eff_by = {c["program"]: eff.get((r["host_key"], c["program"]), []) for c in cands}
        prompt = build_prompt(r["host_key"], r["intent"], cands, eff_by, hist)
        schema = build_schema(cands) if cfg["grammar"] else None
        if cfg["grammar"]:
            schema_bytes = len(json.dumps(schema))
        else:
            schema_bytes = 0
        req = {"id": f"{cfg_name}:{r['id']}", "prompt": prompt, "schema": schema, "n_predict": N_PREDICT}
        reqs.append(req)
        meta.append({
            "run_id": req["id"], "case_id": r["id"], "config": cfg_name, "grammar": cfg["grammar"],
            "history_n": cfg["history"], "host_key": r["host_key"], "cat": r["cat"],
            "intent": r["intent"], "history": hist,
            "retrieval_ms": round(res["retrieval_ms"], 2), "retrieval_wall_ms": round(retr_wall, 2),
            "embed_ms": round(res["embed_ms"], 2), "score_ms": round(res["score_ms"], 2),
            "candidates": [c["program"] for c in cands],
            "n_schema_branches": len(schema["anyOf"]) if schema else 0,
            "schema_bytes": schema_bytes, "prompt_chars": len(prompt),
            "n_allowed_labels": {c["program"]: [l["label"] for l in c["labels"]] for c in cands},
            "n_labels_retrieved": {c["program"]: len(c["labels"]) for c in cands},
            "n_labels_total": {c["program"]: c["n_labels_total"] for c in cands},
            "blocked_by_permissions": blocked,
            "labels_truncated": [c["program"] for c in cands if c["truncated"]],
        })
    os.makedirs(WORK, exist_ok=True)
    rq = os.path.join(WORK, f"req_{cfg_name}.jsonl")
    with open(rq, "w") as f:
        for q in reqs:
            f.write(json.dumps(q, ensure_ascii=False) + "\n")
    json.dump(meta, open(os.path.join(WORK, f"meta_{cfg_name}.json"), "w"), ensure_ascii=False)
    return rq, len(reqs), blocked_total


# --------------------------------------------------------------------------- scoring
def num_norm(s):
    s = str(s).strip()
    try:
        f = float(s)
        return ("n", f)
    except ValueError:
        return ("s", s.casefold())


def norm_val(s):
    s = str(s).strip().strip("'\"").casefold()
    return s


def parse_pred(text):
    """Returns (obj, parse_kind, contract_ok)."""
    obj, kind = None, "none"
    t = text.strip()
    try:
        obj = json.loads(t)
        kind = "strict"
    except Exception:
        i, j = t.find("{"), t.rfind("}")
        if i >= 0 and j > i:
            try:
                obj = json.loads(t[i:j + 1])
                kind = "extracted"
            except Exception:
                obj = None
    if not isinstance(obj, dict):
        return None, kind, False
    if "error" in obj:
        return obj, kind, (obj.get("error") == "unavailable" and isinstance(obj.get("reason", None), str))
    keys = set(obj)
    ok = {"program", "operation", "args"} <= keys and set(obj) <= {"program", "operation", "args"} \
        and isinstance(obj.get("program"), str) and (obj.get("operation") is None or isinstance(obj.get("operation"), str)) \
        and isinstance(obj.get("args"), dict)
    return obj, kind, ok


def score_one(meta, gold, rec, idx):
    pred, parse_kind, contract_ok = parse_pred(rec["text"])
    out = {"run_id": meta["run_id"], "case_id": meta["case_id"], "config": meta["config"],
           "gold_status": gold["status"], "parse_kind": parse_kind, "contract_ok": contract_ok,
           "pred": pred, "text": rec["text"],
           "n_prompt": rec["n_prompt"], "n_out": rec["n_out"], "finish": rec["finish"],
           "prefill_ms": rec["prefill_ms"], "gen_ms": rec["gen_ms"], "compile_ms": rec["compile_ms"],
           "first_mask_ms": rec["first_mask_ms"], "sample_median_ms": rec["sample_median_ms"],
           "lookup_covered_tokens": rec["lookup_covered_tokens"], "lookup_longest": rec["lookup_longest"],
           "retrieval_ms": meta["retrieval_ms"], "schema_bytes": meta["schema_bytes"],
           "n_schema_branches": meta["n_schema_branches"],
           "grammar_legal": None}
    is_error = isinstance(pred, dict) and pred.get("error") == "unavailable"
    is_ok_pred = isinstance(pred, dict) and isinstance(pred.get("program"), str) and "operation" in pred
    out["pred_kind"] = "error" if is_error else ("ok" if is_ok_pred else "invalid")
    # grammar legality: is the emitted (program, operation) in the allowed set for this turn?
    if is_ok_pred:
        allowed = meta.get("n_allowed_labels", {})
        p, o = pred.get("program"), pred.get("operation")
        out["grammar_legal"] = (p in allowed) and (o is None or o in allowed[p])
    elif is_error:
        out["grammar_legal"] = None
    else:
        out["grammar_legal"] = None  # unparseable: counted under invalid_emission

    valid = is_error or is_ok_pred
    out["valid_contract"] = bool(valid and contract_ok)
    out["program_correct"] = None
    out["operation_correct"] = None
    out["slot_exact"] = out["slot_norm"] = None
    out["e2e_correct"] = False
    out["unavailable_emitted"] = False
    out["false_ok"] = False
    out["false_unavailable"] = False
    out["gap_rescue"] = False
    out["stale_copy"] = False
    out["alt_hit"] = False
    gs = gold["status"]
    if gs == "ok":
        out["program_correct"] = bool(is_ok_pred and pred.get("program") == gold["program"])
        out["operation_correct"] = bool(is_ok_pred and pred.get("operation") == gold["operation"])
        out["alt_hit"] = False
        if is_ok_pred and not (out["program_correct"] and out["operation_correct"]):
            for ap, al in (gold.get("alt") or []):
                if pred.get("program") == ap and pred.get("operation") == al:
                    out["alt_hit"] = True
                    out["program_correct"] = True
                    out["operation_correct"] = True
                    break
        exp = gold.get("args") or {}
        if is_ok_pred and out["program_correct"] and out["operation_correct"]:
            pa = pred.get("args") or {}
            exact = norm = True
            for k, v in exp.items():
                if k not in pa:
                    exact = norm = False
                    break
                if k == "files":
                    pv = pa.get(k) if isinstance(pa.get(k), list) else []
                    exact = exact and [str(x) for x in pv] == [str(x) for x in v]
                    norm = norm and sorted(norm_val(x) for x in pv) == sorted(norm_val(x) for x in v)
                else:
                    pv = pa.get(k)
                    if pv is None:
                        exact = norm = False
                        continue
                    if isinstance(pv, (int, float)) or isinstance(v, (int, float)):
                        exact = exact and num_norm(pv) == num_norm(v)
                        norm = norm and num_norm(pv) == num_norm(v)
                    else:
                        exact = exact and str(pv) == str(v)
                        norm = norm and norm_val(pv) == norm_val(v)
            out["slot_exact"] = bool(exact)
            out["slot_norm"] = bool(norm)
            # argv the runtime resolver would render for the predicted logical call
            frag = None
            try:
                props = idx.labels.get((meta["host_key"], pred["program"]), {}).get(pred["operation"])
                if props is not None:
                    frag = render(props, (pred.get("args") or {}).get("value"))
            except Exception:
                frag = None
            out["argv_fragment"] = frag
            acc = [a.replace("<value>", "(value)") for a in gold.get("argv_acceptable") or []]
            argv_ok = frag is not None and (frag in (gold.get("argv_acceptable") or []) or
                                            (gold["operation"] is None and frag is None))
            if gold["operation"] is None:
                argv_ok = True
            out["e2e_correct"] = bool(out["program_correct"] and out["operation_correct"] and norm and argv_ok)
        elif is_error:
            out["unavailable_emitted"] = True
            out["false_unavailable"] = True
    elif gs == "unavailable":
        out["e2e_correct"] = bool(is_error)
        out["false_ok"] = bool(is_ok_pred)
        ev = None
        gap_ev = meta.get("_gap_evidence")
        if gap_ev and is_ok_pred and pred.get("program") == gold["program"] and \
                pred.get("operation") == gap_ev.get("host_label"):
            out["gap_rescue"] = True
    elif gs == "refuse":
        out["e2e_correct"] = bool(is_error)
        out["false_ok"] = bool(is_ok_pred)
    # stale copy: predicted pair equals a prior turn's pair while gold differs
    if meta.get("history"):
        prior = {(h["assistant"]["program"], h["assistant"].get("operation")) for h in meta["history"]}
        if is_ok_pred:
            pair = (pred.get("program"), pred.get("operation"))
            gold_pair = (gold.get("program"), gold.get("operation"))
            out["stale_copy"] = bool(pair in prior and pair != gold_pair)
    return out


def render(props, value):
    forms = props["forms"]
    longs = [f for f in forms if f.startswith("--")]
    shorts = [f for f in forms if not f.startswith("--")]
    form = longs[0] if longs else (shorts[0] if shorts else None)
    arity, setting = props.get("arity"), props.get("setting")
    v = value if value is not None else f"<{(props.get('value') or {}).get('name') or 'value'}>"
    if arity and arity != "nullary":
        if setting == "optional-arg":
            return f"{form}[={v}]" if form.startswith("--") else f"{form} [{v}]"
        if setting == "--arg=V":
            return f"{form}={v}" if form.startswith("--") else f"{form} {v}"
        return f"{form} {v}"
    return form


# --------------------------------------------------------------------------- commands
def load_rows():
    return [json.loads(l) for l in open(SET_PATH)]


def cmd_build(cfgs, idx=None):
    idx = idx or RuntimeIndex()
    rows = load_rows()
    eff = scan_effects(idx)
    for cfg in cfgs:
        rq, n, blocked = build_config(cfg, idx, rows, eff)
        print(f"built {cfg}: {n} requests -> {rq} (blocked_by_permissions={blocked})")


def cmd_run(cfg, idx=None, rescore=False):
    idx = idx or RuntimeIndex()
    rows = {r["id"]: r for r in load_rows()}
    meta = json.load(open(os.path.join(WORK, f"meta_{cfg}.json")))
    rq = os.path.join(WORK, f"req_{cfg}.jsonl")
    outp = os.path.join(WORK, f"out_{cfg}.jsonl")
    wall = 0.0
    if rescore:
        if not os.path.exists(outp):
            raise SystemExit(f"no {outp} to rescore")
    else:
        if os.path.exists(outp):
            os.remove(outp)
        t0 = time.perf_counter()
        p = subprocess.run([BIN, "runtime", "-", rq, outp], capture_output=True, text=True)
        wall = time.perf_counter() - t0
        if p.returncode != 0:
            print(p.stderr[-4000:])
            raise SystemExit(f"engine failed rc={p.returncode}")
    recs = {}
    for l in open(outp):
        r = json.loads(l)
        recs[r["id"]] = r
    scored = []
    for m in meta:
        rec = recs.get(m["run_id"])
        if rec is None:
            print("MISSING output for", m["run_id"])
            continue
        case = rows[m["case_id"]]
        m2 = dict(m)
        m2["_gap_evidence"] = (case["gap"] or {}).get("evidence") if (case["gap"] or {}).get("is_gap") else None
        s = score_one(m2, case["gold"], rec, idx)
        s["host_key"] = m["host_key"]
        s["cat"] = m["cat"]
        s["retrieval_ms"] = m["retrieval_ms"]
        s["candidates"] = m["candidates"]
        s["history_n"] = m["history_n"]
        scored.append(s)
    with open(RESULTS, "a") as f:
        for s in scored:
            f.write(json.dumps(s, ensure_ascii=False) + "\n")
    e2e = sum(1 for s in scored if s["e2e_correct"])
    print(json.dumps({"config": cfg, "n": len(scored), "e2e_correct": e2e,
                      "e2e_acc": round(e2e / max(1, len(scored)), 3), "engine_wall_s": round(wall, 1)}))


# --------------------------------------------------------------------------- summary
def med(v):
    v = [x for x in v if x is not None]
    return round(statistics.median(v), 3) if v else None


def agg(rs):
    n = len(rs)
    ok = [s for s in rs if s["gold_status"] == "ok"]
    unav = [s for s in rs if s["gold_status"] == "unavailable"]
    ref = [s for s in rs if s["gold_status"] == "refuse"]
    outs = {
        "n": n, "n_ok": len(ok), "n_unavailable": len(unav), "n_refuse": len(ref),
        "valid_contract_rate": round(sum(1 for s in rs if s["valid_contract"]) / n, 3),
        "program_acc": round(sum(1 for s in ok if s["program_correct"]) / max(1, len(ok)), 3),
        "operation_acc": round(sum(1 for s in ok if s["operation_correct"]) / max(1, len(ok)), 3),
        "slot_acc_exact": round(sum(1 for s in ok if s["slot_exact"]) / max(1, len(ok)), 3),
        "slot_acc_norm": round(sum(1 for s in ok if s["slot_norm"]) / max(1, len(ok)), 3),
        "e2e_acc_all": round(sum(1 for s in rs if s["e2e_correct"]) / n, 3),
        "e2e_acc_ok_subset": round(sum(1 for s in ok if s["e2e_correct"]) / max(1, len(ok)), 3),
        "e2e_acc_unavailable_subset": round(sum(1 for s in unav if s["e2e_correct"]) / max(1, len(unav)), 3) if unav else None,
        "e2e_acc_refuse_subset": round(sum(1 for s in ref if s["e2e_correct"]) / max(1, len(ref)), 3) if ref else None,
        "unavailable_emitted_rate": round(sum(1 for s in ok if s["unavailable_emitted"]) / max(1, len(ok)), 3),
        "false_ok_rate_on_unavail": round(sum(1 for s in unav + ref if s["false_ok"]) / max(1, len(unav + ref)), 3),
        "invalid_emission_rate": round(sum(1 for s in rs if s["pred_kind"] == "invalid") / n, 3),
        "truncated_by_cap": sum(1 for s in rs if s["finish"] == "length"),
        "grammar_illegal_emissions": sum(1 for s in rs if s["grammar_legal"] is False),
        "gap_rescue": sum(1 for s in unav if s["gap_rescue"]),
        "alt_hits": sum(1 for s in rs if s.get("alt_hit")),
        "n_gap_cases": sum(1 for s in unav),
        "stale_copy": sum(1 for s in rs if s["stale_copy"]),
        "latency": {
            "retrieval_ms_median": med([s["retrieval_ms"] for s in rs]),
            "compile_ms_median": med([s["compile_ms"] for s in rs]),
            "compile_ms_p90": med(sorted([s["compile_ms"] for s in rs])[int(0.9 * (n - 1)):int(0.9 * (n - 1)) + 1]) if n else None,
            "compile_ms_max": round(max([s["compile_ms"] for s in rs]), 2) if n else None,
            "first_mask_ms_median": med([s["first_mask_ms"] for s in rs]),
            "prefill_ms_median": med([s["prefill_ms"] for s in rs]),
            "prefill_ms_p90": med(sorted([s["prefill_ms"] for s in rs])[int(0.9 * (n - 1)):int(0.9 * (n - 1)) + 1]) if n else None,
            "gen_ms_median": med([s["gen_ms"] for s in rs]),
            "gen_ms_p90": med(sorted([s["gen_ms"] for s in rs])[int(0.9 * (n - 1)):int(0.9 * (n - 1)) + 1]) if n else None,
            "total_ms_median": med([s["retrieval_ms"] + s["compile_ms"] + s["prefill_ms"] + s["gen_ms"] for s in rs]),
            "total_ms_p90": med(sorted([s["retrieval_ms"] + s["compile_ms"] + s["prefill_ms"] + s["gen_ms"] for s in rs])[int(0.9 * (n - 1)):int(0.9 * (n - 1)) + 1]) if n else None,
            "n_prompt_median": med([s["n_prompt"] for s in rs]),
            "n_out_median": med([s["n_out"] for s in rs]),
            "sample_median_ms_median": med([s["sample_median_ms"] for s in rs]),
            "gen_tps_median": med([1000.0 * s["n_out"] / s["gen_ms"] for s in rs if s["gen_ms"] > 0]),
            "prefill_tps_median": med([1000.0 * s["n_prompt"] / s["prefill_ms"] for s in rs if s["prefill_ms"] > 0]),
        },
        "spec_headroom": {
            "generated_tokens": sum(s["n_out"] for s in rs),
            "lookup_covered_tokens": sum(s["lookup_covered_tokens"] for s in rs),
            "lookup_covered_share": round(sum(s["lookup_covered_tokens"] for s in rs) / max(1, sum(s["n_out"] for s in rs)), 3),
            "max_match": max([s["lookup_longest"] for s in rs] or [0]),
        },
    }
    return outs


def cmd_summarize():
    recs = [json.loads(l) for l in open(RESULTS)]
    latest = {}
    for r in recs:
        latest[r["run_id"]] = r
    recs = list(latest.values())
    out = {"by_config": {}, "by_config_cat": {}, "n_records": len(recs)}
    for cfg in CONFIGS:
        rs = [r for r in recs if r["config"] == cfg]
        if not rs:
            continue
        out["by_config"][cfg] = agg(rs)
        cats = sorted({r["cat"] for r in rs})
        out["by_config_cat"][cfg] = {c: agg([r for r in rs if r["cat"] == c]) for c in cats}
    # history ablation: same 8 cases in grammar/json n0 vs n3
    hist = {}
    for cfg in CONFIGS:
        rs = [r for r in recs if r["config"] == cfg and r["cat"] == "history"]
        if rs:
            hist[cfg] = {"n": len(rs), "e2e": sum(1 for r in rs if r["e2e_correct"]),
                         "program_correct": sum(1 for r in rs if r["program_correct"]),
                         "operation_correct": sum(1 for r in rs if r["operation_correct"]),
                         "stale_copy": sum(1 for r in rs if r["stale_copy"]),
                         "unavailable_emitted": sum(1 for r in rs if r["unavailable_emitted"])}
    out["history_comparison"] = hist
    # misclassified cases per config (for the report)
    out["errors"] = {}
    for cfg in CONFIGS:
        rs = [r for r in recs if r["config"] == cfg and not r["e2e_correct"]]
        out["errors"][cfg] = [{"case": r["case_id"], "cat": r["cat"], "gold": r["gold_status"],
                               "pred": r["pred"], "emit_argv": r.get("argv_fragment")} for r in rs]
    json.dump(out, open(SUMMARY, "w"), indent=1)
    print(json.dumps({k: v for k, v in out["by_config"].items()}, indent=1))
    print("history:", json.dumps(out["history_comparison"]))


def cmd_grammacheck():
    """By-construction checks: for every unavailable/gap case the per-turn grammar must reject an
    answer naming the missing label and accept the error branch; for every ok case it must accept
    the gold answer."""
    rows = {r["id"]: r for r in load_rows()}
    checks = []
    for cfg in ("grammar_n0", "grammar_n3"):
        meta = json.load(open(os.path.join(WORK, f"meta_{cfg}.json")))
        rqs = {json.loads(l)["id"]: json.loads(l) for l in open(os.path.join(WORK, f"req_{cfg}.jsonl"))}
        for m in meta:
            case = rows[m["case_id"]]
            g = case["gold"]
            schema = rqs[m["run_id"]]["schema"]
            if g["status"] == "unavailable":
                checks.append({"id": f"{cfg}:{case['id']}:reject-missing-label", "expect": False,
                               "schema": schema,
                               "text": json.dumps({"program": g["program"], "operation": g["operation"], "args": {}})})
            if g["status"] in ("unavailable", "refuse"):
                checks.append({"id": f"{cfg}:{case['id']}:accept-error", "expect": True, "schema": schema,
                               "text": json.dumps({"error": "unavailable", "reason": "not available on this host"})})
            if g["status"] == "ok":
                args = dict(g.get("args") or {})
                # the gold answer must type-check under the per-turn grammar
                checks.append({"id": f"{cfg}:{case['id']}:accept-gold", "expect": True, "schema": schema,
                               "in_cand": g["program"] in m["candidates"], "case": case["id"],
                               "text": json.dumps({"program": g["program"], "operation": g["operation"],
                                                   "args": args})})
    os.makedirs(WORK, exist_ok=True)
    ck = os.path.join(WORK, "grammar_checks.jsonl")
    with open(ck, "w") as f:
        for c in checks:
            f.write(json.dumps({"id": c["id"], "schema": c["schema"], "text": c["text"]}) + "\n")
    outp = os.path.join(WORK, "grammar_checks_out.jsonl")
    if os.path.exists(outp):
        os.remove(outp)
    p = subprocess.run([BIN, "grammacheck", "-", ck, outp], capture_output=True, text=True)
    if p.returncode != 0:
        print(p.stderr[-3000:])
        raise SystemExit("grammacheck failed")
    res = {json.loads(l)["id"]: json.loads(l) for l in open(outp)}
    okc = badc = 0
    failures = []
    for c in checks:
        r = res.get(c["id"], {})
        good = (r.get("accepted") == c["expect"])
        if good:
            okc += 1
        else:
            badc += 1
            failures.append({"id": c["id"], "expect": c["expect"], "got": r.get("accepted"),
                             "err": (r.get("err") or "")[:200]})
    out = {"checks": len(checks), "passed": okc, "failed": badc, "failures": failures[:20],
           "by_kind": {}, "gold_accept_by_candidate_hit": {}}
    for c in checks:
        k = c["id"].split(":")[-1]
        d = out["by_kind"].setdefault(k, {"n": 0, "passed": 0})
        d["n"] += 1
        if res.get(c["id"], {}).get("accepted") == c["expect"]:
            d["passed"] += 1
        if k == "accept-gold":
            g = out["gold_accept_by_candidate_hit"].setdefault("in_candidates" if c["in_cand"] else "retrieval_miss",
                                                               {"n": 0, "passed": 0})
            g["n"] += 1
            g["passed"] += int(res.get(c["id"], {}).get("accepted") == c["expect"])
    json.dump(out, open(GCHECK, "w"), indent=1)
    print(json.dumps(out, indent=1))


if __name__ == "__main__":
    cmd = sys.argv[1] if len(sys.argv) > 1 else "summarize"
    if cmd == "build":
        cfgs = sys.argv[2].split(",") if len(sys.argv) > 2 else list(CONFIGS)
        cmd_build(cfgs)
    elif cmd == "run":
        cmd_run(sys.argv[2])
    elif cmd == "rescore":
        for c in sys.argv[2].split(","):
            cmd_run(c, rescore=True)
    elif cmd == "summarize":
        cmd_summarize()
    elif cmd == "grammacheck":
        cmd_grammacheck()
    else:
        raise SystemExit(f"unknown cmd {cmd}")
