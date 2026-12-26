#!/usr/bin/env python3
"""harvest/vm/surface_report_data.py — compact, committed summary of the surface probe pilots.

The full proof lives in data/system/<snapshot>/surface/ (git-ignored store, protocol 33 §7):
SURFACE-{census,diff,negatives,run}.json per family.  This script folds every family that has a
surface/ dir into one reviewable JSON in the research data dir:

  docs/2-research/data/program-surface/SURFACE-2R65a.json

Usage: python3 harvest/vm/surface_report_data.py [--out path] [--tag 2R65a]
"""
from __future__ import annotations

import argparse
import collections
import json
import os
import time

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
SNAP_ROOT = os.path.join(REPO, "data", "system")
OUT = os.path.join(REPO, "docs", "2-research", "data", "program-surface", "SURFACE-2R65a.json")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", default=OUT)
    ap.add_argument("--tag", default="2R65a")
    a = ap.parse_args()
    fams = {}
    for snap in sorted(d for d in os.listdir(SNAP_ROOT) if os.path.isdir(os.path.join(SNAP_ROOT, d, "surface"))):
        sdir = os.path.join(SNAP_ROOT, snap, "surface")
        cen = json.load(open(os.path.join(sdir, "SURFACE-census.json")))
        dif = json.load(open(os.path.join(sdir, "SURFACE-diff.json")))
        neg = json.load(open(os.path.join(sdir, "SURFACE-negatives.json")))
        run = json.load(open(os.path.join(sdir, "SURFACE-run.json")))
        classes = {}
        for cls, c in cen["classes"].items():
            d = dif["classes"].get(cls, {})
            classes[cls] = {
                "group": c["group"], "mode": c["mode"], "mode_code": c["mode_code"],
                "pre_capture": c["pre_capture"], "status": c["status"],
                "universe": {"count": c["universe"]["count"], "measure": c["universe"]["measure"],
                             "enumerator": c["universe"]["enumerator"], "evidence": c["universe"]["evidence"]},
                "captured": {"enumerators": c["captured"]["enumerators_total"],
                             "ok": c["captured"]["enumerators_ok"],
                             "rows": c["captured"]["captured_rows"],
                             "bytes": c["captured"]["captured_bytes"]},
                "residue_n": c["residue_n"], "negatives_n": c["negatives_n"],
                "residue_by_reason": d.get("residue_reasons", {}),
                "paired": ({k: d["paired"].get(k) for k in ("label", "a", "b", "a_count", "b_count",
                                                             "in_a_not_b_count", "in_b_not_a_count")}
                           if d.get("paired") and not d["paired"].get("skipped") else None),
            }
        rec = {"family": cen["family"], "snapshot": snap, "group": cen["group"],
               "generated_at": cen["generated_at"], "totals": cen["totals"],
               "pre_capture_states": dif["pre_capture_states"],
               "residue_by_reason": dif["residue_by_reason"],
               "residue_gap_total": dif["residue_gap_total"],
               "residue_gap_by_reason": dif["residue_gap_by_reason"],
               "residue_checked_absent_total": dif.get("residue_checked_absent_total"),
               "negatives": neg["counts"],
               "verify_sample": {k: v for k, v in (run.get("verify_sample") or {}).items() if k != "files"},
               "classes": classes}
        if os.path.exists(os.path.join(sdir, "ROOT-GATED.json")):
            rg = json.load(open(os.path.join(sdir, "ROOT-GATED.json")))
            rec["root_gated"] = {"count": rg["count"],
                                 "entries": [{"class": e["class"], "enumerator": e["enumerator"],
                                              "command": e["command"], "binary": e["binary"],
                                              "tool_present": e["tool_present"]} for e in rg["entries"]]}
        fams[snap] = rec
    doc = {"schema": "surface-summary-v1", "round": a.tag, "protocol": "33 (system-surface-exhaustiveness)",
           "probe": "harvest/vm/surface_probe.py", "claims": "claims/migrate_surface.py (source surface)",
           "generated": time.strftime("%Y-%m-%d"), "families": fams,
           "note": "full raw capture and per-class census/diff/negatives live in data/system/<snapshot>/surface/ (git-ignored store)"}
    os.makedirs(os.path.dirname(a.out), exist_ok=True)
    with open(a.out, "w", encoding="utf-8") as fh:
        json.dump(doc, fh, indent=1, ensure_ascii=False)
        fh.write("\n")
    print("wrote", a.out, os.path.getsize(a.out), "bytes;", list(fams))


if __name__ == "__main__":
    main()
