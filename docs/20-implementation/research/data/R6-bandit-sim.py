#!/usr/bin/env python3
"""R-IMPL-6 bandit simulation: at what signal volume does a learned ranker beat
a deterministic prior-best baseline for a 20-arm accept/reject ranking problem?

Model
-----
* K = 20 candidate arms (e.g. resolver candidates for one slot kind / recipe
  suggestions for one intent), each with a fixed unknown accept probability
  p_k.  Rewards are Bernoulli(p_k) per offer; one offer = one "signal".
* The deterministic baseline always offers the arm the journal's prior ranks
  first (prior rank 1).  Its expected accept rate is p_true[b].
* Regimes differ only by where the true best arm sits in the prior order:
    r=1  (prior aligned, gap 0)   -> ceiling equals the baseline; any gap is cost
    r=4  (mild mis-ranking, gap 12 pp)
    r=8  (moderate, 26 pp)
    r=12 (severe, 36 pp)
* Policies: UCB1, Thompson (Beta-Bernoulli), epsilon-greedy (eps = 0.05).
* Warm start: the journal supplies m pseudo-observations per arm, generated
  from Bernoulli(p) with label flip rate rho (rho=0: priors are unbiased counts;
  rho=0.2 / 0.4 / 0.5: 20% / 40% / 50% corrupted labels; rho='inverted': the
  journal ranks the arms backwards, systematic misalignment).  Warm-started UCB1 adds the pseudo-counts to
  (n, s); warm-started Thompson starts at Beta(1+s0, 1+f0); warm-started
  epsilon-greedy initialises its value estimate from the pseudo-counts.
* "Beats the baseline at 95% confidence" at round t:
      mean_s D_s(t) - 1.6449 * sd_s(D_s(t)) / sqrt(S) > 0
  where D_s(t) is the cumulative accept count of the policy minus the baseline
  over t offers for seed s (one-sided 95%, S seeds, common random numbers).

Deterministic numpy only; run: python3 R6-bandit-sim.py
Writes R6-bandit-sim.json next to this file.
"""
import json
import math
import os

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, "R6-bandit-sim.json")

K = 20
T = 3000
S = 400
SEED = 20261222
Z = 1.6448536269514722  # one-sided 95%

# true accept probabilities, sorted (index 0 = best arm)
P_TRUE = np.array([0.78, 0.74, 0.70, 0.66, 0.62, 0.58, 0.55, 0.52, 0.50, 0.48,
                   0.45, 0.42, 0.40, 0.38, 0.35, 0.32, 0.30, 0.28, 0.25, 0.22])

REGIMES = {"r1_aligned": 1, "r4_mild": 4, "r8_moderate": 8, "r12_severe": 12}
WARM = {"none": None, "rho0.0": 0.0, "rho0.2": 0.2, "rho0.4": 0.4, "rho0.5": 0.5,
        "rho_inverted": "inverted"}
WARM_M = 10  # pseudo-observations per arm contributed by the journal
POLICIES = ["ucb1", "thompson", "eps_greedy"]
EPS = 0.05

rng = np.random.default_rng(SEED)


def baseline_arm(r):
    """Prior rank -> arm mapping.  The arm at prior rank 1 is arm id 0; in
    regime r the true best arm sits at prior rank r, so prior_order swaps the
    arm ids r-1 and 0.  Returns the prior order (array, rank 1 first)."""
    order = list(range(K))
    if r > 1:
        order[0], order[r - 1] = order[r - 1], order[0]
    return np.array(order, dtype=int)


def prior_rank_positions(r):
    order = baseline_arm(r)
    pos = np.empty(K, dtype=int)
    for rank, arm in enumerate(order):
        pos[arm] = rank
    return pos


def prior_counts(rho, rng_seed):
    """(s0, f0) pseudo-counts per arm from a journal with label-flip rate rho.
    rho == 'inverted' means the prior ranks the arms backwards (p -> 1 - p)."""
    if rho == "inverted":
        p_prior = 1.0 - P_TRUE
    else:
        p_prior = (1 - rho) * P_TRUE + rho * (1 - P_TRUE)
    g = np.random.default_rng(rng_seed)
    s0 = g.binomial(WARM_M, p_prior).astype(float)
    f0 = WARM_M - s0
    return s0, f0


