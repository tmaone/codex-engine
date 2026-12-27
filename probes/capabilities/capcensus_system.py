#!/usr/bin/env python3
"""probes/capabilities/capcensus_system.py — the SYSTEM landscape capability census (2-R75,
protocol 34 §4).

Builds three things, all from captured evidence (docs records, the SYSTEM enumerator catalogue,
the ledger knob stores):

  A. the service action matrix   10 actions x {systemd, launchd, openrc}  (30 cells)
  B. the knob operation matrix   get / set / persist / enumerate x {sysctl, defaults, proc-sys,
                                 modprobe-param, kconfig, nix-option, sysctl.d}  (28 cells)
  C. the domain candidates       from SYSTEM-correspondence (51 pairs): identity, storage,
                                 network, firewall, scheduling, logging, time, boot — the
                                 capability candidates each class names, their family
                                 counterparts, the enumerators that evidence them, and whether
                                 the candidate is designed (a census class) or partial/unknown.

Confirmation: each cell's token is searched (word boundary) in the text of its family's captured
docs records; a token not found is residue (`unconfirmed`). `absent` cells are negatives with a
reason (curated). Knob families with a ledger knob store (kconfig, nix) are confirmed by the store
and by their docs.

Output: docs/2-research/data/program-surface/CAPCENSUS-system.json (schema capcensus-system/1)
Usage:  python3 probes/capabilities/capcensus_system.py
"""
from __future__ import annotations

import argparse
import collections
import json
import os
import re
import sqlite3
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import capcensus_src as S  # noqa: E402

REPO = os.path.dirname(os.path.dirname(os.path.abspath(HERE)))
DOCS = os.path.join(REPO, "data", "docs")
DATA = os.path.join(REPO, "docs", "2-research", "data", "program-surface")
OUT = os.path.join(DATA, "CAPCENSUS-system.json")
DB = os.path.join(REPO, "data", "claims", "claims.db")
GROUPS = ["systemd", "launchd", "openrc"]
TOOLKEY = {"systemd": "systemd", "launchd": "macos", "openrc": "openrc"}


def doc_text(path):
    d = json.load(open(os.path.join(DOCS, path)))
    parts = [d.get("summary") or "", d.get("synopsis") or "", d.get("description") or ""]
    parts += [str(o.get("description") or "") for o in (d.get("options") or [])]
    for o in (d.get("options") or []):
        for fm in (o.get("forms") or []):
            parts.append(str(fm.get("form") or ""))
    parts += [str(x) for x in (d.get("files") or [])]
    parts += [str(x) for x in (d.get("environment") or [])]
    return " ".join(parts)


def vocab(paths):
    return "\n".join(doc_text(p) for p in paths)


def confirm(token, text):
    if not token:
        return False
    return bool(re.search(r"(?<![A-Za-z0-9_])" + re.escape(token) + r"(?![A-Za-z0-9_])", text))


