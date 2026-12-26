#!/usr/bin/env python3
"""2-R51 — capability classes: (a) derived from the graph, (b) curated bridges.

(a) derived: every program name in the union of the 8 families' baseline+dev cards is a
    name class; members are its cards per family with the graph's implementation class
    (data/graph/cards-full.db / dev.db: in_class gnu|bsd|busybox|uutils|gawk|mawk|unknown).
    Equivalence is 'full' when the family members share one implementation class,
    'partial' when the class differs across families (GNU vs BSD vs busybox vs uutils:
    the option delta the cards record). The graph's 58,053 equivalent_to edges are the
    option-level supergraph that backs this: they are counted per name.
(b) curated: probes/capabilities/curated_bridges.json (T5), function-named capability ids,
    each with members, per-member equivalence, notes and fill hints.

Usage: python3 probes/capabilities/classes.py
Writes: docs/2-research/data/program-surface/CAP-classes.json
"""
from __future__ import annotations

import json
import os
import re
import sqlite3
import sys
import time
from collections import Counter, defaultdict

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(os.path.dirname(HERE))
DATA = os.path.join(REPO, "docs", "2-research", "data", "program-surface")
DB_FULL = os.path.join(REPO, "data", "graph", "cards-full.db")
DB_DEV = os.path.join(REPO, "data", "graph", "dev.db")
FAMILIES = ["macos", "ubuntu", "debian", "fedora", "arch", "opensuse", "gentoo", "nixos"]
FAMKEY = {"macos": "macos-27.3", "ubuntu": "ubuntu-26.04", "debian": "debian-13",
          "fedora": "fedora-45", "arch": "arch", "opensuse": "opensuse-tumbleweed",
          "gentoo": "gentoo", "nixos": "nixos-system-26.11"}
OPT_RX = re.compile(r"^bin:(?P<name>.+?)@(?P<fam>[^@]+?)(?:/option/(?P<slug>.+))?$")


def graph_programs(db):
    """name -> {fam: {class, kind, owner}} from program nodes; also option-edge counts."""
    con = sqlite3.connect(f"file:{db}?mode=ro", uri=True)
    progs = defaultdict(dict)
    for name, family, cls, props in con.execute(
            "SELECT name, family, class, props FROM nodes WHERE type='program'"):
        p = json.loads(props) if props else {}
        progs[name][family] = {"class": cls, "kind": p.get("kind"), "owner": p.get("owner")}
    # option-level equivalent_to edges per name (the cards' option supergraph)
    opt_edges = Counter()
    opt_labels = defaultdict(set)
    for src, dst, label in con.execute(
            "SELECT src, dst, label FROM edges WHERE type='equivalent_to'"):
        m = OPT_RX.match(src)
        if m and m.group("slug"):
            opt_edges[m.group("name")] += 1
            opt_labels[m.group("name")].add(label)
    counts = {r[0]: r[1] for r in con.execute("SELECT type, COUNT(*) FROM edges GROUP BY type")}
    ncls = {r[0]: r[1] for r in con.execute(
        "SELECT class, COUNT(*) FROM nodes WHERE type='program' GROUP BY 1")}
    nprog = con.execute("SELECT COUNT(*) FROM nodes WHERE type='program'").fetchone()[0]
    con.close()
    return progs, opt_edges, opt_labels, counts, ncls, nprog