def run(policy, r, rho, S=S, T=T, seed=SEED):
    """Vectorised over S seeds. Returns arrays: reward (S,T) cumulative, and
    per-round reward mean (S,T) not stored; cumulative only."""
    p = P_TRUE
    order = baseline_arm(r)
    b = int(order[0])
    rank_pos = prior_rank_positions(r)
    g = np.random.default_rng(seed)
    s = np.zeros((S, K))
    n = np.zeros((S, K))
    cum = np.zeros((S, T))
    cum_base = np.zeros((S, T))
    counts = np.zeros((S, K))
    if rho is not None:
        s0, f0 = prior_counts(rho, seed + 7919)
        s0 = np.broadcast_to(s0, (S, K)).copy()
        f0 = np.broadcast_to(f0, (S, K)).copy()
    for t in range(T):
        u = g.random((S, K))
        if policy == "ucb1":
            if rho is not None:
                nn = n + WARM_M
                ss = s + s0
            else:
                nn = n
                ss = s
            mean = ss / np.maximum(nn, 1)
            bonus = np.sqrt(2.0 * np.log(np.maximum(t + 1, 2)) / np.maximum(nn, 1))
            score = mean + np.where(nn > 0, bonus, 0.0) + 1e-9 * g.random((S, K))
            a = score.argmax(axis=1)
            untried = (nn == 0).any(axis=1)
            if untried.any():
                # play untried arms in prior order (deterministic evidence ranking)
                masked = np.where(nn == 0, rank_pos[None, :], 10 ** 6)
                a = np.where(untried, masked.argmin(axis=1), a)
        elif policy == "thompson":
            if rho is not None:
                alpha = 1.0 + s + s0
                beta = 1.0 + (n - s) + f0
            else:
                alpha = 1.0 + s
                beta = 1.0 + (n - s)
            theta = g.beta(alpha, beta)
            a = theta.argmax(axis=1)
        elif policy == "eps_greedy":
            if rho is not None:
                nn2 = n + WARM_M
                mean = (s + s0) / nn2
            else:
                nn2 = n
                mean = s / np.maximum(n, 1)
            a = mean.argmax(axis=1)
            untried = (nn2 == 0).any(axis=1)
            if untried.any():
                masked = np.where(nn2 == 0, rank_pos[None, :], 10 ** 6)
                a = np.where(untried, masked.argmin(axis=1), a)
            explore = g.random(S) < EPS
            rand_a = g.integers(0, K, S)
            a = np.where(explore, rand_a, a)
        else:
            raise ValueError(policy)
        # common random numbers: the same u[s, a] draw decides both arms' rewards
        r_pol = (u[np.arange(S), a] < p[a]).astype(float)
        r_base = (u[:, b] < p[b]).astype(float)
        s[np.arange(S), a] += r_pol
        n[np.arange(S), a] += 1
        counts[np.arange(S), a] += 1
        cum[:, t] = (cum[:, t - 1] if t else 0.0) + r_pol
        cum_base[:, t] = (cum_base[:, t - 1] if t else 0.0) + r_base
    return cum, cum_base, counts, b


def first_beat(cum, cum_base, level="mean95", sustain=100):
    """First t (1-indexed offers) where the policy beats the baseline.
    level='mean' : mean_s D_s(t) > 0.
    level='mean95': one-sided 95% lower confidence bound > 0.
    The sustained variant additionally requires the criterion to hold for the
    next `sustain` rounds (guards against a single early crossing)."""
    D = cum - cum_base
    if level == "mean":
        ok = D.mean(axis=0) > 0
    else:
        m = D.mean(axis=0)
        sd = D.std(axis=0, ddof=1)
        ok = (m - Z * sd / math.sqrt(D.shape[0])) > 0
    idx = np.where(ok)[0]
    if idx.size == 0:
        return None
    if sustain:
        # earliest index from which ok holds for `sustain` consecutive rounds
        run = 0
        for i in range(len(ok)):
            run = run + 1 if ok[i] else 0
            if run >= sustain:
                return int(i - sustain + 2)  # 1-indexed start of the run
        return None
    return int(idx[0]) + 1


