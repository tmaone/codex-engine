#!/usr/bin/env python3
"""Load LINGUAL-cases.json and check every authored case against the card corpus:
the program card exists on the named host (or on the other host when the host is
'both'), and each expected option form is one of the card's option forms.

Usage: python3 probes/lingual/cases.py [--check]
"""
import argparse
import json
import os

SNAP = {"macos-27.3": "macos-27.3-arm64-2026-12-23", "ubuntu-26.04": "ubuntu-26.04-arm64-2026-12-23"}


def _resolve_snaps():
    """2-R60: the snapshot dirs of the live data/cards store (VM-first / latest date)."""
    import sys
    repo = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
    if os.path.join(repo, "harvest") not in sys.path:
        sys.path.insert(0, os.path.join(repo, "harvest"))
    import snapselect
    return snapselect.resolve_store_snaps(os.path.join(repo, "data", "cards"), SNAP)


SNAP = _resolve_snaps()
CASE_FILE = "docs/2-research/data/program-surface/LINGUAL-cases.json"


def hosts_of(c):
    h = c["host"]
    return list(SNAP) if h == "both" else [h]


def card(snap, prog):
    p = os.path.join("data/cards", SNAP[snap], prog, "card.json")
    if not os.path.exists(p):
        return None
    return json.load(open(p))


def forms_of(c):
    return {f["form"] for o in (c.get("options", {}).get("value") or []) for f in o.get("forms", [])}


def check():
    d = json.load(open(CASE_FILE))
    bad = []
    for c in d["cases"]:
        exp = c["expected"]
        prog = exp.get("program")
        if not prog:
            continue
        ok_any = False
        for h in hosts_of(c):
            cc = card(h, prog)
            if cc is None:
                continue
            fs = forms_of(cc)
            have = [f for f in exp.get("option_forms", []) if f in fs]
            missing = [f for f in exp.get("option_forms", []) if f not in fs]
            if missing:
                bad.append({"id": c["id"], "host": h, "program": prog, "missing_forms": missing})
            else:
                ok_any = True
        if not ok_any:
            bad.append({"id": c["id"], "program": prog, "issue": "no card on the named host"})
    print(json.dumps({"cases": len(d["cases"]), "bad": bad}, indent=1))
    return bad


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("--check", action="store_true")
    a = ap.parse_args()
    if a.check:
        check()
    else:
        d = json.load(open(CASE_FILE))
        print(len(d["cases"]), d["counts"])
