#!/usr/bin/env python3
"""claims/migrate_capop.py — the protocol 34 capability accounting matrix into the ledger (T5, 2-R73).

Input: docs/2-research/data/program-surface/CAPOP-managers.json (schema capop-v1, built by
probes/capabilities/capop_managers.py; 20 operations x 10 package-manager families = 200 cells).

Ledger source: `capabilities` (release 2026-12-26, tier T5) — same source as the protocol 31
capability claims (claims/migrate_capabilities.py); appended, idempotent on claim_id.

Claims written (subject = capability:<verb>-<object>, protocol 31 §2 form):
  has_label / has_description     the operation (verb, object, definition)              T5
  acts_on                         the object the capability acts on (package, cache, …)  T5
  has_effect                      {state[], artifacts[]} — derived from op semantics     T5
  provides_op                     per cell {manager, tool, form, status, kind, confirm}  T5
  via_subcommand                  per subcommand/flag/config cell {manager, tool, token} T5
  uses_option                     per resolved key option / non-interactive / dry-run    T5
  configured_by                   per cell {manager, keys[], files[], env[]}             T5
  requires_privilege              per cell {manager, privilege}                          T5
  level_of                        per cell x host {manager, host, level, basis}          T5
  equivalent_to                   per op, manager vs the canonical implementation
                                  {from, to, equivalence full|partial, delta}           T5
  no_equivalent                   per absent cell {manager, reason}                      T5

Evidence: the anchor is the CAPOP-managers.json record itself (file + sha256 + pointer into
cells[]); the cell's own evidence list (docs page, help capture, card, observed config) is in
the value, so a claim can be followed to the T1/T2 source it was confirmed against.

Usage:  python3 claims/migrate_capop.py            (migrate + validate the new claims)
        python3 claims/migrate_capop.py --check    (validate only, no write)
"""
from __future__ import annotations

import argparse
import collections
import hashlib
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
if HERE not in sys.path:
    sys.path.insert(0, HERE)
import claimlib as L  # noqa: E402

REPO = L.REPO
SOURCE = "capability-ops"
RELEASE = "2026-12-26"
CAPOP = os.path.join(REPO, "docs", "2-research", "data", "program-surface", "CAPOP-managers.json")


def anchor_ok(rec: dict, sha: str) -> list[str]:
    errs = []
    f = rec.get("file")
    if not f or not os.path.exists(os.path.join(REPO, f)):
        return ["anchor file missing: %r" % f]
    if sha and sha not in (rec.get("sha256") or ""):
        errs.append("anchor sha mismatch")
    return errs


