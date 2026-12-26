#!/usr/bin/env python3
"""harvest/snapselect.py — canonical snapshot discovery (2-R60 cutover audit).

Single source of truth for every reader that scans the snapshot roots
`data/programs`, `data/container-extension` and `data/development`.

A family can have several snapshots at once (container `*-2026-12-23`, VM `*-2026-12-26`,
development `*-2026-12-25`, macOS host `macos-27.3-arm64-2026-12-23`).  Readers must pick
ONE per family, deterministically:

  1. SOURCE FIRST — a VM snapshot (`source: "vm"` in `_snapshot.json`) or the macOS HOST
     capture beats a container snapshot; container snapshots are only used when no VM/host
     snapshot of that family exists.
  2. LATEST DATE — the `-arm64-<YYYY-MM-DD>` suffix, newest wins.
  3. the snapshot directory name breaks a tie (sorted, first).

Canonical family id of a snapshot = the part before `-arm64-`, normalised through `ALIASES`
(`archlinux` -> `arch`, `nixos` -> `nixos-26.11`, `nixos-system-26.11` -> `nixos-26.11`):

    <canonical>-arm64-<date>     data/programs, data/cards, data/system, data/packages
    <canonical>.split("-")[0]    data/docs/<family> (macos, ubuntu, debian, fedora, arch,
                                 opensuse, alpine, gentoo, nixos)

CLI:  python3 harvest/snapselect.py [--json] [--include-dev] [--roots dir,dir]
"""
from __future__ import annotations

import argparse
import json
import os

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(HERE)
PROGRAMS = os.path.join(REPO, "data", "programs")
EXT = os.path.join(REPO, "data", "container-extension")
DEV = os.path.join(REPO, "data", "development")
DEFAULT_ROOTS = (PROGRAMS, EXT)

# legacy container-era snapshot prefixes -> the canonical family id
ALIASES = {
    "archlinux": "arch",
    "archarm": "arch",
    "nixos": "nixos-26.11",
    "nixos-system-26.11": "nixos-26.11",
}
# source ranks: vm and host are authoritative, a container snapshot is the fallback
RANK = {"vm": 0, "host": 0, "container": 1}


def canonical_id(snapshot: str) -> str:
    """Canonical family id of a snapshot directory name."""
    base = snapshot.split("-arm64-")[0]
    return ALIASES.get(base, base)


def family_short(canonical: str) -> str:
    """`data/docs/<family>` directory name of a canonical family id."""
    return canonical.split("-")[0]


def date_of(snapshot: str) -> str:
    """The `YYYY-MM-DD` suffix of a snapshot directory name ("" when absent)."""
    parts = snapshot.split("-arm64-")
    return parts[1] if len(parts) > 1 else ""


def meta(snapshot_dir: str) -> dict:
    """The snapshot's `_snapshot.json` ({} when missing/unreadable)."""
    p = os.path.join(snapshot_dir, "_snapshot.json")
    if not os.path.isfile(p):
        return {}
    try:
        return json.load(open(p))
    except Exception:  # noqa: BLE001
        return {}


def source_of(snapshot_dir: str, canonical: str) -> str:
    """`vm` (source: vm in _snapshot.json), `host` (macOS host capture) or `container`."""
    m = meta(snapshot_dir)
    s = m.get("source")
    if s:
        return str(s)
    if m.get("image"):
        return "container"
    if canonical.startswith("macos"):
        return "host"
    return "container"


def candidates(roots=None, include_dev: bool = False):
    """Every snapshot directory under the roots, described (not yet selected)."""
    if roots is None:
        roots = list(DEFAULT_ROOTS) + ([DEV] if include_dev else [])
    out = []
    for root in roots:
        if not os.path.isdir(root):
            continue
        for d in sorted(os.listdir(root)):
            p = os.path.join(root, d)
            if not os.path.isdir(p) or "-arm64-" not in d:
                continue
            can = canonical_id(d)
            out.append({"snapshot": d, "dir": p, "canonical": can, "family_key": can,
                        "family_short": family_short(can), "source": source_of(p, can),
                        "date": date_of(d), "root": root,
                        "development": os.path.abspath(root) == os.path.abspath(DEV)})
    return out


def select(roots=None, include_dev: bool = False, source: str | None = None):
    """One snapshot per canonical family: source rank first (vm/host > container), then date.

    `source` filters the result to one source kind ("vm", "host", "container")."""
    best = {}
    # stable two-pass sort: newest (date, name) first, then by source rank — a VM/host snapshot
    # always beats a container snapshot of the same family, otherwise the latest date wins
    ordered = sorted(candidates(roots, include_dev=include_dev),
                     key=lambda c: (c["date"], c["snapshot"]), reverse=True)
    ordered.sort(key=lambda c: RANK.get(c["source"], 2))
    for c in ordered:
        best.setdefault(c["canonical"], c)
    out = list(best.values())
    if source:
        out = [c for c in out if c["source"] == source]
    return sorted(out, key=lambda c: c["canonical"])


def snapshot_of(canonical: str, roots=None, include_dev: bool = False):
    """The selected snapshot dict of one canonical family id (None when absent)."""
    for c in select(roots, include_dev=include_dev):
        if c["canonical"] == canonical or c["family_short"] == canonical:
            return c
    return None


def store_snapshot(store: str, family: str):
    """Latest snapshot directory of `family` in a derived store (data/cards, ...)."""
    if not os.path.isdir(store):
        return None
    hits = []
    for d in sorted(os.listdir(store)):
        if d.startswith("_") or "-arm64-" not in d:
            continue
        can = canonical_id(d)
        if family in (can, family_short(can)) or can.split("-")[0] == family:
            hits.append((date_of(d), d))
    return sorted(hits)[-1][1] if hits else None


def resolve_store_snaps(store: str, snaps: dict) -> dict:
    """{family: snapshot} for code that hard-coded container-era snapshot dirs (2-R60).

    An entry whose snapshot directory no longer exists in `store` resolves to the store's
    current snapshot of that family (`store_snapshot`: latest date); existing entries are kept."""
    out = {}
    for fam, snap in snaps.items():
        if snap and os.path.isdir(os.path.join(store, snap)):
            out[fam] = snap
        else:
            out[fam] = store_snapshot(store, fam) or snap
    return out


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--json", action="store_true")
    ap.add_argument("--include-dev", action="store_true")
    ap.add_argument("--roots", default=None, help="comma-separated snapshot roots")
    a = ap.parse_args()
    roots = [os.path.join(REPO, r) if not os.path.isabs(r) else r for r in a.roots.split(",")] if a.roots else None
    cands = candidates(roots, include_dev=a.include_dev)
    sel = select(roots, include_dev=a.include_dev)
    if a.json:
        print(json.dumps({"candidates": cands, "selected": sel}, indent=1))
        return
    print("%-22s %-32s %-10s %-10s %s" % ("canonical", "snapshot", "source", "date", "duplicate/legacy"))
    by_can = {}
    for c in cands:
        by_can.setdefault(c["canonical"], []).append(c)
    for c in sel:
        others = [x["snapshot"] for x in by_can[c["canonical"]] if x["snapshot"] != c["snapshot"]]
        print("%-22s %-32s %-10s %-10s %s" % (c["canonical"], c["snapshot"], c["source"], c["date"],
                                              ", ".join(others) or "-"))


if __name__ == "__main__":
    main()
