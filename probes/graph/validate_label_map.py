#!/usr/bin/env python3
"""Validate labels/short-label-map.json on the F1 graph and the runtime eval set (2-R39).

Reads the rebuilt graph (data/graph/graph.db) and the RUNTIME set, and reports:
  * graph before/after: placeholder labels, operations, (operation, host) pairs resolved/unresolved
  * runtime answerability: the case-level check from 2-R35 (no LLM: a case is answerable when the
    host's option for the case's shared short form resolves to the case's gold operation label)
  * the query battery: which of the 24 queries changed and how
  * macOS coverage: placeholders before/after and the remaining top-30 placeholders

Before-values come from the F1 baseline (data/graph/coverage.json + battery.json) or from
--before-cards (a copy of data/graph/cards from before the map was applied).

Usage: python3 probes/graph/validate_label_map.py
       [--db data/graph/graph.db] [--out docs/2-research/data/program-surface/LABEL-validation.json]
       [--before-cards DIR] [--before-coverage FILE] [--before-battery FILE]
"""
from __future__ import annotations

import argparse
import collections
import glob
import json
import os
import sqlite3
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(os.path.dirname(HERE))
sys.path.insert(0, HERE)
import labels  # noqa: E402

OUT_DIR = os.path.join(REPO, "docs", "2-research", "data", "program-surface")
SET_PATH = os.path.join(OUT_DIR, "RUNTIME-set.jsonl")
HOSTS = ["macos-27.3", "ubuntu-26.04", "alpine-3.24", "fedora-45"]


def card_stats(cards_dir):
    """Placeholder/option stats straight from cards (used for the baseline or the current tree)."""
    opts = collections.defaultdict(lambda: collections.defaultdict(dict))
    for snap in os.listdir(cards_dir):
        p = os.path.join(cards_dir, snap)
        if not os.path.isdir(p):
            continue
        fam = snap.split("-")[0]
        for f in glob.glob(os.path.join(p, "*.json")):
            name = os.path.basename(f)[:-5]
            d = json.load(open(f))
            for o in d["options"]["value"]:
                opts[name][fam][o["label"]] = o
    n_opt = sum(len(v) for per in opts.values() for v in per.values())
    n_ph = sum(1 for per in opts.values() for v in per.values() for lab in v if lab.startswith("short-"))
    real = ph = 0
    ph_ops = real_ops = 0
    for prog, per in opts.items():
        labels_ = set().union(*[set(v) for v in per.values()]) if per else set()
        for lab in labels_:
            holders = [h for h, v in per.items() if lab in v]
            if len(holders) < 2:
                continue
            if lab.startswith("short-"):
                ph += len(holders)
                ph_ops += 1
            else:
                real += len(holders)
                real_ops += 1
    return {"options": n_opt, "placeholders": n_ph, "resolved_pairs_real": real,
            "resolved_pairs_placeholder": ph, "resolved_pairs_total": real + ph,
            "operations_real": real_ops, "operations_placeholder": ph_ops,
            "operations_total": real_ops + ph_ops}


def graph_stats(db):
    con = sqlite3.connect(db)
    con.row_factory = sqlite3.Row
    q = lambda s, a=(): con.execute(s, a).fetchall()
    nodes = dict(q("SELECT type, COUNT(*) FROM nodes GROUP BY type"))
    edges = dict(q("SELECT type, COUNT(*) FROM edges GROUP BY type"))
    basis = dict(q("SELECT json_extract(props,'$.label_basis'), COUNT(*) FROM nodes WHERE type='option' GROUP BY 1"))
    ops = {r["id"]: (r["program"], r["name"]) for r in q("SELECT id,program,name FROM nodes WHERE type='operation'")}
    prog_hosts = collections.defaultdict(set)
    for r in q("SELECT program,family FROM nodes WHERE type='program'"):
        prog_hosts[r["program"]].add(r["family"])
    resolved = collections.Counter()
    for r in q("SELECT src FROM edges WHERE type='resolves_to'"):
        resolved[r["src"]] += 1
    real = ph = real_ops = ph_ops = gaps_real = gaps_ph = 0
    for oid, (p, name) in ops.items():
        holders = resolved.get(oid, 0)
        present = len(prog_hosts.get(p, ()))
        if name.startswith("short-"):
            ph += holders
            ph_ops += 1
            gaps_ph += present - holders
        else:
            real += holders
            real_ops += 1
            gaps_real += present - holders
    ph_labels = [l for l in basis if l and l.startswith("short-placeholder")]
    return {
        "nodes": sum(nodes.values()), "edges": sum(edges.values()), "nodes_by_type": nodes,
        "edges_by_type": edges, "option_label_basis": basis,
        "placeholders": basis.get("short-placeholder", 0),
        "n_operations": len(ops), "operations_real": real_ops, "operations_placeholder": ph_ops,
        "resolved_pairs_real": real, "resolved_pairs_placeholder": ph,
        "resolved_pairs_total": real + ph,
        "gaps_real": gaps_real, "gaps_placeholder": gaps_ph, "gaps_total": gaps_real + gaps_ph,
        "pairs_present_total": real + ph + gaps_real + gaps_ph,
    }


