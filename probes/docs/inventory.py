#!/usr/bin/env python3
"""2-R45 — documentation corpus inventory (protocol 27 §8.1).

Per family: pages by section directory (man1..man9, man3p, man3const, mann, …; locale
directories are counted as locale pages but are not page sections), pages by the file
suffix actually printed by `man` (`foo.3p.gz`), levels (protocol 27 §2), as-shipped vs
completed counts (from `_snapshot.json` `added_for_docs`), and the missing-level cases.

usage: probes/docs/inventory.py [--json out]
"""
from __future__ import annotations

import argparse
import collections
import json
import os
import re

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
PROG = os.path.join(REPO, "data", "programs")
EXT = os.path.join(REPO, "data", "container-extension")
SEC_RE = re.compile(r"^man(\d\w*|n)$")           # man1..man9, man3p, man2const, macos mann
LOCALE_RE = re.compile(r"^[a-z]{2,3}([_@][A-Za-z0-9]+)?(\.[A-Za-z0-9-]+)?$")
FN_RE = re.compile(r"^(.*?)\.(\d\w*)(\.gz|\.bz2|\.xz|\.zst|\.lzma)?$")

# protocol 27 §2 default section → level
LEVEL = {"1": "program", "1p": "program", "1m": "program", "6": "program",
         "2": "development", "3": "development", "3p": "development", "0": "development",
         "0p": "development", "9": "development", "n": "development",
         "4": "system", "5": "system", "7": "system", "8": "system", "8p": "system"}


def level_of(section_dir: str) -> str:
    s = section_dir[3:] if section_dir.startswith("man") else section_dir
    s = re.sub(r"posix$", "p", s)
    base = s[0] if s else ""
    if base in "16":
        return "program"
    if base in "0239" or s in ("n",):
        return "development"
    if base in "4578":
        return "system"
    return "system"


def fam_short(snap: str) -> str:
    return snap.split("-arm64-")[0].split("-")[0]


def roots():
    """One snapshot per canonical family (2-R60): VM/host snapshot first, then latest date."""
    import sys
    if os.path.join(REPO, "harvest") not in sys.path:
        sys.path.insert(0, os.path.join(REPO, "harvest"))
    import snapselect
    out = []
    for c in snapselect.select(roots=[PROG, EXT]):
        m = os.path.join(c["dir"], "os", "man")
        if os.path.isdir(m):
            out.append((c["family_short"], c["snapshot"], m))
    return out


def scan_man(root):
    sec, filesec, locales, other = {}, {}, {}, {}
    comp = collections.Counter()
    locales_detail = {}
    for d in sorted(os.listdir(root)):
        p = os.path.join(root, d)
        if not os.path.isdir(p):
            continue
        files = []
        for dp, _, fs in os.walk(p):
            for f in fs:
                files.append(os.path.join(dp, f))
        if SEC_RE.match(d):
            sec[d] = len(files)
            for f in files:
                fn = os.path.basename(f)
                if fn.startswith("._") or fn == ".DS_Store":
                    continue
                m = FN_RE.match(fn)
                cs = (m.group(2) if m and m.group(2) else d[3:])
                cs = cs[:-5] + "p" if cs.endswith("posix") else cs
                filesec[cs] = filesec.get(cs, 0) + 1
                if f.endswith(".gz"):
                    comp["gz"] += 1
                elif f.endswith(".zst"):
                    comp["zst"] += 1
                elif f.endswith(".bz2"):
                    comp["bz2"] += 1
                elif f.endswith(".xz"):
                    comp["xz"] += 1
                else:
                    comp["none"] += 1
        elif LOCALE_RE.match(d):
            sub = sorted(x for x in os.listdir(p) if os.path.isdir(os.path.join(p, x)))
            locales[d] = len(files)
            locales_detail[d] = {"files": len(files), "subdirs": sub}
        else:
            other[d] = len(files)
    return {"sections": sec, "pages": sum(sec.values()), "file_sections": filesec,
            "levels": levels_of(sec), "locales": locales_detail, "locale_count": len(locales),
            "locale_pages": sum(locales.values()), "other": other, "compression": dict(comp)}


