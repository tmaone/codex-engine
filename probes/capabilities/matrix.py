#!/usr/bin/env python3
"""2-R51 — capability matrix probe, step 1: the name presence matrix.

names x 8 families x {baseline, dev} from data/cards and data/cards-development.

Usage: python3 probes/capabilities/matrix.py
Writes: docs/2-research/data/program-surface/CAP-matrix.json
"""
from __future__ import annotations

import json
import os
import time
from collections import Counter

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(os.path.dirname(HERE))
DATA = os.path.join(REPO, "docs", "2-research", "data", "program-surface")
CARDS = os.path.join(REPO, "data", "cards")
CARDS_DEV = os.path.join(REPO, "data", "cards-development")
FAMILIES = ["macos", "ubuntu", "debian", "fedora", "arch", "opensuse", "gentoo", "nixos"]


def names(p):
    return {d for d in os.listdir(p) if os.path.isdir(os.path.join(p, d)) and not d.startswith("_")}


def load(root, suffix=None):
    """One snapshot per family from a cards store (2-R60: latest date wins, `suffix` = optional
    legacy date filter kept for callers that still pass one)."""
    out = {}
    hits = {}
    for d in sorted(os.listdir(root)):
        if d.startswith("_") or "-arm64-" not in d:
            continue
        if suffix and not d.endswith(suffix):
            continue
        fam = d.split("-arm64")[0].split("-")[0]
        if fam not in FAMILIES:
            continue
        date = d.split("-arm64-")[-1]
        if fam not in hits or date >= hits[fam][0]:
            hits[fam] = (date, d)
    for fam, (_, d) in hits.items():
        out[fam] = names(os.path.join(root, d))
    return out


def frame_label(root):
    """Human-readable description of the snapshots actually loaded (one per family)."""
    snaps = [d for d in sorted(os.listdir(root)) if "-arm64-" in d and not d.startswith("_")]
    return "%s (one snapshot per family: %s)" % (os.path.relpath(root, REPO), ", ".join(snaps))


def main():
    t0 = time.perf_counter()
    base = load(CARDS)
    dev = load(CARDS_DEV)
    union = set()
    for f in FAMILIES:
        union |= base.get(f, set()) | dev.get(f, set())
    rows = {}
    for n in sorted(union):
        rows[n] = {f: {"baseline": n in base.get(f, set()), "dev": n in dev.get(f, set())} for f in FAMILIES}
    # membership histogram: in how many families (either frame)
    any_fam = {n: sum(1 for f in FAMILIES if rows[n][f]["baseline"] or rows[n][f]["dev"]) for n in rows}
    base_hist = Counter(sum(1 for f in FAMILIES if n in base.get(f, set())) for n in union)
    dev_hist = Counter(sum(1 for f in FAMILIES if n in dev.get(f, set())) for n in union)
    comb_hist = Counter(any_fam.values())
    per_family = {f: {"baseline": len(base.get(f, set())), "dev": len(dev.get(f, set())),
                      "union": len(base.get(f, set()) | dev.get(f, set())),
                      "dev_only": len(dev.get(f, set()) - base.get(f, set())),
                      "baseline_only": len(base.get(f, set()) - dev.get(f, set()))}
                  for f in FAMILIES}
    out = {
        "round": "2-R60", "protocol": "31 §6 (v0.1)",
        "generated_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "families": FAMILIES,
        "frames": {"baseline": frame_label(CARDS), "dev": frame_label(CARDS_DEV)},
        "union": len(union),
        "per_family": per_family,
        "membership_histogram": {
            "baseline": {str(k): v for k, v in sorted(base_hist.items())},
            "dev": {str(k): v for k, v in sorted(dev_hist.items())},
            "combined": {str(k): v for k, v in sorted(comb_hist.items())},
        },
        "names_in_all_8": sum(1 for n in rows if any_fam[n] == 8),
        "names_in_1": sum(1 for n in rows if any_fam[n] == 1),
        "names": rows,
        "seconds": round(time.perf_counter() - t0, 1),
    }
    with open(os.path.join(DATA, "CAP-matrix.json"), "w") as f:
        json.dump(out, f, indent=0)
    print(json.dumps({"union": len(union), "per_family": per_family,
                      "hist_combined": out["membership_histogram"]["combined"],
                      "hist_baseline": out["membership_histogram"]["baseline"],
                      "all8": out["names_in_all_8"], "seconds": out["seconds"]}, indent=1))


if __name__ == "__main__":
    main()