def build():
    t0 = time.time()
    db = sqlite3.connect(DB)
    c = db.cursor()
    knob_store_n = {}
    for pref in ("knob:kconfig:", "knob:nix:", "knob:sysctl:"):
        knob_store_n[pref] = c.execute("select count(*) from subjects where cls='knob' and subject like ?", (pref + "%",)).fetchone()[0]
    db.close()

    # ------------------------------------------------------------------ A. service actions
    svc_vocab = {g: vocab(S.SERVICE_GROUPS[g]["docs"]) for g in GROUPS}
    svc_cells = []
    for (action, group, tool, form, token, kind, status, note) in S.SERVICE_CELLS:
        if status == "absent" or not token:
            st, cf = "absent", None
        else:
            cf = confirm(token, svc_vocab[group])
            st = status if cf else "unconfirmed"
        svc_cells.append({
            "action": action, "group": group, "families": S.SERVICE_GROUPS[group]["families"],
            "tool": tool, "form": form, "token": token, "kind": kind, "status": st,
            "confirm": ("token-in-docs" if cf else ("reason: " + (note or "") if st == "absent" else None)),
            "note": note,
            "evidence": [p for p in S.SERVICE_GROUPS[group]["docs"] if os.path.exists(os.path.join(DOCS, p))],
        })
    svc_actions = [{"action": a, "capability": cap, "definition": d} for a, cap, d in S.SERVICE_ACTIONS]

    # ------------------------------------------------------------------ B. knob ops
    knob_vocab = {f: vocab(v["docs"]) for f, v in S.KNOB_FAMILIES.items() if v["docs"]}
    knob_cells = []
    for (op, fam, tool, form, token, kind, status, note) in S.KNOB_CELLS:
        fdef = S.KNOB_FAMILIES[fam]
        if status == "absent" or not token:
            st, cf = "absent", None
        else:
            if fdef.get("knob_store"):
                cf = confirm(token, knob_vocab.get(fam, "")) or bool(knob_store_n.get(fdef["knob_store"]))
            else:
                cf = confirm(token, knob_vocab.get(fam, ""))
            st = status if cf else "unconfirmed"
        lvl = "L0" if st == "absent" else ("L2" if fdef.get("l2") else "L1")
        knob_cells.append({
            "op": op, "family": fam, "families": fdef["families"], "tool": tool, "form": form,
            "token": token, "kind": kind, "status": st, "level": lvl,
            "confirm": ("token-in-docs" if cf else ("knob-store" if st != "unconfirmed" and fdef.get("knob_store") else ("reason: " + (note or "") if st == "absent" else None))),
            "note": note, "surface": fdef.get("surface"),
            "evidence": [p for p in fdef["docs"] if os.path.exists(os.path.join(DOCS, p))],
        })
    knob_ops = [{"op": o, "capability": cap, "definition": d} for o, cap, d in S.KNOB_OPS]

    # ------------------------------------------------------------------ C. domains (correspondence)
    cat = json.load(open(os.path.join(DATA, "SYSTEM-catalogue.json")))
    cor = json.load(open(os.path.join(DATA, "SYSTEM-correspondence.json")))
    enumer = json.load(open(os.path.join(DATA, "SYSTEM-enumerators.json")))
    cls_group = {cl["id"]: cl["group"] for cl in cat["classes"]}
    enr_by_class = collections.defaultdict(list)
    for e in enumer["enumerators"]:
        for k in e.get("classes") or [e.get("primary_class")]:
            enr_by_class[k].append(e)
    designed_ids = set(cl["id"] for cl in S.CLASSES) | set(cap for _, cap, _ in S.SERVICE_ACTIONS) | \
        set(cap for _, cap, _ in S.KNOB_OPS)
    cap89 = json.load(open(os.path.join(DATA, "CAP-classes.json")))["curated"]["capabilities"]
    designed_ids |= set(x["capability_id"] for x in cap89)
    try:
        capop = json.load(open(os.path.join(DATA, "CAPOP-managers.json")))
        designed_ids |= set(o["capability"] for o in capop.get("ops", []))
    except Exception:
        pass
    fam_group = {"ubuntu": "systemd", "debian": "systemd", "fedora": "systemd", "opensuse": "systemd",
                 "arch": "systemd", "nixos": "systemd", "gentoo": "openrc", "alpine": "openrc", "macos": "macos"}
    corr_by_class = {p["class"]: p for p in cor["pairs"]}
    cap_re = re.compile(r"capability:[a-z0-9][a-z0-9._-]*")

    def norm(cid):
        base = cid.split(":", 1)[1].replace(".", "-").replace("_", "-").lower()
        return "capability:" + base

    domains_out = []
    all_candidates = {}
    for dom, classes in S.DOMAINS.items():
        entries = []
        for cl in classes:
            p = corr_by_class.get(cl)
            if not p:
                continue
            found = []
            for m in cap_re.finditer(p["capability"]):
                cid = norm(m.group(0))
                if cid in ("capability:none", "capability:na", "capability:no"):
                    continue
                if cid not in found:
                    found.append(cid)
            # existing ids referenced with the word 'existing' are kept as candidates too
            enr = enr_by_class.get(cl, [])
            fams_ev = sorted(set(f for e in enr for f in e.get("families", [])))
            lvl = {}
            for g in GROUPS:
                gf = S.SERVICE_GROUPS[g]["families"]
                lvl[g] = "L1" if any(f in fams_ev for f in gf) else "unknown"
            cands = []
            for cid in found:
                alias = S.ALIASES.get(cid)
                if cid in designed_ids:
                    dst = "designed"
                elif alias and alias in designed_ids:
                    dst = "designed"
                elif p["status"] == "unknown":
                    dst = "unknown"
                else:
                    dst = "partial"
                rec = {"capability": cid, "design": dst}
                if alias and alias in designed_ids and alias != cid:
                    rec["alias_of"] = alias
                cands.append(rec)
                all_candidates.setdefault(cid, {"capability": cid, "classes": [], "design": dst,
                                                "status": p["status"], "alias_of": rec.get("alias_of")})
                all_candidates[cid]["classes"].append(cl)
                if dst == "designed":
                    all_candidates[cid]["design"] = "designed"
            entries.append({
                "class": cl, "group": cls_group.get(cl), "axis": p["axis"], "status": p["status"],
                "delta": p.get("delta"), "candidates": cands,
                "enumerators": len(enr), "enumerator_ids": [e["id"] for e in enr][:8],
                "families_evidenced": fams_ev, "level_by_group": lvl,
                "tools": {g: S.DOMAIN_TOOLS.get(dom, {}).get(TOOLKEY[g], []) for g in GROUPS},
                "evidence": p.get("evidence"),
            })
        domains_out.append({
            "domain": dom, "classes": entries,
            "candidates": sum(len(x["candidates"]) for x in entries),
            "designed": sum(1 for x in entries for y in x["candidates"] if y["design"] == "designed"),
            "partial": sum(1 for x in entries for y in x["candidates"] if y["design"] == "partial"),
            "unknown": sum(1 for x in entries for y in x["candidates"] if y["design"] == "unknown"),
        })

    def tally(cells, key):
        out = collections.Counter()
        for c_ in cells:
            out[c_["status"]] += 1
        return dict(out)

    svc_t, knob_t = tally(svc_cells, "action"), tally(knob_cells, "op")
    svc_by_group = {g: tally([c for c in svc_cells if c["group"] == g], "action") for g in GROUPS}
    knob_by_fam = {f: tally([c for c in knob_cells if c["family"] == f], "op") for f in S.KNOB_FAMILIES}
    census = {
        "service_actions": {"actions": len(S.SERVICE_ACTIONS), "groups": len(S.SERVICE_GROUPS), "cells": len(svc_cells),
                            "by_status": svc_t, "by_group": svc_by_group,
                            "cells_pct_present_or_partial": round(100.0 * (svc_t.get("present", 0) + svc_t.get("partial", 0)) / len(svc_cells), 1)},
        "knob_ops": {"ops": len(S.KNOB_OPS), "families": len(S.KNOB_FAMILIES), "cells": len(knob_cells),
                     "by_status": knob_t, "by_family": knob_by_fam,
                     "cells_pct_present_or_partial": round(100.0 * (knob_t.get("present", 0) + knob_t.get("partial", 0)) / len(knob_cells), 1),
                     "knob_store_subjects": knob_store_n},
        "domains": {"domains": len(domains_out), "correspondence_classes": sum(len(d["classes"]) for d in domains_out),
                    "candidates": len(all_candidates),
                    "designed": sum(1 for v in all_candidates.values() if v["design"] == "designed"),
                    "partial": sum(1 for v in all_candidates.values() if v["design"] == "partial"),
                    "unknown": sum(1 for v in all_candidates.values() if v["design"] == "unknown"),
                    "by_domain": [{"domain": d["domain"], "classes": len(d["classes"]), "candidates": d["candidates"],
                                   "designed": d["designed"], "partial": d["partial"], "unknown": d["unknown"]} for d in domains_out]},
        "levels": {"service_L1": sum(1 for c in svc_cells if c["status"] in ("present", "partial")),
                   "service_L0": svc_t.get("absent", 0),
                   "knob_L2": sum(1 for c in knob_cells if c["level"] == "L2"),
                   "knob_L1": sum(1 for c in knob_cells if c["level"] == "L1"),
                   "knob_L0": sum(1 for c in knob_cells if c["level"] == "L0"),
                   "L3": 0, "note": "L3 not evaluated: no surface-state record says a specific knob was configured for these cells"},
        "residue": {"service_unconfirmed": svc_t.get("unconfirmed", 0), "knob_unconfirmed": knob_t.get("unconfirmed", 0),
                    "candidate_unknown_classes": [d["domain"] + ":" + e["class"] for d in domains_out for e in d["classes"] if e["status"] == "unknown"],
                    "notes": ["alpine docs store is partial (no rc-service / rc-update pages) — the openrc group's tokens are confirmed against the gentoo pages + the gentoo/alpine enumerators E-022..E-029",
                              "launchd reload / mask are absent by design of launchd (no such verb) — recorded as negatives",
                              "kconfig set is absent: compile-time surface, no runtime setter"]},
    }
    doc = {
        "schema": "capcensus-system/1", "round": "2-R75", "protocol": "34 (v0.1 §4)",
        "generated_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "sources": {"catalogue": "SYSTEM-catalogue.json", "enumerators": "SYSTEM-enumerators.json",
                    "correspondence": "SYSTEM-correspondence.json", "docs": "data/docs/<family>/<sec>/<name>.json",
                    "knob_stores": "data/claims/claims.db subjects cls=knob", "candidate_source": "probes/capabilities/capcensus_src.py (T5)"},
        "service_actions": svc_actions, "service_groups": {g: {"families": v["families"], "docs": v["docs"]} for g, v in S.SERVICE_GROUPS.items()},
        "service_cells": svc_cells,
        "knob_ops": knob_ops, "knob_families": {f: {"families": v["families"], "docs": v["docs"], "l2": v["l2"], "surface": v.get("surface")} for f, v in S.KNOB_FAMILIES.items()},
        "knob_cells": knob_cells,
        "domains": domains_out, "candidates": sorted(all_candidates.values(), key=lambda x: x["capability"]),
        "census": census, "seconds": round(time.time() - t0, 1),
    }
    return doc


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--json", action="store_true")
    a = ap.parse_args()
    doc = build()
    with open(OUT, "w", encoding="utf-8") as fh:
        json.dump(doc, fh, indent=1, ensure_ascii=False)
    print(json.dumps({"out": os.path.relpath(OUT, REPO), "service": doc["census"]["service_actions"]["by_status"],
                      "service_by_group": doc["census"]["service_actions"]["by_group"],
                      "knob": doc["census"]["knob_ops"]["by_status"], "knob_by_family": doc["census"]["knob_ops"]["by_family"],
                      "domains": {k: v for k, v in doc["census"]["domains"].items() if k != "by_domain"},
                      "seconds": doc["seconds"]}, indent=1))
    if a.json:
        print(json.dumps(doc["census"], indent=1))


if __name__ == "__main__":
    main()
