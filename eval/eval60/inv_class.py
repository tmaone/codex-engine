import json, importlib.util, os, collections, sys
HERE = "/Users/mds/.hermes/cache/scratch/codex-research-R1/eval"
sp = importlib.util.spec_from_file_location("ec", os.path.join(HERE, "eval_common.py"))
ec = importlib.util.module_from_spec(sp); sp.loader.exec_module(ec)
rows = {r["id"]: r for r in ec.load_set()}
for m in sys.argv[1:]:
    inv = []
    for l in open(ec.SURF + f"EVAL-{m}.jsonl"):
        r = json.loads(l)
        try: d = json.loads(r["text_out"])
        except Exception: continue
        full, _ = ec.doc_text(rows[r["id"]])
        win = full[:ec.WINDOW]
        for o in d["options"]:
            for t in (ec.OPT_RE.findall(o["name"]) or [o["name"].strip()]):
                if t not in win: inv.append((r["id"], r["kind"], t))
    c = collections.Counter(t for _, _, t in inv)
    no = [t for t in c if t.startswith("--no-")]
    print("==", m, "invented", len(inv), "unique", len(c), "no-prefixed unique", len(no),
          "no-prefixed occurrences", sum(c[t] for t in no))
    print("  docs:", collections.Counter(i for i, _, _ in inv))
    print("  top:", c.most_common(15))
    print("  non-no samples:", [t for t in c if not t.startswith("--no-")][:20])
