#!/usr/bin/env python3
"""MODEL_CAPS probes (T217 / ORD-213) — measure one model and write its caps record.

Each cap is a value with provenance: the probe, host fingerprint, engine version, model hash
(`m1:<16 hex>`, header + size) and time. Nothing is declared here: every value comes from a
measurement on this host, or from the gate transcripts named with --gate-json.

Caps measured per model:
  facts      arch, quant, size_bytes, model_hash          (tuner profile / GGUF facts)
  ctx        largest context that loads and generates    (llama-cli -c <n> -n 1)
  grammar    grammar-constrained JSON output parses      (llama-cli --grammar, GBNF)
  json_schema structured output via JSON schema          (llama-cli -j SCHEMA)
  tools      protocol tool calls + gate overall          (--gate-json: coding gate)
  pp_tok_s / tg_tok_s / memory_rss_mb  (llama-bench -p 512 -n 128; /usr/bin/time -l)

Usage:
  eval/caps/probe_caps.py --id qwen3.5-2b --variant Q4_K_M \
      --file /Volumes/ext/models/Qwen3.5-2B-Q4_K_M.gguf \
      --gate-json /tmp/t214-gate.json --ctx-probe 8192,16384,32768
"""
import argparse
import json
import os
import re
import subprocess
import sys
import time
from pathlib import Path

HOME = os.environ.get("HOME", "/Users/mds")
CODEX = os.environ.get("CODEX_BIN", "target/debug/codex")
ENGINE_BIN = os.environ.get("LLAMA_CPP_BIN", f"{HOME}/.hermes/tools/llama.cpp-v1.3.0/build-full/bin")
CLI = os.path.join(ENGINE_BIN, "llama-cli")
BENCH = os.path.join(ENGINE_BIN, "llama-bench")

GBNF = 'root ::= "{" ws "\\"ok\\"" ws ":" ws ("true" | "false") ws "}" ws\nws ::= " "*'
SCHEMA = {"type": "object", "properties": {"ok": {"type": "boolean"}}, "required": ["ok"], "additionalProperties": False}


def run(cmd, timeout=600):
    t0 = time.time()
    p = subprocess.run(cmd, capture_output=True, text=True, timeout=timeout)
    return p.returncode, p.stdout, p.stderr, time.time() - t0


def state_models_dir():
    """The models state dir the CLI uses (`codex models paths --json` → state.path parent)."""
    rc, out, err, _ = run([CODEX, "models", "paths", "--json"], timeout=60)
    if rc != 0:
        raise SystemExit(f"codex models paths failed: {err.strip()[:300]}")
    value = json.loads(out)
    state = Path(value["state"]["path"])
    return state.parent if state.name == "models" else state


def codex_bin():
    return os.path.abspath(CODEX)


def newest_profile(models_dir, file_path):
    """The tuner profile for the file (newest by mtime), or None."""
    profiles = models_dir / "models" / "profiles"
    best = None
    for path in sorted(profiles.glob("*.json")):
        try:
            data = json.loads(path.read_text())
        except Exception:
            continue
        model = data.get("model") or {}
        if model.get("path") == file_path:
            if best is None or path.stat().st_mtime > best[0]:
                best = (path.stat().st_mtime, data)
    return best[1] if best else None


def tune_if_needed(models_dir, args):
    prof = newest_profile(models_dir, args.file)
    if prof is not None and not args.retune:
        print(f"  tuner profile found: {prof.get('model', {}).get('hash')} ({prof.get('engine_version')})")
        return prof
    print("  running tuner (--bench --quick) …")
    cmd = [codex_bin(), "models", "tune", args.id, "--model-file", args.file, "--engine", BENCH, "--bench", "--quick"]
    rc, out, err, secs = run(cmd, timeout=1800)
    if rc != 0:
        raise SystemExit(f"tuner failed ({rc}): {(out + err)[-400:]}")
    prof = newest_profile(models_dir, args.file)
    if prof is None:
        raise SystemExit("tuner produced no profile for the file")
    print(f"  tuner done in {secs:.0f}s: {prof['model']['hash']}")
    return prof


def probe_ctx(file, ctxs, threads, n_gpu_layers):
    """Largest ctx that loads and generates one token; returns (best, tried)."""
    tried = {}
    best = None
    for ctx in sorted(ctxs):
        cmd = [CLI, "-m", file, "-c", str(ctx), "-n", "1", "-p", "hi", "--temp", "0", "--seed", "1",
               "-ngl", str(n_gpu_layers), "-t", str(threads), "--flash-attn", "on", "--single-turn"]
        try:
            rc, out, err, secs = run(cmd, timeout=900)
            ok = rc == 0
        except subprocess.TimeoutExpired:
            ok, secs = False, 900.0
        tried[ctx] = {"ok": ok, "secs": round(secs, 1)}
        print(f"  ctx {ctx}: {'ok' if ok else 'FAIL'} ({secs:.0f}s)")
        if ok:
            best = ctx
    return best, tried


