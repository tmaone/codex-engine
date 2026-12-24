#!/usr/bin/env python3
"""R26 runner: one (model, level, doc) -> one grammar-constrained JSON, resumable (append-only jsonl).

usage: run150.py --model 2B --level P2 --port 8092 --out FILE [--max-docs N] [--grammar FILE]
                 [--n-predict 3500] [--ids id1,id2,...] [--window 12000]
"""
import argparse, importlib.util, json, os, sys, time, urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
sp = importlib.util.spec_from_file_location("ec", os.path.join(HERE, "e150_common.py"))
ec = importlib.util.module_from_spec(sp); sp.loader.exec_module(ec)

TEMPLATE = ("<|im_start|>system\n{system}<|im_end|>\n<|im_start|>user\n{user}<|im_end|>\n"
            "<|im_start|>assistant\n<think>\n\n</think>\n\n")


def post(port, body, timeout=600):
    req = urllib.request.Request(f"http://127.0.0.1:{port}/completion",
                                 data=json.dumps(body).encode(),
                                 headers={"Content-Type": "application/json"})
    t0 = time.time()
    with urllib.request.urlopen(req, timeout=timeout) as r:
        return json.loads(r.read()), time.time() - t0


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--model", required=True)
    ap.add_argument("--level", default="P2")
    ap.add_argument("--port", type=int, default=8092)
    ap.add_argument("--out", required=True)
    ap.add_argument("--grammar", default=ec.SURF + "EVAL-schema-150.gbnf")
    ap.add_argument("--max-docs", type=int, default=1000)
    ap.add_argument("--n-predict", type=int, default=3500)
    ap.add_argument("--window", type=int, default=ec.WINDOW)
    ap.add_argument("--ids", default="")
    ap.add_argument("--prompt-text", default="", help="literal preamble (overrides level)")
    args = ap.parse_args()

    pre = json.load(open(ec.SURF + "EVAL150-preambles.json"))
    pre_text = args.prompt_text or pre[args.level].split("<<DOC>>")[0].rstrip()
    grammar = open(args.grammar).read()
    rows = ec.load_set()
    if args.ids:
        want = set(args.ids.split(","))
        rows = [r for r in rows if r["id"] in want]
    done = set()
    if os.path.exists(args.out):
        for l in open(args.out):
            try:
                done.add(json.loads(l)["id"])
            except Exception:
                pass
    written = 0
    with open(args.out, "a") as f:
        for row in rows:
            if row["id"] in done or written >= args.max_docs:
                continue
            full, src = ec.doc_text(row)
            text = full[:args.window]
            user = f"Program: {row['program']}\n\n{text}"
            prompt = TEMPLATE.format(system=pre_text, user=user)
            rec = {"id": row["id"], "kind": row["kind"], "family": row["family"], "program": row["program"],
                   "model": args.model, "level": args.level, "n_predict": args.n_predict,
                   "text_source": src, "full_chars": len(full), "window_chars": len(text),
                   "prompt_chars": len(prompt), "window_truncated": len(full) > args.window}
            try:
                resp, secs = post(args.port, {
                    "prompt": prompt, "grammar": grammar, "n_predict": args.n_predict,
                    "temperature": 0.0, "seed": 42, "top_k": 1, "cache_prompt": False})
                rec.update({
                    "text_out": resp.get("content", ""),
                    "finish_reason": "length" if resp.get("stop_type") == "limit" else str(resp.get("stop_type")),
                    "tokens_predicted": resp.get("tokens_predicted"),
                    "tokens_evaluated": resp.get("tokens_evaluated"),
                    "timings": {k: round(v, 2) if isinstance(v, float) else v
                                for k, v in (resp.get("timings") or {}).items()},
                    "latency_s": round(secs, 2)})
                try:
                    d = json.loads(rec["text_out"])
                    rec["valid_json"] = isinstance(d, dict) and isinstance(d.get("summary"), str) \
                        and isinstance(d.get("options"), list) and isinstance(d.get("subcommands"), list)
                except Exception as e:
                    rec["valid_json"] = False
                    rec["parse_error"] = str(e)[:120]
            except Exception as e:
                rec.update({"text_out": "", "valid_json": False, "finish_reason": "error",
                            "latency_s": None, "error": f"{type(e).__name__}: {e}"[:200]})
            f.write(json.dumps(rec, ensure_ascii=False) + "\n")
            f.flush()
            written += 1
            if written % 10 == 0:
                print(f"{args.model}/{args.level} {written} this run; last={row['id']} "
                      f"valid={rec.get('valid_json')} stop={rec.get('finish_reason')} "
                      f"s={rec.get('latency_s')} gen={rec.get('tokens_predicted')} "
                      f"t={time.strftime('%H:%M:%S')}", flush=True)
    print("DONE", args.model, args.level, "written", written, time.strftime("%H:%M:%S"), flush=True)


if __name__ == "__main__":
    main()
