#!/usr/bin/env python3
"""2-R45 — doc-node queries on the graph + the documentation coverage files.

Reads the graph DB ($GRAPH_DB, default data/graph/graph.db), runs the protocol 27 §8.3
queries and writes

  docs/2-research/data/program-surface/DOCS-graph.json    doc nodes/edges, level×family, queries
  docs/2-research/data/program-surface/DOCS-missing.json  the no-doc surface

usage: probes/docs/graph_docs.py [--db path]
"""
from __future__ import annotations

import argparse
import json
import os
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(os.path.dirname(HERE))
GP = os.path.join(REPO, "probes", "graph")
sys.path.insert(0, GP)
import graph  # noqa: E402

DATA = os.path.join(REPO, "docs", "2-research", "data", "program-surface")
CARDS = os.path.join(REPO, "data", "cards")
SYSJSON = os.path.join(DATA, "LINGUAL-system.json")
INV = os.path.join(DATA, "DOCS-inventory.json")
MENTION_TERMS = ["ssh_config", "sshd_config", "systemd", "launchd", "launchctl", "launchd.plist",
                 "sysctl", "sudoers", "fstab", "crontab", "pf.conf", "resolv.conf"]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--db", default=graph.DB_PATH)
    ap.add_argument("--battery-a", default="", help="battery.json built without the doc pass (same cards)")
    ap.add_argument("--battery-b", default="", help="battery.json built with the doc pass")
    ap.add_argument("--battery-old", default="", help="the battery.json recorded before 2-R45")
    a = ap.parse_args()
    g = graph.Graph(a.db)
    con = g.con
    t0 = time.perf_counter()

    doc_nodes = con.execute("SELECT COUNT(*) FROM nodes WHERE type='doc'").fetchone()[0]
    corpus_nodes = con.execute("SELECT COUNT(*) FROM nodes WHERE type='doc' AND "
                               "json_extract(props,'$.doc_id') IS NOT NULL").fetchone()[0]
    new_types = {"doc_corpus_pages": corpus_nodes, "doc_card_sources": doc_nodes - corpus_nodes}
    new_types.update({r[0]: r[1] for r in con.execute(
        "SELECT type, COUNT(*) FROM nodes WHERE type IN ('level','api','knob','lingual') GROUP BY type")})
    doc_edges = {r[0]: r[1] for r in con.execute(
        "SELECT type, COUNT(*) FROM edges WHERE type IN ('belongs_to_level','documents',"
        "'describes_format','describes_knob','describes_syscall','is_source_of') OR "
        "(type='see_also' AND src LIKE 'doc:%') GROUP BY type")}
    # see_also edges among docs vs the card-graph see_also edges
    docs_sees = con.execute("SELECT COUNT(*) FROM edges WHERE type='see_also' AND src LIKE 'doc:%'").fetchone()[0]
    card_sees = con.execute("SELECT COUNT(*) FROM edges WHERE type='sees_also'").fetchone()[0]

    # docs by level per family (labels on doc nodes are the level; props.family is the short name)
    by_fam = {}
    for fam, lvl, n in con.execute(
            "SELECT json_extract(props,'$.family'), label, COUNT(*) FROM nodes WHERE type='doc' "
            "AND json_extract(props,'$.doc_id') IS NOT NULL GROUP BY 1,2"):
        by_fam.setdefault(fam, {})[lvl] = n

    # documents edges per family (doc → card)
    docs_with_card = {r[0]: r[1] for r in con.execute(
        "SELECT json_extract(n.props,'$.family'), COUNT(DISTINCT n.id) FROM nodes n "
        "JOIN edges e ON e.src=n.id AND e.type='documents' WHERE n.type='doc' GROUP BY 1")}
    # describes_format: how many distinct config paths are documented by a page
    fmt = con.execute("SELECT COUNT(*), COUNT(DISTINCT dst) FROM edges WHERE type='describes_format'").fetchone()

    unatt = g.docs_not_attached()
    unatt_by = {}
    for d in unatt["docs"]:
        k = (d["family"], d["level"])
        unatt_by[f"{k[0]}/{k[1]}"] = unatt_by.get(f"{k[0]}/{k[1]}", 0) + 1
    unatt_level = {}
    for d in unatt["docs"]:
        unatt_level[d["level"]] = unatt_level.get(d["level"], 0) + 1

    mentions = {}
    for term in MENTION_TERMS:
        r = g.docs_mentioning(term)
        mentions[term] = {"count": r["count"], "by_family": r["by_family_shown"],
                          "sample": [x["doc_id"] for x in r["docs"][:8]]}

    samples = []
    for did in ("doc:ubuntu/5/ssh_config", "doc:ubuntu/1/systemctl", "doc:macos/5/launchd.plist",
                "doc:ubuntu/3p/close", "doc:arch/3/printf"):
        r = con.execute("SELECT id, family, name, label, props FROM nodes WHERE id=?", (did,)).fetchone()
        if r:
            p = json.loads(r[4])
            samples.append({"node": r[0], "family": r[1], "name": r[2], "level": r[3],
                            "title_line": p.get("title_line"), "summary": p.get("summary"),
                            "edges": {t: n for t, n in con.execute(
                                "SELECT type, COUNT(*) FROM edges WHERE src=? GROUP BY type",
                                (did,)).fetchall()}})

    out = {
        "round": "2-R45", "protocol": "27 §5 (v0.1)", "db": a.db,
        "generated_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "counts": {"doc_nodes": doc_nodes, "new_node_types": new_types,
                   "doc_edges": doc_edges, "see_also_doc_edges": docs_sees,
                   "see_also_card_edges": card_sees,
                   "describes_format_config_paths": fmt[1] if fmt else 0},
        "docs_by_family_level": by_fam,
        "docs_with_documents_edge_by_family": docs_with_card,
        "docs_not_attached": {"count": unatt["count"], "by_level": unatt_level,
                              "by_family_level": unatt_by},
        "queries": {"docs_mentioning": mentions},
        "samples": samples,
        "seconds": round(time.perf_counter() - t0, 1),
    }
    if a.battery_a and a.battery_b:
        def cmp(ba, bb):
            ra = {q["id"]: q for q in ba["battery"]}
            rb = {q["id"]: q for q in bb["battery"]}
            diff = []
            for k in sorted(set(ra) | set(rb)):
                if k not in ra or k not in rb:
                    diff.append({"id": k, "why": "missing"})
                elif ra[k]["result"] != rb[k]["result"]:
                    diff.append({"id": k, "why": "result differs", "question": ra[k]["question"]})
                elif ra[k]["summary"] != rb[k]["summary"]:
                    diff.append({"id": k, "why": "summary differs"})
            return {"n_queries": len(ra), "n_differing": len(diff), "diff": diff,
                    "latency_ms_a": {q["id"]: q["latency_ms_median"] for q in ba["battery"]},
                    "latency_ms_b": {q["id"]: q["latency_ms_median"] for q in bb["battery"]}}
        A = json.load(open(a.battery_a))
        B = json.load(open(a.battery_b))
        bat = {"a_db": A.get("graph_db"), "b_db": B.get("graph_db"),
               "a_embedder": (A.get("semantic_meta") or {}).get("embedder_kind"),
               "b_embedder": (B.get("semantic_meta") or {}).get("embedder_kind"),
               "docs_vs_no_docs_same_cards": cmp(A, B)}
        if a.battery_old:
            O = json.load(open(a.battery_old))
            bat["recorded_before_2R45_vs_now"] = {
                "old_n_option_units": (O.get("semantic_meta") or {}).get("n_option_units"),
                "now_n_option_units": (B.get("semantic_meta") or {}).get("n_option_units"),
                "note": "the card set changed between the two runs (commit d74911d: 94,569 -> 106,501 "
                        "options), not the doc pass",
                **cmp(O, B)}
        out["battery"] = bat
    with open(os.path.join(DATA, "DOCS-graph.json"), "w") as f:
        json.dump(out, f, indent=1)

    # ---- DOCS-missing.json: the no-doc surface
    inv = json.load(open(INV)) if os.path.isfile(INV) else {}
    knobs_nodoc = []
    if os.path.isfile(SYSJSON):
        sj = json.load(open(SYSJSON))
        for k in sj.get("knobs", []):
            if not k.get("documented"):
                knobs_nodoc.append({"knob": k.get("knob"), "kind": k.get("kind")})
            else:
                # documented in the index but no doc node describes_knob it
                pass
    knob_edges = con.execute("SELECT COUNT(*), COUNT(DISTINCT dst) FROM edges WHERE type='describes_knob'").fetchone()
    # cards whose program has no doc page of its own in the same family (program level)
    missing_cards = {}
    for snap in sorted(os.listdir(CARDS)) if os.path.isdir(CARDS) else []:
        d = os.path.join(CARDS, snap)
        if not os.path.isdir(d) or snap.startswith("_") or not any(
                os.path.isfile(os.path.join(d, n, "card.json")) for n in os.listdir(d)):
            continue
        fam = snap.split("-arm64-")[0].split("-")[0]
        fk = snap.split("-arm64-")[0]
        have = {r[0] for r in con.execute(
            "SELECT je.value FROM nodes n, json_each(json_extract(n.props,'$.aliases')) je "
            "WHERE n.type='doc' AND n.family=? AND (n.label='program' OR "
            "json_extract(n.props,'$.section') LIKE '8%')", (fk,))}
        names = []
        for n in sorted(os.listdir(d)):
            if os.path.isfile(os.path.join(d, n, "card.json")):
                names.append(n)
        miss = [n for n in names if n not in have]
        missing_cards[fam] = {"cards": len(names), "cards_without_command_page": len(miss),
                              "sample": miss[:15]}
    page_no_card = {}
    for r in con.execute(
            "SELECT json_extract(props,'$.family'), COUNT(*) FROM nodes WHERE type='doc' "
            "AND label='program' AND NOT EXISTS (SELECT 1 FROM edges e WHERE e.src=nodes.id "
            "AND e.type='documents') GROUP BY 1"):
        page_no_card[r[0]] = r[1]

    missing = {
        "round": "2-R45", "protocol": "27 §6 (v0.1)",
        "generated_at": out["generated_at"],
        "families_missing_level": inv.get("missing_level", []),
        "docs_not_attached_to_a_card": {"count": unatt["count"], "by_level": unatt_level,
                                        "by_family_level": unatt_by},
        "program_pages_without_card": page_no_card,
        "cards_without_command_page": missing_cards,
        "knobs_without_doc": {"count_from_index": len(knobs_nodoc), "knobs": knobs_nodoc,
                              "describes_knob_edges": knob_edges[0],
                              "distinct_knobs_described": knob_edges[1]},
        "limits": [
            "info pages (/usr/share/info) and /usr/share/doc are counted in the inventory "
            "(not parsed): protocol 27 §6 defers them to a later pass",
            "translated man pages (locale dirs: 5,884 pages) are counted, not parsed",
            "macOS ships no man 2/3: the development level is empty by design there (686 pages "
            "are man 9 / man n only)",
            "POSIX man 1p/3p pages missing for fedora, gentoo, nixos (package not available / "
            "no build image); debian 13 dropped manpages-posix",
            "alpine ships no man pages for the busybox applets (man1 = 18 pages)",
            "describes_format matches page name == basename(config path): 442 edges over 110 "
            "distinct config paths only; the conservative rule misses paths whose basename is "
            "not a page name (drop-ins, /var paths)",
            "options[] are parsed for program-level pages only (man 1/8/1p/8p); inline "
            "options in DESCRIPTION count only when they are an own .It/.TP block",
            "see_also edges are the resolved ones only (95,735); the 24,776 unresolved refs "
            "are counted in DOCS-parse.json but do not enter the graph",
            "lingual is_source_of edges exist only for the 2-R44 pilot store "
            "(data/lingual/subjects.json, 143 subjects)",
        ],
    }
    with open(os.path.join(DATA, "DOCS-missing.json"), "w") as f:
        json.dump(missing, f, indent=1)
    print(json.dumps({"doc_nodes": doc_nodes, "new_types": new_types, "doc_edges": doc_edges,
                      "not_attached": unatt["count"], "seconds": out["seconds"]}, indent=1))


if __name__ == "__main__":
    main()
