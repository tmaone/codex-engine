#!/usr/bin/env python3
"""P7: llama.cpp CLI (Homebrew 1.2.0) and static crate build (llama-cpp-2 0.1.161)
Metal (-ngl 999) vs CPU (-ngl 0), 0.8B Q4_K_M, n=200, same prompt, 3 paired reps."""
import json, os, re, subprocess, sys, time

SCRATCH = "/Users/mds/.hermes/cache/scratch/closeout-P7"
MODEL = "/Users/mds/.hermes/cache/scratch/codex-research-R1/models/Qwen3.5-0.8B-Q4_K_M.gguf"
PROBE = SCRATCH + "/rsbin/target/release/p1probe"
OUT = SCRATCH + "/gguf-results.jsonl"
PROMPT = "Reply with a JSON object."
N = "200"


def loadavg():
    a = os.getloadavg()
    return [round(x, 2) for x in a]


def siblings():
    try:
        out = subprocess.run(["ps", "-Ao", "pid,pcpu,rss,comm"], capture_output=True, text=True).stdout.splitlines()
    except Exception:
        return []
    rows = []
    for line in out[1:]:
        p = line.split(None, 3)
        if len(p) < 4:
            continue
        comm = p[3]
        if any(k in comm for k in ("llama", "mlx", "torch", "python")) and "hindsight" not in comm and "closeout" not in comm:
            try:
                if float(p[1]) > 1.0:
                    rows.append({"pid": int(p[0]), "pcpu": float(p[1]), "rss_mib": round(int(p[2]) / 1024, 1), "comm": comm[:120]})
            except ValueError:
                pass
    return rows[:6]


def run_cli(ngl, verbose_log=None):
    args = ["llama-completion", "-m", MODEL, "-c", "4096", "-t", "4", "-ngl", str(ngl),
            "--temp", "0", "--seed", "42", "-n", N, "--no-warmup", "-no-cnv",
            "--no-display-prompt", "-p", PROMPT]
    if verbose_log:
        args = ["llama-completion", "-v"] + args[1:]
    cmd = ["/usr/bin/time", "-l"] + args
    t0 = time.perf_counter()
    with open(SCRATCH + "/cli.out", "w") as fo, open(SCRATCH + "/cli.err", "w") as fe:
        rc = subprocess.run(cmd, stdout=fo, stderr=fe).returncode
    wall = time.perf_counter() - t0
    err = open(SCRATCH + "/cli.err", errors="replace").read()
    if verbose_log:
        open(verbose_log, "w").write(err)
    def g(pat):
        m = re.search(pat, err)
        return float(m.group(1)) if m else None
    d = {
        "path": "llama.cpp-homebrew-1.2.0-cli", "ngl": ngl, "rc": rc, "wall_s": round(wall, 3),
        "load_ms": g(r"load time =\s+([\d.]+) ms"),
        "ttft_ms": g(r"prompt eval time =\s+([\d.]+) ms"),
        "prompt_tokens": g(r"prompt eval time =\s+[\d.]+ ms /\s+(\d+) tokens"),
        "eval_ms": g(r"eval time =\s+([\d.]+) ms"),
        "eval_runs": g(r"eval time =\s+[\d.]+ ms /\s+(\d+) runs"),
        "ms_per_tok": g(r"eval time =\s+[\d.]+ ms /\s+\d+ runs\s+\(\s*([\d.]+) ms per token"),
        "total_ms": g(r"total time =\s+([\d.]+) ms"),
        "max_rss_b": g(r"(\d+)\s+maximum resident set size"),
        "mtl_embed": "MTL : EMBED_LIBRARY = 1" in err,
        "gpu_layers_line": next((l.strip() for l in err.splitlines() if "offloaded" in l.lower() or "offload" in l.lower()), None),
        "loadavg_before": loadavg(), "siblings_before": siblings(),
    }
    if verbose_log:
        d["metal_lines"] = [l.strip() for l in err.splitlines() if re.search(r"ggml_metal|MTL|Metal|offloaded|MTLCreateSystem", l)][:12]
    return d


def run_crate(ngl, verbose_log=None):
    env = dict(os.environ, P1_NGL=str(ngl), P1_THREADS="4")
    cmd = ["/usr/bin/time", "-l", PROBE, "gen", MODEL, "-", N]
    t0 = time.perf_counter()
    with open(SCRATCH + "/crate.out", "w") as fo, open(SCRATCH + "/crate.err", "w") as fe:
        rc = subprocess.run(cmd, env=env, stdout=fo, stderr=fe).returncode
    wall = time.perf_counter() - t0
    out = open(SCRATCH + "/crate.out", errors="replace").read()
    err = open(SCRATCH + "/crate.err", errors="replace").read()
    if verbose_log:
        open(verbose_log, "w").write(err)
    j = None
    for line in out.splitlines():
        line = line.strip()
        if line.startswith("{") and '"cmd":"gen"' in line:
            try:
                j = json.loads(line)
            except Exception:
                pass
    m = re.search(r"(\d+)\s+maximum resident set size", err)
    d = {
        "path": "llama-cpp-2-0.1.161-static", "ngl": ngl, "rc": rc, "wall_s": round(wall, 3),
        "max_rss_b": int(m.group(1)) if m else None,
        "loadavg_before": loadavg(), "siblings_before": siblings(),
        "stderr_head": [l for l in err.splitlines() if l.strip()][:6],
    }
    if j:
        d.update({
            "backend_ms": j.get("backend_ms"), "load_ms": j.get("load_ms"), "ctx_ms": j.get("ctx_ms"),
            "ttft_ms": j.get("prompt_ms"), "first_token_ms": j.get("first_token_ms"),
            "prompt_tokens": j.get("n_prompt"), "n_out": j.get("n_out"),
            "rest_ms": j.get("rest_ms"), "gen_ms": j.get("gen_ms"), "wall_ms": j.get("wall_ms"),
            "ms_per_tok": round(j["rest_ms"] / (j["n_out"] - 1), 3) if j.get("n_out", 0) > 1 else None,
            "tok_per_s": j.get("tok_per_s_rest"), "text": (j.get("text") or "")[:160],
        })
    return d


if __name__ == "__main__":
    which = sys.argv[1] if len(sys.argv) > 1 else "all"
    reps = int(sys.argv[2]) if len(sys.argv) > 2 else 3
    mode = sys.argv[3] if len(sys.argv) > 3 else "timed"
    with open(OUT, "a") as f:
        for rep in range(1, reps + 1):
            for placement, ngl in (("metal", 999), ("cpu", 0)):
                if which in ("all", "cli"):
                    vlog = (SCRATCH + f"/cli-{placement}-verbose.log") if (mode == "verbose") else None
                    d = run_cli(ngl, vlog)
                    d["rep"] = rep
                    d["mode"] = mode
                    f.write(json.dumps(d) + "\n"); f.flush()
                    print(json.dumps({k: d.get(k) for k in ("path", "ngl", "rep", "wall_s", "ttft_ms", "ms_per_tok", "max_rss_b", "rc")}), flush=True)
                if which in ("all", "crate"):
                    vlog = (SCRATCH + f"/crate-{placement}-verbose.log") if (mode == "verbose") else None
                    d = run_crate(ngl, vlog)
                    d["rep"] = rep
                    d["mode"] = mode
                    f.write(json.dumps(d) + "\n"); f.flush()
                    print(json.dumps({k: d.get(k) for k in ("path", "ngl", "rep", "wall_s", "ttft_ms", "ms_per_tok", "max_rss_b", "rc")}), flush=True)
