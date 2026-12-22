
"""Compare CoreML EP MLComputeUnits settings on the bge-small embedder (fp32) and int8 reranker."""
import json, os, resource, statistics, subprocess, sys, time
import numpy as np, onnxruntime as ort
from tokenizers import Tokenizer
def rss():
    return round(int(subprocess.check_output(["ps","-o","rss=","-p",str(os.getpid())]).decode())/1024.0,1)

def run(model, tokpath, kind, units, reps=3):
    tok = Tokenizer.from_file(tokpath)
    ids = tok.encode("def f(x):\n    return x + 1\n" * 40).ids[:512]
    L = 512
    arr = np.zeros((1, L), dtype=np.int64); arr[0, :len(ids)] = ids
    mask = np.zeros((1, L), dtype=np.int64); mask[0, :len(ids)] = 1
    d = {"input_ids": arr, "attention_mask": mask}
    so = ort.SessionOptions(); so.intra_op_num_threads = 4; so.log_severity_level = 3
    po = {"ModelFormat": "MLProgram", "MLComputeUnits": units, "RequireStaticInputShapes": "0"}
    t0 = time.perf_counter()
    s = ort.InferenceSession(model, sess_options=so, providers=[("CoreMLExecutionProvider", po), "CPUExecutionProvider"])
    load = time.perf_counter() - t0
    names = {i.name for i in s.get_inputs()}
    if "token_type_ids" in names: d["token_type_ids"] = np.zeros_like(arr)
    if "position_ids" in names: d["position_ids"] = arr.copy()
    for n in names:
        if n.startswith("past_key_values"): d[n] = np.zeros((1, 8, 0, 128), dtype=np.float32)
        if n in ("image_features","video_features","audio_features"): d[n] = np.zeros((0,512), dtype=np.float32)
    d = {k: v for k, v in d.items() if k in names}
    s.run(None, d)  # warmup
    ts = []
    for _ in range(reps):
        t = time.perf_counter(); s.run(None, d); ts.append(round((time.perf_counter()-t)*1000, 1))
    out = {"model": os.path.basename(model), "units": units, "load_s": round(load, 2),
           "providers": s.get_providers(), "rss_after": rss(), "rss_peak": round(resource.getrusage(resource.RUSAGE_SELF).ru_maxrss/1048576.0,1),
           "lat_ms_runs": ts, "lat_ms_median": statistics.median(ts), "seq": L}
    del s
    return out

model = sys.argv[1]; tok = sys.argv[2]
res = []
for units in ["ALL", "CPUOnly", "CPUAndGPU"]:
    try:
        res.append(run(model, tok, "embed", units))
    except Exception as e:
        res.append({"units": units, "error": f"{type(e).__name__}: {e}"})
print(json.dumps(res, indent=1))
