#!/usr/bin/env python3
"""desc_run.py — 2B runs for the description prototype (2-R30 steps 2b, 2c, judge).

Modes:
  synth    : P2-style prompt, full doc window (first 12,000 chars) -> JSON {"description": str} <= 7000 chars
  compress : same grammar, prompt carries ONLY the extractive floor text (expand/compress to 400-1000 words)
  judge    : 1-5 fluency rubric for a list of (doc_id, method) outputs (--judge-json)

One llama-server request at a time, greedy (temperature 0, top_k 1, seed 42), no-think chat template,
grammar-constrained JSON (ws bounded {0,8}), n_predict 2500, context 8192.

usage: desc_run.py --mode synth --port 8092 --out DIR/synth.jsonl [--max-docs N] [--ids a,b]
       DESC src: docs/2-research/data/program-surface/DESC-sample.json (+ DESC-extractive.json for compress/judge)
"""
import argparse, json, os, sys, time, urllib.request
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import desc_lib as L

SAMPLE = L.SURF + "DESC-sample.json"
EXTRACT = L.SURF + "DESC-extractive.json"

TEMPLATE = ("<|im_start|>system\n{system}<|im_end|>\n<|im_start|>user\n{user}<|im_end|>\n"
            "<|im_start|>assistant\n<think>\n\n</think>\n\n")

GRAMMAR_DESC = r'''
root ::= "{" ws "\"description\"" ws ":" ws jstr ws "}"
ws ::= [ \t\n]{0,8}
char ::= [^"\\\x7F\x00-\x1F] | "\\" (["\\/bfnrt] | "u" [0-9a-fA-F]{4})
jstr ::= "\"" char{0,7000} "\""
'''.strip()

GRAMMAR_JUDGE = r'''
root ::= "{" ws "\"score\"" ws ":" ws score ws "," ws "\"reason\"" ws ":" ws jstr ws "}"
ws ::= [ \t\n]{0,8}
score ::= [1-5]
char ::= [^"\\\x7F\x00-\x1F] | "\\" (["\\/bfnrt] | "u" [0-9a-fA-F]{4})
jstr ::= "\"" char{0,240} "\""
'''.strip()

SYNTH_SYSTEM = (
    "You are a principal-level computer systems engineer and principal researcher. You inspect "
    "program documentation and extract what it reveals. Write a description of the program as "
    "documented in the text.\nReturn one JSON object with one field: \"description\", 400 to 1000 "
    "words of plain prose saying what the program is and does as the documentation states: what "
    "it takes as input, what it produces as output, and its options and modes of operation. Use "
    "only facts stated in the text. Do not invent options, numbers or behaviour. Do not use "
    "marketing language. Output only the JSON.")

SYNTH_SYSTEM_T = (
    "You are a principal-level computer systems engineer and principal researcher. You inspect "
    "program documentation and extract what it reveals. Write a description of the program as "
    "documented in the text.\nReturn one JSON object with one field: \"description\", about "
    "{target} words (at least {lo} words) of plain prose saying what the program is and does as "
    "the documentation states: what it takes as input, what it produces as output, and its "
    "options and modes of operation. Use only facts stated in the text. Do not invent options, "
    "numbers or behaviour. Do not use marketing language. Output only the JSON.")

COMPRESS_SYSTEM = (
    "You are a principal-level computer systems engineer and principal researcher. You edit "
    "program documentation. Rewrite the extract below as a description of the program in 400 to "
    "1000 words of plain prose: say what the program is and does, what it takes as input, what it "
    "produces as output, and its options and modes of operation. Use only facts contained in the "
    "extract. Do not invent options, numbers or behaviour. Do not use marketing language. Output "
    "only the JSON.")

JUDGE_SYSTEM = (
    "You are a principal-level editor. Rate how well the text below reads as a description of a "
    "program: 1 = broken, repetitive or unreadable; 2 = poor; 3 = acceptable; 4 = good; 5 = clear, "
    "fluent prose. Judge readability and coherence only, not factual accuracy. Return one JSON "
    "object with \"score\" (1-5) and \"reason\" (one short sentence). Output only the JSON.")

