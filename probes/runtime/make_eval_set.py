#!/usr/bin/env python3
"""Resolve the authored runtime cases (cases.py) against the F1 graph into RUNTIME-set.jsonl.

For every case the graph decides the ground truth:
  ok           the (program, label) resolves on the host -> argv fragment + acceptable set
  unavailable  the program exists but the label does not -> classified as
                 gap_short_form    a short-only option on that host carries the same short form
                                   as a peer host's option for this label (vocabulary gap)
                 host_unsupported  no such short-form evidence (implementation difference)
  refuse       (authored) intent is too ambiguous for a single logical call

Nothing is invented: every truth comes from a node id in data/graph/graph.db.
"""
from __future__ import annotations

import json
import os
import sqlite3
import sys
from collections import Counter

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
sys.path.insert(0, os.path.join(REPO, "probes", "graph"))
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from cases import CASES, HOSTS  # noqa: E402

DB = os.path.join(REPO, "data", "graph", "graph.db")
OUT_DIR = os.path.join(REPO, "docs", "2-research", "data", "program-surface")
OUT_SET = os.path.join(OUT_DIR, "RUNTIME-set.jsonl")
OUT_META = os.path.join(OUT_DIR, "RUNTIME-set-meta.json")


class Truth:
    def __init__(self, db=DB):
        self.con = sqlite3.connect(db)
        self.con.row_factory = sqlite3.Row
        self._opt_cache = {}

    def option(self, name, family, label):
        key = (name, family, label)
        if key not in self._opt_cache:
            r = self.con.execute(
                "SELECT id, props, class FROM nodes WHERE type='option' AND program=? AND family=? AND label=?",
                (name, family, label)).fetchone()
            self._opt_cache[key] = (dict(id=r["id"], class_=r["class"], props=json.loads(r["props"])) if r else None)
        return self._opt_cache[key]

    def options_of(self, name, family):
        rows = self.con.execute(
            "SELECT label, props FROM nodes WHERE type='option' AND program=? AND family=?", (name, family)).fetchall()
        return {r["label"]: json.loads(r["props"]) for r in rows}

    def program(self, name, family):
        r = self.con.execute("SELECT props, class FROM nodes WHERE id=?", (f"bin:{name}@{family}",)).fetchone()
        return (json.loads(r["props"]), r["class"]) if r else None

    def hosts_of_name(self, name):
        return [r[0] for r in self.con.execute("SELECT family FROM nodes WHERE type='program' AND program=?", (name,))]

    def short_form_evidence(self, name, label, family):
        """Find a short-only option on `family` holding the same short form as a peer host's
        option for (name, label).  Returns the evidence record or None."""
        peers = []
        for h in self.hosts_of_name(name):
            if h == family:
                continue
            o = self.option(name, h, label)
            if not o:
                continue
            forms = [f["form"] for f in o["props"]["forms"]]
            peers.append((h, forms))
        if not peers:
            return None
        for h_opt_label, props in self.options_of(name, family).items():
            h_forms = [f["form"] for f in props["forms"]]
            for peer_host, pforms in peers:
                shared = [f for f in h_forms if f in pforms and not f.startswith("--")]
                if shared:
                    return {"rule": "same-short-form", "host_option": f"bin:{name}@{family}/option/{h_opt_label}",
                            "host_label": h_opt_label, "host_forms": h_forms, "shared_short_form": shared[0],
                            "peer_host": peer_host, "peer_forms": pforms,
                            "host_label_basis": props.get("label_basis")}
        return None


def render_variants(props, value):
    """All argv spellings the resolver could legitimately render for this option."""
    forms = [f["form"] for f in props["forms"]]
    arity = props.get("arity")
    setting = props.get("setting")
    v = value if value is not None else "<value>"
    out = []
    for f in forms:
        if arity == "nullary" or not arity:
            out.append(f)
        elif setting == "optional-arg":
            out.append(f"{f}[={v}]" if f.startswith("--") else f"{f} [{v}]")
        elif setting == "--arg=V":
            out.append(f"{f}={v}" if f.startswith("--") else f"{f} {v}")
        else:
            out.append(f"{f} {v}")
    return out


def primary_fragment(props, value):
    """Mirror of probes/graph/graph.py Graph.resolve (first long form, else first short)."""
    forms = [f["form"] for f in props["forms"]]
    longs = [f for f in forms if f.startswith("--")]
    shorts = [f for f in forms if not f.startswith("--")]
    form = longs[0] if longs else (shorts[0] if shorts else None)
    arity = props.get("arity")
    setting = props.get("setting")
    v = value if value is not None else f"<{(props.get('value') or {}).get('name') or 'value'}>"
    if arity and arity != "nullary":
        if setting == "optional-arg":
            return f"{form}[={v}]" if form.startswith("--") else f"{form} [{v}]"
        if setting == "--arg=V":
            return f"{form}={v}" if form.startswith("--") else f"{form} {v}"
        return f"{form} {v}"
    return form