def first_beat_rate(cum, cum_base, W=100, sustain=100):
    """First t where the trailing-W-offer accept rate of the policy beats the
    baseline's at one-sided 95% (paired over seeds), held for `sustain` rounds."""
    D = cum - cum_base
    dw = D[:, W - 1:] - np.concatenate([np.zeros((D.shape[0], 1)), D[:, :-W]], axis=1)
    dw = dw / W  # paired window rate difference, shape (S, T-W+1), index i -> t = i+W
    m = dw.mean(axis=0)
    sd = dw.std(axis=0, ddof=1)
    ok = (m - Z * sd / math.sqrt(dw.shape[0])) > 0
    run = 0
    for i in range(len(ok)):
        run = run + 1 if ok[i] else 0
        if run >= sustain:
            return int(i - sustain + 1) + W  # 1-indexed offer count
    return None


def summarise(policy, r, rho, cum, cum_base, counts, b):
    D = cum - cum_base
    t95 = first_beat(cum, cum_base, "mean95")
    t95s = first_beat(cum, cum_base, "mean95", sustain=100)
    t_mean = first_beat(cum, cum_base, "mean", sustain=100)
    t_rate = first_beat_rate(cum, cum_base)
    p_best = float(P_TRUE.max())
    p_base = float(P_TRUE[b])
    out = {
        "policy": policy, "prior_rank_of_best": r, "warm": "none" if rho is None else f"rho={rho}",
        "baseline_arm": int(b), "baseline_true_p": round(p_base, 4), "best_true_p": p_best,
        "ceiling_gap_pp": round(100 * (p_best - p_base), 1),
        "t_beats_rate_95": t_rate,
        "t_beat_mean_sustained": t_mean, "t_beat_95": t95, "t_beat_95_sustained": t95s,
        "cum_regret_100": round(float((p_best * 100 - cum[:, 99]).mean()), 1),
        "cum_regret_300": round(float((p_best * 300 - cum[:, 299]).mean()), 1),
        "cum_regret_1000": round(float((p_best * 1000 - cum[:, 999]).mean()), 1),
        "cum_regret_T": round(float((p_best * T - cum[:, T - 1]).mean()), 1),
        "policy_rate_last300": round(float((cum[:, T - 1] - cum[:, T - 301]).mean() / 300), 4),
        "baseline_rate": round(p_base, 4),
        "final_rate_delta_pp": round(100 * float((cum[:, T - 1] - cum[:, T - 301]).mean() / 300 - p_base), 2),
        "frac_seeds_better_at_T": round(float((D[:, T - 1] > 0).mean()), 3),
        "top_arm_share_last300": round(float(counts[:, 0].mean() / T), 3),
    }
    return out


def main():
    res = {"config": {"K": K, "T": T, "S_seeds": S, "seed": SEED, "epsilon": EPS,
                      "warm_pseudo_obs_per_arm": WARM_M,
                      "p_true": [float(x) for x in P_TRUE],
                      "beat_definition": ("first t where mean_s(policy cum accept count - baseline cum "
                                          "accept count) - 1.6449*sd/sqrt(S) > 0 (one-sided 95%, S seeds, "
                                          "common random numbers)"),
                      "baseline": "always offer the arm ranked first by the journal prior"},
           "runs": []}
    rngs = {}
    for reg_name, r in REGIMES.items():
        b = int(baseline_arm(r)[0])
        for pol in POLICIES:
            cum, cum_base, counts, _ = run(pol, r, None)
            row = summarise(pol, r, None, cum, cum_base, counts, b)
            row["regime"] = reg_name
            res["runs"].append(row)
            for wname, rho in WARM.items():
                if rho is None:
                    continue
                cum, cum_base, counts, _ = run(pol, r, rho)
                row = summarise(pol, r, rho, cum, cum_base, counts, b)
                row["regime"] = reg_name
                res["runs"].append(row)
    # write
    with open(OUT, "w", encoding="utf-8") as f:
        json.dump(res, f, indent=1)

    # compact table
    hdr = f"{'regime':13s} {'warm':15s} {'policy':10s} {'gap':>4s} {'t_rate95':>8s} {'t_cum95':>7s} {'reg@300':>8s} {'reg@1000':>8s} {'rate_T':>7s}"
    print(hdr)
    for row in res["runs"]:
        print(f"{row['regime']:13s} {row['warm']:15s} {row['policy']:10s} "
              f"{row['ceiling_gap_pp']:4.0f} {str(row['t_beats_rate_95']):>8s} {str(row['t_beat_95_sustained']):>7s} "
              f"{row['cum_regret_300']:8.1f} {row['cum_regret_1000']:8.1f} {row['policy_rate_last300']:7.4f}")