WINDOW = L.WINDOW
MAX_CHARS = 7000
N_PREDICT = 2500
DERIVATION = {"max_chars": MAX_CHARS, "why": "1000 words x 7 chars/word = 7000 chars (upper bound of the "
              "400-1000 word band); n_predict 2500 covers 7000 JSON chars at ~3 chars/token with slack"}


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
            "tokens_predicted": resp.get("tokens_predicted"),
            "tokens_evaluated": resp.get("tokens_evaluated"),
            "prompt_ms": round(tim.get("prompt_ms", 0), 1) if tim else None,
            "gen_ms": round(tim.get("predicted_ms", 0), 1) if tim else None,
            "prompt_per_s": round(tim.get("prompt_per_second", 0), 1) if tim else None,
            "pred_per_s": round(tim.get("predicted_per_second", 0), 1) if tim else None,
            "latency_s": round(secs, 2), "prompt_chars": len(prompt)}


def load_done(path):
    done = set()
    if os.path.exists(path):
        for l in open(path):
            try:
                done.add(json.loads(l)["id"])
            except Exception:
                pass
    return done


def run_synth(args, sample, extract):
    rows = sample["docs"]
    ex_map = {r["id"]: r for r in extract["docs"]}
    if args.ids:
        want = set(args.ids.split(","))
        rows = [r for r in rows if r["id"] in want]
    done = load_done(args.out)
    written = 0
    with open(args.out, "a") as f:
        for r in rows:
            if r["id"] in done or written >= args.max_docs:
                continue
            text = r["text"][:WINDOW]
            user = f"Program: {r['program']}\n\n{text}"
            rec = {"id": r["id"], "kind": r["kind"], "family": r["family"], "program": r["program"],
                   "bucket": r["bucket"], "mode": args.mode, "window_chars": len(text),
                   "window_truncated": r["text_chars"] > WINDOW,
                   "prompt_id": {"synth": "D2-synth", "synth_target": "D2-synth-target"}.get(args.mode, "D2-synth"),
                   "grammar_id": "DESC-jstr-7000"}
            system = SYNTH_SYSTEM
            if args.mode == "synth_target":
                tgt = ex_map[r["id"]]["complexity"]["target_words"]
                system = SYNTH_SYSTEM_T.format(target=tgt, lo=max(400, tgt - 100))
                rec["target_words"] = tgt
            try:
                out = call(args.port, system, user, GRAMMAR_DESC, args.n_predict)
                rec.update(out)
                try:
                    d = json.loads(rec["text_out"])
                    rec["valid_json"] = isinstance(d, dict) and isinstance(d.get("description"), str) \
                        and len(d["description"]) > 0
                    rec["description"] = d.get("description", "") if rec["valid_json"] else ""
                except Exception as e:
                    rec["valid_json"] = False
                    rec["description"] = ""
                    rec["parse_error"] = str(e)[:120]
            except Exception as e:
                rec.update({"text_out": "", "description": "", "valid_json": False, "finish_reason": "error",
                            "latency_s": None, "error": f"{type(e).__name__}: {e}"[:200]})
            f.write(json.dumps(rec, ensure_ascii=False) + "\n")
            f.flush()
            written += 1
            print(f'{r["id"]} {args.mode} valid={rec.get("valid_json")} stop={rec.get("finish_reason")} '
                  f'gen={rec.get("tokens_predicted")} s={rec.get("latency_s")} chars={len(rec.get("description",""))} '
                  f'{time.strftime("%H:%M:%S")}', flush=True)
            if rec.get("valid_json") and len(rec["description"]) > 20:
                rec_ok = True
    print("DONE", args.mode, "written", written, time.strftime("%H:%M:%S"), flush=True)


