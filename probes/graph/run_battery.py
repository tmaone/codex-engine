#!/usr/bin/env python3
"""Query battery for the F1 graph prototype: runs the exact, resolver and semantic queries,
times each (median of 3 runs), and records corpus/coverage numbers.

Writes data/graph/battery.json and data/graph/coverage.json; prints a markdown summary.
Usage: python3 probes/graph/run_battery.py [--embedder auto]
"""
from __future__ import annotations

import argparse
import collections
import json
import os
import statistics
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(os.path.dirname(HERE))
sys.path.insert(0, HERE)
import graph  # noqa: E402

OUT = os.environ.get("GRAPH_OUT", os.path.join(REPO, "data", "graph"))


def timed(fn, n=3):
    ts = []
    res = None
    for _ in range(n):
        t = time.perf_counter()
        res = fn()
        ts.append((time.perf_counter() - t) * 1000)
    return res, round(statistics.median(ts), 3), round(min(ts), 3)


def coverage_numbers(db_path=graph.DB_PATH):
    con = graph.sqlite3.connect(db_path)
    con.row_factory = graph.sqlite3.Row
    q = lambda s, a=(): con.execute(s, a).fetchall()
    out = {}
    out["nodes_by_type"] = dict(q("SELECT type, COUNT(*) FROM nodes GROUP BY type"))
    out["edges_by_type"] = dict(q("SELECT type, COUNT(*) FROM edges GROUP BY type"))
    out["n_nodes"] = sum(out["nodes_by_type"].values())
    out["n_edges"] = sum(out["edges_by_type"].values())
    out["option_confidence"] = dict(q("SELECT json_extract(props,'$.confidence.bucket'), COUNT(*) FROM nodes WHERE type='option' GROUP BY 1"))
    out["option_confidence_calibration"] = dict(q("SELECT json_extract(props,'$.confidence.calibration'), COUNT(*) FROM nodes WHERE type='option' GROUP BY 1"))
    out["option_origin"] = dict(q("SELECT json_extract(props,'$.origin'), COUNT(*) FROM nodes WHERE type='option' GROUP BY 1"))
    out["option_label_basis"] = dict(q("SELECT json_extract(props,'$.label_basis'), COUNT(*) FROM nodes WHERE type='option' GROUP BY 1"))
    out["class_by_family"] = {}
    for r in q("SELECT family, class, COUNT(*) FROM nodes WHERE type='program' GROUP BY family, class ORDER BY family, COUNT(*) DESC"):
        out["class_by_family"].setdefault(r[0], {})[r[1]] = r[2]
    out["programs_by_family"] = {r[0]: r[1] for r in q("SELECT family, COUNT(*) FROM nodes WHERE type='program' GROUP BY family")}
    out["options_per_program"] = {r[0]: round(r[1], 2) for r in q("SELECT family, AVG(c) FROM (SELECT family, COUNT(*) c FROM nodes WHERE type='option' GROUP BY program, family) GROUP BY family")}
    out["zero_option_cards"] = q("SELECT COUNT(*) FROM (SELECT p.id FROM nodes p WHERE p.type='program' AND NOT EXISTS (SELECT 1 FROM edges e WHERE e.src=p.id AND e.type='has_option'))")[0][0]
    out["sees_also_resolved"] = dict(q("SELECT CASE WHEN json_extract(props,'$.resolved')=1 THEN 'resolved' ELSE 'stub' END, COUNT(*) FROM edges WHERE type='sees_also' GROUP BY 1"))
    # operation layer
    ops = q("SELECT id, program, label FROM nodes WHERE type='operation'")
    out["n_operations"] = len(ops)
    res_counts = collections.Counter()
    cross_class = 0
    same_class = 0
    per_op = collections.defaultdict(list)
    for r in q("SELECT e.src AS op, json_extract(e.props,'$.host') AS host, json_extract(e.props,'$.class') AS cls FROM edges e WHERE e.type='resolves_to'"):
        per_op[r["op"]].append((r["host"], r["cls"]))
    for opid, lst in per_op.items():
        res_counts[len(lst)] += 1
        classes = {c for _, c in lst}
        if len(classes) > 1:
            cross_class += 1
        else:
            same_class += 1
    out["operations_by_hosts_resolved"] = dict(sorted(res_counts.items()))
    out["operations_cross_class"] = cross_class
    out["operations_same_class"] = same_class
    # host coverage of operations: (operation, host) pairs where the program is installed
    prog_hosts = collections.defaultdict(set)
    for r in q("SELECT program, family FROM nodes WHERE type='program'"):
        prog_hosts[r[0]].add(r[1])
    present_pairs = 0
    resolved_pairs = 0
    gaps = collections.Counter()
    for opid, lst in per_op.items():
        nm = opid.split(":", 1)[1].rsplit("/", 1)[0]
        holders = {h for h, _ in lst}
        for h in prog_hosts.get(nm, set()):
            present_pairs += 1
            if h in holders:
                resolved_pairs += 1
            else:
                gaps[h] += 1
    out["operation_host_pairs"] = {"present": present_pairs, "resolved": resolved_pairs,
                                   "gaps": present_pairs - resolved_pairs,
                                   "gaps_by_host": dict(sorted(gaps.items()))}
    out["semantic"] = json.loads(q("SELECT value FROM meta WHERE key='semantic'")[0][0]) if q("SELECT value FROM meta WHERE key='semantic'") else {}
    out["build"] = json.loads(q("SELECT value FROM meta WHERE key='build'")[0][0])
    # card-level numbers from the build stats
    stats_path = os.path.join(graph.CARDS_DIR, "_build_stats.json")
    if os.path.isfile(stats_path):
        st = [s for s in json.load(open(stats_path)) if "error" not in s]
        ms = sorted(s["build_ms"] for s in st)
        out["card_build_ms"] = {"n": len(ms), "mean": round(sum(ms) / len(ms), 1),
                                "median": round(statistics.median(ms), 1),
                                "p95": round(ms[int(0.95 * (len(ms) - 1))], 1), "max": round(ms[-1], 1),
                                "total_s": round(sum(ms) / 1000, 2)}
        out["cards"] = len(st)
        gate_keys = ("G1_forms_in_doc", "G2_dash", "G3_labels", "G4_kinds", "G8_words")
        if st and "G8_words" not in st[0]["gates"] and "G8_description" in st[0]["gates"]:
            # protocol-23 stats (2-R40) name the description gate G8_description
            gate_keys = ("G1_forms_in_doc", "G2_dash", "G3_labels", "G4_kinds", "G8_description")
        out["gates_pass"] = {g: sum(1 for s in st if s["gates"].get(g)) for g in gate_keys}
        out["source_use"] = {k: sum(1 for s in st if s.get(k)) for k in
                             ("man_used", "help_used", "comp_used", "whatis_used", "pkgdesc_used")}
        out["usage_form_counts"] = {k: sum(s.get(k, 0) for s in st) for k in
                                   ("n_man_opts", "n_man_inline", "n_help_opts", "n_comp_opts", "n_usage_forms", "n_gate_dropped", "n_disagreements")}
        out["desc_words"] = {"mean": round(statistics.mean(s["desc_words"] for s in st), 1),
                             "median": statistics.median(s["desc_words"] for s in st)}
    return out


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--embedder", default="auto")
    args = ap.parse_args()
    g = graph.Graph()
    sem = graph.Semantic(prefer=args.embedder)
    battery = []

    def add(qid, question, fn, fmt):
        t = time.perf_counter()
        res = fn()
        wall = (time.perf_counter() - t) * 1000
        res2, med, best = timed(fn)
        battery.append({"id": qid, "question": question, "latency_ms_median": med,
                        "latency_ms_min": best, "first_ms": round(wall, 3),
                        "result": res, "summary": fmt(res)})

    # ---------------- exact queries
    add("Q1", "which programs have an option whose label is verbose",
        lambda: {k: [x["host"] for x in v] for k, v in g.programs_with_label("verbose").items()},
        lambda r: f"{len(r)} programs: " + ", ".join(sorted(r)[:12]) + ("..." if len(r) > 12 else ""))

    add("Q2", "caps: tar --zstd on each installed host (D170 resolver)",
        lambda: g.resolve("tar", "zstd"),
        lambda r: "; ".join(f"{h}: " + (v["argv_fragment"] if v.get("ok") else "ERROR " + v["error"]) for h, v in r["hosts"].items()))

    add("Q3", "operations: sort general-numeric-sort resolved on macOS vs Ubuntu vs Fedora vs Alpine",
        lambda: g.resolve("sort", "general-numeric-sort"),
        lambda r: "; ".join(f"{h}: " + (v["argv_fragment"] if v.get("ok") else "ERROR " + v["error"]) for h, v in r["hosts"].items()))

    add("Q4", "resolve: sort output-file with a value (per-host spelling and attachment)",
        lambda: g.resolve("sort", "output-file", value="out.txt"),
        lambda r: "; ".join(f"{h}: " + (v["argv_fragment"] if v.get("ok") else "ERROR " + v["error"]) for h, v in r["hosts"].items()))

    add("Q5", "operations over one program (sort): every operation and its per-host resolution",
        lambda: {"n": len(g.operations_of("sort")),
                 "rows": [{"label": op["label"], "caps": g.capability_matrix("sort", op["label"])}
                          for op in g.operations_of("sort")]},
        lambda r: f"{r['n']} operations; " + "; ".join(
            f"{x['label']}={sum(1 for v in x['caps'].values() if not v.startswith('ERROR'))}/4" for x in r["rows"][:8]) + " ...")

    add("Q6", "see_also neighbours of sort on macOS (reference graph)",
        lambda: g.see_also("sort", "macos-27.3"),
        lambda r: ", ".join(f"{x['target']}({'resolved' if x['resolved'] else 'stub'})" for x in r) or "(none)")

    add("Q7", "see_also neighbours of sort on fedora (GNU man page)",
        lambda: g.see_also("sort", "fedora-45"),
        lambda r: ", ".join(f"{x['target']}({'resolved' if x['resolved'] else 'stub'})" for x in r) or "(none)")

    add("Q8", "pattern: programs that provide data and have an option labelled output-file",
        lambda: [f"{x['program']}@{x['family']}" for x in g.pattern(provides="data", label="output-file")],
        lambda r: f"{len(r)} program cards: " + ", ".join(r[:8]) + ("..." if len(r) > 8 else ""))

    add("Q9", "options of tar on macOS (label, forms, arity, value kind, confidence)",
        lambda: [{"label": o["label"], "forms": o["forms"], "arity": o["arity"],
                  "kind": (o["value"] or {}).get("kind"), "score": o["confidence"]["score"]}
                 for o in g.options("tar", "macos-27.3")],
        lambda r: f"{len(r)} options; e.g. " + ", ".join(f"{x['label']}({x['arity']})" for x in r[:6]))

    add("Q10", "caps: sort stable-sort / reverse-order across hosts (behaviour vocabulary gap)",
        lambda: {"stable-sort": g.capability_matrix("sort", "stable-sort"),
                 "reverse-order": g.capability_matrix("sort", "reverse-order")},
        lambda r: "; ".join(f"{k}: " + ", ".join(f"{h}={v}" for h, v in r[k].items()) for k in r))

    add("Q11", "caps: grep perl-regexp across hosts (GNU-vs-BSD implementation split)",
        lambda: g.resolve("grep", "perl-regexp"),
        lambda r: "; ".join(f"{h}: " + (v["argv_fragment"] if v.get("ok") else "ERROR " + v["error"]) for h, v in r["hosts"].items()))

    add("Q12", "caps: sort check-sorted with optional value (per-host optional-argument shape)",
        lambda: g.resolve("sort", "check", value="quiet"),
        lambda r: "; ".join(f"{h}: " + (v["argv_fragment"] if v.get("ok") else "ERROR " + v["error"]) for h, v in r["hosts"].items()))

    # ---------------- operational surface queries (2-R41: config files and environment variables)
    add("Q13", "which programs read /etc/paths.d (config path, prefix match)",
        lambda: [f"{x['program']}@{x['host']}" for x in g.programs_reading_config("/etc/paths.d")],
        lambda r: f"{len(r)} cards: " + ", ".join(r[:10]) + ("..." if len(r) > 10 else ""))
    add("Q14", "which programs use the environment variable SSH_AUTH_SOCK",
        lambda: [f"{x['program']}@{x['host']}" for x in g.programs_using_env("SSH_AUTH_SOCK")],
        lambda r: f"{len(r)} cards: " + ", ".join(r[:10]) + ("..." if len(r) > 10 else ""))
    add("Q15", "which programs read ~/.ssh/config",
        lambda: [f"{x['program']}@{x['host']}" for x in g.programs_reading_config("~/.ssh/config")],
        lambda r: f"{len(r)} cards: " + ", ".join(r[:10]) + ("..." if len(r) > 10 else ""))
    add("Q16", "top environment variables by number of program cards (graph aggregate)",
        lambda: g.top_env_vars(15),
        lambda r: ", ".join(f"{x['name']}({x['cards']})" for x in r))
    add("Q17", "top config paths by number of program cards (graph aggregate)",
        lambda: g.top_config_paths(15),
        lambda r: ", ".join(f"{x['path']}({x['cards']})" for x in r))

    # ---------------- semantic queries
    prompts = [
        ("S1", "show hidden files when listing a directory"),
        ("S2", "compress an archive with zstd"),
        ("S3", "invert the match: select lines that do not match the pattern"),
        ("S4", "human readable file sizes"),
        ("S5", "change file permissions recursively"),
        ("S6", "count the number of lines in a file"),
    ]
    for qid, prompt in prompts:
        add(qid, f"semantic (program aggregate): {prompt}",
            lambda p=prompt: sem.query(p, k=5, aggregate=True),
            lambda r: "; ".join(f"{x['program']}@{x['host'].split('-')[0]}({x['kind']},{x['score']})" for x in r))
        add(qid + "o", f"semantic (option units): {prompt}",
            lambda p=prompt: sem.query(p, k=5, kind="option", aggregate=False),
            lambda r: "; ".join(f"{x['program']}@{x['host'].split('-')[0]} {x['ref'].split('/')[-1]}({x['score']})" for x in r))

    cov = coverage_numbers()
    payload = {"generated_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
               "graph_db": graph.DB_PATH, "semantic_meta": sem.meta,
               "battery": battery}
    with open(os.path.join(OUT, "battery.json"), "w") as f:
        json.dump(payload, f, indent=1, ensure_ascii=False)
    with open(os.path.join(OUT, "coverage.json"), "w") as f:
        json.dump(cov, f, indent=1, ensure_ascii=False)

    print("| id | query | latency ms (median) | answer |")
    print("|---|---|---:|---|")
    for b in battery:
        print(f"| {b['id']} | {b['question']} | {b['latency_ms_median']} | {str(b['summary']).replace('|', '/')[:160]} |")
    print()
    print(json.dumps({k: cov[k] for k in ("n_nodes", "n_edges", "n_operations", "option_confidence",
                                          "option_label_basis", "gates_pass", "source_use",
                                          "usage_form_counts", "card_build_ms", "zero_option_cards",
                                          "operations_by_hosts_resolved", "operations_cross_class",
                                          "sees_also_resolved")}, indent=1))


if __name__ == "__main__":
    main()
