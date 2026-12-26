#!/usr/bin/env python3
"""claims/migrate_packages.py — migrate data/packages into claims (2-R63).

  packages.jsonl (3,874 records = 3,468 VM Linux + 406 macOS host; 8 managers)
    package:<manager>:<name>
      pkg_desc    summary (when present)                              T4 extracted  (protocol: pkg_desc)
      has_field(field=package_record)  the record minus summary       T4 verbatim
      installed   {family, snapshot, version, manager, pkg_id, source_db, status}  T4 observed
      pkg_caveats extra.caveats (when a non-empty string)             T4
  managers.json (62 manager-tool records over 9 snapshots)
    program:<family>:<tool>
      has_field(field=manager_tool)  the tool record                  T3 observed
Not migrated in this pass (views, reported): repo.json universes (376,861 packages), trees.json.

Usage: python3 claims/migrate_packages.py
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


def short_family(snapshot: str) -> str:
    return snapshot.split("-arm64-")[0].split("-")[0]


def run() -> dict:
    root = os.path.join(REPO, "data", "packages")
    w = L.Writer("packages", RELEASE, tier="T4", licence=L.LIC["package"],
                 inputs={"stores": ["data/packages"], "protocol": "25/28 (package manifest T4)"})
    counts = collections.Counter()
    per_snap = {}
    snaps = sorted(d for d in os.listdir(root) if os.path.isdir(os.path.join(root, d)))
    n_pkg = n_tool = 0
    for snap in snaps:
        sroot = os.path.join(root, snap)
        fam = short_family(snap)
        pp = os.path.join(sroot, "packages.jsonl")
        c = 0
        if os.path.exists(pp):
            raw = open(pp, "rb").read()
            sha = hashlib.sha256(raw).hexdigest()
            rel = os.path.relpath(pp, REPO)
            for ln, line in enumerate(raw.split(b"\n"), 1):
                if not line.strip():
                    continue
                rec = json.loads(line)
                c += 1
                mgr, name = rec.get("manager"), rec.get("name")
                subject = f"package:{mgr}:{name}"
                q = {"family": rec.get("family") or fam, "snapshot": snap, "manager": mgr, "name": name}
                a = L.anchor(rel, sha, line=ln)
                summ = rec.get("summary")
                if summ:
                    w.add(subject, "pkg_desc", summ, "text", a, "extracted", 0.9, dict(q, field="summary"), "active")
                    counts["pkg_desc"] += 1
                rest = {k: v for k, v in rec.items() if k != "summary"}
                w.add(subject, "has_field", rest, "record", L.anchor(rel, sha, line=ln, pointer="package_record"),
                      "verbatim", 0.95, dict(q, field="package_record"), "active")
                counts["package_record"] += 1
                extra = rec.get("extra") or {}
                status = extra.get("status") or ("installed" if extra.get("installed") else None)
                inst = {"family": rec.get("family") or fam, "snapshot": snap, "version": rec.get("version"),
                        "manager": mgr, "pkg_id": rec.get("pkg_id"), "source_db": rec.get("source_db"),
                        "status": status}
                w.add(subject, "installed", inst, "record", L.anchor(rel, sha, line=ln, pointer="installed"),
                      "observed", 0.95, dict(q, field="installed"), "active")
                counts["installed"] += 1
                cav = extra.get("caveats")
                if isinstance(cav, str) and cav.strip():
                    w.add(subject, "pkg_caveats", cav, "text", L.anchor(rel, sha, line=ln, pointer="caveats"),
                          "verbatim", 0.9, dict(q, field="caveats"), "active")
                    counts["pkg_caveats"] += 1
            n_pkg += c
        mp = os.path.join(sroot, "managers.json")
        if os.path.exists(mp):
            raw = open(mp, "rb").read()
            sha = hashlib.sha256(raw).hexdigest()
            rel = os.path.relpath(mp, REPO)
            d = json.loads(raw)
            for i, tool in enumerate(d.get("present") or []):
                t = tool.get("tool")
                n_tool += 1
                subj = f"program:{fam}:{t}"
                q = {"family": fam, "snapshot": snap, "tool": t, "manager_inventory": True}
                w.add(subj, "has_field", tool, "record",
                      L.anchor(rel, sha, pointer="present[%d]" % i), "observed", 0.9,
                      dict(q, field="manager_tool"), "active", tier="T3", licence=L.LIC["etc-observed"])
                counts["manager_tool"] += 1
        per_snap[snap] = {"packages": c}
    w.inputs.update({"snapshots": snaps, "packages": n_pkg, "manager_tools": n_tool,
                     "claims_by_predicate": dict(counts)})
    info = w.finalize()
    info.update({"packages": n_pkg, "manager_tools": n_tool, "by_predicate": dict(counts)})
    return info


if __name__ == "__main__":
    print(json.dumps(run(), indent=1))
