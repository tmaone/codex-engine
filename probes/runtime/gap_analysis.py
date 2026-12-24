#!/usr/bin/env python3
"""Vocabulary-gap analysis (step F2): what the eval set can answer with the F1 label map, what a
curated short-label map would add, and a ranked proposal list for the top short labels.

Two levels:
  eval-set level   how many RUNTIME-set cases are answerable with F1 labels, how many are blocked
                   by a short-<letter> placeholder (gap_short_form) vs a real implementation gap
  graph level       every (operation, host) pair where the program is installed; a gap is
                   "short-form reachable" when the host holds a short-only option with the same
                   short form as a peer host's option for that label.  Proposals for the top 50
                   (program, short label) entries are ranked by the number of (operation, host)
                   pairs they unlock.

Outputs: RUNTIME-gap.json, RUNTIME-label-proposals.json (top 50 + full list count)
"""
from __future__ import annotations

import json
import os
import sqlite3
import sys
from collections import Counter, defaultdict

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
DB = os.path.join(REPO, "data", "graph", "graph.db")
OUT_DIR = os.path.join(REPO, "docs", "2-research", "data", "program-surface")
SET_PATH = os.path.join(OUT_DIR, "RUNTIME-set.jsonl")
HOSTS = ["macos-27.3", "ubuntu-26.04", "alpine-3.24", "fedora-45"]
SHORT = lambda l: l.startswith("short-")


