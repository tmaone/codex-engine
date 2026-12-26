#!/usr/bin/env python3
"""2-R51 — coverage and gap installability (the probe; installs nothing).

For every curated capability and every family:
  as_shipped     the canonical name is present in the family's baseline or dev card frame
  by_equivalent  the canonical name is absent but another member of the capability is present
  gap            no member present
and for every gap, the light installability probe:
  gap_installable    a candidate package name exists in that family's package universe
  gap_no_equivalent  nothing matched (also the residue for a capability another OS has no
                     counterpart of)
  gap_unmeasured     the family's universe names were not captured (gentoo, 2-R50 §9)

Candidates = the member names + the capability's fill_hints (plus Debian Contents lookup for
ubuntu/debian: usr/bin/<cmd> -> package). Nothing is installed.

Usage: python3 probes/capabilities/gaps.py
Writes: docs/2-research/data/program-surface/CAP-gaps.json
"""
from __future__ import annotations

import json
import os
import sys
import time
from collections import defaultdict

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(os.path.dirname(HERE))
sys.path.insert(0, HERE)
import universe as U  # noqa: E402

DATA = os.path.join(REPO, "docs", "2-research", "data", "program-surface")
FAMILIES = ["macos", "ubuntu", "debian", "fedora", "arch", "opensuse", "gentoo", "nixos"]
DEB_FAMS = ("ubuntu", "debian")


