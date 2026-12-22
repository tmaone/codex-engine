#!/usr/bin/env python3
"""R5 probes: CI widths / power for recall@k gates, calibration sample size, kappa CI.
numpy only (scipy unavailable on host). Deterministic seeds.
Writes docs/20-implementation/research/data/R5-probe-*.json
"""
import json, math, os
import numpy as np

OUT = "/Users/mds/codex-engine/docs/20-implementation/research/data"
RNG = np.random.default_rng(20261222)

def wilson(p, n, z=1.959964):
    if n == 0: return (0.0, 1.0)
    denom = 1 + z*z/n
    centre = (p + z*z/(2*n)) / denom
    half = z*math.sqrt(p*(1-p)/n + z*z/(4*n*n)) / denom
    return (max(0.0, centre-half), min(1.0, centre+half))

# ---------------------------------------------------------------- probe 1: recall@k CI & power
def probe_ci():
    rows = []
    for n in (70, 80, 100, 125, 250, 500):
        for p in (0.5, 0.6, 0.7, 0.8, 0.9, 0.95):
            lo, hi = wilson(p, n)
            rows.append({"n": n, "p": p, "wilson_halfwidth_pts": round(100*(hi-lo)/2, 2),
                         "lower": round(lo, 4), "upper": round(hi, 4)})
    # fractional per-query recall (recall@10 with g gold items, g in 1..4) -> bootstrap CI on mean
    frac = []
    for n in (70, 125, 250, 500):
        for base in (0.6, 0.75, 0.9):
            for g in (1, 2, 4):
                # per-query recall in units of 1/g: simulate hits ~ Binomial(g, base)
                hits = RNG.binomial(g, base, size=n)
                per_q = hits / g
                bt = RNG.choice(per_q, size=(2000, n), replace=True).mean(axis=1)
                lo, hi = np.percentile(bt, [2.5, 97.5])
                frac.append({"n": n, "mean_recall": base, "gold_per_query": g,
                             "boot_halfwidth_pts": round(100*(hi-lo)/2, 2),
                             "analytic_halfwidth_pts": round(100*1.96*per_q.std(ddof=1)/math.sqrt(n), 2)})
    # paired comparison power: McNemar on per-query hit indicators
    def mcnemar_power(n, p1, p2, reps=4000, alpha=0.05):
        # build independent-ish paired Bernoulli with given marginal rates
        a = np.array([[1, 0], [0, 1]])
        hits = 0
        for _ in range(reps):
            # simple coupling: draw u; x1 = u<p1 ; x2 correlated through shared latent
            u = RNG.random(n)
            # shared component rho=0.6
            rho = 0.6
            v1 = (u < p1).astype(int)
            w = RNG.random(n)
            v2 = np.where(w < rho, v1, (RNG.random(n) < p2).astype(int))
            b = int(np.sum((v1 == 1) & (v2 == 0)))
            c = int(np.sum((v1 == 0) & (v2 == 1)))
            if b + c == 0: continue
            chi = (abs(b - c) - 1)**2 / (b + c)
            if chi > 3.8415: hits += 1
        return hits / reps
    power = []
    for n in (70, 125, 250, 500, 1000):
        for delta in (0.05, 0.08, 0.10):
            pr = mcnemar_power(n, 0.70, 0.70 + delta)
            power.append({"n": n, "baseline_rate": 0.70, "delta": delta, "power": round(pr, 3)})
    # MDE at 80% power, n=250/500 (scan)
    mde = []
    for n in (125, 250, 500):
        for delta in (0.04, 0.05, 0.06, 0.07, 0.08, 0.10, 0.12):
            mde.append({"n": n, "delta": delta, "power": round(mcnemar_power(n, 0.70, 0.70+delta, reps=3000), 3)})
    return {"probe": "recall CI widths (Wilson) and bootstrap on fractional per-query recall@10",
            "basis": "modeled on host: numpy simulation, seed 20261222",
            "wilson": rows, "fractional_bootstrap": frac,
            "paired_power_note": "paired-comparison power lives in R5-probe-power.json (closed form) and R5-probe-power-sim.json (Gaussian-copula simulation with exact marginals); an earlier coupling in this file under-realised the stated delta and was removed"}

# ---------------------------------------------------------------- probe 2: calibration
def pava(y):
    """isotonic (non-decreasing) regression via pool-adjacent-violators, unit weights."""
    y = np.asarray(y, dtype=float)
    n = len(y)
    vals = []; sizes = []
    for i in range(n):
        v = float(y[i]); sz = 1
        while vals and vals[-1] > v:
            pv = vals.pop(); ps = sizes.pop()
            v = (pv*ps + v*sz) / (ps + sz); sz = ps + sz
        vals.append(v); sizes.append(sz)
    out = np.empty(n)
    start = 0
    for v, sz in zip(vals, sizes):
        out[start:start+sz] = v
        start += sz
    return out

def ece(y, p, bins=15):
    edges = np.linspace(0, 1, bins+1)
    e = 0.0
    for i in range(bins):
        lo, hi = edges[i], edges[i+1]
        m = (p >= lo) & (p < hi) if i < bins-1 else (p >= lo) & (p <= hi)
        if m.sum() == 0: continue
        e += (m.sum()/len(p)) * abs(y[m].mean() - p[m].mean())
    return e