def main():
    t0 = time.perf_counter()
    m = json.load(open(os.path.join(DATA, "CAP-matrix.json")))
    rows = m["names"]
    pdev, _e_d, _ld, ecnt_dev, ncls_dev, nprog_dev = graph_programs(DB_DEV)
    pfull, efull, _lf, ecnt_full, ncls_full, nprog_full = graph_programs(DB_FULL)

    # ---------- (a) derived name classes
    derived = {}
    multi_class = 0
    single_family = 0
    for name in sorted(rows):
        fams = [f for f in FAMILIES if rows[name][f]["baseline"] or rows[name][f]["dev"]]
        classes = {}
        kinds = {}
        owners = {}
        for f in fams:
            k = FAMKEY[f]
            info = (pfull.get(name, {}).get(k) or pdev.get(name, {}).get(k) or {})
            if info.get("class") and info["class"] != "unknown":
                classes[f] = info["class"]
            if info.get("kind"):
                kinds[f] = info["kind"]
            if info.get("owner"):
                owners[f] = info["owner"]
        known = set(classes.values())
        equiv = "full" if len(known) <= 1 and known else ("partial" if known else "unknown")
        if len(known) > 1:
            multi_class += 1
        if len(fams) == 1:
            single_family += 1
        derived[name] = {
            "capability_id": None,  # the name class has no function name; see curated layer
            "families": fams,
            "n_families": len(fams),
            "frame": "|".join(f for f in ("baseline", "dev")
                              if any(rows[name][x][f] for x in fams)),
            "classes": classes,
            "equivalence": equiv,
            "kind": kinds if len(kinds) < 9 else {},
            "option_equivalent_edges": efull.get(name, 0),
        }

    # ---------- (b) curated capability classes
    cur = json.load(open(os.path.join(HERE, "curated_bridges.json")))
    caps = []
    for c in cur["capabilities"]:
        members = []
        for mem in c["members"]:
            n = mem["name"]
            r = rows.get(n)
            fams = [f for f in FAMILIES if r and (r[f]["baseline"] or r[f]["dev"])]
            in_baseline = [f for f in FAMILIES if r and r[f]["baseline"]]
            in_dev = [f for f in FAMILIES if r and r[f]["dev"]]
            cls = {}
            for f in fams:
                k = FAMKEY[f]
                info = (pfull.get(n, {}).get(k) or pdev.get(n, {}).get(k) or {})
                if info.get("class") and info["class"] != "unknown":
                    cls[f] = info["class"]
                if info.get("owner") and info["kind"] == "alias":
                    cls[f + ":owner"] = info["owner"]
            members.append({
                "name": n, "equivalence": mem["equivalence"], "note": mem.get("note", ""),
                "families_baseline": in_baseline, "families_dev": in_dev,
                "n_families": len(fams),
                "classes": cls,
                "option_equivalent_edges": efull.get(n, 0),
            })
        known_members = [x for x in members if x["n_families"] > 0]
        overall = "partial" if any(x["equivalence"] == "partial" for x in members) else "full"
        caps.append({
            "capability_id": c["id"], "name": c["name"], "canonical": c["canonical"],
            "equivalence": overall, "note": c.get("note", ""),
            "members": members,
            "members_present": [x["name"] for x in known_members],
            "members_absent": [x["name"] for x in members if x["n_families"] == 0],
            "fill_hints": c.get("fill_hints", {}),
            "evidence_tier": "T5 curated bridge + T1/T2 cards (member coverage, implementation classes)",
        })

    out = {
        "round": "2-R60 (re-run on the VM card store)", "protocol": "31 §2, §5 (v0.1)",
        "generated_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "graph": {
            "db_baseline": "data/graph/cards-full.db", "db_dev": "data/graph/dev.db",
            "programs_baseline": nprog_full, "programs_dev": nprog_dev,
            "implementation_classes_baseline": ncls_full,
            "implementation_classes_dev": ncls_dev,
            "equivalent_to_edges_baseline": ecnt_full.get("equivalent_to", 0),
            "equivalent_to_edges_dev": ecnt_dev.get("equivalent_to", 0),
            "in_class_edges_baseline": ecnt_full.get("in_class", 0),
            "note": "equivalent_to edges in the graph are option-level (deduced, same-(name,label)-across-hosts star); the class-aware overlay adds in_class per program. There is no program-level equivalent_to edge: cross-name equivalence exists only as the curated layer.",
            "option_edges_by_name_top": efull.most_common(10),
        },
        "derived": {
            "n_classes": len(derived),
            "n_single_family": single_family,
            "n_multi_implementation_class": multi_class,
            "n_with_option_equivalence": sum(1 for v in derived.values() if v["option_equivalent_edges"]),
            "equivalence_counts": dict(Counter(v["equivalence"] for v in derived.values())),
            "classes": derived,
        },
        "curated": {
            "source": "probes/capabilities/curated_bridges.json",
            "n_classes": len(caps),
            "n_full": sum(1 for c in caps if c["equivalence"] == "full"),
            "n_partial": sum(1 for c in caps if c["equivalence"] == "partial"),
            "n_merging_names": sum(1 for c in caps if len(c["members_present"]) > 1),
            "n_single_name": sum(1 for c in caps if len(c["members_present"]) == 1),
            "n_with_absent_member": sum(1 for c in caps if c["members_absent"]),
            "n_members_total": sum(len(c["members"]) for c in caps),
            "n_members_present": sum(len(c["members_present"]) for c in caps),
            "names_covered": len({x["name"] for c in caps for x in c["members"]}),
            "capabilities": caps,
        },
        "seconds": round(time.perf_counter() - t0, 1),
    }
    with open(os.path.join(DATA, "CAP-classes.json"), "w") as f:
        json.dump(out, f, indent=0)
    print(json.dumps({"derived": {k: v for k, v in out["derived"].items() if k != "classes"},
                      "curated": {k: v for k, v in out["curated"].items() if k != "capabilities"},
                      "graph": {k: v for k, v in out["graph"].items() if k != "option_edges_by_name_top"},
                      "seconds": out["seconds"]}, indent=1))


if __name__ == "__main__":
    main()
