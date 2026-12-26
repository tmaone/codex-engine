#!/usr/bin/env python3
"""adapters/ubuntu_contents.py — T7 adapter: Ubuntu resolute Contents-arm64 → ownership (2-R66c).

Source: `dists/resolute/Contents-arm64.gz` (57 MB gz; main/universe/multiverse/restricted rows
in one file, component prefixed in the package column for non-main components).
Mapping, derived indexes and claim shapes are in `contents_index.py` (shared with debian).
"""
from __future__ import annotations

import contents_index as CI
from common import LICENCES, RELEASE

SID = "ubuntu-contents"
SPEC = LICENCES[SID]
FAMILY = "ubuntu"
URL = "http://archive.ubuntu.com/ubuntu/dists/resolute/Contents-arm64.gz"
SPECS = [{"name": "Contents-arm64.gz", "url": URL, "component": "main", "arch": "arm64"}]
URL_NOTE = URL + " (Ubuntu 26.04 resolute, arm64; all components in one index)"
POLICY = {"active_requires_existing": True, "active_prefixes": ["package:dpkg:"],
          "proposed_prefixes": ["program:ubuntu:"]}
EXTRA = {"distro": "ubuntu", "suite": "resolute", "release_name": "26.04", "arch": ["arm64"],
         "components": ["main", "universe", "multiverse", "restricted"]}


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
