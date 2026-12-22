#!/usr/bin/env python3
"""P1-B: idle-host grammar CPU tax for 0.8B/2B/4B, llama-completion 1.2.0, n=200.

Writes raw JSON to stdout/file; records load average and heavy processes before every run.
"""
import json
import os
import re
import subprocess
import sys
import time
from datetime import datetime, timezone

HOME = "/Users/mds"
MODELS = [
    ("0.8B", f"{HOME}/.hermes/cache/scratch/codex-research-R1/models/Qwen3.5-0.8B-Q4_K_M.gguf"),
    ("2B", f"{HOME}/.hermes/cache/scratch/codex-research-R1/models/Qwen3.5-2B-Q4_K_M.gguf"),
    ("4B", f"{HOME}/.hermes/cache/scratch/codex-research-R1/models/Qwen3.5-4B-Q4_K_M.gguf"),
]
GRAMMAR = "/Users/mds/codex-engine/docs/2-research/data/R2-contract.gbnf"
BIN = "/opt/homebrew/bin/llama-completion"
OUTDIR = "/Users/mds/.hermes/cache/scratch/closeout-P1/probeB-out-pass2"
REPS = 3
N = 200
PROMPT = "Reply with a JSON object."

EVAL_RE = re.compile(r"eval time\s*=\s*([\d.]+)\s*ms\s*/\s*(\d+)\s*runs\s*\(\s*([\d.]+)\s*ms per token,\s*([\d.]+)\s*tokens per second\)")
LOAD_RE = re.compile(r"load time\s*=\s*([\d.]+)\s*ms")
VOCAB_RE = re.compile(r"n_vocab\s*=\s*(\d+)|vocab(?:\s+size)?\s*[=:]\s*(\d+)", re.I)
RULES_RE = re.compile(r"n_rules\s*[=:]\s*(\d+)")
NOTOK_RE = re.compile(r"n_tokens\s*=\s*(\d+)")


def heavy_procs():
    out = subprocess.run(["ps", "-A", "-o", "pid,pcpu,comm"], capture_output=True, text=True).stdout
    rows = []
    for line in out.splitlines()[1:]:
        parts = line.split(None, 2)
        if len(parts) < 3:
            continue
        pid, pcpu, comm = parts
        try:
            cpu = float(pcpu)
        except ValueError:
            continue
        low = comm.lower()
        if cpu >= 1.0 and any(k in low for k in ("llama", "mlx", "cargo", "rustc", "python", "clang", "qemu", "lima", "colima", "node")):
            rows.append({"pid": int(pid), "cpu": cpu, "comm": comm})
    return rows


def loadavg():
    return os.getloadavg()


def run_once(model_path, use_grammar, tag, rep, ngl):
    cmd = [
        BIN, "-m", model_path, "-c", "4096", "-t", "4", "-ngl", str(ngl), "--temp", "0",
        "-n", str(N), "--no-warmup", "-no-cnv", "--no-display-prompt",
        "-p", PROMPT,
    ]
    if use_grammar:
        cmd += ["--grammar-file", GRAMMAR]
    la_before = loadavg()
    procs_before = heavy_procs()
    t0 = time.monotonic()
    p = subprocess.run(cmd, capture_output=True, text=True)
    wall = time.monotonic() - t0
    la_after = loadavg()
    stderr = p.stderr
    stdout = p.stdout
    m = EVAL_RE.search(stderr)
    load_m = LOAD_RE.search(stderr)
    vocab = None
    for vm in VOCAB_RE.finditer(stderr):
        vocab = int(vm.group(1) or vm.group(2))
    rules_m = RULES_RE.search(stderr) or RULES_RE.search(stdout)
    # also capture grammar init line(s)
    g_lines = [ln.strip() for ln in stderr.splitlines() if re.search(r"grammar|n_rules", ln, re.I)][:12]
    outname = f"{OUTDIR}/{tag}-ngl{ngl}-{rep}-{'grammar' if use_grammar else 'none'}.txt"
    with open(outname, "w") as f:
        f.write(stdout)
    with open(outname + ".err", "w") as f:
        f.write(stderr)
    return {
        "ts": datetime.now(timezone.utc).isoformat(),
        "model": tag,
        "grammar": use_grammar,
        "rep": rep,
        "ngl": ngl,
        "cmd": " ".join(cmd),
        "exit_code": p.returncode,
        "wall_s": round(wall, 3),
        "eval_ms_total": float(m.group(1)) if m else None,
        "eval_runs": int(m.group(2)) if m else None,
        "ms_per_token": float(m.group(3)) if m else None,
        "tok_per_s": float(m.group(4)) if m else None,
        "load_time_ms": float(load_m.group(1)) if load_m else None,
        "n_vocab": vocab,
        "n_rules": int(rules_m.group(1)) if rules_m else None,
        "loadavg_before": list(la_before),
        "loadavg_after": list(la_after),
        "heavy_procs_before": procs_before,
        "grammar_lines": g_lines,
        "stdout_head": stdout[:200],
        "stdout_len": len(stdout),
        "output_file": outname,
    }


def main():
    os.makedirs(OUTDIR, exist_ok=True)
    results = []
    for ngl in (999, 0):
        for tag, path in MODELS:
            for rep in range(1, REPS + 1):
                # alternate order to counter drift
                order = [False, True] if rep % 2 == 1 else [True, False]
                for use_g in order:
                    r = run_once(path, use_g, tag, rep, ngl)
                    results.append(r)
                    print(json.dumps({k: r[k] for k in ("model", "ngl", "grammar", "rep", "ms_per_token", "wall_s", "loadavg_before", "exit_code", "n_vocab", "n_rules")}), flush=True)
    out = "/Users/mds/.hermes/cache/scratch/closeout-P1/P1-probeB-raw-pass2.json"
    with open(out, "w") as f:
        json.dump(results, f, indent=1)
    print("WROTE", out)


if __name__ == "__main__":
    main()