def probe_grammar(file, threads, n_gpu_layers):
    prompt = "Reply with only a JSON object: {\"ok\": true}"
    cmd = [CLI, "-m", file, "-c", "4096", "-n", "48", "-p", prompt, "--temp", "0", "--seed", "1",
           "-ngl", str(n_gpu_layers), "-t", str(threads), "--flash-attn", "on", "--single-turn",
           "--reasoning", "off", "--grammar", GBNF]
    rc, out, err, _ = run(cmd, timeout=600)
    if rc != 0:
        return False, {"rc": rc, "tail": out[-200:]}
    ok, sample = extract_json(out, ("ok",))
    return ok, {"output_tail": out[-200:]}


def probe_json_schema(file, threads, n_gpu_layers):
    prompt = "Reply with a JSON object whose only key is ok set to a boolean."
    cmd = [CLI, "-m", file, "-c", "4096", "-n", "64", "-p", prompt, "--temp", "0", "--seed", "1",
           "-ngl", str(n_gpu_layers), "-t", str(threads), "--flash-attn", "on", "--single-turn",
           "--reasoning", "off", "-j", json.dumps(SCHEMA, separators=(",", ":"))]
    rc, out, err, _ = run(cmd, timeout=600)
    if rc != 0:
        return False, {"rc": rc, "tail": out[-200:]}
    ok, sample = extract_json(out, ("ok",))
    return ok, {"output_tail": out[-200:]}


def extract_json(text, keys):
    """Find the last JSON object in the output; check the keys are present."""
    for match in reversed(list(re.finditer(r"\{[^{}]*\}", text))):
        try:
            value = json.loads(match.group(0))
        except Exception:
            continue
        if isinstance(value, dict) and all(k in value for k in keys):
            return True, value
    return False, None


def probe_bench(file, threads, n_gpu_layers):
    """llama-bench: pp512 and tg128 (t/s), JSON output when available."""
    cmd = [BENCH, "-m", file, "-p", "512", "-n", "128", "-ngl", str(n_gpu_layers), "-t", str(threads),
           "-fa", "1", "-r", "2", "-o", "json"]
    rc, out, err, _ = run(cmd, timeout=1200)
    pp = tg = None
    if rc == 0:
        try:
            rows = json.loads(out[out.index("["):])
            for row in rows:
                name = str(row.get("n_prompt", "")) + "/" + str(row.get("n_gen", ""))
                tps = row.get("avg_ts")
                if row.get("n_gen", 0) == 0 and row.get("n_prompt", 0) > 0:
                    pp = tps
                if row.get("n_gen", 0) > 0 and row.get("n_prompt", 0) == 0:
                    tg = tps
        except Exception:
            pass
    if pp is None or tg is None:
        m = {}
        for key in ("pp512", "tg128"):
            mm = re.search(rf"\|?\s*{key}[^|]*\|\s*([0-9.]+)", out)
            if mm:
                m[key] = float(mm.group(1))
        pp = pp if pp is not None else m.get("pp512")
        tg = tg if tg is not None else m.get("tg128")
    return pp, tg, {"rc": rc, "tail": out[-160:] if rc != 0 else ""}


