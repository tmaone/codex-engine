#!/usr/bin/env python3
"""adapters/debian_contents.py — T7 adapter: Debian trixie Contents indexes → ownership (2-R66c).

Sources: `dists/trixie/{main,contrib}/Contents-{arm64,all}.gz` (4 gz files, 1.8M + 8M rows).
Mapping, derived indexes and claim shapes are in `contents_index.py` (shared with ubuntu).

Licence: the Contents index rows are facts (file path → package); the Debian archive is the
source, no text is copied.  Anchors point into the derived staging files (exec-index.tsv line,
package-index.json pointer) which record the original Contents row number.
"""
from __future__ import annotations

import contents_index as CI
from common import LICENCES, RELEASE

SID = "debian-contents"
SPEC = LICENCES[SID]
FAMILY = "debian"
BASE = "https://deb.debian.org/debian/dists/trixie"
SPECS = [
    {"name": "Contents-main-arm64.gz", "url": BASE + "/main/Contents-arm64.gz", "component": "main", "arch": "arm64"},
    {"name": "Contents-main-all.gz", "url": BASE + "/main/Contents-all.gz", "component": "main", "arch": "all"},
    {"name": "Contents-contrib-arm64.gz", "url": BASE + "/contrib/Contents-arm64.gz", "component": "contrib", "arch": "arm64"},
    {"name": "Contents-contrib-all.gz", "url": BASE + "/contrib/Contents-all.gz", "component": "contrib", "arch": "all"},
]
URL_NOTE = BASE + "/{main,contrib}/Contents-{arm64,all}.gz (Debian 13 trixie, 2026-12-26)"
POLICY = {"active_requires_existing": True, "active_prefixes": ["package:dpkg:"],
          "proposed_prefixes": ["program:debian:"]}
EXTRA = {"distro": "debian", "suite": "trixie", "release_name": "13", "arch": ["arm64", "all"],
         "components": ["main", "contrib"]}


def fetch(release: str = RELEASE) -> dict:
    return CI.fetch(SID, release, SPECS, URL_NOTE, POLICY, EXTRA)


def ingest(release: str = RELEASE) -> dict:
    return CI.ingest(SID, FAMILY, release, POLICY)


def run(release: str = RELEASE) -> dict:
    return CI.run(SID, FAMILY, release, SPECS, URL_NOTE, POLICY, EXTRA)


if __name__ == "__main__":
    import json
    r = run()
    print(json.dumps({k: v for k, v in r.items() if k in ("claims", "added", "duplicates", "by_predicate",
                                                          "subjects", "extra")}, indent=1)[:3000])
