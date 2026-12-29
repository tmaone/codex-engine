#!/usr/bin/env python3
"""ADAPT-E fit: cap each chat row to max_seq_length tokens by cropping the DOC TEXT (never the answer),
recomputing the silver gold on the cropped window so prompt and label stay grounded in the same text.

Why: mlx-lm truncates batch[j][:max_seq_length] from the right, which would cut the assistant JSON for
over-long rows; the 2B 4-bit model on this 16 GB host also OOMs above ~1,100 tokens (lm_head + layer
activations). Rows whose answer alone would exceed the budget are dropped.

usage: ADAPT-fit.py --max-seq 1024 --in data/train.jsonl --out data/train-fit.jsonl
"""
import argparse, glob, json, os, sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import e150_common as C
from transformers import AutoTokenizer

MODEL = glob.glob("/Users/mds/.hermes/cache/huggingface/hub/models--mlx-community--Qwen3.5-2B-4bit/snapshots/*/")[0]


def target_of(win):
    seen, out = set(), []
    for m in C.OPT_RE.finditer(win):
        n = m.group(1)
        if n in seen:
            continue
        seen.add(n)
        out.append(n)
        if len(out) >= 100:
            break
    return out


def fit_row(row, tok, max_seq, instr):
    m = row["messages"]
    prog_line, _, text = m[1]["content"].partition("\n\n")
    lo, hi = 200, len(text)
    best = None
    # binary search the largest char window whose full chat row fits max_seq tokens
    while lo <= hi:
        mid = (lo + hi) // 2
        win = text[:mid]
        names = target_of(win)
        gold = json.dumps({"options": [{"name": n} for n in names]}, separators=(",", ":"))
        msgs = [{"role": "system", "content": instr}, {"role": "user", "content": f"{prog_line}\n\n{win}"},
                {"role": "assistant", "content": gold}]
        s = tok.apply_chat_template(msgs, tokenize=False, enable_thinking=False)
        n = len(tok(s)["input_ids"])
        if n <= max_seq:
            best = (mid, msgs, len(names), n)
            lo = mid + 1
        else:
            hi = mid - 1
    return best


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--max-seq", type=int, default=1024)
    ap.add_argument("--in", dest="inp", required=True)
    ap.add_argument("--out", required=True)
    a = ap.parse_args()
    tok = AutoTokenizer.from_pretrained(MODEL)
    rows = [json.loads(l) for l in open(a.inp)]
    instr = rows[0]["messages"][0]["content"]
    out, dropped, cropped, toks, golds = [], 0, 0, [], []
    for r in rows:
        b = fit_row(r, tok, a.max_seq, instr)
        if b is None:
            dropped += 1
            continue
        mid, msgs, ng, n = b
        orig = len(r["messages"][1]["content"].split("\n\n", 1)[1])
        if mid < orig:
            cropped += 1
        meta = dict(r.get("meta", {}))
        meta["n_gold"] = ng
        meta["orig_chars"] = orig
        meta["fit_chars"] = mid
        out.append({"messages": msgs, "meta": meta})
        toks.append(n)
        golds.append(ng)
    with open(a.out, "w") as f:
        for r in out:
            f.write(json.dumps(r, ensure_ascii=False) + "\n")
    toks.sort()
    print(f"{os.path.basename(a.inp)} -> {os.path.basename(a.out)}: kept {len(out)}/{len(rows)} dropped {dropped} "
          f"cropped {cropped}; tokens med {toks[len(toks)//2]} p95 {toks[int(.95*len(toks))]} max {toks[-1]}; "
          f"gold med {sorted(golds)[len(golds)//2]}, zero {sum(1 for g in golds if g == 0)}")


if __name__ == "__main__":
    main()
