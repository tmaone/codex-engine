#!/usr/bin/env python3
"""claims/migrate_system.py — migrate data/system (services + /etc tree) into claims (2-R63).

  services.jsonl (protocol 25 / harvest/vm/system_store.py, 3,210 records)
    service:<family>:<name>
      has_field(field=service_record)  the record verbatim                         T1 extracted
      is_a        {kind, manager, template}                                        T1 mapped
      has_description  Description= / launchd comment (when non-empty)             T1 extracted
      has_exec    ExecStart=/ProgramArguments argv                                 T1 extracted
      requires    {after, before, requires, wants, binds_to, part_of, conflicts}   T1 extracted
      has_config  per unit file {path, sha256, bytes, dir, text}                   T1 verbatim
      has_enablement {enablement, enabled_by, masked, disabled}                    T2 observed
  etc-tree.tsv (7,801 rows: path, type, size, mtime, mode, sha256, 0, target)
    config:<path>
      is_a        file | symlink                                                    T3 observed
      has_field(field=etc_entry) {type,size,mtime,mode,sha256,target}               T3 observed

Unit files are corpus (T1: what the distribution shipped), the enumerator state
(enablement/disabled/masked, T2: systemctl list-unit-files / launchctl print-disabled) is a
separate claim.  /etc entries are observed host state (T3).  family is the short family name
(snapshot name before -arm64-); `service_id` keeps the snapshot's own id in qualifiers.

Usage: python3 claims/migrate_system.py [--limit-services N] [--limit-etc N]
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
RELEASE = "2026-12-26"
ETC_TYPES = {"f": "file", "d": "dir", "l": "symlink"}


def short_family(snapshot: str) -> str:
    return snapshot.split("-arm64-")[0].split("-")[0]


def emit_services(w: L.Writer, snap: str, path: str, counts: collections.Counter) -> dict:
    fam = short_family(snap)
    raw = open(path, "rb").read()
    sha = hashlib.sha256(raw).hexdigest()
    rel = os.path.relpath(path, REPO)
    sroot = os.path.dirname(path)
    n = 0
    for ln, line in enumerate(raw.split(b"\n"), 1):
        if not line.strip():
            continue
        rec = json.loads(line)
        n += 1
        name = rec.get("name") or rec.get("label") or rec.get("service_id")
        subject = f"service:{fam}:{name}"
        a_rec = L.anchor(rel, sha, line=ln)
        q0 = {"family": fam, "snapshot": snap, "manager": rec.get("manager"), "kind": rec.get("kind"),
              "service_id": rec.get("service_id")}
        w.add(subject, "has_field", rec, "record", a_rec, "extracted", 0.9,
              dict(q0, field="service_record"), "active")
        counts["service_record"] += 1
        w.add(subject, "is_a", {"kind": rec.get("kind"), "manager": rec.get("manager"),
                                "template": rec.get("template")}, "record",
              L.anchor(rel, sha, line=ln, pointer="service_record"), "mapped", 0.95,
              dict(q0, field="kind"), "active")
        counts["is_a"] += 1
        desc = rec.get("description")
        if desc:
            w.add(subject, "has_description", desc, "text", L.anchor(rel, sha, line=ln, pointer="service_record"),
                  "extracted", 0.9, dict(q0, field="description"), "active", tier="T1")
            counts["has_description"] += 1
        ex = rec.get("exec")
        if ex:
            w.add(subject, "has_exec", ex, "list", L.anchor(rel, sha, line=ln, pointer="service_record"),
                  "extracted", 0.9, dict(q0, field="exec"), "active", tier="T1")
            counts["has_exec"] += 1
        deps = {k: rec.get(k) for k in ("after", "before", "requires", "wants", "binds_to", "part_of", "conflicts")
                if rec.get(k)}
        if deps:
            w.add(subject, "requires", deps, "record", L.anchor(rel, sha, line=ln, pointer="service_record"),
                  "extracted", 0.9, dict(q0, field="deps"), "active", tier="T1")
            counts["requires"] += 1
        # unit files (corpus T1)
        uproot = os.path.join(sroot, "units")
        pdir = (rec.get("provenance") or {}).get("dir") or ""
        for f in rec.get("files") or []:
            cand = os.path.join(uproot, pdir, os.path.basename(f))
            if not os.path.exists(cand):
                cand2 = os.path.join(uproot, str(f).lstrip("/"))
                cand = cand2 if os.path.exists(cand2) else None
            val = {"path": f, "dir": pdir}
            if cand and os.path.exists(cand):
                b = open(cand, "rb").read()
                val["sha256"] = hashlib.sha256(b).hexdigest()
                val["bytes"] = len(b)
                try:
                    val["text"] = b.decode("utf-8", errors="replace")
                except Exception:
                    val["text"] = None
                val["captured_at"] = os.path.relpath(cand, REPO)
                method = "verbatim"
            else:
                val["captured_at"] = None
                method = "extracted"
            w.add(subject, "has_config", val, "record", L.anchor(rel, sha, line=ln, pointer="unit_file:%s" % f),
                  method, 0.95, dict(q0, field="files", path=f), "active", tier="T1")
            counts["has_config"] += 1
        en = {k: rec.get(k) for k in ("enablement", "enabled_by", "masked", "disabled") if k in rec}
        if en:
            w.add(subject, "has_enablement", en, "record", L.anchor(rel, sha, line=ln, pointer="service_record"),
                  "observed", 0.85, dict(q0, field="enablement"), "active", tier="T2",
                  licence=L.LIC["etc-observed"])
            counts["has_enablement"] += 1
    return {"services": n}


def emit_etc(w: L.Writer, snap: str, path: str, counts: collections.Counter, limit: int | None = None) -> dict:
    fam = short_family(snap)
    raw = open(path, "rb").read()
    sha = hashlib.sha256(raw).hexdigest()
    rel = os.path.relpath(path, REPO)
    n = 0
    for ln, line in enumerate(raw.decode("utf-8", errors="replace").splitlines(), 1):
        if not line.strip():
            continue
        cols = line.split("\t")
        p = cols[0]
        typ = ETC_TYPES.get(cols[1] if len(cols) > 1 else "f", cols[1] if len(cols) > 1 else "file")
        try:
            size = int(cols[2]) if len(cols) > 2 and cols[2] not in ("", "-") else None
            mtime = int(cols[3]) if len(cols) > 3 and cols[3] not in ("", "-") else None
            mode = cols[4] if len(cols) > 4 else None
        except ValueError:
            size = mtime = None
            mode = cols[4] if len(cols) > 4 else None
        sha_v = cols[5] if len(cols) > 5 and cols[5] not in ("", "-") else None
        target = cols[7] if len(cols) > 7 and cols[7] else None
        subject = "config:" + p
        q = {"family": fam, "snapshot": snap, "path": p}
        a = L.anchor(rel, sha, line=ln)
        w.add(subject, "is_a", typ, "enum", a, "observed", 0.95, dict(q, field="type"), "active", tier="T3",
              licence=L.LIC["etc-observed"])
        counts["is_a_etc"] += 1
        val = {"type": typ, "size": size, "mtime": mtime, "mode": mode, "sha256": sha_v, "target": target}
        w.add(subject, "has_field", val, "record", L.anchor(rel, sha, line=ln, pointer="etc_entry"), "observed",
              0.95, dict(q, field="etc_entry"), "active", tier="T3", licence=L.LIC["etc-observed"])
        counts["etc_entry"] += 1
        n += 1
        if limit and n >= limit:
            break
    return {"etc": n}


def run(limit_services: int | None = None, limit_etc: int | None = None) -> dict:
    root = os.path.join(REPO, "data", "system")
    w = L.Writer("system", RELEASE, tier="T1", licence=L.LIC["unit"],
                 inputs={"stores": ["data/system"], "protocol": "25 (system store)"})
    counts = collections.Counter()
    per = {}
    snaps = sorted(d for d in os.listdir(root) if os.path.isdir(os.path.join(root, d)))
    for snap in snaps:
        sroot = os.path.join(root, snap)
        d = {}
        sp = os.path.join(sroot, "services.jsonl")
        if os.path.exists(sp):
            finfo = emit_services(w, snap, sp, counts)
            if limit_services:
                pass
            d.update(finfo)
        ep = os.path.join(sroot, "etc", "etc-tree.tsv")
        if os.path.exists(ep):
            d.update(emit_etc(w, snap, ep, counts, limit_etc))
        per[snap] = d
    w.inputs.update({"snapshots": snaps, "per_snapshot": per, "services": sum(v.get("services", 0) for v in per.values()),
                     "etc_entries": sum(v.get("etc", 0) for v in per.values()),
                     "claims_by_predicate": dict(counts)})
    info = w.finalize()
    info.update({"per_snapshot": per, "by_predicate": dict(counts)})
    return info


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--limit-etc", type=int, default=None)
    a = ap.parse_args()
    print(json.dumps(run(limit_etc=a.limit_etc), indent=1))


if __name__ == "__main__":
    main()