def probe_memory(file, threads, n_gpu_layers):
    """Peak RSS of llama-cli loading the model at ctx 4096 and generating one token."""
    cmd = ["/usr/bin/time", "-l", CLI, "-m", file, "-c", "4096", "-n", "1", "-p", "hi", "--temp", "0",
           "--seed", "1", "-ngl", str(n_gpu_layers), "-t", str(threads), "--flash-attn", "on", "--single-turn"]
    rc, out, err, _ = run(cmd, timeout=600)
    mb = None
    for line in (out + err).splitlines():
        mm = re.search(r"(\d+)\s+maximum resident set size", line) or re.search(
            r"maximum resident set size\s*=\s*(\d+)", line)
        if mm:
            mb = round(int(mm.group(1)) / (1024 * 1024), 1)
    return mb, rc


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--id", required=True)
    ap.add_argument("--variant", default=None)
    ap.add_argument("--file", required=True)
    ap.add_argument("--gate-json", default=None, help="coding gate result json for this model")
    ap.add_argument("--ctx-probe", default="8192,16384,32768", help="comma ctx sizes to try (empty: skip)")
    ap.add_argument("--ctx-max", type=int, default=None, help="declared ctx ceiling (roster); a ctx above it is not tried")
    ap.add_argument("--threads", type=int, default=7)
    ap.add_argument("--ngl", type=int, default=99)
    ap.add_argument("--retune", action="store_true")
    args = ap.parse_args()

    models_dir = state_models_dir()
    prof = tune_if_needed(models_dir, args)
    facts = prof["model"]
    host = prof.get("host_fingerprint", "")
    engine = prof.get("engine_version", "")
    now = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())

    def prov():
        return {"host": host, "engine": engine, "model_hash": facts["hash"], "measured_at": now}

    def cap(value, probe, note=None):
        c = {"value": value, "probe": probe}
        c.update(prov())
        if note:
            c["note"] = note
        return c

    caps = {}
    caps["arch"] = cap(facts["arch"], "GGUF header")
    caps["quant"] = cap(facts["quant"], "GGUF header", "general.file_type")
    caps["size_bytes"] = cap(facts["size_bytes"], "GGUF header")
    caps["model_hash"] = cap(facts["hash"], "GGUF header + size (blake3, m1:)")

    # context: the tuner's max_context plus the probe ladder
    mc = prof.get("max_context")
    tune_ctx = mc.get("ctx") if isinstance(mc, dict) else mc
    ctxs = [int(x) for x in args.ctx_probe.split(",") if x.strip()]
    if args.ctx_max is not None:
        ctxs = [c for c in ctxs if c <= args.ctx_max]
    best_ctx, tried = (None, {}) if not ctxs else probe_ctx(args.file, ctxs, args.threads, args.ngl)
    if tune_ctx:
        tried = {**{str(k): v for k, v in tried.items()}}
    caps["ctx"] = cap(best_ctx if best_ctx else tune_ctx, "llama-cli -c <n> -n 1 (loads and generates)",
                      f"tuner max_context={tune_ctx}; tried={json.dumps(tried) if tried else 'none'}")

    grammar_ok, grammar_detail = probe_grammar(args.file, args.threads, args.ngl)
    caps["grammar"] = cap(grammar_ok, "llama-cli --grammar GBNF, reasoning off (JSON object with ok:bool)",
                          json.dumps(grammar_detail)[:300])
    schema_ok, schema_detail = probe_json_schema(args.file, args.threads, args.ngl)
    caps["json_schema"] = cap(schema_ok, "llama-cli -j JSON schema, reasoning off (object with ok:bool)",
                              json.dumps(schema_detail)[:300])
    caps["structured_output"] = cap(grammar_ok or schema_ok, "grammar | json_schema")

    pp, tg, bench_detail = probe_bench(args.file, args.threads, args.ngl)
    caps["pp_tok_s"] = cap(round(pp, 2) if pp else None, "llama-bench -p 512 -r 2 (t/s)")
    caps["tg_tok_s"] = cap(round(tg, 2) if tg else None, "llama-bench -n 128 -r 2 (t/s)")
    if prof.get("frontier"):
        caps["tuner_pp8_tok_s"] = cap(prof["frontier"][0].get("mean_tok_s"),
                                      "tuner --measure frontier point (llama-bench -p 8 -n 0: prompt processing)")

    rss, rss_rc = probe_memory(args.file, args.threads, args.ngl)
    caps["memory_rss_mb"] = cap(rss, "peak RSS of llama-cli at ctx 4096 (/usr/bin/time -l)",
                                None if rss_rc == 0 else f"llama-cli rc={rss_rc}")

    if args.gate_json:
        with open(args.gate_json) as fh:
            gate = json.load(fh)
        dims = gate.get("dimensions", {})
        caps["tools"] = cap(
            bool((dims.get("tool_call_validity") or {}).get("rate", 0) > 0),
            "codex models run transcripts (coding gate; protocol tool-call steps)",
            json.dumps({"tool_call_validity": (dims.get("tool_call_validity") or {}).get("rate"),
                        "gate_overall": (gate.get("overall") or {}).get("rate"),
                        "gate": gate.get("gate")}),
        )
        caps["gate_overall"] = cap((gate.get("overall") or {}).get("rate"), "coding gate 16-task scorer")

    record = {
        "model": args.id,
        "variant": args.variant,
        "model_file": args.file,
        "size_bytes": facts["size_bytes"],
        "quant": facts["quant"],
        "arch": facts["arch"],
        **prov(),
        "caps": caps,
    }
    out_path = models_dir / "models" / "caps" / f"{args.id}.json"
    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_text(json.dumps(record, indent=2) + "\n")
    print(f"wrote {out_path}")
    for name, c in caps.items():
        print(f"  {name:<16} {c['value']}  [{c['probe']}]")


if __name__ == "__main__":
    main()
