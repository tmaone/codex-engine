#!/usr/bin/env python3
"""P8 — analytic length bounds for each grammar under test.

For every grammar, construct the longest no-escape JSON document the grammar
accepts (same rule order as the generated GBNF), then count its characters and
its tokens via llama-server /tokenize. A grammar whose worst-case token count is
below the request's n_predict can never be cut off by the length limit.

Usage: python3 P8-bounds.py --port 8090 [--out P8-bounds.json]
"""
import argparse
import json
import urllib.request

BIGI = "9999999999999999"
BIGN = "-9999999999999999.9999999999999999e-9999999999999999"


def tok(port, text, model_hint=""):
    req = urllib.request.Request(
        f"http://127.0.0.1:{port}/tokenize",
        data=json.dumps({"content": text, "add_special": False}).encode(),
        headers={"Content-Type": "application/json"})
    with urllib.request.urlopen(req, timeout=60) as r:
        return len(json.loads(r.read())["tokens"])


def if_objects(n_obj, n_cand, slen):
    obj = ('{"role":"constraints","span":{"start":%s,"end":%s},"literal":"%s","candidates":[%s]}'
           % (BIGI, BIGI, "l" * slen, ",".join(['"%s"' % ("c" * slen)] * n_cand)))
    return "[" + ",".join([obj] * n_obj) + "]"


def r2_witness(slen=256, n_obj=8, n_cand=16, n_con=8, con_vlen=128, tail_len=256):
    return ('{"goal":"transform","objects":%s,"confidence":%s,"destination":{"span":{"start":%s,"end":%s}},'
            '"constraints":[%s],"success":"%s","fallback":"%s"}'
            % (if_objects(n_obj, n_cand, slen), BIGN, BIGI, BIGI,
               ",".join(['{"key":"format","value":"%s"}' % ("v" * con_vlen)] * n_con),
               "s" * tail_len, "f" * tail_len))


def tight_witness():
    return ('{"goal":"transform","objects":%s,"confidence":%s,"destination":{"span":{"start":%s,"end":%s}},'
            '"constraints":[{"key":"format","value":"%s"}],"success":"%s","fallback":"%s"}'
            % (if_objects(2, 2, 48), BIGN, BIGI, BIGI, "v" * 32, "s" * 48, "f" * 48))


def flat_witness():
    return ('{"goal":"transform","source":"%s","destination":"%s","pattern":"%s",'
            '"constraint":{"key":"format","value":"%s"},"mode":"dry-run","limit":%s,"confidence":%s}'
            % ("s" * 48, "d" * 48, "p" * 32, "v" * 32, BIGI, BIGN))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--port", type=int, default=8090)
    ap.add_argument("--out", default="P8-bounds.json")
    args = ap.parse_args()
    res = {}
    for name, w, cap in [("if_compact", r2_witness(), 1024),
                         ("if_tight", tight_witness(), 640),
                         ("if_flat", flat_witness(), 384)]:
        res[name] = {"witness_chars": len(w), "witness_tokens": tok(args.port, w), "n_predict": cap,
                     "cannot_truncate_no_escape": tok(args.port, w) < cap,
                     "witness_head": w[:160], "witness_tail": w[-80:]}
        print(name, res[name]["witness_chars"], "chars", res[name]["witness_tokens"], "tokens vs cap", cap,
              res[name]["cannot_truncate_no_escape"])
    json.dump(res, open(args.out, "w"), indent=1)


if __name__ == "__main__":
    main()
