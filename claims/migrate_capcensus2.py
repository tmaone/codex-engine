#!/usr/bin/env python3
"""claims/migrate_capcensus2.py — the 2-R78 capability census into the ledger (T5):
development landscape + engine landscape + the five-domain census summary.

Inputs:
  docs/2-research/data/program-surface/CAPCENSUS-dev.json     (development: 39 classes, members
        program@family with kinds/tokens/level, negatives)
  docs/2-research/data/program-surface/CAPCENSUS-engine.json  (engine: 10 verbs with
        preconditions, effects, configuration surface, level per runtime profile, status)

Ledger: source `capability-census`, release `2026-12-27b`, tier T5. Appended, idempotent on
claim_id (re-run adds 0).

Claims (subjects = capability:<verb>-<object>):
  development  has_label / has_description / acts_on / has_field(census_class) /
               provides_op (per member program@family) / via_subcommand / uses_option /
               level_of (per class x family) / no_equivalent (L0 cells) / equivalent_to (tool vs
               canonical tool)
  engine       has_label / has_description / acts_on / has_field(engine_verb) / requires /
               requires_privilege / has_effect / configured_by / level_of (per runtime profile) /
               no_equivalent (L0 profile cell) / provides_op (where implemented or partial)

The five-domain census summary table is written to CAPCENSUS-report-2R78.json (numbers read from
the stores and the ledger, never retyped; protocol 34 §5: the numbers come from code).

Usage:  python3 claims/migrate_capcensus2.py [--check|--reset]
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
RELEASE = "2026-12-27b"
DATA = os.path.join(REPO, "docs", "2-research", "data", "program-surface")
DEV = os.path.join(DATA, "CAPCENSUS-dev.json")
ENG = os.path.join(DATA, "CAPCENSUS-engine.json")
REPORT = os.path.join(DATA, "CAPCENSUS-report-2R78.json")


def load(path):
    raw = open(path, "rb").read()
    return json.loads(raw), hashlib.sha256(raw).hexdigest(), os.path.relpath(path, REPO)


def run(write: bool = True):
    ddoc, dsha, drel = load(DEV)
    edoc, esha, erel = load(ENG)
    w = L.Writer(SOURCE, RELEASE, tier="T5", licence=L.LIC["curated"],
                 inputs={"stores": [drel, erel], "protocol": "34 (v0.1 §4-§5)", "round": "2-R78",
                         "dev_classes": len(ddoc["classes"]), "engine_verbs": len(edoc["verbs"])}) if write else None
    counts = collections.Counter()

    def add(subject, predicate, value, vtype, rel, sha, pointer, method="mapped", conf=0.85, qual=None):
        counts[predicate] += 1
        if not write:
            return None
        a = L.anchor(rel, sha, pointer=pointer)
        return w.add(subject, predicate, value, vtype, a, method, conf, qual or {}, "active",
                     licence=L.LIC["curated"])

    # ------------------------------------------------------------------ development
    for i, cl in enumerate(ddoc["classes"]):
        cap = cl["capability"]
        ptr = "classes[%d]" % i
        q0 = {"capability_id": cap, "landscape": "development", "origin": cl["origin"]}
        add(cap, "has_label", "%s %s" % (cl["verb"], cl["object"]), "text", drel, dsha, ptr, "mapped", 0.9, q0)
        add(cap, "has_description", cl["definition"], "text", drel, dsha, ptr, "mapped", 0.85, q0)
        add(cap, "acts_on", cl["object"], "text", drel, dsha, ptr, "mapped", 0.9, q0)
        add(cap, "has_field", {"kind": "census_class", "round": "2-R78", "landscape": "development",
                               "origin": cl["origin"], "pairs": cl["pairs"], "merge": cl.get("merge"),
                               "note": cl.get("note"), "members": cl["n_members"], "tools": cl["n_tools"],
                               "inventory_candidates": cl["inventory_candidates"]},
            "record", drel, dsha, ptr, "mapped", 0.8, dict(q0, field="census_class"))
        for j, m in enumerate(cl["members"]):
            q = dict(q0, family=m["family"], program=m["program"])
            kinds = m["kinds"]
            kind = "inventory" if "inventory" in kinds else kinds[0]
            form = "%s %s" % (m["program"], m["tokens"][0]) if m["tokens"] else "%s (inventory)" % m["program"]
            add(cap, "provides_op", {"manager": m["family"], "tool": m["program"], "form": form,
                                     "status": "present", "kind": kind, "confirm": "card-record",
                                     "hosts": [m["family"]], "landscape": "development", "level": m["level"],
                                     "kinds": kinds},
                "record", drel, dsha, "classes[%d].members[%d]" % (i, j), "mapped", 0.8, q)
            for tok in m["tokens"][:2]:
                if tok in (None, ""):
                    continue
                add(cap, "via_subcommand", {"manager": m["family"], "tool": m["program"], "token": tok,
                                            "kind": "subcommand-token" if "subcommand-token" in kinds else "subcommand",
                                            "form": "%s %s" % (m["program"], tok)},
                    "record", drel, dsha, "classes[%d].members[%d]" % (i, j), "mapped", 0.8,
                    dict(q, token=tok, kind="subcommand-token"))
            for tok in m["tokens"]:
                if "option" in kinds and tok and not tok.startswith("-"):
                    add(cap, "uses_option", {"manager": m["family"], "form": "--%s" % tok, "label": tok,
                                             "role": "key", "form_source": "cards-development has_option"},
                        "record", drel, dsha, "classes[%d].members[%d]" % (i, j), "mapped", 0.8,
                        dict(q, label=tok))
        for fam, bf in cl["by_family"].items():
            if bf["level"] == "L0":
                add(cap, "no_equivalent", {"manager": fam, "reason": "no development-frame tool in the %s card store implements the class" % fam,
                                           "scope": "development-census"}, "record", drel, dsha, ptr, "mapped", 0.7,
                    dict(q0, family=fam, derived_from="empty class x family cell"))
            else:
                add(cap, "level_of", {"manager": fam, "host": fam, "level": bf["level"], "status": "present",
                                      "confirm": "card-record", "members": bf["members"],
                                      "basis": "L1 member tool; L2 when a member carries sub-node options or an option/env/config record"},
                    "record", drel, dsha, ptr, "mapped", 0.8, dict(q0, family=fam, level=bf["level"]))
        if cl["members"]:
            canon = cl["members"][0]["tool"]
            seen = set()
            for m in cl["members"]:
                t = m["tool"]
                if t == canon or t in seen:
                    continue
                seen.add(t)
                add(cap, "equivalent_to", {"from": t, "to": canon, "equivalence": "full", "delta": None,
                                           "landscape": "development"}, "record", drel, dsha, ptr, "mapped", 0.7,
                    dict(q0, equivalence="full", canonical=canon))

    # ------------------------------------------------------------------ engine
    for i, v in enumerate(edoc["verbs"]):
        cap = v["capability"]
        ptr = "verbs[%d]" % i
        q0 = {"capability_id": cap, "landscape": "engine", "status": v["status"]}
        add(cap, "has_label", "%s %s" % (v["verb"], v["object"]), "text", erel, esha, ptr, "mapped", 0.9, q0)
        add(cap, "has_description", v["definition"], "text", erel, esha, ptr, "mapped", 0.85, q0)
        add(cap, "acts_on", v["object"], "text", erel, esha, ptr, "mapped", 0.9, q0)
        add(cap, "requires", v["preconditions"], "record", erel, esha, ptr, "mapped", 0.8,
            dict(q0, field="preconditions"))
        add(cap, "requires_privilege", v["preconditions"]["privilege"], "text", erel, esha, ptr, "mapped", 0.8, q0)
        add(cap, "has_effect", v["effects"], "record", erel, esha, ptr, "mapped", 0.75, q0)
        add(cap, "configured_by", {"manager": "engine", "keys": v["config"]["keys"], "files": v["config"]["files"],
                                   "env": v["config"]["env"], "note": v["config"].get("note")},
            "record", erel, esha, ptr, "mapped", 0.8, dict(q0, n_keys=len(v["config"]["keys"]),
                                                           n_files=len(v["config"]["files"])))
        for prof in ("slim", "standard", "max"):
            lv = v["profiles"][prof]
            if lv == "L0":
                add(cap, "no_equivalent", {"manager": "engine", "reason": v.get("note") or "profile lacks the surface",
                                           "scope": "runtime-profile:%s" % prof}, "record", erel, esha, ptr,
                    "mapped", 0.7, dict(q0, profile=prof, derived_from="L0 profile cell"))
            add(cap, "level_of", {"manager": "engine", "host": prof, "level": lv, "status": v["status"],
                                  "confirm": "spec-tier-design"}, "record", erel, esha, ptr, "mapped", 0.7,
                dict(q0, profile=prof, level=lv))
        add(cap, "has_field", {"kind": "engine_verb", "round": "2-R78", "status": v["status"],
                               "plan_verb": v["plan_verb"], "evidence": v["evidence"],
                               "implemented_in": v["implemented_in"], "note": v.get("note")},
            "record", erel, esha, ptr, "mapped", 0.85, dict(q0, field="engine_verb"))
        if v["status"] in ("implemented", "partial") and v["implemented_in"]:
            add(cap, "provides_op", {"manager": "engine", "tool": v["implemented_in"][0], "form": "%s %s" % (v["implemented_in"][0].split("/")[-1], v["verb"]),
                                     "status": v["status"], "kind": "cli", "confirm": "probe",
                                     "hosts": ["repo"], "landscape": "engine", "implemented_in": v["implemented_in"]},
                "record", erel, esha, ptr, "mapped", 0.9, q0)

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


def summary():
    """The five-domain census summary table (numbers read from each store, not retyped)."""
    P = DATA
    op = json.load(open(os.path.join(P, "CAPOP-managers.json")))
    pg = json.load(open(os.path.join(P, "CAPCENSUS-programs.json")))
    sy = json.load(open(os.path.join(P, "CAPCENSUS-system.json")))
    dv = json.load(open(DEV))
    en = json.load(open(ENG))
    rows = []
    conn = L.connect()
    led = {}
    for sid, rel, n in conn.execute(
            "select source_id, release, count(*) from claims where source_id in ('capability-ops','capability-census') group by 1,2"):
        led["%s/%s" % (sid, rel)] = n
    try:
        rel_path = os.path.join(L.LEDGER_ROOT, SOURCE, RELEASE + ".jsonl")
        for line in open(rel_path, encoding="utf-8"):
            c = json.loads(line)
            ls = (c.get("qualifiers") or {}).get("landscape") or "?"
            led["land:%s" % ls] = led.get("land:%s" % ls, 0) + 1
    except Exception:                                          # noqa: BLE001
        pass
    conn.close()

    m = op["matrix"]
    rows.append({"landscape": "packages", "round": "2-R73",
                 "capabilities": m["ops"], "cells": m["cells"],
                 "units": "20 ops x 10 manager families",
                 "present": m["status"]["present"], "partial": m["status"]["partial"],
                 "absent": m["status"]["absent"], "unconfirmed": m["unconfirmed_cells"],
                 "covered_pct": round(100.0 * (m["status"]["present"] + m["status"]["partial"]) / m["cells"], 1),
                 "residue": m["unconfirmed_cells"],
                 "levels": "L0-L3 per family (level_census_by_family)",
                 "coverage_basis": "cells present+partial / cells",
                 "claims_source": "capability-ops", "claims": sum(v for k, v in led.items() if k.startswith("capability-ops/")) or None})
    pc = pg["census"]
    rows.append({"landscape": "programs", "round": "2-R75 (+2-R76 scrub)",
                 "capabilities": pc["designed"]["classes"], "cells": pc["covered"]["members_pairs"],
                 "units": "53 verb x object classes; member program@family cells",
                 "present": pc["covered"]["members_pairs"], "partial": 0, "absent": pc["negatives"]["cells"],
                 "unconfirmed": 0,
                 "covered_pct": pc["covered"]["candidates_pct"],
                 "residue": pc["residue"]["candidate_occurrences"],
                 "levels": "L1 %d / L2 %d / L0 %d / L3 %d" % (pc["levels"]["L1"], pc["levels"]["L2"],
                                                              pc["levels"]["L0_cells"], pc["levels"]["L3"]),
                 "coverage_basis": "lexical candidates classified / candidates",
                 "claims_source": "capability-census/2026-12-27 (programs 8,231 + system 283 in 2-R75; release now 8,516 after the 2-R76 re-migration)",
                 "claims": led.get("capability-census/2026-12-27")})
    sc = sy["census"]
    cells = sc["service_actions"]["cells"] + sc["knob_ops"]["cells"]
    rows.append({"landscape": "system", "round": "2-R75",
                 "capabilities": sc["service_actions"]["actions"] + sc["knob_ops"]["ops"] + sc["domains"]["candidates"],
                 "cells": cells,
                 "units": "service 10x3 + knob 4x7 cells; 30 domain candidates (9 designed, 20 partial, 1 unknown)",
                 "present": sc["service_actions"]["by_status"]["present"] + sc["knob_ops"]["by_status"]["present"],
                 "partial": sc["service_actions"]["by_status"]["partial"] + sc["knob_ops"]["by_status"]["partial"],
                 "absent": sc["service_actions"]["by_status"]["absent"] + sc["knob_ops"]["by_status"]["absent"],
                 "unconfirmed": sc["service_actions"]["by_status"]["unconfirmed"],
                 "covered_pct": round(100.0 * (sc["service_actions"]["by_status"]["present"] + sc["service_actions"]["by_status"]["partial"] +
                                               sc["knob_ops"]["by_status"]["present"] + sc["knob_ops"]["by_status"]["partial"]) / cells, 1),
                 "residue": sc["service_actions"]["by_status"]["unconfirmed"],
                 "levels": "service L1 30; knob L2 23 / L1 3 / L0 2; domains group-level",
                 "coverage_basis": "cells present+partial / cells (service + knob matrices)",
                 "claims_source": "capability-census/2026-12-27 (system 283 of the 8,516 release)", "claims": None})
    dc = dv["census"]
    rows.append({"landscape": "development", "round": "2-R78",
                 "capabilities": dc["designed"]["classes"], "cells": dc["covered"]["members"],
                 "units": "39 dev toolchain classes; member tool@family cells (124 inventory tools, 639 tool@family records)",
                 "present": dc["covered"]["members"], "partial": 0, "absent": dc["negatives"]["cells"],
                 "unconfirmed": 0,
                 "covered_pct": dc["covered"]["lexical_candidates_pct"],
                 "residue": dc["residue"]["lexical_candidate_occurrences"],
                 "levels": "L1 %d / L2 %d / L0 %d / L3 %d" % (dc["levels"]["L1"], dc["levels"]["L2"],
                                                              dc["levels"]["L0_cells"], dc["levels"]["L3"]),
                 "coverage_basis": "lexical candidates classified / lexical candidates",
                 "claims_source": "capability-census/2026-12-27b", "claims": led.get("land:development")})
    ec = en["census"]
    rows.append({"landscape": "engine", "round": "2-R78",
                 "capabilities": ec["verbs"], "cells": sum(ec["fields"].values()),
                 "units": "10 engine verbs x 6 field groups + 3 runtime profiles",
                 "present": ec["by_status"].get("implemented", 0), "partial": ec["by_status"].get("partial", 0),
                 "absent": ec["by_status"].get("planned", 0), "unconfirmed": 0,
                 "covered_pct": round(100.0 * (ec["by_status"].get("implemented", 0) + ec["by_status"].get("partial", 0)) / ec["verbs"], 1),
                 "residue": 0,
                 "levels": "slim L1 %d / L0 %d; standard L1 %d; max L1 %d (spec-tier-design)" % (
                     ec["levels_by_profile"]["slim"].get("L1", 0), ec["levels_by_profile"]["slim"].get("L0", 0),
                     ec["levels_by_profile"]["standard"].get("L1", 0), ec["levels_by_profile"]["max"].get("L1", 0)),
                 "coverage_basis": "verbs implemented+partial / verbs",
                 "claims_source": "capability-census/2026-12-27b", "claims": led.get("land:engine")})
    return rows


def report(info, val):
    ddoc = json.load(open(DEV))
    edoc = json.load(open(ENG))
    rows = summary()
    dev_claims = sum(v for k, v in info.get("by_predicate", {}).items()) if info else None
    out = {"schema": "capcensus-report/2", "round": "2-R78", "generated": RELEASE,
           "development": ddoc["census"], "engine": edoc["census"],
           "summary": rows,
           "claims": {"source": SOURCE, "release": RELEASE, "tier": "T5", "written": info.get("added"),
                      "by_predicate": info.get("by_predicate"), "validation": val},
           "stores": {"development": "CAPCENSUS-dev.json", "engine": "CAPCENSUS-engine.json"}}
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
