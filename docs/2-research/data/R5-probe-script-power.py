#!/usr/bin/env python3
"""R5 probe 4: paired-comparison sample size arithmetic by per-query difference sd.
delta_MDE = (z_{1-a/2} + z_{1-b}) * sigma_d / sqrt(n);  CI half-width = z * sigma_d/sqrt(n).
numpy only."""
import json, math
OUT = "/Users/mds/codex-engine/docs/20-implementation/research/data/R5-probe-power.json"
z = lambda p: None
# normal quantiles without scipy: use known constants / Acklam-free simple values
Z = {0.95: 1.6449, 0.975: 1.95996, 0.80: 0.8416, 0.90: 1.2816}
rows = []
for n in (70, 100, 125, 250, 500, 750, 1000, 2000):
    for sd in (0.10, 0.15, 0.20, 0.25, 0.30, 0.39):
        mde80 = (1.95996 + 0.8416) * sd / math.sqrt(n)
        mde90 = (1.95996 + 1.2816) * sd / math.sqrt(n)
        rows.append({"n": n, "sigma_d": sd,
                     "mde_80pct_power_pts": round(100 * mde80, 2),
                     "mde_90pct_power_pts": round(100 * mde90, 2),
                     "ci95_halfwidth_pts": round(100 * 1.95996 * sd / math.sqrt(n), 2)})
need = []
for sd in (0.10, 0.15, 0.20, 0.25, 0.30, 0.39):
    for delta in (0.05, 0.08, 0.10):
        n80 = ((1.95996 + 0.8416) * sd / delta) ** 2
        need.append({"sigma_d": sd, "delta_pts": round(100 * delta, 1),
                     "n_for_80pct_power": math.ceil(n80)})
res = {"probe": "paired-comparison sample size arithmetic",
       "formula": "delta_MDE = (z_{0.975}+z_{power}) * sigma_d / sqrt(n)",
       "basis": "modeled (closed form, normal approximation) on host; sigma_d = sd of per-query score difference",
       "table": rows, "required_n": need,
       "host": {"python": "3.14.9", "scipy": "absent", "z_values": Z}}
json.dump(res, open(OUT, "w"), indent=1)
print("wrote", OUT)
for r in need:
    if r["delta_pts"] == 8.0:
        print(r)
