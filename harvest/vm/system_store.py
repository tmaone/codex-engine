#!/usr/bin/env python3
"""harvest/vm/system_store.py — materialise data/system from the VM snapshots (2-R60).

The OS-services landscape (2-R49 Part B) lives in data/system/<snapshot>/ built by the
container-era capture (harvest/os_services_in_container.sh, no systemd running: 19 service
records on Ubuntu).  Every VM snapshot now carries the same layer captured from the booted
guest:

    data/programs/<snap>/os/services/{units,enum,knobs,cron,meta,services.jsonl,_snapshot.json}
    data/programs/<snap>/os/etc/{etc-tree.tsv,etc-dirs.txt,files/}
    data/programs/<snap>/os/system/{state,kernel,devices,network,logging,pam,time,packages,...}

This tool copies them into the canonical data/system store in the 2-R49 layout:

    data/system/<snap>/{units,enum,knobs,cron,meta,services.jsonl,etc,system,_snapshot.json,manifest.json}

with `_snapshot.json` marked `source: vm` (+ canonical id, programs snapshot, pin sha256).
The macOS snapshot (data/system/macos-27.3-arm64-2026-12-25) is the HOST capture and is
never touched.

usage: harvest/vm/system_store.py [--write] [--snapshot <name>]
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import shutil
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(os.path.dirname(HERE))
if os.path.join(REPO, "harvest") not in sys.path:
    sys.path.insert(0, os.path.join(REPO, "harvest"))
import snapselect  # noqa: E402

SYSTEM_STORE = os.path.join(REPO, "data", "system")
OS_PARTS = ("services", "etc", "system")


def sha256_file(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for b in iter(lambda: f.read(1 << 20), b""):
            h.update(b)
    return h.hexdigest()


def build(snap, write=True):
    src = snap["dir"]
    osdir = os.path.join(src, "os")
    dst = os.path.join(SYSTEM_STORE, snap["snapshot"])
    svc_meta = os.path.join(osdir, "services", "_snapshot.json")
    if not os.path.isfile(svc_meta):
        return {"snapshot": snap["snapshot"], "skipped": "no os/services/_snapshot.json"}
    meta = json.load(open(svc_meta))
    snap_meta = snapselect.meta(src)
    meta["source"] = "vm"
    meta["captured_from"] = os.path.relpath(src, REPO)
    meta["canonical"] = snap["canonical"]
    meta["family_at_capture"] = meta.get("family")
    meta["family"] = snap["canonical"]      # 2-R60: canonical family id (arch, nixos-26.11, ...)
    meta["programs_snapshot"] = snap["snapshot"]
    meta["pin_sha256"] = (snap_meta.get("pin") or {}).get("sha256")
    meta["materialised_at"] = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())
    meta["materialised_by"] = "harvest/vm/system_store.py (2-R60)"
    if write:
        if os.path.isdir(dst):
            shutil.rmtree(dst)
        os.makedirs(dst)
        # os/services/* -> the 2-R49 data/system layout
        for d in ("units", "enum", "knobs", "cron", "meta"):
            s = os.path.join(osdir, "services", d)
            if os.path.isdir(s):
                # symlinks=True: the unit / runlevel trees keep their (sometimes dangling)
                # symlinks verbatim — following them would drop openrc runlevel links
                shutil.copytree(s, os.path.join(dst, d), symlinks=True)
        for f in ("services.jsonl",):
            s = os.path.join(osdir, "services", f)
            if os.path.isfile(s):
                shutil.copy2(s, os.path.join(dst, f))
        for d in ("etc", "system"):
            s = os.path.join(osdir, d)
            if os.path.isdir(s):
                shutil.copytree(s, os.path.join(dst, d), symlinks=True)
        with open(os.path.join(dst, "_snapshot.json"), "w") as f:
            json.dump(meta, f, indent=1, sort_keys=True, ensure_ascii=True)
            f.write("\n")
        entries, nbytes = [], 0
        for dp, _, fs in os.walk(dst):
            for fn in sorted(fs):
                p = os.path.join(dp, fn)
                rel = os.path.relpath(p, dst)
                if rel == "manifest.json":
                    continue
                if os.path.islink(p):
                    entries.append({"path": rel, "symlink": os.readlink(p), "bytes": 0, "sha256": None})
                    continue
                b = os.path.getsize(p)
                nbytes += b
                entries.append({"path": rel, "bytes": b, "sha256": sha256_file(p)})
        entries.sort(key=lambda e: e["path"])
        with open(os.path.join(dst, "manifest.json"), "w") as f:
            json.dump({"snapshot": snap["snapshot"], "source": "vm", "files": len(entries),
                       "bytes": nbytes, "entries": entries}, f, indent=1, ensure_ascii=True)
            f.write("\n")
    return {"snapshot": snap["snapshot"], "canonical": snap["canonical"],
            "source": meta["source"], "services": meta.get("services"),
            "etc_entries": (meta.get("etc") or {}).get("entries"),
            "init_manager": (meta.get("supplement") or {}).get("init_manager")}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--write", action="store_true")
    ap.add_argument("--snapshot", default=None)
    a = ap.parse_args()
    snaps = snapselect.select(roots=[snapselect.PROGRAMS], source="vm")
    if a.snapshot:
        snaps = [s for s in snaps if s["snapshot"] == a.snapshot or s["canonical"] == a.snapshot]
    rows = []
    for s in snaps:
        rows.append(build(s, write=a.write))
    if a.write:
        # summary of what data/system now holds
        out = {"round": "2-R60", "generated_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
               "store": "data/system", "source": "vm", "snapshots": rows}
        p = os.path.join(SYSTEM_STORE, "_vm_store.json")
        with open(p, "w") as f:
            json.dump(out, f, indent=1, ensure_ascii=True)
            f.write("\n")
    print(json.dumps(rows, indent=1))


if __name__ == "__main__":
    main()
