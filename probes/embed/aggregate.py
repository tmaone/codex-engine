#!/usr/bin/env python3
"""Assemble EMB-results.json / EMB-latency.json / EMB-build.json from the part-2 runs.

Inputs: data/emb/{sample.json, slice.json, qsents.jsonl, variants.json, rerank.json, verdict.json}
        data/emb/idx/*__main.json, idx/*__slice.json
Outputs: docs/2-research/data/program-surface/EMB-{results,latency,build}.json
"""
from __future__ import annotations

import collections
import glob
import hashlib
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import corpus as C  # noqa: E402

OUT = C.D
IDX = os.path.join(C.EMB_DIR, "idx")
QS = os.path.join(C.EMB_DIR, "qsents.jsonl")

# licence gate is on shipping, not on evaluation (protocol 28 §6); the table records it per model
LICENCE = {
    "bge-small": "MIT", "granite-97m": "Apache-2.0", "embeddinggemma": "Gemma Terms of Use (use-restricted)",
    "harrier-270m": "MIT", "gte-modernbert": "Apache-2.0", "qwen3-emb": "Apache-2.0",
    "pplx-embed": "MIT", "jina-v5-nano": "CC-BY-NC-4.0 (evaluation only — not shippable)",
}

PART1_ULTRA = {
    "measured": False,
    "status": ("not measured — owner decision: $0 API budget, no OpenAI/Gemini/Voyage key configured in this "
               "environment; no API calls made. Embeddings must match between index and query, so an ULTRA "
               "(API) index is a user-side choice at ship time (user brings the key, we export/import the "
               "vectors), not an index we build"),
    "expectation_from_part1": {
        "text-embedding-3-large": {"dims": 3072, "price_per_M_tokens": 0.13, "cost_200k_units_usd": 7.8, "mmteb_v2": 58.93},
        "gemini-embedding-001": {"dims": 3072, "price_per_M_tokens": 0.15, "cost_200k_units_usd": 9.0, "mmteb_v2": 68.37},
        "gemini-embedding-2": {"dims": 3072, "price_per_M_tokens": 0.20, "cost_200k_units_usd": 12.0, "ctx": 8192},
        "voyage-4-large": {"price_per_M_tokens": 0.12, "cost_200k_units_usd": 7.2, "ctx": 32768, "mrl": "256-2048"},
        "voyage-4-lite": {"price_per_M_tokens": 0.02, "cost_200k_units_usd": 1.2},
        "qwen3-embedding-4b-local": {"build_200k_hours_modeled": 120},
        "qwen3-embedding-8b-local": {"build_200k_hours_modeled": 226, "mmteb_v2": 70.58},
    },
    "note": "index size at 3072d int8 = 614 MB for 200k units (8x the 384d index); MRL truncation to 1024/512 is the mitigation (part 1 W41/W42: retrieval degrades fastest of the MRL cuts)",
    "decision": "offer as optional index-time choice (export/import of a user-supplied API-key index), not shipped; see report section 5 for the evidence-based recommendation",
}


def load_idx(pattern):
    out = {}
    for f in sorted(glob.glob(os.path.join(IDX, pattern))):
        m = json.load(open(f))
        out[m["model"]] = m
    return out


