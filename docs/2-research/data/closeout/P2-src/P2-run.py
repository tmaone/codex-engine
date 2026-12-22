#!/usr/bin/env python3
"""P2 — decode the 200-prompt set under a GBNF grammar and score every prompt.

Targets:
  intentframe : grammar R2-intentframe.gbnf, schema R2-schema-intentframe.json
  contract    : grammar R2-contract.gbnf,    schema R2-schema-contract.json

Transport: llama-server POST /completion (one slot, one request at a time,
cache_prompt=false so every prompt is fully evaluated), greedy sampling
(temperature 0, seed 42), explicit no-think chat template (enable_thinking
false -> assistant turn is prefilled with '<think>\\n\\n</think>\\n\\n').

Resumable: rows already present in --out (by id) are skipped.
Usage: python3 P2-run.py --target intentframe --port 8087 --out P2-if.jsonl \
                         --n-predict 224 --dataset P2-dataset.jsonl
"""
import argparse
import json
import os
import socket
import time
import urllib.error
import urllib.request

import importlib.util

HERE = os.path.dirname(os.path.abspath(__file__))
_spec = importlib.util.spec_from_file_location("p2validate", os.path.join(HERE, "P2-validate.py"))
p2validate = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(p2validate)
validate = p2validate.validate

DATA = "/Users/mds/codex-engine/docs/2-research/data"

SYSTEM = {
    "intentframe": (
        "You convert a file-operation request into one IntentFrame JSON object. "
        "Emit only the JSON. Fields: goal (one of enumerate, move, copy, transform, import, "
        "trash, verify, install, unknown); objects (array of at most 4 items, each "
        "{role: objects|destination|constraints|success|fallback, span:{start,end}, literal, "
        "candidates}); destination ({span:{start,end}} or null); constraints (array of at most "
        "1 item {key: by|chunk|format|since|until, value}); success; fallback; confidence "
        "(0..1). literal and candidates hold exact substrings of the request; span offsets "
        "are character offsets into the user request."
    ),
    "contract": (
        "You convert a file-operation request into one Contract execution plan as a JSON "
        "object. Emit only the JSON. Fields: id (uuidv7 string); from (user|agent|session|"
        "cron|tui|mcp); nodes (array of at most 2 execution nodes, each with id, kind and "
        "that kind's required parameters, e.g. cell needs path, tool needs bin and argv, "
        "report needs format, assert needs check); mode (dry-run|check|apply); optional "
        "verbosity, priority, deadline, wait, report, rollback, postconditions, satisfiable, "
        "secrets, annotations. Never repeat a node."
    ),
}
TEMPLATE = "<|im_start|>system\n{system}<|im_end|>\n<|im_start|>user\n{user}<|im_end|>\n<|im_start|>assistant\n<think>\n\n</think>\n\n"


def render(system, user):
    return TEMPLATE.format(system=system, user=user)


def post(port, body, timeout=240):
    req = urllib.request.Request(
        f"http://127.0.0.1:{port}/completion",
        data=json.dumps(body).encode(),
        headers={"Content-Type": "application/json"},
    )
    t0 = time.time()
    with urllib.request.urlopen(req, timeout=timeout) as r:
        return json.loads(r.read()), (time.time() - t0) * 1000


# ---------------------------------------------------------------- non-emptiness

def if_flags(doc):
    objects = doc.get("objects") or []
    bound = [o for o in objects if isinstance(o, dict) and ((o.get("literal") or "").strip() or o.get("candidates"))]
    return {
        "n_objects": len(objects),
        "n_bound_objects": len(bound),
        "n_constraints": len(doc.get("constraints") or []),
        "non_empty": len(bound) >= 1,
        "structural_non_empty": len(objects) >= 1,
    }


NODE_META_KEYS = {"id", "kind"}


def contract_flags(doc):
    nodes = doc.get("nodes") or []
    bound = []
    for n in nodes:
        if not isinstance(n, dict):
            continue
        if any(v not in (None, "", [], {}) for k, v in n.items() if k not in NODE_META_KEYS):
            bound.append(n)
    kinds = {}
    for n in nodes:
        if isinstance(n, dict):
            kinds[str(n.get("kind"))] = kinds.get(str(n.get("kind")), 0) + 1
    return {
        "n_nodes": len(nodes),
        "n_bound_nodes": len(bound),
        "node_kinds": kinds,
        "non_empty": len(nodes) >= 1 and len(bound) >= 1,
        "structural_non_empty": len(nodes) >= 1,
    }


# ---------------------------------------------------------------- slot extraction

def span_text(prompt, span):
    try:
        s, e = int(span.get("start")), int(span.get("end"))
    except Exception:
        return None, False
    if 0 <= s <= e <= len(prompt):
        return prompt[s:e], True
    return None, False


