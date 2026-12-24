#!/usr/bin/env python3
"""Aggregate the Step K (2-R37) turn-benchmark raw records (data/knobs/raw/tb-*.jsonl and
cpu-*.jsonl) into docs/2-research/data/program-surface/KNOB-turnbench.json and print a table."""
import json, os, statistics as st

HERE = "/Users/mds/codex-engine"
SURF = HERE + "/docs/2-research/data/program-surface/"
RAW = HERE + "/data/knobs/raw/"


def med(xs):
    xs = [x for x in xs if x == x]
    return round(st.median(xs), 3) if xs else None


def main():
    files = sorted(f for f in os.listdir(RAW) if f.endswith(".jsonl") and (f.startswith("tb-") or f.startswith("cpu-")))
    out = {"cases": "6-case turn replica (data/knobs/turn-cases.jsonl) or 1-case CPU file",
           "model": "Qwen3.5-2B-Q4_K_M", "runs": {}}
    base_shas = None
    for f in files:
        name = f[:-6]
        recs = [json.loads(l) for l in open(RAW + f) if l.strip()]
        if not recs:
            out["runs"][name] = {"error": "empty output; see raw/" + name + ".err"}
            print(name, "EMPTY")
            continue
        r = recs[-1]
        cases = r.get("cases", [])
        ok = [c for c in cases if "prefill_ms" in c and "gen_ms" in c]
        shas = [c.get("text_sha") for c in ok]
        if name == "tb-base":
            base_shas = shas
        row = {
            "mode": r.get("mode"), "knobs": r.get("knobs"), "load_ms": round(r.get("load_ms", 0), 1),
            "rss_after_load_mib": round(r.get("rss_kb", {}).get("after_load", 0) / 1024, 1),
            "rss_after_ctx_mib": round(r.get("rss_kb", {}).get("after_ctx", 0) / 1024, 1),
            "rss_after_turn_mib": round(r.get("rss_kb", {}).get("after_turn", 0) / 1024, 1),
            "n_cases": len(cases), "n_ok": len(ok),
            "n_prompt_median": med([c["n_prompt"] for c in ok]),
            "prefill_ms_median": med([c["prefill_ms"] for c in ok]),
            "prompt_tps_median": med([c["prompt_tps"] for c in ok]),
            "gen_ms_median": med([c["gen_ms"] for c in ok]),
            "gen_tps_median": med([c["gen_tps"] for c in ok]),
            "compile_ms_median": med([c.get("compile_ms", 0) for c in ok]),
            "restore_ms_median": med([c["restore_ms"] for c in ok if "restore_ms" in c]),
            "ctx_create_ms_median": med([c["ctx_create_ms"] for c in ok if "ctx_create_ms" in c]),
            "total_ms_median": med([c["prefill_ms"] + c["gen_ms"] for c in ok]),
            "suffix_prefill_ms_median": med([c["prefill_ms"] for c in ok if "restore_ms" in c]),
            "prefix_prefill_ms": r.get("prefix_prefill_ms"),
            "state_bytes": r.get("state_bytes"), "state_save_ms": r.get("state_save_ms"),
            "seq_rm_error": r.get("seq_rm_error"),
            "devices": [d["name"] + "/" + d["backend"] for d in r.get("devices", [])],
            "errors": [c for c in cases if "error" in c][:4],
        }
        if base_shas is not None and len(shas) == len(base_shas):
            row["same_text_cases"] = sum(1 for a, b in zip(shas, base_shas) if a == b)
        out["runs"][name] = row
        print(f"{name:18s} load={row['load_ms']:6.0f}ms rss={row['rss_after_load_mib']:6.0f}/{row['rss_after_turn_mib']:6.0f}MiB "
              f"prefill={row['prefill_ms_median']}ms pp={row['prompt_tps_median']}tps gen={row['gen_tps_median']}tps "
              f"same={row.get('same_text_cases')}/{row['n_ok']} err={row['errors'][:1]} dev={row['devices']}")
    outp = SURF + "KNOB-turnbench.json"
    json.dump(out, open(outp, "w"), indent=1)
    print("wrote", outp)


if __name__ == "__main__":
    main()
