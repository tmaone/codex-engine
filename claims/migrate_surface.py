#!/usr/bin/env python3
"""claims/migrate_surface.py — the system-surface probe outputs → claims (2-R65a, protocol 33 §7).

Reads every `data/system/<snapshot>/surface/` written by harvest/vm/surface_probe.py:

  SURFACE-census.json          per class: mode, universe count + source, captured counts,
                               residue, negatives, status, pre-existing capture state
        system:<family>:class/<class>
          has_field(field=surface_census)   the census record verbatim        T2 observed
  <class>/raw/<E-id>.out        the raw enumerator capture (bounded, redacted)
        system:<family>:surface/<class>/<E-id>
          has_field(field=surface_file)     path/bytes/lines/sha256/rc/status/cmd   T3 observed
  SURFACE-negatives.json        checked-and-absent checks, each with its command
        system:<family>:absent/<class>/<id>
          has_field(field=surface_negative) value absent (null), the check +
          command + kind in qualifiers                                     T2 observed
  SURFACE-diff.json             residue (root-gated, tool-absent, ...) — kept in the JSON proof,
                               summarised in the census record (residue_n, status)

Idempotent on claim_id (Writer).  Run: python3 claims/migrate_surface.py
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
SNAP_ROOT = os.path.join(REPO, "data", "system")


def short_family(snapshot: str) -> str:
    return snapshot.split("-arm64-")[0].split("-")[0]


def sha_file(path: str) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as fh:
        for b in iter(lambda: fh.read(1 << 20), b""):
            h.update(b)
    return h.hexdigest()


def emit_snapshot(w: L.Writer, snap: str, counts: collections.Counter, per: dict) -> dict:
    fam = short_family(snap)
    sdir = os.path.join(SNAP_ROOT, snap, "surface")
    out = {}
    # ---- census: one record per class
    cen_p = os.path.join(sdir, "SURFACE-census.json")
    if os.path.exists(cen_p):
        cen = json.load(open(cen_p))
        rel = os.path.relpath(cen_p, REPO)
        sha = sha_file(cen_p)
        n = 0
        for cls, rec in cen["classes"].items():
            subject = "system:%s:class/%s" % (fam, cls)
            q = {"family": fam, "snapshot": snap, "class": cls, "group": rec.get("group"),
                 "mode": rec.get("mode"), "mode_code": rec.get("mode_code"),
                 "field": "surface_census"}
            w.add(subject, "has_field", rec, "record", L.anchor(rel, sha, pointer="classes.%s" % cls),
                  "observed", 0.9, q, "active", tier="T2", licence=L.LIC["surface"])
            counts["surface_census"] += 1
            n += 1
        out["census"] = n
    # ---- diff (residue) is part of the proof file; keep a per-class residue claim-count in census
    # ---- raw capture files (T3)
    nf = 0
    for cls in sorted(os.listdir(sdir)):
        raw = os.path.join(sdir, cls, "raw")
        if not os.path.isdir(raw):
            continue
        for fn in sorted(os.listdir(raw)):
            if not fn.endswith(".meta.json"):
                continue
            eid = fn[:-10]
            meta = json.load(open(os.path.join(raw, fn)))
            outp = os.path.join(raw, eid + ".out")
            if not os.path.exists(outp):
                continue
            relout = os.path.relpath(outp, REPO)
            sha = sha_file(outp)
            val = {"path": relout, "bytes": meta.get("bytes"), "lines": meta.get("lines"),
                   "rc": meta.get("rc"), "status": meta.get("status"), "cmd": meta.get("cmd"),
                   "root": meta.get("root"), "truncated": meta.get("truncated", False),
                   "redacted": meta.get("redacted", 0), "elevated": meta.get("elevated", False)}
            subject = "system:%s:surface/%s/%s" % (fam, cls, eid)
            q = {"family": fam, "snapshot": snap, "class": cls, "enumerator": eid,
                 "field": "surface_file"}
            w.add(subject, "has_field", val, "record", L.anchor(relout, sha), "observed", 0.95, q,
                  "active", tier="T3", licence=L.LIC["surface"])
            counts["surface_file"] += 1
            nf += 1
    out["files"] = nf
    # ---- negatives (value absent)
    neg_p = os.path.join(sdir, "SURFACE-negatives.json")
    if os.path.exists(neg_p):
        neg = json.load(open(neg_p))
        rel = os.path.relpath(neg_p, REPO)
        sha = sha_file(neg_p)
        nn = 0
        for i, c in enumerate(neg.get("absent") or []):
            if c.get("kind") == "placeholder":
                continue          # not a negative claim: a catalogue command we could not instantiate
            nid = c.get("id") or ("X%d" % i)
            subject = "system:%s:absent/%s/%s" % (fam, c.get("class"), nid)
            q = {"family": fam, "snapshot": snap, "class": c.get("class"), "check": c.get("check"),
                 "command": c.get("command"), "kind": c.get("kind"), "observed": "absent",
                 "field": "surface_negative", "index": i}
            if c.get("detail"):
                q["detail"] = str(c["detail"])[:400]
            w.add(subject, "has_field", None, "absent", L.anchor(rel, sha, pointer="absent[%d]" % i),
                  "observed", 0.9, q, "active", tier="T2", licence=L.LIC["surface"])
            counts["surface_negative"] += 1
            nn += 1
        out["negatives"] = nn
    return out


def run() -> dict:
    w = L.Writer("surface", RELEASE, tier="T2", licence=L.LIC["surface"],
                 inputs={"stores": ["data/system/*/surface"], "protocol": "33 (system-surface-exhaustiveness)",
                         "probe": "harvest/vm/surface_probe.py"})
    counts = collections.Counter()
    per = {}
    snaps = sorted(d for d in os.listdir(SNAP_ROOT)
                   if os.path.isdir(os.path.join(SNAP_ROOT, d, "surface")))
    for snap in snaps:
        per[snap] = emit_snapshot(w, snap, counts, per)
    w.inputs.update({"snapshots": snaps, "per_snapshot": per, "claims_by_field": dict(counts)})
    info = w.finalize()
    info.update({"per_snapshot": per, "by_field": dict(counts)})
    return info


def main():
    print(json.dumps(run(), indent=1))


if __name__ == "__main__":
    main()
