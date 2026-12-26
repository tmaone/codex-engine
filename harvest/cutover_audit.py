#!/usr/bin/env python3
"""harvest/cutover_audit.py — 2-R60 cutover audit inventory (snapshots → source → verify).

Walks every snapshot root (data/programs, data/development, data/system, data/packages,
data/container-extension when present) and reports per snapshot: canonical family id, the
snapshot directory, `_snapshot.json` source (vm | host | container), capture date, and the
VM verify verdict (data/vm/verify-<canonical>.json: ok + checks passed/total).

Also records the canonical-store state (data/docs, data/cards, data/system, data/graph) and
the selected snapshot per family (harvest/snapselect.py).

usage: python3 harvest/cutover_audit.py [--write]
Writes: docs/2-research/data/program-surface/CUTOVER-2R60.json
"""
from __future__ import annotations

import argparse
import glob
import json
import os
import sqlite3
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(HERE)
if HERE not in sys.path:
    sys.path.insert(0, HERE)
import snapselect  # noqa: E402

ROOTS = ["programs", "development", "system", "packages", "container-extension"]
OUT = os.path.join(REPO, "docs", "2-research", "data", "program-surface", "CUTOVER-2R60.json")


def verify_of(canonical):
    """data/vm/verify-<canonical>.json verdict (None when the family has no VM verify)."""
    p = os.path.join(REPO, "data", "vm", "verify-%s.json" % canonical)
    if not os.path.isfile(p):
        return None
    d = json.load(open(p))
    checks = d.get("checks") or []
    return {"ok": bool(d.get("ok")), "checks": len(checks),
            "checks_ok": sum(1 for c in checks if c.get("ok")),
            "blocking": d.get("blocking") or []}


def inventory():
    rows = []
    for root in ROOTS:
        for c in snapselect.candidates(roots=[os.path.join(REPO, "data", root)]):
            m = snapselect.meta(c["dir"])
            rows.append({
                "root": "data/" + root, "dir": c["snapshot"], "canonical": c["canonical"],
                "source": c["source"], "date": c["date"],
                "family_field": m.get("family"), "capture_date": m.get("capture_date"),
                "pin_sha256": ((m.get("pin") or {}).get("sha256") or None),
                "verify": verify_of(c["canonical"]) if c["source"] == "vm" else None,
            })
    return rows


def store_state():
    out = {}
    docs = {}
    for fam in sorted(os.listdir(os.path.join(REPO, "data", "docs"))):
        mf = os.path.join(REPO, "data", "docs", fam, "_manifest.json")
        if os.path.isfile(mf):
            j = json.load(open(mf))
            docs[fam] = {"records": j.get("records"), "errors": j.get("errors"), "round": j.get("round")}
    out["docs"] = {"per_family": docs, "total": sum(v["records"] or 0 for v in docs.values())}
    cm = os.path.join(REPO, "data", "cards", "_manifest.json")
    if os.path.isfile(cm):
        j = json.load(open(cm))
        out["cards"] = {"total": j["cards"], "per_family": j["per_family"],
                        "valid": j["validation"]["valid"], "invalid": j["validation"]["invalid"],
                        "snapshots": j["snapshots"], "built_at": j["built_at"]}
    sys_st = {}
    for d in sorted(os.listdir(os.path.join(REPO, "data", "system"))):
        sj = os.path.join(REPO, "data", "system", d, "_snapshot.json")
        if os.path.isfile(sj):
            j = json.load(open(sj))
            sys_st[d] = {"source": j.get("source") or ("host" if d.startswith("macos") else "container"),
                         "services": (j.get("services") or {}).get("total"),
                         "family": j.get("family")}
    out["system"] = sys_st
    for name, db in (("graph_full", "cards-full.db"), ("graph_sample", "graph.db"), ("graph_dev", "dev.db")):
        p = os.path.join(REPO, "data", "graph", db)
        if os.path.isfile(p):
            con = sqlite3.connect(p)
            try:
                n = con.execute("select count(*) from nodes").fetchone()[0]
                e = con.execute("select count(*) from edges").fetchone()[0]
            finally:
                con.close()
            out[name] = {"db": "data/graph/" + db, "nodes": n, "edges": e,
                         "bytes": os.path.getsize(p)}
    return out


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--write", action="store_true")
    a = ap.parse_args()
    rows = inventory()
    sel = snapselect.select(roots=[snapselect.PROGRAMS, snapselect.EXT])
    res = {
        "round": "2-R60", "protocol": "32 §7 (cutover audit)",
        "generated_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "snapshots": rows,
        "selected": [{"canonical": c["canonical"], "snapshot": c["snapshot"], "source": c["source"],
                      "date": c["date"]} for c in sel],
        "stores": store_state(),
    }
    if a.write:
        os.makedirs(os.path.dirname(OUT), exist_ok=True)
        with open(OUT, "w") as f:
            json.dump(res, f, indent=1, ensure_ascii=True)
            f.write("\n")
    # table
    print("| root | snapshot | source | date | verify |")
    print("|---|---|---|---|---|")
    for r in rows:
        v = r["verify"]
        vs = "n/a" if not v else ("%s %d/%d" % ("OK" if v["ok"] else "FAIL", v["checks_ok"], v["checks"]))
        print("| %s | %s | %s | %s | %s |" % (r["root"], r["dir"], r["source"], r["date"], vs))
    print(json.dumps({"selected": res["selected"], "stores": res["stores"]}, indent=1)[:2500])


if __name__ == "__main__":
    main()
