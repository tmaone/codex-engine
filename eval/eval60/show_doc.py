import json, sys, importlib.util, os
HERE = "/Users/mds/.hermes/cache/scratch/codex-research-R1/eval"
sp = importlib.util.spec_from_file_location("ec", os.path.join(HERE, "eval_common.py"))
ec = importlib.util.module_from_spec(sp); sp.loader.exec_module(ec)
model = sys.argv[1]; ids = sys.argv[2:]
rows = {r["id"]: r for r in ec.load_set()}
for l in open(ec.SURF + f"EVAL-{model}.jsonl"):
    r = json.loads(l)
    if r["id"] not in ids: continue
    try:
        d = json.loads(r["text_out"])
        print(r["id"], "SUMMARY:", d["summary"][:160])
        print("  NAMES:", [o["name"] for o in d["options"]][:30])
        print("  SUBS:", d["subcommands"][:15])
    except Exception as e:
        print(r["id"], "unparsed len", len(r["text_out"]), r["finish_reason"], r["text_out"][-160:])
    full, src = ec.doc_text(rows[r["id"]])
    print("  CAND:", ec.candidates(full)[:30])
