#!/usr/bin/env python3
"""claims/migrate_capabilities.py — protocol 31 capabilities into claims (T5, 2-R63).

Inputs (all curated / derived from the curated layer):
  probes/capabilities/curated_bridges.json            89 capabilities, 170 members
  docs/2-research/data/program-surface/CAP-gaps.json   status_by_capability: 89 x 8 = 712 pairs
  docs/2-research/data/program-surface/CAP-classes.json curated capability classes (89) + matrix presence
  docs/2-research/data/program-surface/CAP-matrix.json  per-name per-family frame membership (presence)

  capability:<kebab>   (= the capability_id of the curated layer)
    has_label        name                                            T5 mapped
    has_description  the bridge note (when present)                  T5 mapped
    provides         per core member {program, equivalence, note, families_baseline, families_dev,
                     n_families, classes, option_equivalent_edges}   T5 mapped   (protocol 31 §2)
    equivalent_to    program:<family>:<canonical> -> program:<family>:<member>  (ref value, qualifiers
                     equivalence full|partial, capability)            T5 mapped   (program ↔ program)
    satisfies        per family with status as_shipped|by_equivalent; value = the status entry    T5
    gap              per family with status gap; value = the status entry                          T5
    fills_gap        derived when install == gap_installable; value = {package, via}               T5
    no_equivalent    derived when install == gap_no_equivalent; value = the status entry           T5
    has_field(field=capability_class)  the CAP-classes curated entry (verbatim)                    T5
    has_field(field=cap_summary)       the CAP-gaps per_capability aggregate (verbatim)            T5

CAP-matrix name classes (6,338 names, capability_id null) and CAP-classes derived classes are the
matrix view, not capability subjects: not migrated (reported).

Usage: python3 claims/migrate_capabilities.py
"""
from __future__ import annotations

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
RELEASE = "2026-12-26"
BRIDGES = os.path.join(REPO, "probes", "capabilities", "curated_bridges.json")
GAPS = os.path.join(REPO, "docs", "2-research", "data", "program-surface", "CAP-gaps.json")
CLASSES = os.path.join(REPO, "docs", "2-research", "data", "program-surface", "CAP-classes.json")
MATRIX = os.path.join(REPO, "docs", "2-research", "data", "program-surface", "CAP-matrix.json")


def load(path):
    raw = open(path, "rb").read()
    return json.loads(raw), hashlib.sha256(raw).hexdigest(), os.path.relpath(path, REPO)


def run() -> dict:
    br, br_sha, br_rel = load(BRIDGES)
    gaps, gaps_sha, gaps_rel = load(GAPS)
    cls, cls_sha, cls_rel = load(CLASSES)
    mx, mx_sha, mx_rel = load(MATRIX)
    w = L.Writer("capabilities", RELEASE, tier="T5", licence=L.LIC["curated"],
                 inputs={"stores": [br_rel, gaps_rel, cls_rel, mx_rel], "protocol": "31 (v0.1)"})
    counts = collections.Counter()
    sbc = gaps["status_by_capability"]
    per_cap = gaps.get("per_capability") or {}
    curated = {c["capability_id"]: c for c in cls["curated"]["capabilities"]}
    names = mx["names"]

    def present(name: str) -> set:
        d = names.get(name) or {}
        return {fam for fam, v in d.items() if v.get("baseline") or v.get("dev")}

    for i, cap in enumerate(br["capabilities"]):
        cid = cap["id"]
        q0 = {"capability_id": cid, "name": cap.get("name"), "canonical": cap.get("canonical")}
        a_br = L.anchor(br_rel, br_sha, pointer="capabilities[%d]" % i)
        w.add(cid, "has_label", cap.get("name"), "text", a_br, "mapped", 0.9, dict(q0, field="name"), "active")
        counts["has_label"] += 1
        if cap.get("note"):
            w.add(cid, "has_description", cap["note"], "text", a_br, "mapped", 0.85,
                  dict(q0, field="note"), "active")
            counts["has_description"] += 1
        ce = curated.get(cid)
        if ce:
            w.add(cid, "has_field", ce, "record", L.anchor(cls_rel, cls_sha, pointer="curated.capabilities[%s]" % cid),
                  "mapped", 0.9, dict(q0, field="capability_class"), "active")
            counts["capability_class"] += 1
            members = ce.get("members") or []
        else:
            members = cap.get("members") or []
        if cid in per_cap:
            w.add(cid, "has_field", per_cap[cid], "record",
                  L.anchor(gaps_rel, gaps_sha, pointer="per_capability.%s" % cid), "mapped", 0.9,
                  dict(q0, field="cap_summary"), "active")
            counts["cap_summary"] += 1
        # provides + program-level equivalent_to
        canon = cap.get("canonical")
        canon_fams = present(canon) if canon and canon != "*" else set()
        for j, m in enumerate(members):
            name = m.get("name")
            a_m = L.anchor(cls_rel, cls_sha, pointer="curated.capabilities[%s].members[%d]" % (cid, j)) if ce else a_br
            w.add(cid, "provides", m, "record", a_m, "mapped", 0.9,
                  dict(q0, field="members", member=name, equivalence=m.get("equivalence"), index=j),
                  "active", licence=L.LIC["curated"])
            counts["provides"] += 1
            if canon and canon != "*" and name and name != canon and m.get("equivalence") in ("full", "partial"):
                fams = present(name) & canon_fams
                for fam in sorted(fams):
                    w.add(f"program:{fam}:{canon}", "equivalent_to", f"program:{fam}:{name}", "ref", a_m,
                          "mapped", 0.9 if m.get("equivalence") == "full" else 0.75,
                          dict(q0, family=fam, equivalence=m["equivalence"], capability=cid,
                               member=name, derived_from="provides"), "active", licence=L.LIC["curated"])
                    counts["equivalent_to"] += 1
        # satisfaction per family
        st = sbc.get(cid) or {}
        for fam, entry in sorted(st.items()):
            a_s = L.anchor(gaps_rel, gaps_sha, pointer="status_by_capability.%s.%s" % (cid, fam))
            q = dict(q0, family=fam, status=entry.get("status"), field="status")
            status = entry.get("status")
            if status in ("as_shipped", "by_equivalent"):
                w.add(cid, "satisfies", entry, "record", a_s, "mapped", 0.9, q, "active")
                counts["satisfies"] += 1
            else:
                w.add(cid, "gap", entry, "record", a_s, "mapped", 0.9, q, "active")
                counts["gap"] += 1
            ins = entry.get("install")
            if ins == "gap_installable":
                w.add(cid, "fills_gap", {"package": entry.get("package"), "via": entry.get("via")}, "record",
                      a_s, "mapped", 0.85, dict(q, package=entry.get("package"), derived_from="gap"), "active")
                counts["fills_gap"] += 1
            elif ins == "gap_no_equivalent":
                w.add(cid, "no_equivalent", entry, "record", a_s, "mapped", 0.85,
                      dict(q, derived_from="gap"), "active")
                counts["no_equivalent"] += 1
    w.inputs.update({"capabilities": len(br["capabilities"]), "capability_family_pairs": sum(len(v) for v in sbc.values()),
                     "members": sum(len(c.get("members") or []) for c in cls["curated"]["capabilities"]),
                     "claims_by_predicate": dict(counts)})
    info = w.finalize()
    info.update({"by_predicate": dict(counts)})
    return info


if __name__ == "__main__":
    print(json.dumps(run(), indent=1))
