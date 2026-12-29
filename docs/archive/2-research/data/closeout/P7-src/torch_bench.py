#!/usr/bin/env python3
"""P7: PyTorch MPS probe — availability + fp32/fp16 matmul throughput, CPU vs MPS."""
import json, os, resource, time
import torch

OUT = "/Users/mds/.hermes/cache/scratch/closeout-P7/torch-results.json"
rec = {"torch": torch.__version__, "mps_built": torch.backends.mps.is_built(), "mps_available": torch.backends.mps.is_available(),
       "loadavg": [round(x, 2) for x in os.getloadavg()], "results": []}
print(rec["torch"], rec["mps_built"], rec["mps_available"], flush=True)
size, k, REPS = 2048, 2048, 5
COMBOS = [("fp32", torch.float32, "cpu"), ("fp32", torch.float32, "mps"), ("fp16", torch.float16, "mps")]
if "--fp16cpu" in os.environ.get("TORCH_ARGS", ""):
    COMBOS.append(("fp16", torch.float16, "cpu"))
for dtype_name, dtype, dev in COMBOS:
    if True:
        if dev == "mps" and not rec["mps_available"]:
            continue
        t0 = time.perf_counter()
        a = torch.randn(size, k, dtype=dtype, device=dev)
        b = torch.randn(k, size, dtype=dtype, device=dev)
        if dev == "mps":
            torch.mps.synchronize()
        w = time.perf_counter() - t0
        t0 = time.perf_counter()
        c = a @ b
        if dev == "mps":
            torch.mps.synchronize()
        first = time.perf_counter() - t0
        ts = []
        for i in range(REPS):
            t0 = time.perf_counter()
            c = a @ b
            if dev == "mps":
                torch.mps.synchronize()
            ts.append(time.perf_counter() - t0)
        ts_sorted = sorted(ts)
        med = ts_sorted[len(ts_sorted) // 2]
        flops = 2 * size * size * k
        row = {"device": dev, "dtype": dtype_name, "n": size, "setup_s": round(w, 4), "first_call_s": round(first, 4),
               "median_s": round(med, 5), "min_s": round(min(ts), 5), "gflops_median": round(flops / med / 1e9, 1),
               "gflops_min": round(flops / min(ts) / 1e9, 1),
               "mps_alloc_mb": round(torch.mps.current_allocated_memory() / 1e6, 1) if dev == "mps" else None}
        rec["results"].append(row)
        print(row, flush=True)
        del a, b, c
        if dev == "mps":
            torch.mps.empty_cache()
rec["max_rss_b"] = resource.getrusage(resource.RUSAGE_SELF).ru_maxrss
open(OUT, "w").write(json.dumps(rec, indent=1))
print("DONE", flush=True)
