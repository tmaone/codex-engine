import json, importlib.util, os, sys, collections
HERE = "/Users/mds/.hermes/cache/scratch/codex-research-R1/eval"
sp = importlib.util.spec_from_file_location("ec", os.path.join(HERE, "eval_common.py"))
ec = importlib.util.module_from_spec(sp); sp.loader.exec_module(ec)
rows = {r["id"]: r for r in ec.load_set()}

def norm(s):
    s = (s or "").strip()
    while s and s[0] in "-−–—": s = s[1:]
    return s.strip().lower()

for m in sys.argv[1:]:
    extra, inv = [], []
    kindextra = collections.Counter()
    for l in open(ec.SURF + f"EVAL-{m}.jsonl"):
        r = json.loads(l)
        try: d = json.loads(r["text_out"])
        except Exception: continue
        full, _ = ec.doc_text(rows[r["id"]])
        win = full[:ec.WINDOW]
        cn = {norm(c) for c in ec.candidates(full)}
        for o in d["options"]:
            for t in (ec.OPT_RE.findall(o["name"]) or [o["name"].strip()]):
                if t in win and norm(t) not in cn:
                    extra.append(t); kindextra[r["kind"]] += 1
                if t not in win:
                    inv.append(t)
    dash = [t for t in extra if t.startswith("-")]
    print("==", m, "extra", len(extra), dict(kindextra), "dashlike", len(dash), sorted(set(dash))[:20])
    print("   non-dash extras:", sorted(set(t for t in extra if not t.startswith("-")))[:20])
    print("   invented", len(inv), "dashlike", sum(1 for t in inv if t.startswith("-")),
          sorted(set(inv))[:25])
