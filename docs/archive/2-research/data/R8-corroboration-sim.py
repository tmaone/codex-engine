#!/usr/bin/env python3
"""R8-corroboration-sim — probabilistic model of the §31.9 corroboration rule.

No external dependencies. Deterministic (fixed seed). Exact binomial arithmetic
checked against a Monte-Carlo estimate.

Question answered
-----------------
If a learned store promotes a value to the durable ("act-able") tier only when k
*independent* sources corroborate it, then for a corroboration pool of n eligible
principals of which a fraction f are compromised:

  T1  P(a single forged value is promoted) as a function of k and f (n = 12)
  T2  the same as a function of the pool size n (the k-of-n drift)
  T3  the laundering case: one compromised source manufactures k-1 extra
      "corroborations" -> naive de-duplication by source id vs provenance-aware
      de-duplication by upstream (taint)
  T4  false-rejection: a truthful value attested by s independent sources,
      per-source reliability r = 0.98
  T5  confirmation cost if single-source truths are routed to a one-time
      confirmation instead of a silent rejection

What is modeled vs measured
---------------------------
Everything here is MODELED arithmetic on a stated threat model. The compromise
fraction f is a prior, not a measurement; external anchors for the prior are in
20-R8-poisoning.md §5 (TMA-NM: k=2 is defeated by two independent compromises,
67 %; a correlated pair fools a naive count, 67 %, and 0 % once the domain-aware
check collapses it; AgentPoison: 63 % end-to-end ASR at < 0.1 % poisoning ratio).
"""
import json
import math
import os
import random

SEED = 20261222
MC_TRIALS = 200_000
OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)),
                   "R8-corroboration-sim.json")

P_TRUE_PER_SOURCE = 0.98      # per-source probability of reporting the true value
POOL_DEFAULT = 12             # eligible independent principals in the default pool


def binom_pmf(n, p, j):
    return math.comb(n, j) * (p ** j) * ((1 - p) ** (n - j))


def binom_tail(n, p, k):
    """P(Bin(n, p) >= k)."""
    if k <= 0:
        return 1.0
    if k > n:
        return 0.0
    return sum(binom_pmf(n, p, j) for j in range(k, n + 1))


def p_forged(k, f, n=POOL_DEFAULT):
    """Worst case: every compromised source vouches for the forged value."""
    return binom_tail(n, f, k)


def p_forged_laundered(k, f, n=POOL_DEFAULT, c=1.0):
    """With probability c one compromised source can manufacture k-1 extra
    corroborations that pass a naive (source-id) de-duplication; with prob 1-c
    the attacker is limited to genuine compromises."""
    genuine = binom_tail(n, f, k)
    at_least_one = binom_tail(n, f, 1)
    return c * at_least_one + (1 - c) * genuine


def p_forged_taint_aware(k, f, n=POOL_DEFAULT, c=1.0):
    """Laundered corroborations collapse onto the upstream of their single
    origin, so they add one vote in total; the attacker is back to needing k
    genuinely independent compromises."""
    return binom_tail(n, f, k)


def p_true_promoted(k, s, r=P_TRUE_PER_SOURCE):
    """A truthful value attested by s independent sources, each reliable with
    probability r; compromised/erroneous sources do not corroborate it."""
    return binom_tail(s, r, k)


def mc_forged(k, f, n, trials=MC_TRIALS, seed=SEED):
    rng = random.Random(seed)
    hits = 0
    for _ in range(trials):
        vouch = 0
        for _ in range(n):
            if rng.random() < f:
                vouch += 1
        if vouch >= k:
            hits += 1
    return hits / trials


