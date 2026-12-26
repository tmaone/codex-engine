#!/usr/bin/env python3
"""2-R45 — merge fetched doc-package man pages into a family snapshot (protocol 22 `added_for_docs`).

Reads the fetched /usr/share/man tree copied out of a temp container, adds only files whose
(section, page name) is not already in the family's os/man, leaves the as-shipped files
untouched, and records both counts in the snapshot's _snapshot.json under `added_for_docs`.

usage: merge_docs.py <family> <fetched-man-dir> <packages.tsv> [--image IMG] [--note TEXT]
"""
from __future__ import annotations

import argparse
import json
import os
import re
import shutil

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
PROG = os.path.join(REPO, "data", "programs")
EXT = os.path.join(REPO, "data", "container-extension")
SEC_RE = re.compile(r"^man(\d\w*|n)$")
NAME_RE = re.compile(r"^(.*?)\.(\d\w*)(\.gz|\.bz2|\.xz|\.zst|\.lzma)?$")


def fam_dir(fam):
    """The family's canonical snapshot (2-R60: VM/host snapshot first, then latest date)."""
    import sys
    if os.path.join(REPO, "harvest") not in sys.path:
        sys.path.insert(0, os.path.join(REPO, "harvest"))
    import snapselect
    c = snapselect.snapshot_of(fam, roots=[PROG, EXT])
    if not c:
        raise SystemExit("no snapshot for " + fam)
    return c["dir"]


def page_key(fn):
    m = NAME_RE.match(fn)
    if m:
        return m.group(1), m.group(2)
    return fn, ""


def existing(section_dir):
    out = set()
    if not os.path.isdir(section_dir):
        return out
    for f in os.listdir(section_dir):
        out.add(page_key(f))
    return out


def counts(snap):
    root = os.path.join(snap, "os", "man")
    c = {}
    for d in sorted(os.listdir(root)):
        if SEC_RE.match(d) and os.path.isdir(os.path.join(root, d)):
            c[d] = sum(len(fs) for _, _, fs in os.walk(os.path.join(root, d)))
    return c


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("family")
    ap.add_argument("src")
    ap.add_argument("packages")
    ap.add_argument("--image", default="")
    ap.add_argument("--note", default="")
    a = ap.parse_args()
    snap = fam_dir(a.family)
    root = os.path.join(snap, "os", "man")
    before = counts(snap)
    pkgs = []
    if os.path.isfile(a.packages):
        for line in open(a.packages):
            parts = line.rstrip("\n").split("\t")
            if len(parts) >= 2 and parts[0]:
                pkgs.append({"name": parts[0], "version": parts[1]})
    added = {}
    skipped = 0
    for sd in sorted(os.listdir(a.src)):
        if not SEC_RE.match(sd):
            continue
        sp = os.path.join(a.src, sd)
        if not os.path.isdir(sp):
            continue
        dp = os.path.join(root, sd)
        have = existing(dp)
        new = 0
        for f in sorted(os.listdir(sp)):
            srcf = os.path.join(sp, f)
            if not os.path.isfile(srcf):
                continue
            k = page_key(f)
            if k in have:
                skipped += 1
                continue
            os.makedirs(dp, exist_ok=True)
            dstf = os.path.join(dp, f)
            shutil.copyfile(srcf, dstf)
            have.add(k)
            new += 1
        if new:
            added[sd] = new
    after = counts(snap)
    sj = os.path.join(snap, "_snapshot.json")
    snapdoc = json.load(open(sj))
    prev = snapdoc.get("added_for_docs") or {}
    if prev.get("files_added"):
        for k, v in (prev.get("added_by_section") or {}).items():
            added[k] = added.get(k, 0) + v
        for p in prev.get("packages") or []:
            if p not in pkgs:
                pkgs.append(p)
        skipped += prev.get("files_skipped", 0)
        before = (prev.get("as_shipped") or before)
    snapdoc["added_for_docs"] = {
        "protocol": "22 §added_for_docs / 27 (v0.1)",
        "round": "2-R45",
        "date": "2026-12-25",
        "image": a.image,
        "packages": pkgs,
        "files_added": sum(added.values()),
        "files_skipped": skipped,
        "added_by_section": added,
        "as_shipped": before,
        "completed": after,
        "notes": a.note,
    }
    snapdoc["docs_as_shipped"] = {"pages": sum(before.values()), "sections": before}
    snapdoc["docs_completed"] = {"pages": sum(after.values()), "sections": after}
    with open(sj, "w") as f:
        json.dump(snapdoc, f, indent=1)
    print(a.family, "added", sum(added.values()), added, "skipped", skipped)


if __name__ == "__main__":
    main()