def main():
    con = sqlite3.connect(DB)
    con.row_factory = sqlite3.Row
    # ---- options per (program, host)
    opts = defaultdict(dict)     # program -> host -> label -> forms
    for r in con.execute("SELECT program, family, label, props FROM nodes WHERE type='option'"):
        p = json.loads(r["props"])
        opts[r["program"]].setdefault(r["family"], {})[r["label"]] = [f["form"] for f in p["forms"]]
    programs_by_host = defaultdict(set)
    for r in con.execute("SELECT program, family FROM nodes WHERE type='program'"):
        programs_by_host[r["family"]].add(r["program"])

    # ---- proposals: (program, host, short label) -> proposed label with peer evidence
    proposals = []
    for prog, per_host in opts.items():
        for host, labels in per_host.items():
            for lab, forms in labels.items():
                if not SHORT(lab):
                    continue
                shorts = [f for f in forms if not f.startswith("--")]
                if not shorts:
                    continue
                peer_labels = Counter()
                peer_ev = []
                for oh, olabels in per_host.items():
                    if oh == host:
                        continue
                    for olab, oforms in olabels.items():
                        if SHORT(olab):
                            continue
                        shared = [f for f in oforms if f in shorts]
                        if shared:
                            peer_labels[olab] += 1
                            peer_ev.append({"host": oh, "label": olab, "forms": oforms, "shared": shared[0]})
                if not peer_labels:
                    continue
                top, n_top = peer_labels.most_common(1)[0]
                proposals.append({
                    "program": prog, "host": host, "short_label": lab, "forms": forms,
                    "proposed_label": top, "agree": n_top, "n_peers": sum(peer_labels.values()),
                    "unanimous": len(peer_labels) == 1,
                    "candidates": dict(peer_labels), "evidence": peer_ev,
                })

    # ---- gain: apply the proposals (unanimous first) and count newly resolved (operation, host) pairs
    def resolved_pairs(mapping):
        """mapping: dict (program, host, short_label) -> label.  Returns (real, placeholder) pair counts."""
        real = short = 0
        for prog, per_host in opts.items():
            labels_by_host = {}
            for host, labels in per_host.items():
                new = set()
                for lab in labels:
                    if SHORT(lab) and (prog, host, lab) in mapping:
                        new.add(mapping[(prog, host, lab)])
                    else:
                        new.add(lab)
                labels_by_host[host] = new
            all_labels = set().union(*labels_by_host.values()) if labels_by_host else set()
            for lab in all_labels:
                holders = [h for h, ls in labels_by_host.items() if lab in ls]
                if len(holders) >= 2:
                    c = len([h for h in holders if prog in programs_by_host[h]])
                    if SHORT(lab):
                        short += c
                    else:
                        real += c
        return real, short

    # baseline count of (operation, host) pairs
    base_pairs = 0
    for prog, per_host in opts.items():
        labels_union = set().union(*[set(l) for l in per_host.values()]) if per_host else set()
        for lab in labels_union:
            holders = [h for h, ls in per_host.items() if lab in ls]
            if len(holders) >= 2:
                base_pairs += len([h for h in holders if prog in programs_by_host[h]])
    # F1 measured 4,068 resolved (including short-<letter> operations); report both
    unanimous = [p for p in proposals if p["unanimous"]]
    mapping_all = {(p["program"], p["host"], p["short_label"]): p["proposed_label"] for p in proposals}
    mapping_unanimous = {(p["program"], p["host"], p["short_label"]): p["proposed_label"]
                         for p in proposals if p["unanimous"]}
    pairs_after_all = resolved_pairs(mapping_all)
    pairs_after_unanimous = resolved_pairs(mapping_unanimous)
    base_real, base_short = resolved_pairs({})

    # ---- per-proposal gain: how many additional (operation, host) pairs become resolvable
    for p in proposals:
        # this proposal makes (p.program, p.host) resolve p.proposed_label (if the label exists elsewhere)
        # and removes the placeholder option's contribution to the short-<letter> op
        holders = [h for h, ls in opts[p["program"]].items() if p["proposed_label"] in ls and not SHORT(p["proposed_label"])]
        unlock = 1 if holders else 0
        placeholder_op = (p["program"], p["short_label"]) in {
            (op, lab) for op, lab in con.execute(
                "SELECT program, name FROM nodes WHERE type='operation'") if SHORT(lab)}
        # placeholder operation loses one host (net -1 where the placeholder op exists and had >=2 hosts)
        p["gain_pairs"] = unlock
        p["placeholder_op_exists"] = bool(placeholder_op)
        p["n_option_nodes_equivalent"] = 1

    proposals.sort(key=lambda p: (-p["gain_pairs"], -p["n_peers"], p["program"], p["short_label"]))

    # ---- graph-level gap inventory
    gap_rows = []
    reach = Counter()
    for prog, per_host in opts.items():
        labels_union = set().union(*[set(l) for l in per_host.values()]) if per_host else set()
        for lab in sorted(labels_union):
            holders = [h for h, ls in per_host.items() if lab in ls]
            if len(holders) < 2:
                continue
            for h in HOSTS:
                if prog not in programs_by_host[h] or h in holders:
                    continue
                # does the host hold a short-only option whose short form matches a peer option's form?
                peers_forms = [f for ph, ls in per_host.items() if ph != h for f in ls.get(lab, [])]
                peers_shorts = {f for f in peers_forms if not f.startswith("--")}
                ev = None
                for olab, oforms in per_host.get(h, {}).items():
                    if SHORT(olab) and peers_shorts & set(oforms):
                        ev = (olab, sorted(peers_shorts & set(oforms))[0])
                        break
                reach["reachable_short_form" if ev else "no_short_evidence"] += 1
                gap_rows.append({"program": prog, "operation": lab, "host": h,
                                 "kind": "reachable_short_form" if ev else "no_short_evidence",
                                 "host_short_label": ev[0] if ev else None, "shared_form": ev[1] if ev else None})
    gap_counts = Counter(g["kind"] for g in gap_rows)
    gap_by_host = Counter((g["host"], g["kind"]) for g in gap_rows)

    # ---- eval-set level
    rows = [json.loads(l) for l in open(SET_PATH)]
    n = len(rows)
    ok = [r for r in rows if r["gold"]["status"] == "ok"]
    unav = [r for r in rows if r["gold"]["status"] == "unavailable"]
    gap_cases = [r for r in unav if r["gap"]["class"] == "gap_short_form"]
    unsup = [r for r in unav if r["gap"]["class"] == "host_unsupported"]
    evalset = {
        "n_cases": n, "n_intents_single_turn": sum(1 for r in rows if r["cat"] != "history"),
        "n_history": sum(1 for r in rows if r["cat"] == "history"),
        "answerable_f1": len(ok), "blocked_f1": len(unav),
        "blocked_gap_short_form": len(gap_cases), "blocked_host_unsupported": len(unsup),
        "refuse": sum(1 for r in rows if r["gold"]["status"] == "refuse"),
        "answerable_f1_rate": round(len(ok) / n, 3),
        "answerable_with_short_label_map": len(ok) + len(gap_cases),
        "answerable_with_short_label_map_rate": round((len(ok) + len(gap_cases)) / n, 3),
        "blocked_by_host": dict(Counter(r["host_key"] for r in unav)),
        "cases_blocked_by_gap": [{"id": r["id"], "host": r["host_key"], "program": r["gold"]["program"],
                                  "operation": r["gold"]["operation"],
                                  "host_short_label": (r["gap"]["evidence"] or {}).get("host_label"),
                                  "shared_form": (r["gap"]["evidence"] or {}).get("shared_short_form")}
                                 for r in gap_cases],
        "cases_blocked_real": [{"id": r["id"], "host": r["host_key"], "program": r["gold"]["program"],
                                "operation": r["gold"]["operation"]} for r in unsup],
    }

    # ---- graph numbers
    option_nodes = con.execute("SELECT COUNT(*) FROM nodes WHERE type='option'").fetchone()[0]
    short_nodes = con.execute("SELECT COUNT(*) FROM nodes WHERE type='option' AND label LIKE 'short-%'").fetchone()[0]
    short_ops = con.execute("SELECT COUNT(*) FROM nodes WHERE type='operation' AND name LIKE 'short-%'").fetchone()[0]
    ops_short_holders = con.execute(
        "SELECT COUNT(*) FROM edges e JOIN nodes o ON o.id=e.dst WHERE e.type='resolves_to' AND o.label LIKE 'short-%'").fetchone()[0]
    graph = {
        "option_nodes": option_nodes, "short_placeholder_nodes": short_nodes,
        "short_placeholder_share": round(short_nodes / option_nodes, 3),
        "operations_total": con.execute("SELECT COUNT(*) FROM nodes WHERE type='operation'").fetchone()[0],
        "operations_named_short_placeholder": short_ops,
        "resolves_to_edges_on_short_placeholder_options": ops_short_holders,
        "f1_resolved_pairs_recomputed": base_pairs,
        "f1_gap_pairs": len(gap_rows),
        "gap_pairs_reachable_by_short_form": gap_counts.get("reachable_short_form", 0),
        "gap_pairs_no_short_evidence": gap_counts.get("no_short_evidence", 0),
        "gap_by_host": {f"{h.split('-')[0]}": {k: gap_by_host[(h, k)] for (hh, k) in gap_by_host if hh == h} for h in HOSTS},
        "proposals_total": len(proposals),
        "proposals_unanimous": len(unanimous),
        "proposals_conflicting": len(proposals) - len(unanimous),
        "pairs_resolved_real_before": base_real,
        "pairs_resolved_placeholder_before": base_short,
        "pairs_resolved_real_after_all": pairs_after_all[0],
        "pairs_resolved_placeholder_after_all": pairs_after_all[1],
        "pairs_resolved_real_after_unanimous": pairs_after_unanimous[0],
        "pairs_resolved_placeholder_after_unanimous": pairs_after_unanimous[1],
        "real_pairs_gained_all": pairs_after_all[0] - base_real,
        "real_pairs_gained_unanimous": pairs_after_unanimous[0] - base_real,
        "placeholders_removed_all": base_short - pairs_after_all[1],
    }
    top50 = proposals[:50]
    top50_gain = sum(p["gain_pairs"] for p in top50)
    out = {"evalset": evalset, "graph": graph, "top50_gain_pairs": top50_gain,
           "rule": "same-short-form: a short-only option on host H is mapped to label L when another host's "
                   "option for the same program carries L and a long form, and both carry the same short form; "
                   "unanimous = all peers agree on L"}
    json.dump(out, open(os.path.join(OUT_DIR, "RUNTIME-gap.json"), "w"), indent=1)
    json.dump({"rule": out["rule"], "count": len(proposals),
               "top50": [{"program": p["program"], "host": p["host"], "short_label": p["short_label"],
                          "forms": p["forms"], "proposed_label": p["proposed_label"], "agree": p["agree"],
                          "n_peers": p["n_peers"], "unanimous": p["unanimous"],
                          "candidates": p["candidates"], "gain_pairs": p["gain_pairs"], "evidence": p["evidence"]}
                         for p in top50],
               "rest_summary": {"n": max(0, len(proposals) - 50),
                                "example": [{"program": p["program"], "host": p["host"],
                                             "short_label": p["short_label"],
                                             "proposed_label": p["proposed_label"]} for p in proposals[50:60]]}},
              open(os.path.join(OUT_DIR, "RUNTIME-label-proposals.json"), "w"), indent=1)
    print(json.dumps({"evalset": evalset | {"cases_blocked_by_gap": len(evalset["cases_blocked_by_gap"]),
                                            "cases_blocked_real": len(evalset["cases_blocked_real"])},
                      "graph": graph, "top50_gain_pairs": top50_gain}, indent=1))
    print("top 15 proposals:")
    for p in top50[:15]:
        print(f"  {p['program']:8s} {p['host']:13s} {p['short_label']:12s} -> {p['proposed_label']:24s} "
              f"peers {p['n_peers']} agree {p['agree']} unanimous={p['unanimous']} forms {p['forms']}")


if __name__ == "__main__":
    main()
