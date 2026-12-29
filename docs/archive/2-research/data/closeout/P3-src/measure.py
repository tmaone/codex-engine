
"""P3 close-out probe: ORT/ONNX embedder + reranker RSS and latency (CPU vs CoreML)."""
import argparse, json, os, resource, statistics, subprocess, sys, threading, time
import numpy as np
import onnxruntime as ort
from tokenizers import Tokenizer

def rss_mib():
    out = subprocess.check_output(["ps", "-o", "rss=", "-p", str(os.getpid())]).decode().strip()
    return int(out) / 1024.0

def maxrss_mib():
    # macOS: ru_maxrss is bytes
    v = resource.getrusage(resource.RUSAGE_SELF).ru_maxrss
    return v / (1024.0 * 1024.0)

SHORT_DOC = "def parse_config(path: str) -> Config:\n    with open(path) as f:\n        return Config(**json.load(f))\n"
LONG_DOC = ("The governor samples the resident set of the process with task_info and compares it "
            "against the soft tier target before loading another model. When the projected resident "
            "size crosses the target it degrades in a fixed order: first the reranker is unloaded, "
            "then the language model is down-shifted to a smaller quantisation, and the embedder is "
            "unloaded last because search and recall depend on it. ") * 12
QUERY = "How does the governor decide when to unload a model and emit model.degraded?"
CANDS = [
 "The governor samples the resident set of the process with task_info and compares it against the soft tier target before loading another model. When the projected resident size crosses the target it degrades in a fixed order: first the reranker is unloaded, then the language model is down-shifted, and the embedder is unloaded last.",
 "Embeddings are computed with a fixed sequence length padding class so that the ONNX graph sees a constant input shape and the execution provider can compile it once.",
 "The reranker scores a query against each candidate document and returns logits that are sorted descending to give the final order.",
 "The index is stored in a single SQLite database with a vector table and an FTS5 table for lexical search.",
 "A manifest declares the engine, the model files and their hashes, and the tier budget in MiB.",
 "Grammar-constrained decoding converts a JSON schema or GBNF grammar into a token mask applied at each sampling step.",
 "The daemon is started on demand and exits after an idle timeout; it never listens on a network port.",
 "Telemetry records rss_warm_mb per model together with the context size and backend that produced it.",
 "Tokenisers are loaded once and cached in memory; they cost roughly fifty megabytes per process.",
 "When the machine has only eight gigabytes the max tier must degrade rather than load all models.",
]

def build_embed_inputs(tok, texts, pad_to):
    encs = [tok.encode(t) for t in texts]
    ids = np.zeros((len(texts), pad_to), dtype=np.int64)
    mask = np.zeros((len(texts), pad_to), dtype=np.int64)
    for i, e in enumerate(encs):
        n = min(len(e.ids), pad_to)
        ids[i, :n] = e.ids[:n]
        mask[i, :n] = 1
    return {"input_ids": ids, "attention_mask": mask, "token_type_ids": np.zeros_like(ids)}

def build_rerank_inputs(tok, query, docs, pad_to=None):
    encs = [tok.encode(query, d) for d in docs]
    L = pad_to or max(len(e.ids) for e in encs)
    ids = np.zeros((len(docs), L), dtype=np.int64)
    mask = np.zeros((len(docs), L), dtype=np.int64)
    for i, e in enumerate(encs):
        n = min(len(e.ids), L)
        ids[i, :n] = e.ids[:n]
        mask[i, :n] = 1
    return {"input_ids": ids, "attention_mask": mask}

