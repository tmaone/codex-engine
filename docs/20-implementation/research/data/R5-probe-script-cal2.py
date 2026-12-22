#!/usr/bin/env python3
"""R5 probe 2b: calibration data requirement with a MISCALIBRATED raw score.
truth p = sigmoid(1.6 s); raw reported score r = sigmoid(0.5 s)  (under-confident / compressed).
Fit isotonic and Platt (1-D logistic) on m pairs, evaluate on 5000 held-out.
numpy only, deterministic."""
import json, math
import numpy as np
OUT = "/Users/mds/codex-engine/docs/20-implementation/research/data/R5-probe-calibration2.json"
RNG = np.random.default_rng(20261223)

def pava(y):
    vals=[];sizes=[]
    for i in range(len(y)):
        v=float(y[i]);sz=1
        while vals and vals[-1]>v:
            pv=vals.pop();ps=sizes.pop()
            v=(pv*ps+v*sz)/(ps+sz);sz=ps+sz
        vals.append(v);sizes.append(sz)
    out=np.empty(len(y));st=0
    for v,sz in zip(vals,sizes):
        out[st:st+sz]=v;st+=sz
    return out

def ece(y,p,bins=15):
    edges=np.linspace(0,1,bins+1);e=0.0
    for i in range(bins):
        lo,hi=edges[i],edges[i+1]
        m=(p>=lo)&(p<hi) if i<bins-1 else (p>=lo)&(p<=hi)
        if m.sum()==0: continue
        e+=(m.sum()/len(p))*abs(y[m].mean()-p[m].mean())
    return e

def platt_fit(x,y,iters=40):
    a,b=1.0,0.0
    for _ in range(iters):
        z=np.clip(a*x+b,-30,30);p=1/(1+np.exp(-z));w=p*(1-p)+1e-9
        g=np.array([np.sum((p-y)*x),np.sum(p-y)])
        H=np.array([[np.sum(w*x*x),np.sum(w*x)],[np.sum(w*x),np.sum(w)+1e-9]])
        step=np.linalg.solve(H+1e-6*np.eye(2),g)
        a-=step[0];b-=step[1]
    return a,b

N=20000
s=RNG.normal(0,1,N)
ptrue=1/(1+np.exp(-1.6*s)); y=(RNG.random(N)<ptrue).astype(int)
raw=1/(1+np.exp(-0.5*s))
st=RNG.normal(0,1,5000)
pt=1/(1+np.exp(-1.6*st)); yt=(RNG.random(5000)<pt).astype(int)
rawt=1/(1+np.exp(-0.5*st))
rows=[]
for m in (125,250,500,1000,2000,4000,8000):
    tr,te,bri,bri_pl=[],[],[],[]
    for _ in range(30):
        idx=RNG.choice(N,size=m,replace=False)
        sm,ym=s[idx],y[idx]; rm=1/(1+np.exp(-0.5*sm))
        order=np.argsort(rm)
        iso=pava(ym[order]); knots=rm[order]
        pred_tr=np.empty(m); pred_tr[order]=iso
        pred=np.interp(rawt,knots,iso,left=iso[0],right=iso[-1])
        tr.append(ece(ym,pred_tr)); te.append(ece(yt,pred))
        bri.append(np.mean((pred-yt)**2))
        a,b=platt_fit(np.log(np.clip(rm,1e-6,1-1e-6)/(1-np.clip(rm,1e-6,1-1e-6))),ym)
        z=a*np.log(np.clip(rawt,1e-6,1-1e-6)/(1-np.clip(rawt,1e-6,1-1e-6)))+b
        pred_pl=1/(1+np.exp(-z))
        bri_pl.append(np.mean((pred_pl-yt)**2))
    rows.append({"m_pairs":m,"ece_iso_train":round(float(np.mean(tr)),4),
                 "ece_iso_heldout":round(float(np.mean(te)),4),
                 "ece_iso_heldout_sd":round(float(np.std(te)),4),
                 "brier_iso":round(float(np.mean(bri)),4),
                 "brier_platt":round(float(np.mean(bri_pl)),4)})
res={"probe":"calibration data requirement with miscalibrated raw score",
 "basis":"modeled/simulated on host: truth sigmoid(1.6s), raw sigmoid(0.5s); held-out 5000; 30 fits per m; seed 20261223",
 "raw_ece_heldout":round(float(ece(yt,rawt)),4),
 "raw_brier_heldout":round(float(np.mean((rawt-yt)**2)),4),
 "rows":rows,
 "isotonic_dof_worst_case":{str(n): round((3/(4*math.pi**2)**(1/3))*n**(2/3),1) for n in (250,500,1000,2000,5000)},
 "host":{"python":"3.14.9","numpy":np.__version__,"scipy":"absent"}}
json.dump(res,open(OUT,"w"),indent=1)
print(json.dumps(res,indent=1))
