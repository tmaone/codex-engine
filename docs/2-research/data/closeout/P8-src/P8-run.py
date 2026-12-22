#!/usr/bin/env python3
"""P8 — run the P2 200-prompt dataset against the P8 grammars.

Variants (all greedy, temperature 0, seed 42, no-think template, cache_prompt false):
  if_compact        R2 IntentFrame schema, compact-whitespace GBNF  (space ::= "")
  if_tight          tight IntentFrame schema (2 objects, 2 candidates, 48/32-char
                    strings), R2-compatible subset, compact GBNF
  if_flat           flat IntentFrame schema (8 scalar slots, no objects array), compact GBNF
  contract_compact  R2 Contract schema, compact-whitespace GBNF

Reuses P2's validators, slot extractors and scorers (imported from P2-src).
Concurrent requests against a multi-slot llama-server (-np N); --concurrency N.
Resumable by id. Writes one JSON record per prompt.
"""
import argparse
import importlib.util
import json
import os
import socket
import threading
import time
import urllib.error
import urllib.request
from concurrent.futures import ThreadPoolExecutor

HERE = os.path.dirname(os.path.abspath(__file__))
P2SRC = "/Users/mds/.hermes/cache/scratch/closeout-P2"
DATA = "/Users/mds/codex-engine/docs/2-research/data"


