import json, importlib.util, os
HERE = "/Users/mds/.hermes/cache/scratch/codex-research-R1/eval"
sp = importlib.util.spec_from_file_location("ec", os.path.join(HERE, "eval_common.py"))
ec = importlib.util.module_from_spec(sp); sp.loader.exec_module(ec)
rows = {r["id"]: r for r in ec.load_set()}
r = rows["sub-08"]
print(r["program"], r["family"], r["bytes"], r["n_options_regex"])
full, src = ec.doc_text(r)
print(full[:700].replace("\n", "\\n"))
for m in ["0.8B", "2B", "4B"]:
    for l in open(ec.SURF + f"EVAL-{m}.jsonl"):
        x = json.loads(l)
        if x["id"] == "sub-08":
            print(m, x["finish_reason"], len(x["text_out"]), x["text_out"][-200:].replace("\n", " "))
