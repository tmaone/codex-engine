"""Build the doc-kind-holdout training sets from the fitted train.jsonl (same rows, same 1024 cap).
  kindB (man-only):    meta.kind == man
  kindC (help+sub):    meta.kind in (help, sub)
usage: ADAPT-kind-sets.py <outdir>
"""
import json, os, sys
from collections import Counter

src = "/Users/mds/codex-engine/docs/2-research/data/program-surface/ADAPT-src/data/train-fit.jsonl"
out = sys.argv[1]
rows = [json.loads(l) for l in open(src)]
for name, kinds in (("kindB", ("man",)), ("kindC", ("help", "sub"))):
    d = os.path.join(out, name, "data")
    os.makedirs(d, exist_ok=True)
    sel = [r for r in rows if r["meta"]["kind"] in kinds]
    with open(os.path.join(d, "train.jsonl"), "w") as f:
        for r in sel:
            f.write(json.dumps(r, ensure_ascii=False) + "\n")
    # a small valid set: first 20 rows of the selection, held out from nothing (validation only for loss)
    with open(os.path.join(d, "valid.jsonl"), "w") as f:
        for r in sel[:20]:
            f.write(json.dumps(r, ensure_ascii=False) + "\n")
    print(name, kinds, len(sel), Counter(r["meta"]["kind"] for r in sel),
          "median chars", sorted(r["meta"]["fit_chars"] for r in sel)[len(sel)//2])