def drift_experiment():
    """Non-stationarity: at t=1500 the true accept probabilities are reversed
    (the best arm becomes the worst). Compare vanilla UCB1, a sliding-window
    UCB (window 200) and a discounted UCB (gamma 0.99), cold start, r=4 regime."""
    out = {}
    T2 = 3000
    change = 1500
    base_arm = int(baseline_arm(4)[0])
    p1 = P_TRUE
    p2 = P_TRUE[::-1].copy()
    for warm in (None, 0.0):
        for name in ("ucb1", "ucb1_window200", "ucb1_discount0.99"):
            g = np.random.default_rng(SEED + 31)
            n = np.zeros((S, K))
            s = np.zeros((S, K))
            win = np.zeros((S, K, 200))
            win_n = np.zeros((S, K, 200))
            w_s = np.zeros((S, K))
            w_n = np.zeros((S, K))
            if warm is not None:
                s0, f0 = prior_counts(0.0, SEED + 7919)
                s0 = np.broadcast_to(s0, (S, K)).copy()
            cum = np.zeros((S, T2))
            for t in range(T2):
                p = p1 if t < change else p2
                u = g.random((S, K))
                if name == "ucb1":
                    ss = s + (s0 if warm is not None else 0.0)
                    nn = n + (WARM_M if warm is not None else 0.0)
                    mean = ss / np.maximum(nn, 1)
                    bonus = np.sqrt(2 * np.log(max(t + 1, 2)) / np.maximum(nn, 1))
                elif name == "ucb1_window200":
                    wn = win_n.sum(axis=2)
                    ws = win.sum(axis=2)
                    mean = ws / np.maximum(wn, 1)
                    bonus = np.sqrt(2 * np.log(max(t + 1, 2)) / np.maximum(wn, 1))
                else:
                    mean = w_s / np.maximum(w_n, 1e-9)
                    bonus = np.sqrt(2 * np.log(max(t + 1, 2)) / np.maximum(w_n, 1e-9))
                a = (mean + bonus).argmax(axis=1)
                r_pol = (u[np.arange(S), a] < p[a]).astype(float)
                s[np.arange(S), a] += r_pol
                n[np.arange(S), a] += 1
                win[np.arange(S), a, t % 200] = r_pol
                win_n[np.arange(S), a, t % 200] = 1.0
                w_s *= 0.99
                w_n *= 0.99
                w_s[np.arange(S), a] += r_pol
                w_n[np.arange(S), a] += 1.0
                cum[:, t] = (cum[:, t - 1] if t else 0.0) + r_pol
            rate_after = float((cum[:, T2 - 1] - cum[:, T2 - 301]).mean() / 300)
            out[f"{name}|warm={'none' if warm is None else 'rho=0.0'}"] = {
                "policy": name, "warm": "none" if warm is None else "rho=0.0",
                "post_change_rate_last300": round(rate_after, 4),
                "post_change_ceiling": round(float(p2.max()), 4),
                "baseline_arm_post_change_p": round(float(p2[base_arm]), 4),
                "post_change_regret_300": round(float((p2.max() * 300 - (cum[:, T2 - 1] - cum[:, T2 - 301])).mean()), 1),
            }
    return out


if __name__ == "__main__":
    main()
    res = json.load(open(OUT, encoding="utf-8"))
    res["drift"] = drift_experiment()
    with open(OUT, "w", encoding="utf-8") as f:
        json.dump(res, f, indent=1)
    print("\ndrift (permute p at t=1500):")
    for k, v in res["drift"].items():
        print(k, v["post_change_rate_last300"], "regret300", v["post_change_regret_300"])
