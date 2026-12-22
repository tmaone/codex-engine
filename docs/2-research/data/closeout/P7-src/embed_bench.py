#!/usr/bin/env python3
"""P7: llama-embedding Metal (-ngl 999) vs CPU (-ngl 0) on the R-1 Q8 embedder
(embeddinggemma-2-Q8_0.gguf) and the 0.8B Q4_K_M decoder-as-embedder.
Docs: 'min' (1 token, measures process+load overhead), 'short', 'long'.
3 interleaved reps; wall clock; n_tokens from batch_decode log; RSS from /usr/bin/time -l;
saves the printed vector for a Metal-vs-CPU cosine check."""
import json, math, os, re, subprocess, sys, time

SCRATCH = "/Users/mds/.hermes/cache/scratch/closeout-P7"
R1 = "/Users/mds/.hermes/cache/scratch/codex-research-R1/models"
MODELS = {"embeddinggemma-2": R1 + "/embeddinggemma-2-Q8_0.gguf", "qwen3.5-0.8b": R1 + "/Qwen3.5-0.8B-Q4_K_M.gguf"}
OUT = SCRATCH + "/embed-results.jsonl"
SHORT = "The codex engine stores memory in a local SQLite database and never sends it to a server."
SENT = ("Ranking of candidate documents by relevance requires a compact vector representation of each paragraph, "
        "and the embedding model must map semantically similar passages to nearby points on the unit sphere. ")
LONG = (SENT * 24).strip()
DOCS = {"min": "x", "short": SHORT, "long": LONG}


def loadavg():
    return [round(x, 2) for x in os.getloadavg()]


def run(model_key, ngl, doc_name, rep):
    prompt = DOCS[doc_name]
    args = ["llama-embedding", "-m", MODELS[model_key], "-ngl", str(ngl), "-t", "4", "-c", "2048", "-p", prompt]
    outfile = f"{SCRATCH}/emb-{model_key}-{doc_name}-ngl{ngl}.out"
    t0 = time.perf_counter()
    with open(outfile, "w") as fo, open(SCRATCH + "/emb.err", "w") as fe:
        rc = subprocess.run(["/usr/bin/time", "-l"] + args, stdout=fo, stderr=fe).returncode
    wall = time.perf_counter() - t0
    err = open(SCRATCH + "/emb.err", errors="replace").read()
    def g(pat):
        m = re.search(pat, err)
        return float(m.group(1)) if m else None
    out = open(outfile, errors="replace").read()
    dim = None
    if "embedding 0:" in out:
        dim = len(out.split("embedding 0:", 1)[1].split()[:4096])
    d = {"path": "llama-embedding-1.2.0", "model": model_key, "doc": doc_name, "ngl": ngl, "rep": rep, "rc": rc,
         "wall_s": round(wall, 3), "tokens": g(r"n_tokens = (\d+)"), "n_seq": g(r"n_seq = (\d+)"),
         "max_rss_b": g(r"(\d+)\s+maximum resident set size"), "dim": dim,
         "outfile": outfile, "loadavg_before": loadavg(),
         "abort": next((l.strip() for l in err.splitlines() if "GGML_ASSERT" in l or "error" in l.lower()), None)}
    with open(OUT, "a") as f:
        f.write(json.dumps(d) + "\n")
    print({k: d.get(k) for k in ("model", "doc", "ngl", "rep", "wall_s", "tokens", "max_rss_b", "dim", "rc", "abort")}, flush=True)
    return d


if __name__ == "__main__":
    reps = int(sys.argv[1]) if len(sys.argv) > 1 else 3
    models = sys.argv[2].split(",") if len(sys.argv) > 2 else ["embeddinggemma-2", "qwen3.5-0.8b"]
    for rep in range(1, reps + 1):
        for mk in models:
            for dn in ("min", "short", "long"):
                for ngl in (999, 0):
                    run(mk, ngl, dn, rep)