def build():
    T = Truth()
    rows = []
    for c in CASES:
        host_key = HOSTS[c["host"]]
        rec = {
            "id": c["id"], "host": c["host"], "host_key": host_key, "cat": c["cat"],
            "intent": c["intent"],
            "history": [{"intent": h["intent"],
                         "assistant": {"program": h["program"], "operation": h.get("label"),
                                       "args": h.get("args") or {}}}
                        for h in c.get("history", [])],
            "gold": None, "gap": None,
            "provenance": {"authored": "probes/runtime/cases.py",
                           "resolved_from": "data/graph/graph.db (F1 graph, 476 cards)"},
        }
        args = c.get("args") or {}
        if c["cat"] == "refuse" or c["program"] is None:
            rec["gold"] = {"status": "refuse", "program": None, "operation": None, "args": {},
                           "reason_kind": "ambiguous-intent"}
            rec["gap"] = {"class": "refuse", "is_gap": False, "evidence": None}
            rows.append(rec)
            continue
        name, label = c["program"], c.get("label")
        prog = T.program(name, host_key)
        if prog is None:
            raise SystemExit(f"{c['id']}: program {name} not in graph for {host_key}")
        if label is None:
            rec["gold"] = {"status": "ok", "program": name, "operation": None, "args": args,
                           "argv_fragment": None, "argv_acceptable": [], "program_node": f"bin:{name}@{host_key}",
                           "note": "program default behaviour, no option implied"}
            rec["gap"] = {"class": "resolves", "is_gap": False, "evidence": None}
            rec["provenance"]["nodes"] = [f"bin:{name}@{host_key}"]
            rows.append(rec)
            continue
        opt = T.option(name, host_key, label)
        if opt:
            props = opt["props"]
            frag = primary_fragment(props, args.get("value"))
            rec["gold"] = {
                "status": "ok", "program": name, "operation": label, "args": args,
                "argv_fragment": frag, "argv_acceptable": render_variants(props, args.get("value")),
                "forms": [f["form"] for f in props["forms"]], "arity": props.get("arity"),
                "setting": props.get("setting"), "value_kind": (props.get("value") or {}).get("kind"),
                "value_enum": (props.get("value") or {}).get("enum_values"),
                "option_node": opt["id"], "class": opt["class_"],
                "label_basis": props.get("label_basis"),
                "confidence": (props.get("confidence") or {}).get("score"),
                "alt": c.get("alt") or [],
            }
            rec["gap"] = {"class": "resolves", "is_gap": False, "evidence": None}
            rec["provenance"]["nodes"] = [opt["id"], f"bin:{name}@{host_key}"]
        else:
            ev = T.short_form_evidence(name, label, host_key)
            rec["gold"] = {"status": "unavailable", "program": name, "operation": label, "args": {},
                           "error": "behaviour_unavailable_on_host",
                           "reason_expected": f"{name} exists on {host_key} but has no operation labelled '{label}'"}
            rec["gap"] = {"class": "gap_short_form" if ev else "host_unsupported",
                          "is_gap": bool(ev), "evidence": ev}
            rec["provenance"]["nodes"] = ([ev["host_option"], ev["peer_host"]] if ev else [f"bin:{name}@{host_key}"])
        rows.append(rec)

    os.makedirs(OUT_DIR, exist_ok=True)
    with open(OUT_SET, "w") as f:
        for r in rows:
            f.write(json.dumps(r, ensure_ascii=False) + "\n")
    cats = Counter(r["cat"] for r in rows)
    hosts = Counter(r["host_key"] for r in rows)
    status = Counter(r["gold"]["status"] for r in rows)
    gclass = Counter(r["gap"]["class"] for r in rows)
    meta = {"n": len(rows), "by_cat": dict(cats), "by_host": dict(hosts), "by_gold_status": dict(status),
            "by_gap_class": dict(gclass),
            "answerable_f1": sum(1 for r in rows if r["gold"]["status"] == "ok"),
            "unavailable_f1": sum(1 for r in rows if r["gold"]["status"] == "unavailable"),
            "answerable_if_short_map": sum(1 for r in rows
                                           if r["gold"]["status"] == "ok" or r["gap"]["is_gap"]),
            "refuse": sum(1 for r in rows if r["gold"]["status"] == "refuse"),
            "source": "probes/runtime/cases.py resolved against data/graph/graph.db (F1, step F1 476 cards)"}
    json.dump(meta, open(OUT_META, "w"), indent=1)
    print(json.dumps(meta, indent=1))
    print("\nper-case:")
    for r in rows:
        g = r["gold"]
        if g["status"] == "ok":
            s = f"{r['cat']:9s} {r['id']} {r['host_key']:13s} ok  {g['program']:6s} {str(g['operation']):22s} {g.get('argv_fragment') or g.get('value_enum') or ''}"
        else:
            ev = (r["gap"]["evidence"] or {})
            s = (f"{r['cat']:9s} {r['id']} {r['host_key']:13s} {g['status']:11s} {g['program'] or '-':6s} "
                 f"{str(g['operation']):22s} {r['gap']['class']:17s} {ev.get('host_forms', '')} <- {ev.get('peer_forms', '')}")
        print(s)


if __name__ == "__main__":
    build()
