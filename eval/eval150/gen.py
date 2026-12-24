"""Tiny /completion client shared by the R26 experiment scripts."""
import json, os, time, urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
SURF = "/Users/mds/codex-engine/docs/2-research/data/program-surface/"
TEMPLATE = ("<|im_start|>system\n{system}<|im_end|>\n<|im_start|>user\n{user}<|im_end|>\n"
            "<|im_start|>assistant\n<think>\n\n</think>\n\n")


def gen(port, system, user, grammar, n_predict=3500, seed=42, timeout=900):
    prompt = TEMPLATE.format(system=system, user=user)
    body = {"prompt": prompt, "grammar": grammar, "n_predict": n_predict, "temperature": 0.0,
            "seed": seed, "top_k": 1, "cache_prompt": False}
    req = urllib.request.Request(f"http://127.0.0.1:{port}/completion",
                                 data=json.dumps(body).encode(),
                                 headers={"Content-Type": "application/json"})
    t0 = time.time()
    with urllib.request.urlopen(req, timeout=timeout) as r:
        d = json.loads(r.read())
    return {"text_out": d.get("content", ""), "finish_reason": "length" if d.get("stop_type") == "limit"
            else str(d.get("stop_type")), "tokens_predicted": d.get("tokens_predicted"),
            "tokens_evaluated": d.get("tokens_evaluated"), "latency_s": round(time.time() - t0, 2),
            "timings": {k: round(v, 2) if isinstance(v, float) else v
                        for k, v in (d.get("timings") or {}).items()}}


def preamble(level="P2"):
    pre = json.load(open(SURF + "EVAL150-preambles.json"))
    return pre[level].split("<<DOC>>")[0].rstrip()


def gbnf_lit(s):
    """GBNF string literal for s."""
    return '"' + s.replace("\\", "\\\\").replace('"', '\\"') + '"'