def if_slots(doc, prompt, gold):
    """Extract the slots an IntentFrame can carry, plus span quality metrics."""
    objects = [o for o in (doc.get("objects") or []) if isinstance(o, dict)]
    by_role = {}
    for o in objects:
        by_role.setdefault(str(o.get("role")), []).append(o)

    def vals(items, allow_span=True):
        out = []
        for o in items:
            if (o.get("literal") or "").strip():
                out.append(o["literal"].strip())
            for c in (o.get("candidates") or []):
                if isinstance(c, str) and c.strip():
                    out.append(c.strip())
            if allow_span and o.get("span"):
                t, ok = span_text(prompt, o["span"])
                if ok and t:
                    out.append(t.strip())
        return out

    src_vals = vals(by_role.get("objects", []))
    dst_vals = vals(by_role.get("destination", []))
    if doc.get("destination") and isinstance(doc["destination"], dict) and doc["destination"].get("span"):
        t, ok = span_text(prompt, doc["destination"]["span"])
        if ok and t:
            dst_vals.append(t.strip())
    con_objs = vals(by_role.get("constraints", []))
    constraints = [c for c in (doc.get("constraints") or []) if isinstance(c, dict)]

    span_stats = {"items_with_literal": 0, "span_exact": 0, "span_in_range": 0, "span_mismatch_examples": []}
    for o in objects:
        lit = (o.get("literal") or "").strip()
        if not lit:
            continue
        span_stats["items_with_literal"] += 1
        t, ok = span_text(prompt, o.get("span") or {})
        if ok:
            span_stats["span_in_range"] += 1
            if t == lit:
                span_stats["span_exact"] += 1
            elif len(span_stats["span_mismatch_examples"]) < 3:
                span_stats["span_mismatch_examples"].append({"literal": lit[:40], "span_text": (t or "")[:40]})
        elif len(span_stats["span_mismatch_examples"]) < 3:
            span_stats["span_mismatch_examples"].append({"literal": lit[:40], "span": o.get("span")})

    return {
        "goal": doc.get("goal"),
        "source_vals": src_vals[:12],
        "destination_vals": dst_vals[:12],
        "constraint_objs": con_objs[:8],
        "constraints": [{"key": c.get("key"), "value": c.get("value")} for c in constraints][:8],
        "span_stats": span_stats,
    }


def contract_slots(doc):
    nodes = [n for n in (doc.get("nodes") or []) if isinstance(n, dict)]
    paths, strings = [], []
    limit_vals = []
    for n in nodes:
        if isinstance(n.get("path"), str) and n["path"].strip():
            paths.append(n["path"].strip())
        if isinstance(n.get("bin"), str) and n["bin"].strip():
            strings.append(n["bin"].strip())
        if isinstance(n.get("argv"), list):
            for a in n["argv"]:
                if isinstance(a, str) and a.strip():
                    strings.append(a.strip())
        for k in ("until", "check", "over", "if", "postcondition", "label", "when"):
            if isinstance(n.get(k), str) and n[k].strip():
                strings.append(n[k].strip())
        if isinstance(n.get("limit"), int):
            limit_vals.append(n["limit"])
        for b in (n.get("branches") or []):
            if isinstance(b, dict) and isinstance(b.get("path"), str):
                paths.append(b["path"].strip())
    return {
        "mode": doc.get("mode"),
        "paths": paths[:12],
        "strings": list(dict.fromkeys(strings))[:24],
        "limits": limit_vals,
    }


def match(goldval, vals):
    """True if any extracted value equals or contains the gold value."""
    if goldval is None:
        return None
    g = str(goldval)
    return any(v == g or g in v for v in vals)


def score_if(slots, gold):
    out = {}
    out["intent"] = (slots["goal"] == gold["intent"]) if gold["intent"] else None
    out["source"] = match(gold["source"], slots["source_vals"])
    out["destination"] = match(gold["destination"], slots["destination_vals"]) if gold["destination"] else None
    if gold["ckey"]:
        got = next((c for c in slots["constraints"] if c.get("key") == gold["ckey"]), None)
        out["ckey"] = got is not None
        out["cvalue"] = bool(got and str(got.get("value", "")).strip() == str(gold["cvalue"]))
    else:
        out["ckey"] = None
        out["cvalue"] = None
    pool = list(slots["source_vals"]) + list(slots["destination_vals"]) + list(slots["constraint_objs"]) + \
        [str(c.get("value")) for c in slots["constraints"]]
    out["pattern"] = match(gold["pattern"], pool)
    out["mode"] = None   # not expressible in IntentFrame
    out["limit"] = None  # not expressible in IntentFrame
    return out


