#!/usr/bin/env python3
"""R25 runner: one doc -> one grammar-constrained JSON, resumable, append-only jsonl.

usage: python3 eval_run.py --model 0.8B --port 8091 --max-docs 60 [--tag manrendered]
"""
import argparse, importlib.util, json, os, sys, time, urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
_sp = importlib.util.spec_from_file_location("ec", os.path.join(HERE, "eval_common.py"))
ec = importlib.util.module_from_spec(_sp); _sp.loader.exec_module(ec)

SYSTEM = ("You read one program's documentation and return one JSON object with three fields: "
          "\"summary\", one plain sentence of at most 400 characters; \"options\", every "
          "command-line option given in the text, each as {\"name\": \"<option>\"} with the name "
          "copied exactly as written (keep its leading dashes); \"subcommands\", every subcommand "
          "named in the text, copied exactly. Use only names that appear in the text; never invent "
          "one. List each option and each subcommand at most once, and stop after the lists. "
          "Emit only the JSON.")
TEMPLATE = ("<|im_start|>system\n{system}<|im_end|>\n<|im_start|>user\n{user}<|im_end|>\n"
            "<|im_start|>assistant\n<think>\n\n</think>\n\n")
NPREDICT = 700


def render(system, user):
    return TEMPLATE.format(system=system, user=user)


def post(port, body, timeout=300):
    req = urllib.request.Request(f"http://127.0.0.1:{port}/completion",
                                 data=json.dumps(body).encode(),
                                 headers={"Content-Type": "application/json"})
    t0 = time.time()
    with urllib.request.urlopen(req, timeout=timeout) as r:
        return json.loads(r.read()), time.time() - t0


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--model", required=True)
    ap.add_argument("--port", type=int, default=8091)
    ap.add_argument("--max-docs", type=int, default=60)
    ap.add_argument("--tag", default="")
    ap.add_argument("--out", default="")
    ap.add_argument("--kind", default="")
    args = ap.parse_args()
    out = args.out or ec.SURF + f"EVAL-{args.model}{args.tag}.jsonl"
    grammar = open(ec.SURF + "EVAL-schema.gbnf").read()
    rows = ec.load_set()
    if args.kind:
        rows = [r for r in rows if r["kind"] == args.kind]
    done = set()
    if os.path.exists(out):
        for l in open(out):
            try:
                done.add(json.loads(l)["id"])
            except Exception:
                pass
    written = 0
    with open(out, "a") as f:
        for row in rows:
            if row["id"] in done:
                continue
            if written >= args.max_docs:
                break
            full, src = ec.doc_text(row)
            text = full[:ec.WINDOW]
            user = f"Program: {row['program']}\n\n{text}"
            rec = {"id": row["id"], "kind": row["kind"], "model": args.model,
                   "text_source": src, "full_chars": len(full), "window_chars": len(text),
                   "window_truncated": len(full) > ec.WINDOW, "n_predict": NPREDICT}
            try:
                resp, secs = post(args.port, {
                    "prompt": render(SYSTEM, user), "grammar": grammar, "n_predict": NPREDICT,
                    "temperature": 0.0, "seed": 42, "top_k": 1, "cache_prompt": False})
                out_text = resp.get("content", "")
                rec.update({"text_out": out_text,
                            "finish_reason": "length" if resp.get("stop_type") == "limit"
                                             else str(resp.get("stop_type")),
                            "tokens_predicted": resp.get("tokens_predicted"),
                            "tokens_evaluated": resp.get("tokens_evaluated"),
                            "latency_s": round(secs, 2)})
                try:
                    doc = json.loads(out_text)
                    rec["valid_json"] = True
                    rec["schema_ok"] = (isinstance(doc, dict) and isinstance(doc.get("summary"), str)
                                        and isinstance(doc.get("options"), list)
                                        and isinstance(doc.get("subcommands"), list))
                except Exception as e:
                    rec["valid_json"] = False
                    rec["schema_ok"] = False
                    rec["parse_error"] = str(e)[:120]
            except Exception as e:
                rec.update({"text_out": "", "valid_json": False, "schema_ok": False,
                            "finish_reason": "error", "latency_s": None,
                            "error": f"{type(e).__name__}: {e}"[:200]})
            f.write(json.dumps(rec, ensure_ascii=False) + "\n")
            f.flush()
            written += 1
            if written % 5 == 0:
                print(f"{args.model} {written} this run; last={row['id']} valid={rec.get('valid_json')} "
                      f"stop={rec.get('finish_reason')} s={rec.get('latency_s')}", flush=True)
    print("DONE", args.model, "written", written, time.strftime("%H:%M:%S"), flush=True)


if __name__ == "__main__":
    main()