def run_compress(args, sample, extract):
    ex = {r["id"]: r for r in extract["docs"]}
    rows = sample["docs"]
    if args.ids:
        want = set(args.ids.split(","))
        rows = [r for r in rows if r["id"] in want]
    done = load_done(args.out)
    written = 0
    with open(args.out, "a") as f:
        for r in rows:
            if r["id"] in done or written >= args.max_docs:
                continue
            e = ex[r["id"]]
            ftext = e["floor"]["text"]
            fw = e["floor"]["words"]
            rec = {"id": r["id"], "kind": r["kind"], "family": r["family"], "program": r["program"],
                   "bucket": r["bucket"], "mode": "compress", "floor_words": fw,
                   "prompt_id": "D2-compress", "grammar_id": "DESC-jstr-7000"}
            if fw < 20:
                rec.update({"skipped": True, "skip_reason": "extractive floor < 20 words — nothing to compress/expand",
                            "valid_json": False, "description": "", "latency_s": None})
                f.write(json.dumps(rec, ensure_ascii=False) + "\n")
                f.flush()
                print(f'{r["id"]} compress SKIP floor_words={fw}', flush=True)
                continue
            user = f"Program: {r['program']}\n\nExtract:\n{ftext}"
            rec["extract_chars"] = len(ftext)
            try:
                out = call(args.port, COMPRESS_SYSTEM, user, GRAMMAR_DESC, args.n_predict)
                rec.update(out)
                try:
                    d = json.loads(rec["text_out"])
                    rec["valid_json"] = isinstance(d, dict) and isinstance(d.get("description"), str) \
                        and len(d["description"]) > 0
                    rec["description"] = d.get("description", "") if rec["valid_json"] else ""
                except Exception as e:
                    rec["valid_json"] = False
                    rec["description"] = ""
                    rec["parse_error"] = str(e)[:120]
            except Exception as e:
                rec.update({"text_out": "", "description": "", "valid_json": False, "finish_reason": "error",
                            "latency_s": None, "error": f"{type(e).__name__}: {e}"[:200]})
            f.write(json.dumps(rec, ensure_ascii=False) + "\n")
            f.flush()
            written += 1
            print(f'{r["id"]} compress valid={rec.get("valid_json")} stop={rec.get("finish_reason")} '
                  f'gen={rec.get("tokens_predicted")} s={rec.get("latency_s")} chars={len(rec.get("description",""))} '
                  f'{time.strftime("%H:%M:%S")}', flush=True)
    print("DONE compress written", written, time.strftime("%H:%M:%S"), flush=True)


def run_judge(args, sample, extract):
    """Judge a balanced set: --judge-json = [{id, method, text}] built by desc_judge.py."""
    items = json.load(open(args.judge_json))
    done = load_done(args.out)
    with open(args.out, "a") as f:
        for it in items:
            key = f'{it["id"]}|{it["method"]}'
            if key in done:
                continue
            user = f"TEXT:\n{it['text'][:6000]}"
            rec = {"id": key, "doc_id": it["id"], "method": it["method"], "words": len(it["text"].split())}
            try:
                out = call(args.port, JUDGE_SYSTEM, user, GRAMMAR_JUDGE, 64)
                rec.update(out)
                try:
                    d = json.loads(rec["text_out"])
                    rec["score"] = int(d.get("score"))
                    rec["reason"] = d.get("reason", "")
                except Exception as e:
                    rec["score"] = None
                    rec["parse_error"] = str(e)[:100]
            except Exception as e:
                rec.update({"score": None, "error": f"{type(e).__name__}: {e}"[:200]})
            f.write(json.dumps(rec, ensure_ascii=False) + "\n")
            f.flush()
            print(f'{key} score={rec.get("score")} s={rec.get("latency_s")} {rec.get("reason","")[:80]}', flush=True)
    print("DONE judge", time.strftime("%H:%M:%S"), flush=True)


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("--mode", required=True, choices=["synth", "synth_target", "compress", "judge"])
    ap.add_argument("--port", type=int, default=8092)
    ap.add_argument("--out", required=True)
    ap.add_argument("--max-docs", type=int, default=1000)
    ap.add_argument("--ids", default="")
    ap.add_argument("--n-predict", type=int, default=N_PREDICT)
    ap.add_argument("--judge-json", default="")
    args = ap.parse_args()
    sample = json.load(open(SAMPLE))
    extract = json.load(open(EXTRACT))
    if args.mode == "judge":
        run_judge(args, sample, extract)
    elif args.mode == "compress":
        run_compress(args, sample, extract)
    else:
        run_synth(args, sample, extract)