def score_contract(slots, gold):
    out = {}
    out["intent"] = None  # not expressible as an intent verb in Contract
    out["source"] = match(gold["source"], slots["paths"] + slots["strings"])
    out["destination"] = match(gold["destination"], slots["paths"] + slots["strings"]) if gold["destination"] else None
    out["ckey"] = None
    out["cvalue"] = None
    out["pattern"] = match(gold["pattern"], slots["paths"] + slots["strings"])
    out["mode"] = (slots["mode"] == gold["mode"]) if gold["mode"] else None
    out["limit"] = (gold["limit"] in slots["limits"]) if gold["limit"] else None
    return out


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--target", required=True, choices=["intentframe", "contract"])
    ap.add_argument("--port", type=int, default=8087)
    ap.add_argument("--out", required=True)
    ap.add_argument("--dataset", default=os.path.join(HERE, "P2-dataset.jsonl"))
    ap.add_argument("--n-predict", type=int, default=None)
    ap.add_argument("--max-rows", type=int, default=None)
    ap.add_argument("--timeout", type=float, default=240.0)
    ap.add_argument("--model", default="")
    args = ap.parse_args()

    n_predict = args.n_predict or (224 if args.target == "intentframe" else 320)
    schema_path = os.path.join(DATA, "R2-schema-intentframe.json" if args.target == "intentframe"
                               else "R2-schema-contract.json")
    gbnf_path = os.path.join(DATA, "R2-intentframe.gbnf" if args.target == "intentframe"
                             else "R2-contract.gbnf")
    schema = json.load(open(schema_path))
    grammar = open(gbnf_path).read()
    rows = [json.loads(l) for l in open(args.dataset)]

    done = set()
    if os.path.exists(args.out):
        for l in open(args.out):
            try:
                done.add(json.loads(l)["id"])
            except Exception:
                pass

    meta = {
        "target": args.target, "model": args.model, "n_predict": n_predict,
        "temperature": 0.0, "seed": 42, "grammar": gbnf_path, "grammar_bytes": len(grammar),
        "schema": schema_path, "template": TEMPLATE, "system": SYSTEM[args.target],
        "started": time.strftime("%Y-%m-%dT%H:%M:%S"), "loadavg_start": os.getloadavg(),
    }
    print(json.dumps({"meta": meta}))

    with open(args.out, "a") as f:
        written = 0
        for row in rows:
            if row["id"] in done:
                continue
            if args.max_rows and written >= args.max_rows:
                break
            prompt = render(SYSTEM[args.target], row["prompt"])
            rec = {"id": row["id"], "target": args.target, "prompt": row["prompt"],
                   "gold": row["gold"], "n_predict": n_predict, "loadavg": os.getloadavg()}
            try:
                resp, ms = post(args.port, {
                    "prompt": prompt, "grammar": grammar, "n_predict": n_predict,
                    "temperature": 0.0, "seed": 42, "top_k": 1, "cache_prompt": False,
                }, timeout=args.timeout)
                raw = resp.get("content", "")
                rec.update({
                    "raw": raw, "stop_type": resp.get("stop_type"),
                    "truncated_flag": resp.get("truncated"),
                    "tokens_predicted": resp.get("tokens_predicted"),
                    "tokens_evaluated": resp.get("tokens_evaluated"),
                    "latency_ms": round(ms, 1),
                    "decode_ms": round(resp["timings"]["predicted_ms"], 1),
                    "prompt_ms": round(resp["timings"]["prompt_ms"], 1),
                    "ms_per_token": round(resp["timings"]["predicted_per_token_ms"], 2),
                })
                rec["finish_reason"] = "length" if resp.get("stop_type") == "limit" else str(resp.get("stop_type"))
                try:
                    doc = json.loads(raw)
                    rec["parsed"] = True
                except Exception as e:
                    doc = None
                    rec["parsed"] = False
                    rec["parse_error"] = str(e)[:200]
                if doc is not None:
                    errs = validate(doc, schema)
                    rec["schema_valid"] = len(errs) == 0
                    rec["schema_errors"] = [f"{p}: {m}" for p, m in errs[:5]]
                    rec["n_schema_errors"] = len(errs)
                    flags = if_flags(doc) if args.target == "intentframe" else contract_flags(doc)
                    rec.update(flags)
                    if args.target == "intentframe":
                        slots = if_slots(doc, row["prompt"], row["gold"])
                        rec["slots"] = slots
                        rec["field_ok"] = score_if(slots, row["gold"])
                        rec["confidence"] = doc.get("confidence")
                    else:
                        slots = contract_slots(doc)
                        rec["slots"] = slots
                        rec["field_ok"] = score_contract(slots, row["gold"])
                        rec["uuid_id"] = doc.get("id")
                        rec["from"] = doc.get("from")
                else:
                    rec["schema_valid"] = False
                    rec["non_empty"] = False
                    rec["schema_errors"] = ["unparseable"]
            except (socket.timeout, TimeoutError, urllib.error.URLError, urllib.error.HTTPError, OSError) as e:
                rec.update({"error": f"{type(e).__name__}: {e}"[:300], "schema_valid": False,
                            "non_empty": False, "parsed": False, "finish_reason": "error",
                            "latency_ms": round(ms, 1) if 'ms' in dir() else None})
            f.write(json.dumps(rec, ensure_ascii=False) + "\n")
            f.flush()
            written += 1
            if written % 10 == 0:
                print(f"{args.target} {written} done; last={row['id']} valid={rec.get('schema_valid')} "
                      f"stop={rec.get('finish_reason')} ms={rec.get('latency_ms')}", flush=True)
    print(json.dumps({"done": args.target, "loadavg_end": os.getloadavg(),
                      "finished": time.strftime("%Y-%m-%dT%H:%M:%S")}))


if __name__ == "__main__":
    main()
