#!/usr/bin/env python3
"""R5 probe 1b: paired-gate power with exact marginals (Gaussian copula)."""
import json, math
import numpy as np
OUT="/Users/mds/codex-engine/docs/20-implementation/research/data/R5-probe-power-sim.json"
RNG=np.random.default_rng(20261224)

def qnorm(p):
    # Acklam-free: use statistics.NormalDist
    from statistics import NormalDist
    return NormalDist().inv_cdf(p)

def sim(n,p1,p2,rho,reps=2000):
    z1=RNG.normal(size=n); z2=rho*z1+math.sqrt(1-rho*rho)*RNG.normal(size=n)
    pass
rows=[]
for rho in (0.5,0.7,0.85):
    z1=RNG.normal(size=400000); z2=rho*z1+math.sqrt(1-rho*rho)*RNG.normal(size=400000)
    for p1,p2 in ((0.70,0.78),(0.70,0.60),(0.70,0.80)):
        v1=(z1<qnorm(p1)).astype(int); v2=(z2<qnorm(p2)).astype(int)
        d=v1-v2
        sig=float(d.std())
        for n in (70,125,250,500,1000):
            hits=0; reps=2000
            z1s=RNG.normal(size=(reps,n)); z2s=rho*z1s+math.sqrt(1-rho*rho)*RNG.normal(size=(reps,n))
            a=(z1s<qnorm(p1)).astype(int); b=(z2s<qnorm(p2)).astype(int)
            bb=((a==1)&(b==0)).sum(axis=1); cc=((a==0)&(b==1)).sum(axis=1)
            disc=bb+cc
            chi=(np.abs(bb-cc)-1)**2/np.maximum(disc,1)
            hits=int(((chi>3.8415)&(disc>0)).sum())
            rows.append({"rho":rho,"p1":p1,"p2":p2,"true_delta_pts":round(100*abs(p1-p2),1),
                         "sigma_d":round(sig,3),"n":n,"power":round(hits/reps,3)})
res={"probe":"paired gate power, Gaussian-copula binarisation (exact marginals)",
     "basis":"modeled/simulated on host; seed 20261224; McNemar continuity-corrected, alpha=0.05 two-sided",
     "rows":rows,"host":{"python":"3.14.9","numpy":np.__version__}}
json.dump(res,open(OUT,"w"),indent=1)
for r in rows:
    if r["true_delta_pts"]==8.0: print(r)