def main():
    t0 = time.perf_counter()
    m = json.load(open(os.path.join(DATA, "CAP-matrix.json")))
    rows = m["names"]
    cl = json.load(open(os.path.join(DATA, "CAP-classes.json")))
    caps = cl["curated"]["capabilities"]

    univ = {f: U.load_universe(f) for f in U.SNAPS}
    # Debian Contents for every name/hint we might need (streamed once)
    wanted = set()
    for c in caps:
        for mem in c["members"]:
            wanted.add(mem["name"])
        for lst in c["fill_hints"].values():
            wanted.update(lst)
    contents = U.Contents(wanted)

    def present(name, fam, frame):
        r = rows.get(name)
        return bool(r and r[fam][frame])

    table = {}          # capid -> {family: {...}}
    gap_list = defaultdict(list)
    cov = {f: defaultdict(int) for f in FAMILIES}

    for c in caps:
        cid = c["capability_id"]
        canon = c["canonical"]
        table[cid] = {}
        for fam in FAMILIES:
            mems_present = [x["name"] for x in c["members"]
                            if present(x["name"], fam, "baseline") or present(x["name"], fam, "dev")]
            frame = None
            member_used = None
            if canon == "*":
                state = "as_shipped" if mems_present else "gap"
                member_used = mems_present[0] if mems_present else None
                if mems_present:
                    frame = ("baseline" if any(present(x, fam, "baseline") for x in mems_present)
                             else "dev")
            elif present(canon, fam, "baseline"):
                state, frame, member_used = "as_shipped", "baseline", canon
            elif present(canon, fam, "dev"):
                state, frame, member_used = "as_shipped", "dev", canon
            elif mems_present:
                state, member_used = "by_equivalent", mems_present[0]
                frame = "baseline" if any(present(x, fam, "baseline") for x in mems_present) else "dev"
            else:
                state = "gap"

            row = {"status": state}
            if state == "as_shipped":
                row["member"] = member_used
                row["frame"] = frame
                row["equivalence"] = next(x["equivalence"] for x in c["members"]
                                          if x["name"] == member_used)
                cov[fam]["as_shipped"] += 1
                if frame == "dev":
                    cov[fam]["as_shipped_dev_only"] += 1
                if row["equivalence"] == "partial":
                    cov[fam]["as_shipped_partial"] += 1
            elif state == "by_equivalent":
                row["member"] = member_used
                row["frame"] = frame
                row["equivalence"] = next(x["equivalence"] for x in c["members"]
                                          if x["name"] == member_used)
                row["asked_for"] = canon
                cov[fam]["by_equivalent"] += 1
                if row["equivalence"] == "partial":
                    cov[fam]["by_equivalent_partial"] += 1
            else:
                cov[fam]["gap"] += 1
                # ---- installability
                hints = list(c["fill_hints"].get(fam, [])) + list(c["fill_hints"].get("*", []))
                cands = []
                for h in hints + [x["name"] for x in c["members"]]:
                    if h not in cands:
                        cands.append(h)
                if fam == "gentoo":
                    row.update({"install": "gap_unmeasured", "candidates_tried": cands,
                                "why": "gentoo universe is a count only (33,683 ebuilds, tree not archived)"})
                    cov[fam]["gap_unmeasured"] += 1
                    gap_list[fam].append({"capability_id": cid, "name": c["name"],
                                          "equivalence": c["equivalence"], **row})
                    table[cid][fam] = row
                    continue
                u = univ[fam]
                matched = None
                matched_via = None
                for cand in cands:
                    if cand in u:
                        matched, matched_via = u[cand], "universe name=" + cand
                        break
                if matched is None and fam in DEB_FAMS:
                    for x in c["members"]:
                        pk = contents.packages_for(x["name"])
                        pk = [p for p in pk if p in u]
                        if pk:
                            matched, matched_via = pk[0], "Contents usr/bin/" + x["name"]
                            break
                if matched:
                    row.update({"install": "gap_installable", "package": matched,
                                "via": matched_via, "candidates_tried": cands})
                    cov[fam]["gap_installable"] += 1
                else:
                    row.update({"install": "gap_no_equivalent", "candidates_tried": cands,
                                "why": "no candidate name in the " + fam + " universe; nothing on "
                                       "the family implements the capability"})
                    cov[fam]["gap_no_equivalent"] += 1
                gap_list[fam].append({"capability_id": cid, "name": c["name"],
                                      "equivalence": c["equivalence"], **row})
            table[cid][fam] = row

    # ---------- derived (name-class) coverage per family: the "before normalization" number
    derived_cov = {}
    names = sorted(rows)
    for fam in FAMILIES:
        b = sum(1 for n in names if rows[n][fam]["baseline"])
        d = sum(1 for n in names if rows[n][fam]["dev"])
        uni = sum(1 for n in names if rows[n][fam]["baseline"] or rows[n][fam]["dev"])
        derived_cov[fam] = {"baseline": b, "dev": d, "union": uni,
                            "pct_union": round(100.0 * uni / len(names), 1)}
    n_all8 = sum(1 for n in names if all(rows[n][f]["baseline"] or rows[n][f]["dev"] for f in FAMILIES))
    derived_cov["_all_8_families"] = {"names": n_all8, "pct": round(100.0 * n_all8 / len(names), 1)}

    # per-capability family counts (how many of the 8 families satisfy a capability)
    per_cap = {}
    for c in caps:
        cid = c["capability_id"]
        t = table[cid]
        per_cap[cid] = {
            "name": c["name"], "equivalence": c["equivalence"],
            "as_shipped": sum(1 for f in FAMILIES if t[f]["status"] == "as_shipped"),
            "by_equivalent": sum(1 for f in FAMILIES if t[f]["status"] == "by_equivalent"),
            "gap": sum(1 for f in FAMILIES if t[f]["status"] == "gap"),
            "gap_installable": sum(1 for f in FAMILIES if t[f].get("install") == "gap_installable"),
            "gap_no_equivalent": sum(1 for f in FAMILIES if t[f].get("install") == "gap_no_equivalent"),
            "gap_unmeasured": sum(1 for f in FAMILIES if t[f].get("install") == "gap_unmeasured"),
        }

    totals = defaultdict(int)
    for f in FAMILIES:
        for k, v in cov[f].items():
            totals[k] += v
    totals["capability_family_pairs"] = len(caps) * len(FAMILIES)

    out = {
        "round": "2-R60 (re-run on the VM card store)", "protocol": "31 §3, §6 (v0.1)",
        "generated_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "families": FAMILIES,
        "curated_capabilities": len(caps),
        "coverage_curated": {f: dict(cov[f]) for f in FAMILIES},
        "coverage_curated_total": dict(totals),
        "coverage_derived_name_classes": derived_cov,
        "derived_union_names": len(names),
        "per_capability": per_cap,
        "gaps_by_family": {f: gap_list[f] for f in FAMILIES},
        "status_by_capability": table,
        "install_probe": {
            "method": "name match of the capability's member names + fill_hints against the family "
                      "package universe (data/packages/<snap>/raw/pkgs/repo listings, 2-R50); "
                      "debian/ubuntu additionally via Debian Contents usr/bin/<cmd> (arm64).",
            "universes": {f: len(univ.get(f, {})) for f in FAMILIES},
            "not_installed": True,
        },
        "seconds": round(time.perf_counter() - t0, 1),
    }
    with open(os.path.join(DATA, "CAP-gaps.json"), "w") as f:
        json.dump(out, f, indent=0)
    print(json.dumps({"coverage": out["coverage_curated"],
                      "totals": out["coverage_curated_total"],
                      "derived": derived_cov,
                      "gaps": {f: [(g["capability_id"], g.get("install"), g.get("package"))
                                   for g in gap_list[f]] for f in FAMILIES},
                      "seconds": out["seconds"]}, indent=1))


if __name__ == "__main__":
    main()
