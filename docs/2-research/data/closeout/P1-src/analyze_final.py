#!/usr/bin/env python3
"""Correctly parse llama-completion perf blocks from pass1/pass2 and aggregate."""
import json, re, statistics, glob, os

BASE = "/Users/mds/.hermes/cache/scratch/closeout-P1"

# line-anchored: 'common_perf_print:        eval time = ...' vs 'prompt eval time = ...'
RE_EVAL = re.compile(r"common_perf_print:\s+eval time\s*=\s*([\d.]+)\s*ms\s*/\s*(\d+)\s*runs\s*\(\s*([\d.]+)\s*ms per token")
RE_PROMPT = re.compile(r"common_perf_print:\s+prompt eval time\s*=\s*([\d.]+)\s*ms\s*/\s*(\d+)\s*tokens")
RE_SAMP = re.compile(r"common_perf_print:\s+sampling time\s*=\s*([\d.]+)\s*ms")
RE_SAMPLERS = re.compile(r"common_perf_print:\s+samplers time\s*=\s*([\d.]+)\s*ms\s*/\s*(\d+)\s*tokens")
RE_TOTAL = re.compile(r"common_perf_print:\s+total time\s*=\s*([\d.]+)\s*ms\s*/\s*(\d+)\s*tokens")
RE_LOAD = re.compile(r"common_perf_print:\s+load time\s*=\s*([\d.]+)\s*ms")


def parse_err(path):
    s = open(path, errors="replace").read()
    out = {"load_time_ms": None, "eval_ms": None, "eval_runs": None, "eval_ms_per_token": None,
           "prompt_ms": None, "sampling_ms": None, "samplers_ms": None, "total_ms": None, "total_tokens": None}
    if m := RE_EVAL.search(s):
        out["eval_ms"] = float(m.group(1)); out["eval_runs"] = int(m.group(2)); out["eval_ms_per_token"] = float(m.group(3))
    if m := RE_PROMPT.search(s):
        out["prompt_ms"] = float(m.group(1))
    if m := RE_SAMP.search(s):
        out["sampling_ms"] = float(m.group(1))
    if m := RE_SAMPLERS.search(s):
        out["samplers_ms"] = float(m.group(1))
    if m := RE_TOTAL.search(s):
        out["total_ms"] = float(m.group(1)); out["total_tokens"] = int(m.group(2))
    if m := RE_LOAD.search(s):
        out["load_time_ms"] = float(m.group(1))
    if out["eval_ms"] is not None and out["sampling_ms"] is not None and out["eval_runs"]:
        out["effective_ms_per_token"] = (out["eval_ms"] + out["sampling_ms"]) / out["eval_runs"]
    if out["sampling_ms"] is not None and out["total_tokens"]:
        out["sampling_ms_per_token"] = out["sampling_ms"] / out["total_tokens"]
    if out["total_ms"] is not None and out["total_tokens"]:
        out["total_ms_per_token"] = out["total_ms"] / out["total_tokens"]
    return out


def load_pass1():
    rows = []
    for line in open(f"{BASE}/probeB-pass1.log"):
        line = line.strip()
        if line.startswith("{") and '"model"' in line:
            r = json.loads(line)
            r["output_file"] = f"{BASE}/probeB-out-pass1/{r['model']}-ngl{r['ngl']}-{r['rep']}-{'grammar' if r['grammar'] else 'none'}.txt"
            rows.append(r)
    return rows


def load_pass2():
    rows = json.load(open(f"{BASE}/P1-probeB-raw-pass2.json"))
    return rows


def med(xs):
    xs = [x for x in xs if x is not None]
    return round(statistics.median(xs), 2) if xs else None


def fold(rows):
    for r in rows:
        r.update(parse_err(r["output_file"] + ".err"))
    summary = {}
    for model in ("0.8B", "2B", "4B"):
        for ngl in (999, 0):
            for g in (False, True):
                rs = [r for r in rows if r["model"] == model and r["ngl"] == ngl and r["grammar"] == g]
                if not rs:
                    continue
                key = f"{model}|ngl{ngl}|{'grammar' if g else 'none'}"
                summary[key] = {
                    "n": len(rs),
                    "eval_ms_per_token": [round(r["eval_ms_per_token"], 2) for r in rs if r["eval_ms_per_token"]],
                    "eval_median": med([r["eval_ms_per_token"] for r in rs]),
                    "sampling_ms_per_token": [round(r["sampling_ms_per_token"], 2) for r in rs if r.get("sampling_ms_per_token")],
                    "sampling_median": med([r["sampling_ms_per_token"] for r in rs]),
                    "total_ms_per_token": [round(r["total_ms_per_token"], 2) for r in rs if r.get("total_ms_per_token")],
                    "total_median": med([r["total_ms_per_token"] for r in rs]),
                    "effective_median": med([r.get("effective_ms_per_token") for r in rs]),
                    "load_time_ms": [round(r["load_time_ms"], 1) if r["load_time_ms"] else None for r in rs],
                    "loadavg_before": [round(r["loadavg_before"][0], 2) for r in rs],
                    "wall_s": [r["wall_s"] for r in rs],
                }
    return summary


def main():
    p1 = load_pass1()
    p2 = load_pass2()
    s1 = fold(p1)
    s2 = fold(p2)
    json.dump({"pass1": {"rows": p1, "summary": s1}, "pass2": {"rows": p2, "summary": s2}},
              open(f"{BASE}/P1-probeB-analysis.json", "w"), indent=1)
    for name, s in (("PASS1 (contended, 4B ngl0 aborted)", s1), ("PASS2", s2)):
        print("==", name)
        for k, v in s.items():
            print(f"{k:28s} n={v['n']} eval_med={v['eval_median']:7.2f} samp_med={v['sampling_median']:5.2f} total_med={v['total_median']:7.2f} loadavg={v['loadavg_before']}")
    print("\nPaired deltas pass2 (grammar - none):")
    for model in ("0.8B", "2B", "4B"):
        for ngl in (999, 0):
            for rep in (1, 2, 3):
                g = [r for r in p2 if r["model"] == model and r["ngl"] == ngl and r["grammar"] and r["rep"] == rep][0]
                n = [r for r in p2 if r["model"] == model and r["ngl"] == ngl and not r["grammar"] and r["rep"] == rep][0]
                print(f"{model:4s} ngl={ngl:3d} rep={rep}: eval {g['eval_ms_per_token']:6.2f} vs {n['eval_ms_per_token']:6.2f} (d={g['eval_ms_per_token']-n['eval_ms_per_token']:+6.2f}) | total {g['total_ms_per_token']:6.2f} vs {n['total_ms_per_token']:6.2f} (d={g['total_ms_per_token']-n['total_ms_per_token']:+5.2f}) | samp {g['sampling_ms_per_token']:.2f} vs {n['sampling_ms_per_token']:.2f} (d={g['sampling_ms_per_token']-n['sampling_ms_per_token']:+.2f})")


if __name__ == "__main__":
    main()
