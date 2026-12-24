#!/usr/bin/env python3
"""Print a compact view of one or more turnbench raw records."""
import json, sys

for p in sys.argv[1:]:
    try:
        r = json.loads(open(p).read().strip().splitlines()[-1])
    except Exception as e:
        print(p, "ERR", e)
        continue
    print("==", p.split("/")[-1], r.get("mode"), {k: r.get(k) for k in
          ["state_bytes", "state_save_ms", "prefix_prefill_ms", "seq_rm_error", "suffix_decode_error"]})
    for c in r["cases"]:
        print("  ", c["id"][-14:], "prefill", round(c["prefill_ms"], 1) if c.get("prefill_ms") is not None else None,
              "restore", round(c["restore_ms"], 1) if c.get("restore_ms") is not None else None,
              "ctx", round(c["ctx_create_ms"], 1) if c.get("ctx_create_ms") is not None else None,
              "n_out", c.get("n_out"), "tps", round(c.get("gen_tps", 0), 1), c.get("text_head", "")[:40].replace("\n", " "),
              c.get("error", ""))
