#!/usr/bin/env python3
"""claims/migrate_capcensus.py — the 2-R75 capability census into the ledger (T5).

Inputs:
  docs/2-research/data/program-surface/CAPCENSUS-programs.json  (programs landscape: 53 classes,
        members program@family, levels, negatives)
  docs/2-research/data/program-surface/CAPCENSUS-system.json    (system landscape: service action
        matrix 10x3, knob operation matrix 4x7, 8 domains with correspondence candidates)

Ledger source: `capability-census` (release 2026-12-27, tier T5 — curated + mapped from the
captured card/doc/enumerator stores). Appended, idempotent on claim_id (re-run adds 0).

Claims (subjects = capability:<verb>-<object>, protocol 31 §2 form):
  programs   has_label / has_description / acts_on / provides_op (per member program@family) /
             via_subcommand (per sub-command token) / level_of (per class x family) /
             no_equivalent (class x family with no member) / equivalent_to (program vs canonical)
  system     has_label / has_description / acts_on / provides_op / via_subcommand / level_of /
             configured_by / no_equivalent for the service and knob cells; has_field
             (capability_candidate, domain_class_census) for the correspondence domain candidates

Evidence: the anchor is the CAPCENSUS-*.json record (file + sha256 + pointer into classes[] /
service_cells[] / knob_cells[] / candidates[]); the member/cell value carries its own evidence
(the documented form, the docs pages, the enumerators).

Usage:  python3 claims/migrate_capcensus.py            (migrate + validate + report json)
        python3 claims/migrate_capcensus.py --check    (no write: count only)
        python3 claims/migrate_capcensus.py --reset    (drop this source/release, then migrate)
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
SOURCE = "capability-census"
RELEASE = "2026-12-27"
DATA = os.path.join(REPO, "docs", "2-research", "data", "program-surface")
PROG = os.path.join(DATA, "CAPCENSUS-programs.json")
SYST = os.path.join(DATA, "CAPCENSUS-system.json")
REPORT = os.path.join(DATA, "CAPCENSUS-report-2R75.json")


def load(path):
    raw = open(path, "rb").read()
    return json.loads(raw), hashlib.sha256(raw).hexdigest(), os.path.relpath(path, REPO)


def run(write: bool = True):
    pdoc, psha, prel = load(PROG)
    sdoc, ssha, srel = load(SYST)
    w = L.Writer(SOURCE, RELEASE, tier="T5", licence=L.LIC["curated"],
                 inputs={"stores": [prel, srel], "protocol": "34 (v0.1 §4-§5)", "round": "2-R75",
                         "program_classes": len(pdoc["classes"]), "service_cells": len(sdoc["service_cells"]),
                         "knob_cells": len(sdoc["knob_cells"]), "domain_candidates": len(sdoc["candidates"])}) if write else None
    counts = collections.Counter()

    def add(subject, predicate, value, vtype, rel, sha, pointer, method="mapped", conf=0.85, qual=None):
        counts[predicate] += 1
        if not write:
            return None
        a = L.anchor(rel, sha, pointer=pointer)
        return w.add(subject, predicate, value, vtype, a, method, conf, qual or {}, "active",
                     licence=L.LIC["curated"])

    # ------------------------------------------------------------------ programs
    for i, cl in enumerate(pdoc["classes"]):
        cap = cl["capability"]
        ptr = "classes[%d]" % i
        q0 = {"capability_id": cap, "landscape": "programs", "origin": cl["origin"]}
        add(cap, "has_label", "%s %s" % (cl["verb"], cl["object"]), "text", prel, psha, ptr, "mapped", 0.9, q0)
        add(cap, "has_description", cl["definition"], "text", prel, psha, ptr, "mapped", 0.85, q0)
        add(cap, "acts_on", cl["object"], "text", prel, psha, ptr, "mapped", 0.9, q0)
        if cl.get("merge"):
            add(cap, "has_field", {"kind": "census_class", "round": "2-R75", "candidates": cl["candidates"],
                                   "pairs": cl["pairs"], "merge": cl["merge"], "system": cl["system"]},
                "record", prel, psha, ptr, "mapped", 0.8, dict(q0, field="census_class"))
        for j, m in enumerate(cl["members"]):
            q = dict(q0, family=m["family"], program=m["program"])
            kind = "subcommand" if "subcommand" in m["kinds"] else "summary"
            form = "%s %s" % (m["program"], m["tokens"][0]) if m["tokens"] else "%s (synopsis)" % m["program"]
            add(cap, "provides_op", {"manager": m["family"], "tool": m["program"], "form": form,
                                     "status": "present", "kind": kind, "confirm": "card-record",
                                     "hosts": [m["family"]], "landscape": "programs", "level": m["level"]},
                "record", prel, psha, "classes[%d].members[%d]" % (i, j), "mapped", 0.8, q)
            for tok in m["tokens"][:2]:
                add(cap, "via_subcommand", {"manager": m["family"], "tool": m["program"], "token": tok,
                                            "kind": "subcommand", "form": "%s %s" % (m["program"], tok)},
                    "record", prel, psha, "classes[%d].members[%d]" % (i, j), "mapped", 0.8,
                    dict(q, token=tok, kind="subcommand"))
        for fam, bf in cl["by_family"].items():
            if bf["level"] == "L0":
                add(cap, "no_equivalent", {"manager": fam, "reason": "no member program in the family's card set",
                                           "scope": "programs-census"}, "record", prel, psha, ptr, "mapped", 0.7,
                    dict(q0, family=fam, derived_from="empty class x family cell"))
            else:
                add(cap, "level_of", {"manager": fam, "host": fam, "level": bf["level"], "status": "present",
                                      "confirm": "card-record", "members": bf["members"],
                                      "basis": "L1 member program; L2 when a member carries sub-node options or an option/env/config record"},
                    "record", prel, psha, ptr, "mapped", 0.8, dict(q0, family=fam, level=bf["level"]))
        # equivalence: every non-canonical program name vs the first member's program
        if cl["members"]:
            canon = cl["members"][0]["program"]
            seen = set()
            for m in cl["members"]:
                if m["program"] == canon or m["program"] in seen:
                    continue
                seen.add(m["program"])
                add(cap, "equivalent_to", {"from": m["program"], "to": canon, "equivalence": "full",
                                           "delta": None, "landscape": "programs"}, "record", prel, psha, ptr,
                    "mapped", 0.7, dict(q0, equivalence="full", canonical=canon))

    # ------------------------------------------------------------------ system: service actions
    for i, cell in enumerate(sdoc["service_cells"]):
        cap = next(a["capability"] for a in sdoc["service_actions"] if a["action"] == cell["action"])
        ptr = "service_cells[%d]" % i
        q = {"capability_id": cap, "landscape": "system", "cell": cell["action"], "group": cell["group"],
             "families": cell["families"]}
        if cell["status"] == "absent":
            add(cap, "no_equivalent", {"manager": cell["group"], "reason": cell["note"], "scope": "service-action"},
                "record", srel, ssha, ptr, "mapped", 0.85, dict(q, derived_from="absent cell"))
            continue
        add(cap, "provides_op", {"manager": cell["group"], "tool": cell["tool"], "form": cell["form"],
                                 "status": cell["status"], "kind": cell["kind"], "confirm": cell["confirm"],
                                 "hosts": cell["families"], "landscape": "system", "note": cell["note"]},
            "record", srel, ssha, ptr, "mapped", 0.9 if cell["status"] == "present" else 0.7, q)
        if cell["token"]:
            add(cap, "via_subcommand", {"manager": cell["group"], "tool": cell["tool"], "token": cell["token"],
                                        "kind": cell["kind"], "form": cell["form"]}, "record", srel, ssha, ptr,
                "mapped", 0.85, dict(q, token=cell["token"], kind=cell["kind"]))
        add(cap, "level_of", {"manager": cell["group"], "host": cell["group"], "level": "L1" if cell["status"] == "present" else "L1",
                              "status": cell["status"], "confirm": cell["confirm"]}, "record", srel, ssha, ptr,
            "mapped", 0.8, dict(q, level="L1"))
    for i, a in enumerate(sdoc["service_actions"]):
        q = {"capability_id": a["capability"], "landscape": "system"}
        add(a["capability"], "has_label", "%s service" % a["action"], "text", srel, ssha, "service_actions[%d]" % i, "mapped", 0.9, q)
        add(a["capability"], "has_description", a["definition"], "text", srel, ssha, "service_actions[%d]" % i, "mapped", 0.85, q)
        add(a["capability"], "acts_on", "service", "text", srel, ssha, "service_actions[%d]" % i, "mapped", 0.9, q)

    # ------------------------------------------------------------------ system: knob ops
    for i, cell in enumerate(sdoc["knob_cells"]):
        cap = next(o["capability"] for o in sdoc["knob_ops"] if o["op"] == cell["op"])
        ptr = "knob_cells[%d]" % i
        q = {"capability_id": cap, "landscape": "system", "cell": cell["op"], "knob_family": cell["family"],
             "families": cell["families"]}
        if cell["status"] == "absent":
            add(cap, "no_equivalent", {"manager": cell["family"], "reason": cell["note"], "scope": "knob-op"},
                "record", srel, ssha, ptr, "mapped", 0.85, dict(q, derived_from="absent cell"))
            continue
        add(cap, "provides_op", {"manager": cell["family"], "tool": cell["tool"], "form": cell["form"],
                                 "status": cell["status"], "kind": cell["kind"], "confirm": cell["confirm"],
                                 "hosts": cell["families"], "landscape": "system", "note": cell["note"]},
            "record", srel, ssha, ptr, "mapped", 0.9 if cell["status"] == "present" else 0.7, q)
        if cell["token"]:
            add(cap, "via_subcommand", {"manager": cell["family"], "tool": cell["tool"], "token": cell["token"],
                                        "kind": cell["kind"], "form": cell["form"]}, "record", srel, ssha, ptr,
                "mapped", 0.85, dict(q, token=cell["token"], kind=cell["kind"]))
        if cell.get("surface") and (cell["surface"].get("files") or cell["surface"].get("env")):
            add(cap, "configured_by", {"manager": cell["family"], "keys": [], "files": cell["surface"]["files"],
                                       "env": cell["surface"].get("env") or []}, "record", srel, ssha, ptr,
                "mapped", 0.8, dict(q, n_files=len(cell["surface"]["files"])))
        add(cap, "level_of", {"manager": cell["family"], "host": cell["family"], "level": cell["level"],
                              "status": cell["status"], "confirm": cell["confirm"]}, "record", srel, ssha, ptr,
            "mapped", 0.8, dict(q, level=cell["level"]))
    for i, o in enumerate(sdoc["knob_ops"]):
        q = {"capability_id": o["capability"], "landscape": "system"}
        add(o["capability"], "has_label", "%s knob" % ("read" if o["op"] == "get" else "set" if o["op"] == "set" else "persist" if o["op"] == "persist" else "enumerate"),
            "text", srel, ssha, "knob_ops[%d]" % i, "mapped", 0.9, q)
        add(o["capability"], "has_description", o["definition"], "text", srel, ssha, "knob_ops[%d]" % i, "mapped", 0.85, q)
        add(o["capability"], "acts_on", "knob", "text", srel, ssha, "knob_ops[%d]" % i, "mapped", 0.9, q)

    # ------------------------------------------------------------------ system: domain candidates
    for i, cand in enumerate(sdoc["candidates"]):
        add(cand["capability"], "has_field", {"kind": "capability_candidate", "round": "2-R75",
                                              "landscape": "system", "domain_classes": cand["classes"],
                                              "correspondence_status": cand["status"], "design": cand["design"],
                                              "alias_of": cand.get("alias_of")}, "record", srel, ssha,
            "candidates[%d]" % i, "mapped", 0.8, {"capability_id": cand["capability"], "field": "capability_candidate",
                                                  "design": cand["design"], "landscape": "system"})
    for i, dom in enumerate(sdoc["domains"]):
        for k, e in enumerate(dom["classes"]):
            if not e["candidates"]:
                continue
            subj = e["candidates"][0]["capability"]
            add(subj, "has_field",
                {"kind": "domain_class_census", "class": e["class"], "domain": dom["domain"], "status": e["status"],
                 "candidates": [c["capability"] for c in e["candidates"]], "enumerators": e["enumerators"],
                 "level_by_group": e["level_by_group"], "tools": e["tools"]}, "record", srel, ssha,
                "domains[%d].classes[%d]" % (i, k), "mapped", 0.75,
                {"landscape": "system", "field": "domain_class_census", "class": e["class"]})

    if write:
        w.inputs.update({"claims_by_predicate": dict(counts)})
        info = w.finalize()
    else:
        info = {"dry_run": True, "would_write": dict(counts)}
    info["by_predicate"] = dict(counts)
    return info


def validate_new() -> dict:
    path = os.path.join(L.LEDGER_ROOT, SOURCE, RELEASE + ".jsonl")
    errs, n = [], 0
    by = collections.Counter()
    with open(path, "r", encoding="utf-8") as fh:
        for ln, line in enumerate(fh, 1):
            c = json.loads(line)
            n += 1
            by[c["predicate"]] += 1
            if c["subject"].split(":")[0] != "capability":
                errs.append("line %d subject %s" % (ln, c["subject"]))
            if c["predicate"] not in L.PREDICATES or c["vtype"] not in L.ALLOWED_VTYPES[c["predicate"]]:
                errs.append("line %d predicate/vtype %s/%s" % (ln, c["predicate"], c["vtype"]))
            if not L.subject_ok(c["subject"]):
                errs.append("line %d bad subject %s" % (ln, c["subject"]))
            rec = c["source"]["record"]
            f = rec.get("file")
            if not f or not os.path.exists(os.path.join(REPO, f)):
                errs.append("line %d anchor file missing %r" % (ln, f))
            vh = L.value_hash(c["value"])
            sh = L.source_hash(c["source"]["tier"], rec)
            if L.claim_id(c["subject"], c["predicate"], vh, sh) != c["claim_id"]:
                errs.append("line %d claim_id mismatch" % ln)
    return {"claims": n, "by_predicate": dict(by), "errors": len(errs), "error_samples": errs[:10]}


def report(info, val):
    pdoc = json.load(open(PROG))
    sdoc = json.load(open(SYST))
    out = {"schema": "capcensus-report/1", "round": "2-R75", "generated": RELEASE,
           "programs": pdoc["census"], "system": sdoc["census"],
           "map89": {"n_reused": pdoc["map89"]["n_reused"], "merged_into": pdoc["map89"]["merged_into"],
                     "curated_not_reused": len(pdoc["map89"]["curated_not_reused"])},
           "claims": {"source": SOURCE, "release": RELEASE, "tier": "T5", "written": info.get("added"),
                      "by_predicate": info.get("by_predicate"), "validation": val},
           "stores": {"programs": "CAPCENSUS-programs.json", "system": "CAPCENSUS-system.json"}}
    with open(REPORT, "w", encoding="utf-8") as fh:
        json.dump(out, fh, indent=1, ensure_ascii=False)
    return REPORT


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("--check", action="store_true", help="count only, do not write")
    ap.add_argument("--reset", action="store_true", help="drop this source/release from ledger + index first")
    a = ap.parse_args()
    if a.reset:
        f = os.path.join(L.LEDGER_ROOT, SOURCE, RELEASE + ".jsonl")
        if os.path.exists(f):
            os.remove(f)
        conn = L.connect()
        conn.execute("DELETE FROM claims WHERE source_id=? AND release=?", (SOURCE, RELEASE))
        conn.execute("DELETE FROM releases WHERE source_id=? AND release=?", (SOURCE, RELEASE))
        conn.commit()
        conn.close()
        print(json.dumps({"reset": "%s/%s" % (SOURCE, RELEASE)}))
    info = run(write=not a.check)
    out = {"migration": info}
    if not a.check:
        val = validate_new()
        out["validation"] = val
        rp = report(info, val)
        out["report"] = os.path.relpath(rp, REPO)
    print(json.dumps(out, indent=1))
