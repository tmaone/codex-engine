#!/usr/bin/env python3
import json, sys
for fn in sys.argv[1:]:
    for l in open(fn):
        l = l.strip()
        if not l:
            continue
        d = json.loads(l)
        keys = ["path", "label", "ngl", "rep", "mode", "load_s", "ttft_ms", "ms_per_tok", "prompt_tokens", "n_out", "gen_tokens",
                "max_rss_b", "mlx_peak_gb", "wall_s", "loadavg_before", "rc"]
        print({k: d.get(k) for k in keys if k in d})