def probe_calibration():
    N = 20000
    s = RNG.normal(0, 1, size=N)
    prob = 1/(1+np.exp(-1.6*s))
    y = (RNG.random(N) < prob).astype(int)
    # held-out test set 5000
    st = RNG.normal(0, 1, size=5000)
    pt = 1/(1+np.exp(-1.6*st)); yt = (RNG.random(5000) < pt).astype(int)
    rows = []
    for m in (125, 250, 500, 1000, 2000, 4000, 8000):
        iters = 40
        e_train, e_test, brier = [], [], []
        for _ in range(iters):
            idx = RNG.choice(N, size=m, replace=False)
            sm, ym = s[idx], y[idx]
            order = np.argsort(sm)
            iso = pava(ym[order])
            # map test scores through fitted step function (use sorted train scores as knots)
            knots = sm[order]
            pred_train = np.empty(m); pred_train[order] = iso
            pred_test = np.interp(st, knots, iso, left=iso[0], right=iso[-1])
            e_train.append(ece(ym, pred_train)); e_test.append(ece(yt, pred_test))
            brier.append(np.mean((pred_test - yt)**2))
        rows.append({"calibration_pairs_m": m, "ece_train": round(float(np.mean(e_train)), 4),
                     "ece_heldout": round(float(np.mean(e_test)), 4),
                     "ece_heldout_sd": round(float(np.std(e_test)), 4),
                     "brier_heldout": round(float(np.mean(brier)), 4)})
    # raw score baseline (no calibration): ECE of the raw posterior
    raw_ece = ece(yt, pt)
    # ECE estimator uncertainty by bootstrap at n=250/500
    ece_sd = []
    for n in (250, 500, 1000):
        idx = RNG.choice(N, size=n, replace=False)
        pn = 1/(1+np.exp(-1.6*s[idx])); yn = (RNG.random(n) < pn).astype(int)
        vals = []
        for _ in range(400):
            b = RNG.choice(n, size=n, replace=True)
            vals.append(ece(yn[b], pn[b]))
        ece_sd.append({"n": n, "ece_15bin_sd": round(float(np.std(vals)), 4),
                       "ece_15bin_halfwidth_95": round(float(1.96*np.std(vals)), 4),
                       "expected_per_bin": round(n/15, 1)})
    # iso degrees-of-freedom worst case: (3/(4 pi^2)^(1/3)) n^(2/3)
    dof = [{"n": n, "iso_dof_worst_case": round((3/(4*math.pi**2)**(1/3))*n**(2/3), 1)} for n in (70,125,250,500,1000,2000)]
    return {"probe": "isotonic calibration sample size + ECE estimator uncertainty",
            "basis": "modeled/simulated on host: score~N(0,1), y~Bern(sigmoid(1.6s)); held-out 5000; 40 fits per m",
            "raw_posterior_ece_heldout": round(float(raw_ece), 4),
            "isotonic_fits": rows, "ece_estimator": ece_sd, "iso_dof_bound": dof}

# ---------------------------------------------------------------- probe 3: kappa
def kappa(a, b):
    n = len(a)
    po = np.mean(a == b)
    pa = np.mean(a); pb = np.mean(b)
    pe = pa*pb + (1-pa)*(1-pb)
    if pe == 1: return float('nan')
    return (po - pe)/(1 - pe)

def probe_kappa():
    rows = []
    for (pi, kap) in ((0.5, 0.6), (0.2, 0.5), (0.1, 0.5), (0.05, 0.6)):
        pe = pi*pi + (1-pi)**2
        po = kap + (1-kap)*pe
        a11 = (po - 1 + 2*pi)/2
        if not (0 <= a11 <= min(pi, 1-pi)):
            rows.append({"pi": pi, "kappa": kap, "note": "infeasible joint for equal marginals"})
            continue
        p10 = pi - a11; p01 = pi - a11; p00 = 1 - 2*pi + a11
        probs = np.array([a11, p10, p01, p00]); probs = probs/probs.sum()
        for n in (70, 100, 250, 500, 1000):
            hs = []
            for _ in range(300):
                draw = RNG.choice(4, size=n, p=probs)
                y1 = (draw < 2).astype(int)  # 11,10 -> 1
                # 11,01 -> 1 ; construct explicitly
                y1 = np.array([1 if d in (0,1) else 0 for d in draw])
                y2 = np.array([1 if d in (0,2) else 0 for d in draw])
                bt = []
                for _ in range(200):
                    b = RNG.choice(n, size=n, replace=True)
                    k = kappa(y1[b], y2[b])
                    if not math.isnan(k): bt.append(k)
                if len(bt) > 10:
                    lo, hi = np.percentile(bt, [2.5, 97.5])
                    hs.append(hi-lo)
            rows.append({"pi": pi, "true_kappa": kap, "n": n,
                         "kappa_ci95_width": round(float(np.mean(hs)), 3) if hs else None})
    return {"probe": "Cohen's kappa 95% CI width vs item count n and prevalence",
            "basis": "modeled/simulated on host: multinomial draws, percentile bootstrap 200 reps; seed 20261222",
            "rows": rows}

if __name__ == "__main__":
    os.makedirs(OUT, exist_ok=True)
    for name, fn in (("R5-probe-ci.json", probe_ci),
                     ("R5-probe-calibration.json", probe_calibration),
                     ("R5-probe-kappa.json", probe_kappa)):
        res = fn()
        res["host"] = {"os": "macOS 27.3.1 arm64", "python": "3.14.9", "numpy": np.__version__,
                       "scipy": "absent"}
        p = os.path.join(OUT, name)
        with open(p, "w") as f:
            json.dump(res, f, indent=1)
        print("wrote", p, len(json.dumps(res)), "bytes")