def run(write: bool = True) -> dict:
    raw = open(CAPOP, "rb").read()
    doc = json.loads(raw)
    sha = hashlib.sha256(raw).hexdigest()
    rel = os.path.relpath(CAPOP, REPO)
    w = L.Writer(SOURCE, RELEASE, tier="T5", licence=L.LIC["curated"],
                 inputs={"stores": [rel], "protocol": "34 (v0.1)",
                         "capop_schema": doc["schema"], "cells": len(doc["cells"]),
                         "ops": len(doc["ops"]), "managers": len(doc["managers"])}) if write else None
    counts = collections.Counter()
    cells = doc["cells"]
    cells_by_op: dict[str, list] = collections.defaultdict(list)
    for i, c in enumerate(cells):
        c["_i"] = i
        cells_by_op[c["op"]].append(c)

    def add(subject, predicate, value, vtype, idx, method="mapped", conf=0.9, qual=None, licence=None):
        a = L.anchor(rel, sha, pointer="cells[%d]" % idx)
        if not write:
            counts[predicate] += 1
            return None
        cid = w.add(subject, predicate, value, vtype, a, method, conf, qual or {}, "active",
                    licence=licence or L.LIC["curated"])
        counts[predicate] += 1
        return cid

    ops = {o["op"]: o for o in doc["ops"]}
    for op, o in ops.items():
        subj = o["capability"]
        i0 = cells_by_op[op][0]["_i"]
        add(subj, "has_label", "%s %s" % (o["verb"], o["object"]), "text", i0, "mapped", 0.9,
            {"capability_id": subj, "op": op, "field": "label"})
        add(subj, "has_description", o["definition"], "text", i0, "mapped", 0.85,
            {"capability_id": subj, "op": op, "field": "definition"})
        add(subj, "acts_on", o["object"], "text", i0, "mapped", 0.9, {"capability_id": subj, "op": op})
        add(subj, "has_effect", {"state": o["effects"]["state"], "artifacts": o["effects"]["artifacts"],
                                "basis": "derived: op semantics (curated T5)"}, "record", i0, "derived", 0.75,
            {"capability_id": subj, "op": op}, L.LIC["curated"])

    for op, cs in cells_by_op.items():
        cap = ops[op]["capability"]
        # canonical implementation: first manager (in matrix order) whose cell is 'present'
        canon = next((c for c in cs if c["status"] == "present"), None)
        for c in cs:
            i = c["_i"]
            q0 = {"capability_id": cap, "op": op, "manager": c["manager"], "family": c["hosts"][0]}
            if c["status"] == "absent":
                add(cap, "no_equivalent", {"manager": c["manager"], "reason": c["note"], "scope": "manager-family"},
                    "record", i, "mapped", 0.85, dict(q0, derived_from="absent cell"))
                continue
            add(cap, "provides_op", {"manager": c["manager"], "tool": c["tool"], "form": c["form"],
                                     "status": c["status"], "kind": c["kind"], "confirm": c["confirm"],
                                     "hosts": c["hosts"]}, "record", i, "mapped",
                0.9 if c["confirm"] != "unconfirmed" else 0.6,
                dict(q0, confirm=c["confirm"], status=c["status"], tool=c["tool"]))
            if c["token"] is not None and c["kind"] in ("subcommand", "flag", "config", "file"):
                add(cap, "via_subcommand", {"manager": c["manager"], "tool": c["tool"], "token": c["token"],
                                            "kind": c["kind"], "form": c["form"]}, "record", i, "mapped",
                    0.9 if c["confirm"] != "unconfirmed" else 0.6,
                    dict(q0, token=str(c["token"])[:80], kind=c["kind"], confirm=c["confirm"]))
            for ko in c["key_options"]:
                add(cap, "uses_option", {"manager": c["manager"], "form": ko["form"], "label": ko.get("label"),
                                         "role": "key", "form_source": ko["source"]}, "record", i, "mapped", 0.85,
                    dict(q0, role="key", form=ko["form"]))
            for role, key in (("non_interactive", "non_interactive"), ("dry_run", "dry_run")):
                r = c.get(key)
                if r and r.get("form"):
                    add(cap, "uses_option", {"manager": c["manager"], "form": r["form"], "label": r.get("label"),
                                             "role": role, "form_source": r["source"]}, "record", i, "mapped", 0.85,
                        dict(q0, role=role, form=r["form"]))
            cfg = c["config"]
            if cfg["keys"] or cfg["files"] or cfg["env"]:
                add(cap, "configured_by", {"manager": c["manager"], "keys": cfg["keys"], "files": cfg["files"][:12],
                                           "env": cfg["env"][:12]}, "record", i, "mapped", 0.8,
                    dict(q0, n_keys=len(cfg["keys"]), n_files=len(cfg["files"])))
            add(cap, "requires_privilege", c["privilege"], "enum", i, "mapped", 0.85, dict(q0, field="privilege"))
            if c.get("preconditions"):
                add(cap, "requires", {"manager": c["manager"], **{k: v for k, v in c["preconditions"].items() if k != "privilege"},
                                      "privilege": c["privilege"], "basis": "derived (present=host snapshot; network/config=op semantics)"},
                    "record", i, "derived", 0.75, dict(q0, field="preconditions"))
            for host, lv in c["level"].items():
                add(cap, "level_of", {"manager": c["manager"], "host": host, "level": lv,
                                      "status": c["status"], "confirm": c["confirm"]}, "record", i, "mapped",
                    0.8, dict(q0, host=host, level=lv), L.LIC["curated"])
            if canon is not None and c is not canon:
                eq = "full" if (c["status"] == "present" and c["confirm"] != "unconfirmed") else "partial"
                if c["confirm"] == "unconfirmed":
                    eq = "partial"
                add(cap, "equivalent_to", {"from": "%s@%s" % (c["manager"], op), "to": "%s@%s" % (canon["manager"], op),
                                           "equivalence": eq, "delta": c["note"] or None}, "record", i, "mapped",
                    0.8 if eq == "full" else 0.65, dict(q0, equivalence=eq, canonical=canon["manager"]))

    if write:
        w.inputs.update({"claims_by_predicate": dict(counts)})
        info = w.finalize()
    else:
        info = {"dry_run": True, "would_write": dict(counts)}
    info["by_predicate"] = dict(counts)
    return info