def main():
    ks = [1, 2, 3, 4, 5]
    fs = [0.0, 0.05, 0.1, 0.2, 0.3, 0.4, 0.5]
    ns = [2, 3, 4, 5, 8, 12, 20]
    ss = [1, 2, 3, 4]

    t1 = {
        "description": "P(forged value promoted), pool n=12, no laundering: P(Bin(12,f) >= k)",
        "columns": [f"f={f}" for f in fs],
        "f": fs,
        "rows": {f"k={k}": [round(p_forged(k, f), 4) for f in fs] for k in ks},
    }

    t2 = {
        "description": "P(forged value promoted) vs pool size n: the k-of-n drift (no laundering)",
        "columns": [f"n={n}" for n in ns],
        "n": ns,
        "rows": {
            f"k={k},f={f}": [round(p_forged(k, f, n), 4) for n in ns]
            for k in (2, 3) for f in (0.05, 0.1, 0.2)
        },
    }

    t3 = {
        "description": "Laundering: one compromised source manufactures k-1 corroborations (c=1.0); naive de-duplication vs provenance/taint-aware",
        "n": POOL_DEFAULT,
        "rows": [
            {
                "k": k, "f": f,
                "naive_source_id": round(p_forged_laundered(k, f, POOL_DEFAULT, 1.0), 4),
                "taint_aware": round(p_forged_taint_aware(k, f, POOL_DEFAULT, 1.0), 4),
            }
            for k in (2, 3) for f in (0.05, 0.1, 0.2)
        ],
    }

    t4 = {
        "description": "Truthful value attested by s independent sources at per-source reliability r=0.98: P(promoted); false-rejection = 1 - P",
        "r": P_TRUE_PER_SOURCE,
        "punits": "per cent",
        "rows": [
            {
                "k": k, "s": s,
                "p_promoted_pct": round(100 * p_true_promoted(k, s), 3),
                "false_rejection_pct": round(100 * (1 - p_true_promoted(k, s)), 3),
            }
            for k in (1, 2, 3) for s in ss
        ],
    }

    t5 = {
        "description": "Cost of routing single-source truths to one-time confirmation instead of silent rejection (k=2)",
        "rows": [
            {"p_single_source_facts": p,
             "confirmations_per_100_facts": round(100 * p, 1),
             "silent_rejection_per_100_facts": round(100 * p, 1)}
            for p in (0.3, 0.5, 0.7)
        ],
    }

    checks = []
    for k in (1, 2, 3):
        for f in (0.05, 0.1, 0.2):
            mc = mc_forged(k, f, POOL_DEFAULT)
            ex = p_forged(k, f, POOL_DEFAULT)
            checks.append({
                "k": k, "f": f, "n": POOL_DEFAULT,
                "exact": round(ex, 4), "mc": round(mc, 4),
                "abs_err": round(abs(ex - mc), 4),
            })
    max_err = max(c["abs_err"] for c in checks)

    headline = {
        "k2_f10_n12": round(p_forged(2, 0.1, 12), 4),
        "k2_f10_n3": round(p_forged(2, 0.1, 3), 4),
        "k3_f10_n12": round(p_forged(3, 0.1, 12), 4),
        "k2_f20_n3": round(p_forged(2, 0.2, 3), 4),
        "k2_launder_f10": round(p_forged_laundered(2, 0.1, 12, 1.0), 4),
        "k2_taint_f10": round(p_forged_taint_aware(2, 0.1, 12, 1.0), 4),
        "true_s1_k2_false_rejection_pct": round(100 * (1 - p_true_promoted(2, 1)), 3),
        "true_s2_k2_p_promoted_pct": round(100 * p_true_promoted(2, 2), 3),
    }

    doc = {
        "item": "R-IMPL-8",
        "artifact": "R8-corroboration-sim",
        "modeled": True,
        "threat_model": (
            "n eligible independent principals can ever attest a value; each is compromised "
            "independently with probability f and a compromised principal vouches for the forged "
            "value (worst case). Promotion to the durable tier requires k attestations. A truthful "
            "value attested by s independent sources at per-source reliability r=0.98 is promoted "
            "if at least k of those s attest. Laundering: with prob c one compromised principal can "
            "emit k-1 extra attestations that look independent to a de-duplication that keys on "
            "source id; a provenance/taint-aware key collapses them to one vote."
        ),
        "parameters": {
            "seed": SEED, "mc_trials": MC_TRIALS,
            "pool_default": POOL_DEFAULT, "p_true_per_source": P_TRUE_PER_SOURCE,
        },
        "tables": {"T1": t1, "T2": t2, "T3": t3, "T4": t4, "T5": t5},
        "mc_validation": {"cells": checks, "max_abs_err": max_err},
        "headline": headline,
        "ts": "2026-12-22",
    }
    with open(OUT, "w") as fh:
        json.dump(doc, fh, indent=1)

    print("headline:", json.dumps(headline, indent=1))
    print("T1 k=2:", t1["rows"]["k=2"])
    print("T1 k=3:", t1["rows"]["k=3"])
    print("T2 k=2,f=0.1:", t2["rows"]["k=2,f=0.1"])
    print("T3:", json.dumps(t3["rows"]))
    print("T4:", json.dumps(t4["rows"]))
    print("max_abs_err(mc vs exact):", max_err)


if __name__ == "__main__":
    main()
