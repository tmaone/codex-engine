#!/usr/bin/env python3
"""ADAPT-E runner: one (condition, doc) -> one grammar-constrained JSON, resumable.

Same request path as the 2-R26 runner (run150.py): llama-server /completion, greedy, no-think chat
template, 12,000-char window. Two prompts:
  --prompt p2      2-R26 P2 preamble + EVAL-schema-150.gbnf (the incumbent: summary/options/subcommands)
  --prompt options ADAPT instruction + ADAPT-schema-options.gbnf ({"options":[{"name"}]} only)

usage: ADAPT-run.py --set eval-hold --prompt p2 --tag base-P2 --port 8092 --out FILE
"""
import argparse, json, os, sys, time, urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
SURF = os.path.dirname(HERE)                       # docs/2-research/data/program-surface
TEMPLATE = ("<|im_start|>system\n{system}<|im_end|>\n<|im_start|>user\n{user}<|im_end|>\n"
            "<|im_start|>assistant\n<think>\n\n</think>\n\n")


def post(port, body, timeout=900):
    req = urllib.request.Request(f"http://127.0.0.1:{port}/completion", data=json.dumps(body).encode(),
                                 headers={"Content-Type": "application/json"})
    t0 = time.time()
    with urllib.request.urlopen(req, timeout=timeout) as r:
        return json.loads(r.read()), time.time() - t0


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--set", required=True, choices=["eval-in", "eval-hold"])
    ap.add_argument("--data", default=os.path.join(HERE, "data"))
    ap.add_argument("--prompt", default="options", choices=["p2", "options"])
    ap.add_argument("--tag", required=True)
    ap.add_argument("--port", type=int, default=8092)
    ap.add_argument("--out", required=True)
    ap.add_argument("--window", type=int, default=12000)
    ap.add_argument("--n-predict", type=int, default=0)
    ap.add_argument("--max-docs", type=int, default=1000)
    ap.add_argument("--ids", default="")
    a = ap.parse_args()

    pre = json.load(open(os.path.join(SURF, "EVAL150-preambles.json")))
    man = json.load(open(os.path.join(HERE, "data", "manifest.json")))
    if a.prompt == "p2":
        system = pre["P2"].split("<<DOC>>")[0].rstrip()
        grammar = open(os.path.join(SURF, "EVAL-schema-150.gbnf")).read()
        n_predict = a.n_predict or 3500
    else:
        system = man["instruction"]
        grammar = open(os.path.join(HERE, "ADAPT-schema-options.gbnf")).read()
        n_predict = a.n_predict or 1200
    rows = [json.loads(l) for l in open(os.path.join(a.data, f"{a.set}.jsonl"))]
    if a.ids:
        want = set(a.ids.split(","))
        rows = [r for r in rows if r["id"] in want]
    done = set()
    if os.path.exists(a.out):
        for l in open(a.out):
            try:
                done.add(json.loads(l)["id"])
            except Exception:
                pass
    written = 0
    with open(a.out, "a") as f:
        for row in rows:
            if row["id"] in done or written >= a.max_docs:
                continue
            text = row["text"][:a.window]
            user = f"Program: {row['program']}\n\n{text}"
            prompt = TEMPLATE.format(system=system, user=user)
            rec = {"id": row["id"], "kind": row["kind"], "family": row["family"], "program": row["program"],
                   "tag": a.tag, "prompt": a.prompt, "n_predict": n_predict, "full_chars": row["text_chars"],
                   "window_chars": len(text), "prompt_chars": len(prompt),
                   "window_truncated": row["text_chars"] > a.window}
            try:
                resp, secs = post(a.port, {"prompt": prompt, "grammar": grammar, "n_predict": n_predict,
                                           "temperature": 0.0, "seed": 42, "top_k": 1, "cache_prompt": False})
                rec.update({"text_out": resp.get("content", ""),
                            "finish_reason": "length" if resp.get("stop_type") == "limit" else str(resp.get("stop_type")),
                            "tokens_predicted": resp.get("tokens_predicted"),
                            "tokens_evaluated": resp.get("tokens_evaluated"),
                            "timings": {k: round(v, 2) if isinstance(v, float) else v
                                        for k, v in (resp.get("timings") or {}).items()},
                            "latency_s": round(secs, 2)})
                try:
                    d = json.loads(rec["text_out"])
                    ok = isinstance(d, dict) and isinstance(d.get("options"), list)
                    if a.prompt == "p2":
                        ok = ok and isinstance(d.get("summary"), str) and isinstance(d.get("subcommands"), list)
                    rec["valid_json"] = ok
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
                print(f"{a.tag} {written}; last={row['id']} valid={rec.get('valid_json')} "
                      f"stop={rec.get('finish_reason')} s={rec.get('latency_s')} gen={rec.get('tokens_predicted')} "
                      f"t={time.strftime('%H:%M:%S')}", flush=True)
    print("DONE", a.tag, "written", written, time.strftime("%H:%M:%S"), flush=True)


if __name__ == "__main__":
    main()