def validate_new() -> dict:
    """Light validation of the capability-accounting claims just written (schema + anchors)."""
    path = os.path.join(L.LEDGER_ROOT, SOURCE, RELEASE + ".jsonl")
    errs, n, seen = [], 0, 0
    preds = {"provides_op", "via_subcommand", "uses_option", "configured_by", "acts_on", "requires_privilege",
             "has_effect", "level_of", "equivalent_to", "no_equivalent", "has_label", "has_description", "requires"}
    by = collections.Counter()
    with open(path, "r", encoding="utf-8") as fh:
        for ln, line in enumerate(fh, 1):
            c = json.loads(line)
            if c["predicate"] not in preds:
                continue
            seen += 1
            if c["subject"].split(":")[0] != "capability":
                errs.append("line %d subject %s" % (ln, c["subject"]))
            if c["predicate"] not in L.PREDICATES or c["vtype"] not in L.ALLOWED_VTYPES[c["predicate"]]:
                errs.append("line %d predicate/vtype %s/%s" % (ln, c["predicate"], c["vtype"]))
            if not L.subject_ok(c["subject"]):
                errs.append("line %d bad subject %s" % (ln, c["subject"]))
            rec = c["source"]["record"]
            errs += ["line %d %s" % (ln, e) for e in anchor_ok(rec, None)]
            vh = L.value_hash(c["value"])
            sh = L.source_hash(c["source"]["tier"], rec)
            if L.claim_id(c["subject"], c["predicate"], vh, sh) != c["claim_id"]:
                errs.append("line %d claim_id mismatch" % ln)
            by[c["predicate"]] += 1
            n += 1
    return {"claims_scanned_in_file": seen, "capop_claims": n, "by_predicate": dict(by), "errors": len(errs),
            "error_samples": errs[:10]}


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("--check", action="store_true", help="validate only, do not write")
    ap.add_argument("--reset", action="store_true",
                    help="drop this source/release from the ledger file and index first (re-anchor after a rebuild)")
    a = ap.parse_args()
    if a.reset:
        import sqlite3
        import claimlib as L2
        f = os.path.join(L.LEDGER_ROOT, SOURCE, RELEASE + ".jsonl")
        if os.path.exists(f):
            os.remove(f)
        conn = L2.connect()
        conn.execute("DELETE FROM claims WHERE source_id=? AND release=?", (SOURCE, RELEASE))
        conn.execute("DELETE FROM releases WHERE source_id=? AND release=?", (SOURCE, RELEASE))
        conn.commit()
        conn.close()
        print(json.dumps({"reset": "%s/%s" % (SOURCE, RELEASE)}))
    info = run(write=not a.check)
    out = {"migration": info}
    if not a.check:
        out["validation"] = validate_new()
    print(json.dumps(out, indent=1))