def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--kind", required=True, choices=["embed", "rerank"])
    ap.add_argument("--model", required=True)
    ap.add_argument("--tokenizer", required=True)
    ap.add_argument("--quant", required=True)
    ap.add_argument("--provider", required=True, choices=["cpu", "coreml"])
    ap.add_argument("--threads", type=int, default=4)
    ap.add_argument("--seq", type=int, default=512)
    ap.add_argument("--seconds", type=float, default=22.0)
    ap.add_argument("--reps", type=int, default=5)
    ap.add_argument("--profile", default="")
    ap.add_argument("--out", required=True)
    a = ap.parse_args()

    res = {"kind": a.kind, "model": os.path.basename(a.model), "quant": a.quant,
           "provider_requested": a.provider, "threads": a.threads, "seq": a.seq,
           "ort_version": ort.__version__, "available_providers": ort.get_available_providers(),
           "sampler_hz": 2, "ts": time.strftime("%Y-%m-%dT%H:%M:%S%z"), "host_load": os.getloadavg()}

    tok = Tokenizer.from_file(a.tokenizer)
    print(f"[stage] tokenizer loaded rss={rss_mib():.1f} t={time.time():.0f}", flush=True)

    so = ort.SessionOptions()
    so.intra_op_num_threads = a.threads
    so.inter_op_num_threads = 1
    so.graph_optimization_level = ort.GraphOptimizationLevel.ORT_ENABLE_ALL
    so.log_severity_level = 3
    providers = ["CPUExecutionProvider"] if a.provider == "cpu" else ["CoreMLExecutionProvider", "CPUExecutionProvider"]

    res["rss_preload_mib"] = round(rss_mib(), 1)
    print(f"[stage] preload rss={res['rss_preload_mib']} providers={providers}", flush=True)
    t0 = time.perf_counter()
    try:
        sess = ort.InferenceSession(a.model, sess_options=so, providers=providers)
    except Exception as e:
        res["error"] = f"{type(e).__name__}: {e}"
        res["load_s"] = round(time.perf_counter() - t0, 3)
        json.dump(res, open(a.out, "w"), indent=1, default=str)
        print(json.dumps(res, indent=1, default=str)); return
    res["load_s"] = round(time.perf_counter() - t0, 3)
    print(f"[stage] session built in {res['load_s']}s rss={rss_mib():.1f} providers={sess.get_providers()}", flush=True)
    res["session_providers"] = sess.get_providers()
    res["rss_afterload_mib"] = round(rss_mib(), 1)

    # inputs
    if a.kind == "embed":
        short = build_embed_inputs(tok, [SHORT_DOC], 32)
        long = build_embed_inputs(tok, [LONG_DOC], a.seq)
        batch = build_embed_inputs(tok, [LONG_DOC] * 4, a.seq)
        res["short_tokens"] = int(short["attention_mask"].sum(1)[0])
        res["long_tokens"] = int(long["attention_mask"].sum(1)[0])
        in_info = {i.name: i for i in sess.get_inputs()}
        def adapt(d):
            b, l = d["input_ids"].shape
            o = {k: v for k, v in d.items() if k in in_info}
            if "position_ids" in in_info and "position_ids" not in o:
                o["position_ids"] = np.tile(np.arange(l, dtype=np.int64), (b, 1))
            for n in in_info:
                if n not in o:
                    if n.startswith("past_key_values"):
                        o[n] = np.zeros((b, 8, 0, 128), dtype=np.float32)
                    elif n in ("image_features", "video_features", "audio_features"):
                        o[n] = np.zeros((0, 512), dtype=np.float32)
            missing = [n for n in in_info if n not in o]
            if missing: raise RuntimeError("unhandled inputs: %s" % missing)
            return o
        short, long, batch = adapt(short), adapt(long), adapt(batch)
        res["extra_inputs"] = sorted(set(in_info) - {"input_ids", "attention_mask", "token_type_ids"})[:6]
    else:
        one = build_rerank_inputs(tok, QUERY, CANDS[:10], None)
        short = None
        long = one
        batch = one
        res["cands"] = 10
        res["pair_tokens_max"] = int(one["attention_mask"].sum(1).max())
        res["pair_tokens_mean"] = round(float(one["attention_mask"].sum(1).mean()), 1)

    def run(d):
        return sess.run(None, d)

    # warmup
    run(batch)
    res["rss_after_warmup_mib"] = round(rss_mib(), 1)
    print(f"[stage] warmup done rss={res['rss_after_warmup_mib']}", flush=True)

    # latency, single call
    def timeit(d, reps):
        ts = []
        for _ in range(reps):
            t = time.perf_counter(); run(d); ts.append((time.perf_counter() - t) * 1000.0)
        return ts
    lat = {}
    if a.kind == "embed":
        lat["short_doc_ms"] = timeit(short, a.reps)
        lat["seq512_ms"] = timeit(long, a.reps)
    else:
        lat["rerank10_ms"] = timeit(one, a.reps)
    print(f"[stage] latency done {lat}", flush=True)
    res["latency"] = {k: {"median": round(statistics.median(v), 1), "min": round(min(v), 1),
                          "max": round(max(v), 1), "runs": [round(x, 1) for x in v]} for k, v in lat.items()}

    # steady loop >= seconds with 2 Hz sampler
    samples, stop = [], threading.Event()
    def sample():
        while not stop.is_set():
            try: samples.append(rss_mib())
            except Exception: pass
            time.sleep(0.5)
    th = threading.Thread(target=sample, daemon=True); th.start()
    counts, t_start = 0, time.perf_counter()
    while time.perf_counter() - t_start < a.seconds:
        run(batch); counts += 1
    stop.set(); th.join()
    dur = time.perf_counter() - t_start
    res["steady"] = {"duration_s": round(dur, 1), "inferences": counts,
                     "inf_per_s": round(counts / dur, 2),
                     "rss_samples": len(samples), "rss_min_mib": round(min(samples), 1),
                     "rss_median_mib": round(statistics.median(samples), 1),
                     "rss_max_mib": round(max(samples), 1)}
    res["rss_post_steady_mib"] = round(rss_mib(), 1)
    res["ru_maxrss_mib"] = round(maxrss_mib(), 1)
    res["rss_peak_mib"] = round(max(max(samples), maxrss_mib()), 1)

    # provider placement via profiling (optional, after timings)
    print(f"[stage] steady done {res['steady']}", flush=True)
    if a.profile:
        so2 = ort.SessionOptions(); so2.intra_op_num_threads = a.threads
        so2.enable_profiling = True; so2.profile_file_prefix = a.profile
        s2 = ort.InferenceSession(a.model, sess_options=so2, providers=providers)
        s2.run(None, batch)
        pf = s2.end_profiling()
        try:
            ev = json.load(open(pf))
            from collections import Counter
            c = Counter(e.get("args", {}).get("provider", "?") for e in ev if e.get("cat") == "Node")
            res["profile_node_events_by_provider"] = dict(c)
        except Exception as e:
            res["profile_parse_error"] = str(e)
        try: os.remove(pf)
        except Exception: pass

    json.dump(res, open(a.out, "w"), indent=1, default=str)
    print(json.dumps(res, indent=1, default=str))

if __name__ == "__main__":
    main()