def levels_of(sections: dict) -> dict:
    out = {"program": 0, "system": 0, "development": 0}
    for d, n in sections.items():
        out[level_of(d)] += n
    return out


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--json", default=os.path.join(REPO, "docs", "2-research", "data",
                                                   "program-surface", "DOCS-inventory.json"))
    a = ap.parse_args()
    fams = {}
    for fam, snap, root in roots():
        r = scan_man(root)
        sj = os.path.join(os.path.dirname(root), "..", "_snapshot.json")
        snapdoc = json.load(open(sj)) if os.path.isfile(sj) else {}
        added = snapdoc.get("added_for_docs") or {}
        as_shipped = (snapdoc.get("docs_as_shipped") or {}).get("sections") or r["sections"]
        r.update({"snapshot": snap, "root": os.path.relpath(root, REPO),
                  "as_shipped": {"pages": sum(as_shipped.values()), "sections": as_shipped,
                                 "levels": levels_of(as_shipped)},
                  "added_for_docs": added or None,
                  "completed": {"pages": r["pages"], "sections": r["sections"],
                                "levels": r["levels"]}})
        fams[fam] = r
    missing = missing_levels(fams)
    out = {"protocol": "27 (v0.1)", "round": "2-R45", "families": fams,
           "missing_level": missing,
           "totals": {"pages": sum(f["pages"] for f in fams.values()),
                      "pages_as_shipped": sum(f["as_shipped"]["pages"] for f in fams.values()),
                      "locales": sum(f["locale_count"] for f in fams.values()),
                      "locale_pages": sum(f["locale_pages"] for f in fams.values()),
                      "levels": {lv: sum(f["levels"][lv] for f in fams.values())
                                 for lv in ("program", "system", "development")},
                      "levels_as_shipped": {lv: sum(f["as_shipped"]["levels"][lv] for f in fams.values())
                                            for lv in ("program", "system", "development")}}}
    os.makedirs(os.path.dirname(a.json), exist_ok=True)
    with open(a.json, "w") as f:
        json.dump(out, f, indent=1)
    for fam, f in fams.items():
        print(f"{fam:10s} as-shipped={f['as_shipped']['pages']:6d} completed={f['pages']:6d} "
              f"levels={f['levels']} locales={f['locale_count']:2d}/{f['locale_pages']:5d} "
              f"added={(f['added_for_docs'] or {}).get('files_added', 0)}")
    print("totals", out["totals"])
    for m in missing:
        print("missing:", m["family"], m["level"], m["status"], m.get("detail", ""))


def missing_levels(fams: dict):
    """Protocol 27 §6: the cases where a default image leaves a level (nearly) empty."""
    notes = {
        "ubuntu": {"packages": ["manpages-dev 6.17-1", "manpages-posix 2017a-2build1",
                                "manpages-posix-dev 2017a-2build1"], "status": "fetched",
                   "detail": "man2 1→860, man3 17→2715; posix man1p/man3p pages arrive as *.1posix/*.3posix"},
        "debian": {"packages": ["manpages-dev 6.9.1-1"], "status": "fetched-partial",
                      "detail": "man2 1→712, man3 27→1824; manpages-posix(-dev) is not in the trixie archive"},
        "macos": {"packages": [], "status": "not-shipped",
                       "detail": "no man 2/3 in the base system (the Command Line Tools would carry some; they are dev and out of the baseline) — development level empty by design"},
        "fedora": {"packages": ["(man-pages 6.13 shipped in the family)"], "status": "shipped",
                      "detail": "man2 410 / man3 947 as-shipped; man-pages-posix is not packaged in Fedora 45"},
        "opensuse-tumbleweed": {"packages": ["man-pages-posix 2017a-2.3"], "status": "fetched",
                                "detail": "man2 418 / man3 984 as-shipped; man-pages-posix adds man0p 82 / man1p 175 / man3p 882"},
        "arch": {"packages": ["(man-pages, man-pages-posix shipped)"], "status": "shipped",
                 "detail": "man2 513 / man3 7110, man1p 175 / man3p 882 as-shipped"},
        "gentoo": {"packages": [], "status": "shipped-partial",
                   "detail": "man2 514 / man3 3887 as-shipped; sys-apps/man-pages-posix not installed and the family image is gone (no POSIX pages)"},
        "nixos": {"packages": [], "status": "shipped-partial",
                               "detail": "man2 540 / man3 3737 as-shipped; man-pages-posix not installed and no build image (no POSIX pages)"},
        "alpine": {"packages": ["(man-pages, mandoc via prep-alpine.sh)"], "status": "shipped",
                        "detail": "man2 288 / man3 612 from man-pages; man1 only 18 pages — busybox applet manuals are not shipped by Alpine's base image (busybox --help is the docs there)"},
    }
    out = []
    for fam, f in fams.items():
        sec = f["sections"]
        man2 = sec.get("man2", 0)
        man3 = sum(v for k, v in sec.items() if k.startswith("man3") and k != "man3p")
        sh = f["as_shipped"]["sections"]
        sh2 = sh.get("man2", 0)
        sh3 = sum(v for k, v in sh.items() if k.startswith("man3") and k != "man3p")
        if sh2 < 50 or sh3 < 100 or fam in ("macos", "gentoo", "nixos"):
            n = dict(notes.get(fam, {}))
            n.update({"family": fam, "level": "development",
                      "man2_as_shipped": f["as_shipped"]["sections"].get("man2", 0),
                      "man3_as_shipped": sum(v for k, v in f["as_shipped"]["sections"].items()
                                             if k.startswith("man3") and k != "man3p"),
                      "man2_completed": man2, "man3_completed": man3})
            out.append(n)
    return out


if __name__ == "__main__":
    main()
