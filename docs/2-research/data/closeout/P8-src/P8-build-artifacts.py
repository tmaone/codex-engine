#!/usr/bin/env python3
"""P8 — build P8-detail.json (failure modes, substring fidelity, constraint FP)
and P8-probe.json (config, commands, metric definitions)."""
import json, collections, statistics, hashlib, os, platform, subprocess

B = "/Users/mds/.hermes/cache/scratch/closeout-P8/"
S = B + "P8-src/"


def load(f):
    return [json.loads(l) for l in open(B + f)]


detail = {}
rs = load("P8-0.8B-if_compact.jsonl")
detail["if_compact_0.8B"] = {
    "truncated_ids": [r["id"] for r in rs if r.get("finish_reason") == "length"],
    "objects_per_frame": dict(collections.Counter(str(r.get("n_objects")) for r in rs)),
    "frames_at_objects_maxItems_8": sum(1 for r in rs if r.get("n_objects") == 8),
    "truncated_tails": {r["id"]: r["raw"][-60:] for r in rs if r.get("finish_reason") == "length"},
}
rs = load("P8-0.8B-if_tight.jsonl")
roles, cands, empt = collections.Counter(), collections.Counter(), 0
for r in rs:
    d = json.loads(r["raw"])
    for o in d.get("objects", []):
        roles[o.get("role")] += 1
        cands[len(o.get("candidates", []))] += 1
        if not (o.get("literal") or "").strip():
            empt += 1
detail["if_tight_0.8B"] = {"roles": dict(roles), "candidate_counts": dict(cands), "empty_literals": empt,
                           "objects_per_frame": dict(collections.Counter(str(r.get("n_objects")) for r in rs))}
for tag, f in [("0.8B", "P8-0.8B-if_flat.jsonl"), ("2B", "P8-2B-if_flat.jsonl"), ("4B", "P8-4B-if_flat.jsonl")]:
    rs = load(f)
    nulls = [{"id": r["id"], "intent": r["gold"]["intent"]} for r in rs if not r.get("non_empty")]
    tot = ok = 0
    for r in rs:
        try:
            d = json.loads(r["raw"])
        except Exception:
            continue
        vals = [d.get("source"), d.get("destination"), d.get("pattern")]
        con = d.get("constraint")
        if isinstance(con, dict):
            vals.append(con.get("value"))
        for v in vals:
            if isinstance(v, str) and v.strip():
                tot += 1
                ok += v in r["prompt"]
    fp = sum(1 for r in rs if not r["gold"]["ckey"] and "constraint" in (r.get("filled_slots") or []))
    fn = sum(1 for r in rs if r["gold"]["ckey"] and "constraint" not in (r.get("filled_slots") or []))
    detail[f"if_flat_{tag}"] = {
        "all_null_frames": nulls, "constraint_fp": [fp, 39], "constraint_missed": [fn, 161],
        "string_values": tot, "exact_prompt_substrings": ok,
        "substring_pct": round(100 * ok / tot, 1) if tot else None,
    }
json.dump(detail, open(B + "P8-detail.json", "w"), indent=1)

probe = {
    "probe": "P8", "date": "2026-12-22", "python": platform.python_version(),
    "host": {"model": "Apple M1", "mem_gb": 16, "os": platform.platform()},
    "llama_cpp": "1.2.0 build 13368 commit 7b923e60a (homebrew /opt/homebrew/bin/llama-server)",
    "server_flags": {"ngl": 99, "threads": 4, "ctx_total": 8192, "slots": 4, "ctx_per_slot": 2048, "seed": 42},
    "request": {"temperature": 0.0, "top_k": 1, "seed": 42, "cache_prompt": False, "concurrency": 4},
    "models": {
        "0.8B": {"file": "Qwen3.5-0.8B-Q4_K_M.gguf", "bytes": 532517120, "sha256_16": "bd258782e35f7f45"},
        "2B": {"file": "Qwen3.5-2B-Q4_K_M.gguf", "bytes": 1280835840, "sha256_16": "aaf42c8b7c3cab2b"},
        "4B": {"file": "Qwen3.5-4B-Q4_K_M.gguf", "bytes": 2740937888, "sha256_16": "00fe7986ff5f6b46"},
    },
    "grammars": json.load(open(S + "P8-grammar-manifest.json")),
    "caps": {"if_compact": 1024, "if_tight": 640, "if_flat": 384, "contract_compact": 1024},
    "system_prompts": {
        "if_compact": "same string as P2 SYSTEM[intentframe] (P2-src/P2-run.py)",
        "if_tight": ("You convert a file-operation request into one IntentFrame JSON object. Emit only the JSON. "
                     "Fields: goal (one of enumerate, move, copy, transform, import, trash, verify, install, unknown); "
                     "objects (array of at most 2 items, each {role: objects|destination|constraints|success|fallback, "
                     "span:{start,end}, literal, candidates}); destination ({span:{start,end}} or null); constraints "
                     "(array of at most 1 item {key: by|chunk|format|since|until, value}); success; fallback; confidence "
                     "(0..1). literal and candidates hold exact substrings of the request, at most 48 characters, at "
                     "most 2 candidates; span offsets are character offsets into the user request."),
        "if_flat": ("You convert a file-operation request into one IntentFrame JSON object. Emit only the JSON. Fields: "
                    "goal (one of enumerate, move, copy, transform, import, trash, verify, install, unknown); source "
                    "(exact substring of the request naming the source path, or null); destination (exact substring "
                    "naming the destination path, or null); pattern (the file glob, e.g. *.csv, or null); constraint "
                    "({key: by|chunk|format|since|until, value} or null); mode (dry-run|check|apply or null); limit "
                    "(integer or null); confidence (0..1)."),
        "contract_compact": "same string as P2 SYSTEM[contract]",
    },
    "template": "<|im_start|>system\\n{system}<|im_end|>\\n<|im_start|>user\\n{user}<|im_end|>\\n<|im_start|>assistant\\n<think>\\n\\n</think>\\n\\n",
    "metrics": {
        "schema_valid": "json.loads ok and P2 validator (P2-validate.py) returns no errors over the variant schema",
        "non_empty": {"intentframe variants": ">=1 object with non-blank literal or candidates (P2 if_flags)",
                      "flat": ">=1 of source/destination/pattern non-blank or constraint non-null"},
        "truncated": "server stop_type == 'limit'",
        "exact_match": "valid and non-empty and every scorable field equal-or-containing gold",
        "throughput_s_per_prompt": "wall seconds / n at 4 concurrent slots on the same server",
        "worst_case_tokens": "tokenize(longest accepted no-escape document from the GBNF rule bounds) via /tokenize",
    },
    "notes": [
        "concurrency 4 outputs byte-identical to concurrency 1 on 5/5 if_flat prompts (P8-smoke-flat-c1 vs c4)",
        "contract_compact stopped at n=15 and if_tight 2B at n=27 to hold the 75-minute box",
        "stop=['}'] negative control: 0/5 schema-valid on if_flat 4B (P8-smoke-stop.jsonl)",
        "siblings: LoRA training + ML-accel benchmark active until ~22:40 (load 11.5-16.5 at 22:20); sibling llama-server from ~23:05",
    ],
}
json.dump(probe, open(B + "P8-probe.json", "w"), indent=1)
print("written")