def main():
    sample = json.load(open(os.path.join(C.EMB_DIR, "sample.json")))
    sl = json.load(open(os.path.join(C.EMB_DIR, "slice.json")))
    qs = [json.loads(l) for l in open(QS)]
    main_idx = load_idx("*__main.json")
    slice_idx = load_idx("*__slice.json")
    variants = json.load(open(os.path.join(C.EMB_DIR, "variants_bge.json"))) if os.path.exists(os.path.join(C.EMB_DIR, "variants_bge.json")) else {}
    vprog = json.load(open(os.path.join(C.EMB_DIR, "variants_program_by_source.json"))) if os.path.exists(os.path.join(C.EMB_DIR, "variants_program_by_source.json")) else {}
    rerank = json.load(open(os.path.join(C.EMB_DIR, "rerank.json"))) if os.path.exists(os.path.join(C.EMB_DIR, "rerank.json")) else {}
    verdict_path = os.path.join(C.EMB_DIR, "verdict.json")
    verdict = json.load(open(verdict_path)) if os.path.exists(verdict_path) else {}

    by_job = collections.Counter(q["job"] for q in qs)
    by_src = collections.Counter(f"{q['job']}:{q['source']}" for q in qs)
    qmeta = {
        "n": len(qs), "by_job": dict(sorted(by_job.items())), "by_source": dict(sorted(by_src.items())),
        "sha256": hashlib.sha256(open(QS, "rb").read()).hexdigest(),
        "dropped": {"J6": "locale pages (5,884) unparsed — 2-R45 S6 gate; no multilingual job measured",
                    "J2:R39": "24-query battery is an exact-key graph battery (probes/graph/run_battery.py), not an option-retrieval set — omitted from J2",
                    "shortfalls": "G3a 197/200, G3b 112/120, G3c 58/60, J3:LINGUAL-system 49/74, G2c 45/50, G1 RUNTIME 50/54, G1 LINGUAL 42/44, G4a 138/150, G4b 149/150, G5a 81/100, G5b 36/40 — generator filters (name leakage, min length) and de-duplication"},
    }

    spec_variant = main_idx and next(iter(main_idx.values()))["variant"]
    models = {}
    allnames = list(main_idx) + [n for n in slice_idx if n not in main_idx]
    for name in allnames:
        mi = main_idx.get(name)
        si = slice_idx.get(name)
        base = mi or si
        rec = {
            "display": base["name"], "engine": base["kind"], "dim": base["dim"], "variant": base["variant"],
            "full": {"n_entries": mi["n_entries"], "results": mi.get("results")} if mi else None,
            "slice": {"n_entries": si["n_entries"], "results": si["results"]} if si else None,
            "ms_per_unit": base.get("ms_per_unit"), "model_size_bytes": base.get("model_size_bytes"),
            "licence": LICENCE.get(name, "apache-2.0 / mit (see EMB-candidates.json)"),
        }
        if not mi:
            rec["note"] = "run on the 16.3k slice only (runtime cost or time budget); compare on the slice row"
        models[name] = rec
    hybrid = json.load(open(os.path.join(C.EMB_DIR, "hybrid.json"))) if os.path.exists(os.path.join(C.EMB_DIR, "hybrid.json")) else {}
    for name in models:
        models[name]["licence"] = LICENCE.get(name, models[name]["licence"])

    results_doc = {
        "schema": "EMB-results-v1", "round": "2-R47", "part": 2,
        "generated": "2026-12-25",
        "host": "macOS 27.3.1, Apple M1, 16 GB, 4 threads (ONNX CPU EP) / llama.cpp Metal (ngl 99)",
        "sample": sample["meta"], "slice": sl["meta"], "qsets": qmeta,
        "variant_chosen": spec_variant,
        "variant_sweep": variants,
        "variant_program_by_source": vprog,
        "models": models,
        "hybrid_dense_tfidf": hybrid,
        "ultra": PART1_ULTRA,
        "rerank": rerank,
        "verdict": verdict,
        "caveats": [
            "corpus indexed = 53,728 units of 163,992 (programs/config/env/knobs 100 %, options 25 %, docs 30 %, all query golds included); recall is an upper bound vs the 200k index — the between-model ranking is the compared quantity",
            "J1 aggregates over program-name keys (max over family units); J2 over (program,label) keys; J3 at page (doc_id) level for G3a/G3b and name level for G3c/LINGUAL-system; J5 over option unit ids (host-specific)",
            "index-time truncation 1024 chars (~256 tokens) for every model; 4 threads for ONNX, Metal GPU for llama.cpp models (engine listed per model)",
            "no paid API pass (owner decision, $0 budget); ULTRA row is part-1 evidence only",
            "no 512/2048/8192 long-context variant measured for J3 long units",
            "no host prefilter variant of J1/J5 (the 2-R34 label-overlap boost is not applied)",
        ],
    }
    json.dump(results_doc, open(os.path.join(OUT, "EMB-results.json"), "w"), indent=1, ensure_ascii=False)

    # latency
    lat = {"schema": "EMB-latency-v1", "round": "2-R47", "part": 2, "generated": "2026-12-25",
           "method": "query embed = one query per call, warm, p50/p95 over 40 queries; search = single matvec over the indexed fp32 vectors; build = bulk embed of the sample",
           "embedders": {}, "rerankers": {}}
    for name in allnames:
        mi = main_idx.get(name) or slice_idx.get(name)
        l = mi.get("latency") or {}
        lat["embedders"][name] = {
            "display": mi["name"], "engine": mi["kind"], "dim": mi["dim"],
            "run_on": "53.8k sample" if name in main_idx else "16.3k slice",
            **{k: l.get(k) for k in ("query_embed_ms_p50", "query_embed_ms_p95", "search_ms_p50",
                                     "end_to_end_ms_p50", "search_index_entries")},
            "build_ms_per_unit": mi["ms_per_unit"], "model_load_s": mi["seconds_load"],
        }
    if rerank:
        for rn, r in rerank.get("rerankers", {}).items():
            lat["rerankers"][rn] = {"name": r["name"], "kind": r["kind"], "ms_per_pair_wall": r["ms_per_pair_wall"],
                                    "pairs_per_s": r["pairs_per_s"], "top1_change_rate": r["top1_change_rate"],
                                    "by_job_ms_per_pair_p50": {j: v["ms_per_pair_p50"] for j, v in r["by_job"].items()}}
    json.dump(lat, open(os.path.join(OUT, "EMB-latency.json"), "w"), indent=1, ensure_ascii=False)

    # build
    bld = {"schema": "EMB-build-v1", "round": "2-R47", "part": 2, "generated": "2026-12-25",
           "method": "measured bulk embed of the 53,811-unit sample (ONNX 4 threads, batch 16, length-sorted; llama.cpp llama-server batch 32/16 on Metal); hours_200k = ms/unit x 200,000 / 3.6e6 (sample mix: 51 % options, 29 % docs, 18 % programs); build runs shared the machine 2-3 at a time (conservative, i.e. slower than solo)",
           "full_corpus_units": sample["meta"]["n_full_corpus"], "embedders": {}}
    for name in allnames:
        mi = main_idx.get(name) or slice_idx.get(name)
        n200 = sample["meta"]["n_full_corpus"]
        bld["embedders"][name] = {
            "display": mi["name"], "engine": mi["kind"], "dim": mi["dim"],
            "model_size_bytes": mi["model_size_bytes"], "variant": mi["variant"],
            "licence": LICENCE.get(name, ""),
            "n_entries": mi["n_entries"], "ms_per_unit": mi["ms_per_unit"], "seconds_embed": mi["seconds_embed"],
            "hours_200k_units": mi["hours_200k"],
            "run_on": "full 53.8k sample" if name in main_idx else "16.3k slice",
            "index_fp32_bytes_at_sample": mi["index_fp32_bytes"],
            "index_int8_bytes_at_sample": mi["index_int8_bytes"],
            "index_fp32_bytes_at_200k": int(n200 * mi["dim"] * 4),
            "index_int8_bytes_at_200k": int(n200 * mi["dim"]),
            "parts_in_sample": sample["meta"]["by_kind"],
        }
    json.dump(bld, open(os.path.join(OUT, "EMB-build.json"), "w"), indent=1, ensure_ascii=False)
    print("wrote EMB-results.json, EMB-latency.json, EMB-build.json")
    print("models:", list(main_idx), "slice models:", list(slice_idx))


if __name__ == "__main__":
    main()