def runtime_check(db, set_path=SET_PATH):
    """Re-score the 71-case runtime set: a gap_short_form case becomes answerable when the host's
    option for the case's shared short form now carries the case's gold operation label."""
    rows = [json.loads(l) for l in open(set_path)]
    con = sqlite3.connect(db)
    con.row_factory = sqlite3.Row

    def host_option(host, prog, form):
        best = None
        for r in con.execute("SELECT label, props FROM nodes WHERE type='option' AND program=? AND family=?", (prog, host)):
            p = json.loads(r["props"])
            forms = [f["form"] for f in p.get("forms", [])]
            if form in forms and (best is None or r["label"] != "short-"):
                best = r["label"]
        return best

    out = []
    n_ok_before = n_ok_after = 0
    for r in rows:
        g = r["gold"]
        cls = r["gap"]["class"]
        before = g["status"] == "ok"
        after = before
        new_label = None
        if cls == "gap_short_form":
            ev = r["gap"]["evidence"]
            new_label = host_option(r["host_key"], g["program"], ev["shared_short_form"])
            after = before or (new_label == g["operation"])
        if before:
            n_ok_before += 1
        if after:
            n_ok_after += 1
        if cls == "gap_short_form" or before:
            out.append({"id": r["id"], "host": r["host_key"], "program": g["program"],
                        "operation": g["operation"], "gap_class": cls,
                        "shared_form": (r["gap"]["evidence"] or {}).get("shared_short_form") if r["gap"]["evidence"] else None,
                        "answerable_before": before, "answerable_after": after, "label_after": new_label})
    n = len(rows)
    return {"n_cases": n, "answerable_before": n_ok_before, "answerable_after": n_ok_after,
            "rate_before": round(n_ok_before / n, 3), "rate_after": round(n_ok_after / n, 3),
            "still_blocked": [c for c in out if not c["answerable_after"] and c["gap_class"] == "gap_short_form"],
            "gap_cases": [c for c in out if c["gap_class"] == "gap_short_form"],
            "cases": out}


