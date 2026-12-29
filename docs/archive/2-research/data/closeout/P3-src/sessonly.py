
"""Session-only RSS: no tokenizer loaded. Isolates ORT model/arena cost from tokenizer cost."""
import argparse, json, os, resource, subprocess, sys, time
import numpy as np, onnxruntime as ort
def rss_mib():
    return int(subprocess.check_output(["ps","-o","rss=","-p",str(os.getpid())]).decode().strip())/1024.0
ap=argparse.ArgumentParser()
ap.add_argument("--model",required=True); ap.add_argument("--provider",required=True)
ap.add_argument("--kind",required=True,choices=["embed","rerank"]); ap.add_argument("--threads",type=int,default=4)
ap.add_argument("--seq",type=int,default=512); ap.add_argument("--batch",type=int,default=1); ap.add_argument("--out",required=True)
ap.add_argument("--arena",type=int,default=1); ap.add_argument("--prepack",type=int,default=1); ap.add_argument("--opt",default="all")
a=ap.parse_args()
res={"model":os.path.basename(os.path.dirname(a.model))+"/"+os.path.basename(a.model),"provider":a.provider,"batch":a.batch,"seq":a.seq,"kind":a.kind}
res["rss_base_mib"]=round(rss_mib(),1)
so=ort.SessionOptions(); so.intra_op_num_threads=a.threads; so.inter_op_num_threads=1; so.log_severity_level=3
so.enable_cpu_mem_arena = bool(a.arena)
so.add_session_config_entry("session.disable_prepacking", "0" if a.prepack else "1")
so.graph_optimization_level = {"all": ort.GraphOptimizationLevel.ORT_ENABLE_ALL, "basic": ort.GraphOptimizationLevel.ORT_ENABLE_BASIC, "none": ort.GraphOptimizationLevel.ORT_DISABLE_ALL}[a.opt]
res["arena"]=a.arena; res["prepack"]=a.prepack; res["opt"]=a.opt
provs=["CPUExecutionProvider"] if a.provider=="cpu" else ["CoreMLExecutionProvider","CPUExecutionProvider"]
t0=time.perf_counter()
s=ort.InferenceSession(a.model,sess_options=so,providers=provs)
res["load_s"]=round(time.perf_counter()-t0,3); res["session_providers"]=s.get_providers()
res["rss_afterload_mib"]=round(rss_mib(),1)
B,L=a.batch,a.seq
d={"input_ids":np.random.randint(1000,2000,size=(B,L),dtype=np.int64),"attention_mask":np.ones((B,L),dtype=np.int64)}
names=[i.name for i in s.get_inputs()]
if "token_type_ids" in names: d["token_type_ids"]=np.zeros((B,L),dtype=np.int64)
if "position_ids" in names: d["position_ids"]=np.tile(np.arange(L,dtype=np.int64),(B,1))
for n in names:
    if n.startswith("past_key_values"): d[n]=np.zeros((B,8,0,128),dtype=np.float32)
    if n in ("image_features","video_features","audio_features"): d[n]=np.zeros((0,512),dtype=np.float32)
d={k:v for k,v in d.items() if k in names}
t0=time.perf_counter(); s.run(None,d); res["run1_s"]=round(time.perf_counter()-t0,3)
res["rss_after_run1_mib"]=round(rss_mib(),1)
t0=time.perf_counter(); s.run(None,d); res["run2_s"]=round(time.perf_counter()-t0,3)
res["rss_after_run2_mib"]=round(rss_mib(),1)
res["ru_maxrss_mib"]=round(resource.getrusage(resource.RUSAGE_SELF).ru_maxrss/1048576.0,1)
json.dump(res,open(a.out,"w"),indent=1); print(json.dumps(res,indent=1))
