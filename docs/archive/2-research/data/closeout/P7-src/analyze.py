#!/usr/bin/env python3
import json, os, re, statistics as st

S = "/Users/mds/.hermes/cache/scratch/closeout-P7"
out = {"probe": "P7", "host": {"os": "macOS 27.3.1 (26C91)", "cpu": "Apple M1", "gpu": "Apple M1 8-core, Metal 4 (system_profiler)",
                                "mem_bytes": 17179869184, "accelerate": True, "metal_framework": True, "coreml_framework": True},
       "loadavg_at_end": [round(x, 2) for x in os.getloadavg()]}

# --- GGUF runs
rows = [json.loads(l) for l in open(S + "/gguf-results.jsonl")]
timed = [r for r in rows if r.get("mode") == "timed" and r.get("rc") == 0]
gg = {}
for r in timed:
    key = r["path"] + "|" + ("metal" if r["ngl"] == 999 else "cpu")
    gg.setdefault(key, []).append(r)
out["gguf"] = {}
for k, rs in gg.items():
    tok = [r["ms_per_tok"] for r in rs]
    ttfts = [ (r["ttft_ms"] + (r.get("first_token_ms") or 0)) for r in rs]
    out["gguf"][k] = {"n": len(rs), "ms_per_tok": {"values": tok, "median": round(st.median(tok), 2), "min": round(min(tok), 2), "max": round(max(tok), 2)},
                      "ttft_ms": {"values": [round(x, 1) for x in ttfts], "median": round(st.median(ttfts), 1)},
                      "wall_s": {"median": round(st.median([r["wall_s"] for r in rs]), 2), "min": round(min(r["wall_s"] for r in rs), 2)},
                      "max_rss_mib": {"median": round(st.median([r["max_rss_b"] for r in rs]) / 1048576, 1), "min": round(min(r["max_rss_b"] for r in rs) / 1048576, 1)},
                      "loadavg_median": round(st.median([r["loadavg_before"][0] for r in rs]), 1)}
first = [r for r in rows if r.get("mode") == "verbose"]
out["gguf_first_run"] = [{k: r.get(k) for k in ("path", "ngl", "wall_s", "ttft_ms", "first_token_ms", "ms_per_tok", "load_ms", "backend_ms", "ctx_ms")} for r in first]
comp = [l for l in open(S + "/crate-metal-verbose.log") if "compiled '" in l]
out["metal_compile"] = {"n_libs": len(comp), "sum_compile_s": round(sum(float(l.rsplit(" in ", 1)[1].split()[0]) for l in comp), 1),
                        "max_lib_s": max(float(l.rsplit(" in ", 1)[1].split()[0]) for l in comp),
                        "crate_first_run_wall_s": [r["wall_s"] for r in first if r["path"].startswith("llama-cpp-2") and r["ngl"] == 999]}

# --- MLX
mlx = [json.loads(l) for l in open(S + "/mlx-results.jsonl")]
out["mlx"] = {}
for r in mlx:
    key = r["label"]
    out["mlx"].setdefault(key, []).append({k: r.get(k) for k in ("rep", "load_s", "ttft_ms", "ms_per_tok", "total_s", "prompt_tokens", "gen_tokens",
                                                               "max_rss_b", "mlx_peak_gb", "mlx_active_gb_end", "tps_reported", "loadavg_before", "dev_device_name",
                                                               "dev_architecture", "dev_max_recommended_working_set_size", "mx_device", "mlx_metal_is_available")})
out["mlx_cli"] = []
for f in ("mlxcli1", "mlxcli2"):
    e = open(S + "/" + f + ".err").read(); o = open(S + "/" + f + ".out").read()
    rec = {"err_real_s": float(re.search(r"([\d.]+) real", e).group(1)),
           "max_rss_b": int(re.search(r"(\d+)\s+maximum resident", e).group(1)),
           "peak_memory_gb": float(re.search(r"Peak memory: ([\d.]+) GB", o).group(1)),
           "prompt": re.search(r"Prompt: (.*)", o).group(1), "generation": re.search(r"Generation: (.*)", o).group(1)}
    rec["ms_per_tok"] = round(1000.0 / float(re.search(r"([\d.]+) tokens-per-sec", rec["generation"]).group(1)), 2)
    out["mlx_cli"].append(rec)

# --- embeddings
emb = [json.loads(l) for l in open(S + "/embed-results.jsonl")]
out["embed"] = {}
overhead = {}
for mk in ("embeddinggemma-2",):
    for ngl in (999, 0):
        vals = [r["wall_s"] for r in emb if r["model"] == mk and r["ngl"] == ngl and r["doc"] == "min" and r["rc"] == 0]
        overhead[(mk, ngl)] = st.median(vals)
    for doc in ("short", "long"):
        for ngl in (999, 0):
            rs = [r for r in emb if r["model"] == mk and r["ngl"] == ngl and r["doc"] == doc and r["rc"] == 0]
            walls = [r["wall_s"] for r in rs]
            enc = [w - overhead[(mk, ngl)] for w in walls]
            out["embed"][f"{mk}|{doc}|{'metal' if ngl==999 else 'cpu'}"] = {
                "n": len(rs), "tokens": rs[0]["tokens"], "wall_s": [round(w, 3) for w in walls],
                "wall_median_s": round(st.median(walls), 3), "overhead_min_s": round(overhead[(mk, ngl)], 3),
                "encode_median_s": round(st.median(enc), 3), "encode_vals": [round(x, 3) for x in enc],
                "max_rss_mib": round(st.median([r["max_rss_b"] for r in rs]) / 1048576, 1), "dim": rs[0]["dim"]}
out["embed_qwen_as_embedder"] = [{k: r.get(k) for k in ("ngl", "doc", "wall_s", "tokens", "max_rss_b", "rc", "dim")}
                                 for r in emb if r["model"] == "qwen3.5-0.8b"]
out["embed_cosine"] = json.load(open(S + "/embed-cosine.json")) if os.path.exists(S + "/embed-cosine.json") else None

# --- torch
out["torch"] = json.load(open(S + "/torch-results.json"))
out["siblings_snapshot"] = [l.strip() for l in os.popen("ps -Ao pid,pcpu,rss,comm | grep -E 'llama-server|mlx_lm.lora|mlx_lm' | grep -v grep").read().splitlines()]
allo = [r["loadavg_before"][0] for r in rows] + [r["loadavg_before"][0] for r in mlx] + [r["loadavg_before"][0] for r in emb]
out["loadavg_1min_observed"] = {"min": min(allo), "max": max(allo), "median": st.median(allo)}
out["llamabench_md"] = open(S + "/llamabench.md").read().strip().splitlines()[-8:]
out["ioreg_device_util_line"] = os.popen("ioreg -l -w0 | grep -m1 'Device Utilization %'").read().strip()[-260:]
json.dump(out, open("/Users/mds/codex-engine/docs/2-research/data/closeout/P7-probe.json", "w"), indent=1)
print(json.dumps({k: out[k] for k in ("gguf", "gguf_first_run", "metal_compile", "mlx_cli", "embed", "embed_cosine")}, indent=1)[:7000])
print("MLX", json.dumps(out["mlx"], indent=0)[:2500])
print("TORCH", json.dumps(out["torch"]["results"], indent=0))
print("SIB", out["siblings_snapshot"], out["ioreg_device_util_line"])