def battery_diff(before_path, after_path):
    b = json.load(open(before_path))["battery"]
    a = json.load(open(after_path))["battery"]
    out = []
    for x, y in zip(b, a):
        same = json.dumps(x.get("result"), sort_keys=True) == json.dumps(y.get("result"), sort_keys=True)
        out.append({"id": x["id"], "question": x.get("question"), "same": same})
    return out


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--db", default=os.path.join(REPO, "data", "graph", "graph.db"))
    ap.add_argument("--cards", default=os.path.join(REPO, "data", "graph", "cards"))
    ap.add_argument("--out", default=os.path.join(OUT_DIR, "LABEL-validation.json"))
    ap.add_argument("--before-cards", default="")
    ap.add_argument("--before-coverage", default="")
    ap.add_argument("--before-battery", default="")
    ap.add_argument("--after-battery", default=os.path.join(REPO, "data", "graph", "battery.json"))
    args = ap.parse_args()

    g = graph_stats(args.db)
    rt = runtime_check(args.db)
    after_cards = card_stats(args.cards)
    before = None
    if args.before_cards:
        before = card_stats(args.before_cards)
    before_cov = json.load(open(args.before_coverage)) if args.before_coverage else None
    bat = None
    if args.before_battery and os.path.isfile(args.before_battery) and os.path.isfile(args.after_battery):
        bat = battery_diff(args.before_battery, args.after_battery)

    # macOS coverage + remaining top-30 placeholders
    cards = collections.defaultdict(dict)
    for snap in os.listdir(args.cards):
        p = os.path.join(args.cards, snap)
        if not os.path.isdir(p):
            continue
        fam = snap.split("-")[0]
        for f in glob.glob(os.path.join(p, "*.json")):
            cards[os.path.basename(f)[:-5]][fam] = json.load(open(f))
    rem = []
    for prog, per in cards.items():
        for fam, c in per.items():
            for o in c["options"]["value"]:
                if o["label"].startswith("short-"):
                    forms = [f["form"] for f in o["forms"]]
                    rem.append({"program": prog, "host": fam, "label": o["label"], "forms": forms,
                                "description": (o.get("description") or "")[:160],
                                "basis": o.get("label_basis")})
    rem_by_prog = collections.Counter(r["program"] for r in rem)
    rem_hosts = collections.Counter(r["host"] for r in rem)
    mac = [r for r in rem if r["host"] == "macos"]
    top30 = sorted(rem, key=lambda r: (-sum(1 for x in rem if x["program"] == r["program"] and x["label"] == r["label"]),
                                       r["program"], r["label"]))[:30]
    mapfile = json.load(open(os.path.join(REPO, "labels", "short-label-map.json")))
    mac_resolved = {}
    if args.before_cards:
        before_mac = 0
        for snap in os.listdir(args.before_cards):
            if snap.startswith("macos"):
                for f in glob.glob(os.path.join(args.before_cards, snap, "*.json")):
                    d = json.load(open(f))
                    before_mac += sum(1 for o in d["options"]["value"] if o["label"].startswith("short-"))
        mac_resolved = {"macos_placeholders_before": before_mac,
                        "macos_placeholders_after": len(mac)}

    out = {
        "generated_by": "probes/graph/validate_label_map.py",
        "map": {"schema": mapfile["meta"]["schema"], "version": mapfile["meta"]["version"],
                "counts": mapfile["meta"]["counts"]},
        "graph": {"before": before, "after": g, "before_coverage": before_cov},
        "runtime": rt,
        "battery": {"queries": len(bat) if bat else 0,
                    "same": sum(1 for x in bat if x["same"]) if bat else 0,
                    "changed": [x for x in bat if not x["same"]] if bat else [], "diff": bat},
        "macos": mac_resolved,
        "remaining": {"placeholders": len(rem), "by_host": dict(rem_hosts),
                      "by_program_top": rem_by_prog.most_common(20), "top30": top30},
    }
    json.dump(out, open(args.out, "w"), indent=1)
    summary = {
        "generated_by": "probes/graph/validate_label_map.py",
        "map": {"schema": mapfile["meta"]["schema"], "version": mapfile["meta"]["version"],
                "counts": mapfile["meta"]["counts"],
                "entries_by_evidence": mapfile["meta"].get("entries_by_evidence"),
                "entries_by_confidence": mapfile["meta"].get("entries_by_confidence"),
                "global": {k: v["label"] for k, v in mapfile.get("*", {}).items()},
                "f2_conflicts_resolved": mapfile["meta"].get("f2_conflicts_resolved"),
                "conflict_letters": [{"program": c["program"], "letter": c["letter"],
                                      "chosen": c["chosen"], "rule": c["rule"],
                                      "candidates": c["candidates"]}
                                     for c in mapfile["meta"]["conflicts_resolved"]],
                "collision_letters": sorted(mapfile["meta"]["collisions"]),
                "collision_examples": {L: mapfile["meta"]["collisions"][L]
                                       for L in ("c", "a", "r", "v", "s", "n", "f", "l", "d")
                                       if L in mapfile["meta"]["collisions"]}},
        "graph": {"before": before, "after": {k: g[k] for k in (
            "placeholders", "n_operations", "operations_real", "operations_placeholder",
            "resolved_pairs_real", "resolved_pairs_placeholder", "resolved_pairs_total",
            "gaps_real", "gaps_placeholder", "gaps_total", "option_label_basis")}},
        "runtime": {k: rt[k] for k in ("n_cases", "answerable_before", "answerable_after",
                                       "rate_before", "rate_after")},
        "macos": mac_resolved,
        "remaining": {"placeholders": len(rem), "by_host": dict(rem_hosts),
                      "by_program_top": rem_by_prog.most_common(20), "top30": top30},
    }
    json.dump(summary, open(os.path.join(OUT_DIR, "LABEL-summary.json"), "w"), indent=1)
    print(json.dumps({k: out[k] for k in ("graph", "macos")}, indent=1)[:3000])
    print("runtime:", {k: rt[k] for k in ("n_cases", "answerable_before", "answerable_after", "rate_before", "rate_after")})
    print("battery:", out["battery"]["same"], "/", out["battery"]["queries"], "same;",
          "changed:", [x["id"] for x in out["battery"]["changed"]])
    print("remaining placeholders:", len(rem), dict(rem_hosts))
    print("wrote", args.out)


if __name__ == "__main__":
    main()