def _load(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    m = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(m)
    return m


p2run = _load("p2run", os.path.join(P2SRC, "P2-run.py"))
p2val = _load("p2val", os.path.join(P2SRC, "P2-validate.py"))
validate = p2val.validate

IF_SYSTEM = p2run.SYSTEM["intentframe"]
CONTRACT_SYSTEM = p2run.SYSTEM["contract"]
TEMPLATE = p2run.TEMPLATE

TIGHT_SYSTEM = (
    "You convert a file-operation request into one IntentFrame JSON object. "
    "Emit only the JSON. Fields: goal (one of enumerate, move, copy, transform, import, "
    "trash, verify, install, unknown); objects (array of at most 2 items, each "
    "{role: objects|destination|constraints|success|fallback, span:{start,end}, literal, "
    "candidates}); destination ({span:{start,end}} or null); constraints (array of at most "
    "1 item {key: by|chunk|format|since|until, value}); success; fallback; confidence "
    "(0..1). literal and candidates hold exact substrings of the request, at most 48 "
    "characters, at most 2 candidates; span offsets are character offsets into the user "
    "request."
)
FLAT_SYSTEM = (
    "You convert a file-operation request into one IntentFrame JSON object. Emit only the JSON. "
    "Fields: goal (one of enumerate, move, copy, transform, import, trash, verify, install, "
    "unknown); source (exact substring of the request naming the source path, or null); "
    "destination (exact substring naming the destination path, or null); pattern (the file "
    "glob, e.g. *.csv, or null); constraint ({key: by|chunk|format|since|until, value} or "
    "null); mode (dry-run|check|apply or null); limit (integer or null); confidence (0..1)."
)

VARIANTS = {
    "if_compact": {"schema": os.path.join(DATA, "R2-schema-intentframe.json"),
                   "gbnf": os.path.join(HERE, "P8-if_pretty-compact.gbnf"),
                   "system": IF_SYSTEM, "scorer": "intentframe", "r2_schema": None},
    "if_tight": {"schema": os.path.join(HERE, "P8-schema-if-tight.json"),
                 "gbnf": os.path.join(HERE, "P8-if_tight-compact.gbnf"),
                 "system": TIGHT_SYSTEM, "scorer": "intentframe",
                 "r2_schema": os.path.join(DATA, "R2-schema-intentframe.json")},
    "if_flat": {"schema": os.path.join(HERE, "P8-schema-if-flat.json"),
                "gbnf": os.path.join(HERE, "P8-if_flat-compact.gbnf"),
                "system": FLAT_SYSTEM, "scorer": "flat", "r2_schema": None},
    "contract_compact": {"schema": os.path.join(DATA, "R2-schema-contract.json"),
                         "gbnf": os.path.join(HERE, "P8-contract-compact.gbnf"),
                         "system": CONTRACT_SYSTEM, "scorer": "contract", "r2_schema": None},
}

_LOCK = threading.Lock()


def post(port, body, timeout=300):
    req = urllib.request.Request(
        f"http://127.0.0.1:{port}/completion",
        data=json.dumps(body).encode(),
        headers={"Content-Type": "application/json"},
    )
    t0 = time.time()
    with urllib.request.urlopen(req, timeout=timeout) as r:
        return json.loads(r.read()), (time.time() - t0) * 1000


# ---------------------------------------------------------------- flat scoring

def flat_flags(doc):
    filled = [k for k in ("source", "destination", "pattern") if isinstance(doc.get(k), str) and doc[k].strip()]
    con = doc.get("constraint")
    if isinstance(con, dict):
        filled.append("constraint")
    return {"n_objects": 0, "non_empty": len(filled) >= 1, "structural_non_empty": len(filled) >= 1,
            "filled_slots": filled}


def flat_slots(doc):
    con = doc.get("constraint") if isinstance(doc.get("constraint"), dict) else None
    return {
        "goal": doc.get("goal"),
        "source_vals": [doc["source"].strip()] if isinstance(doc.get("source"), str) and doc["source"].strip() else [],
        "destination_vals": [doc["destination"].strip()] if isinstance(doc.get("destination"), str) and doc["destination"].strip() else [],
        "pattern_vals": [doc["pattern"].strip()] if isinstance(doc.get("pattern"), str) and doc["pattern"].strip() else [],
        "constraints": [{"key": con.get("key"), "value": con.get("value")}] if con else [],
        "mode": doc.get("mode"),
        "limit": doc.get("limit") if isinstance(doc.get("limit"), int) else None,
    }


def score_flat(slots, gold):
    out = {}
    out["intent"] = (slots["goal"] == gold["intent"]) if gold["intent"] else None
    out["source"] = p2run.match(gold["source"], slots["source_vals"])
    out["destination"] = p2run.match(gold["destination"], slots["destination_vals"]) if gold["destination"] else None
    out["pattern"] = p2run.match(gold["pattern"], slots["pattern_vals"] + slots["source_vals"] + slots["destination_vals"])
    if gold["ckey"]:
        got = next((c for c in slots["constraints"] if c.get("key") == gold["ckey"]), None)
        out["ckey"] = got is not None
        out["cvalue"] = bool(got and str(got.get("value", "")).strip() == str(gold["cvalue"]))
    else:
        out["ckey"] = None
        out["cvalue"] = None
    out["mode"] = (slots["mode"] == gold["mode"]) if gold["mode"] else None
    out["limit"] = (slots["limit"] == gold["limit"]) if gold["limit"] is not None else None
    return out


# ---------------------------------------------------------------- one prompt

def run_one(row, v, cfg, schema, schema_r2, grammar, n_predict, port, timeout, stop=None):
    rec = {"id": row["id"], "target": v, "prompt": row["prompt"], "gold": row["gold"],
           "n_predict": n_predict, "loadavg": list(os.getloadavg())}
    prompt = TEMPLATE.format(system=cfg["system"], user=row["prompt"])
    body = {"prompt": prompt, "grammar": grammar, "n_predict": n_predict,
            "temperature": 0.0, "seed": 42, "top_k": 1, "cache_prompt": False}
    if stop:
        body["stop"] = stop
    ms = None
    try:
        resp, ms = post(port, body, timeout=timeout)
        raw = resp.get("content", "")
        rec.update({
            "raw": raw, "stop_type": resp.get("stop_type"), "truncated_flag": resp.get("truncated"),
            "tokens_predicted": resp.get("tokens_predicted"), "tokens_evaluated": resp.get("tokens_evaluated"),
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
            if schema_r2 is not None:
                rec["schema_valid_r2"] = len(validate(doc, schema_r2)) == 0
            sc = cfg["scorer"]
            if sc == "flat":
                rec.update(flat_flags(doc))
                slots = flat_slots(doc)
                rec["slots"] = slots
                rec["field_ok"] = score_flat(slots, row["gold"])
            elif sc == "intentframe":
                rec.update(p2run.if_flags(doc))
                slots = p2run.if_slots(doc, row["prompt"], row["gold"])
                rec["slots"] = slots
                rec["field_ok"] = p2run.score_if(slots, row["gold"])
                rec["confidence"] = doc.get("confidence")
            else:
                rec.update(p2run.contract_flags(doc))
                slots = p2run.contract_slots(doc)
                rec["slots"] = slots
                rec["field_ok"] = p2run.score_contract(slots, row["gold"])
                rec["uuid_id"] = doc.get("id")
                rec["from"] = doc.get("from")
        else:
            rec["schema_valid"] = False
            rec["non_empty"] = False
            rec["schema_errors"] = ["unparseable"]
    except (socket.timeout, TimeoutError, urllib.error.URLError, urllib.error.HTTPError, OSError) as e:
        rec.update({"error": f"{type(e).__name__}: {e}"[:300], "schema_valid": False,
                    "non_empty": False, "parsed": False, "finish_reason": "error",
                    "latency_ms": round(ms, 1) if ms is not None else None})
    return rec


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--variant", required=True, choices=sorted(VARIANTS))
    ap.add_argument("--port", type=int, default=8090)
    ap.add_argument("--out", required=True)
    ap.add_argument("--dataset", default=os.path.join(DATA, "closeout/P2-dataset.jsonl"))
    ap.add_argument("--n-predict", type=int, default=1024)
    ap.add_argument("--concurrency", type=int, default=1)
    ap.add_argument("--max-rows", type=int, default=None)
    ap.add_argument("--timeout", type=float, default=300.0)
    ap.add_argument("--model", default="")
    ap.add_argument("--stop", default=None, help="JSON list of stop strings")
    args = ap.parse_args()

    cfg = VARIANTS[args.variant]
    schema = json.load(open(cfg["schema"]))
    schema_r2 = json.load(open(cfg["r2_schema"])) if cfg["r2_schema"] else None
    grammar = open(cfg["gbnf"]).read()
    rows = [json.loads(l) for l in open(args.dataset)]
    stop = json.loads(args.stop) if args.stop else None

    done = set()
    if os.path.exists(args.out):
        for l in open(args.out):
            try:
                done.add(json.loads(l)["id"])
            except Exception:
                pass
    todo = [r for r in rows if r["id"] not in done]
    if args.max_rows:
        todo = todo[:args.max_rows]

    meta = {"variant": args.variant, "model": args.model, "n_predict": args.n_predict,
            "concurrency": args.concurrency, "grammar": cfg["gbnf"], "grammar_bytes": len(grammar),
            "schema": cfg["schema"], "system": cfg["system"], "stop": stop,
            "temperature": 0.0, "seed": 42, "started": time.strftime("%Y-%m-%dT%H:%M:%S"),
            "loadavg_start": list(os.getloadavg())}
    print(json.dumps({"meta": meta}), flush=True)

    t0 = time.time()
    with open(args.out, "a") as f, ThreadPoolExecutor(max_workers=args.concurrency) as ex:
        written = 0
        futs = {ex.submit(run_one, r, args.variant, cfg, schema, schema_r2, grammar,
                          args.n_predict, args.port, args.timeout, stop): r for r in todo}
        for i, fut in enumerate(futs):
            rec = fut.result()
            with _LOCK:
                f.write(json.dumps(rec, ensure_ascii=False) + "\n")
                f.flush()
                written += 1
            if written % 10 == 0:
                print(f"{args.variant} {written}/{len(todo)} last={rec['id']} valid={rec.get('schema_valid')} "
                      f"ne={rec.get('non_empty')} stop={rec.get('finish_reason')} tok={rec.get('tokens_predicted')} "
                      f"ms={rec.get('latency_ms')} elapsed={time.time()-t0:.0f}s", flush=True)
    print(json.dumps({"done": args.variant, "written": written, "wall_s": round(time.time() - t0, 1),
                      "loadavg_end": list(os.getloadavg()),
                      "finished": time.strftime("%Y-%m-%dT%H:%M:%S")}), flush=True)


if __name__ == "__main__":
    main()
