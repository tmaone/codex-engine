#!/usr/bin/env python3
"""Build the deterministic card sample and write it under data/graph/cards/.

Sample (F1): programs present in all four selected snapshots — macOS 27.3 (BSD userland),
Ubuntu 26.04 (uutils/gnu), Fedora 45 (gnu), Alpine 3.24 (busybox) — so every name has ≥2
implementation classes for the class-aware overlay.  119 names × 4 snapshots = 476 cards.

Usage: python3 probes/graph/build_cards.py [--families macos,ubuntu,fedora,alpine]
                                          [--names a,b,c] [--out data/graph/cards]
Writes: <out>/<snapshot>/<name>.json, <out>/_manifest.json, <out>/_build_stats.json
"""
from __future__ import annotations

import argparse
import glob
import json
import os
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(os.path.dirname(HERE))
sys.path.insert(0, HERE)
import cardbuild  # noqa: E402

PROGRAMS_ROOT = os.path.join(REPO, "data", "programs")
DEFAULT_OUT = os.path.join(REPO, "data", "graph", "cards")
DEFAULT_FAMILIES = ["macos", "ubuntu", "fedora", "alpine"]
PARSER_VERSIONS = {"roff": "roff-mdoc-v1", "help": "help-table-v1", "completions": "census_completions",
                   "label": cardbuild.labels.LABEL_MAP_VERSION, "kind": cardbuild.labels.KIND_MAP_VERSION}


def snapshot_dirs(programs_root=PROGRAMS_ROOT):
    """Snapshot directories under data/programs, plus the container-extension snapshots
    (the Alpine busybox snapshot lives in data/container-extension/, 2-12)."""
    out = {}
    roots = [programs_root, os.path.join(REPO, "data", "container-extension")]
    for root in roots:
        if not os.path.isdir(root):
            continue
        for d in sorted(os.listdir(root)):
            p = os.path.join(root, d)
            if os.path.isdir(p) and "-arm64-" in d and d.split("-arm64-")[0] not in out:
                out[d.split("-arm64-")[0]] = (root, d)
    return out


def program_names(snap_dir):
    d = os.path.join(snap_dir, "programs")
    return {n for n in os.listdir(d) if not n.startswith(".") and os.path.isdir(os.path.join(d, n))}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--families", default=",".join(DEFAULT_FAMILIES))
    ap.add_argument("--names", default="")
    ap.add_argument("--out", default=DEFAULT_OUT)
    ap.add_argument("--limit", type=int, default=0)
    args = ap.parse_args()
    fams = [f.strip() for f in args.families.split(",") if f.strip()]
    snaps = snapshot_dirs()
    chosen = []
    for f in fams:
        cands = [d for k, d in snaps.items() if k.startswith(f)]
        if not cands:
            raise SystemExit(f"no snapshot for family {f}")
        chosen.append(cands[0][1])
    roots = {d: r for r, d in snaps.values()}
    if args.names:
        names = [n.strip() for n in args.names.split(",") if n.strip()]
        names = [n for n in names if all(os.path.isdir(os.path.join(roots[s], s, "programs", n)) for s in chosen)]
    else:
        sets = [program_names(os.path.join(roots[s], s)) for s in chosen]
        names = sorted(set.intersection(*sets))
    if args.limit:
        names = names[:args.limit]
    os.makedirs(args.out, exist_ok=True)
    t0 = time.perf_counter()
    all_stats = []
    card_count = 0
    per_family = {}
    for snap in chosen:
        snap_dir = os.path.join(roots[snap], snap)
        fam = snap.split("-")[0]
        syn = cardbuild.Syn(snap_dir)
        os.makedirs(os.path.join(args.out, snap), exist_ok=True)
        n_ok = 0
        for name in names:
            try:
                card, st = cardbuild.build_card(snap_dir, name, snap, fam, syn)
            except Exception as e:  # a per-card failure is logged, never silently dropped
                all_stats.append({"snapshot": snap, "name": name, "error": repr(e)})
                continue
            with open(os.path.join(args.out, snap, f"{name}.json"), "w", encoding="utf-8") as f:
                json.dump(card, f, ensure_ascii=False)
            card_count += 1
            n_ok += 1
            st = dict(st)
            st.update({"snapshot": snap, "family": fam, "name": name,
                       "n_options": len(card["options"]["value"]),
                       "n_positionals": len(card["positionals"]["value"]),
                       "n_references": len(card["references"]["value"]),
                       "desc_words": len(card["description"]["value"]["text"].split()),
                       "gates": card["gates"]})
            all_stats.append(st)
        per_family[snap] = n_ok
        print(f"{snap}: {n_ok} cards")
    manifest = {
        "built_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "snapshots": chosen, "families": [s.split("-")[0] for s in chosen],
        "names": names, "n_names": len(names), "cards": card_count, "per_family": per_family,
        "parser_versions": PARSER_VERSIONS,
        "wall_seconds": round(time.perf_counter() - t0, 2),
        "sample_rule": "names present in all selected snapshots (programs/<family>/programs/ intersection)",
        "model_pass": None,
    }
    with open(os.path.join(args.out, "_manifest.json"), "w") as f:
        json.dump(manifest, f, indent=1)
    with open(os.path.join(args.out, "_build_stats.json"), "w") as f:
        json.dump(all_stats, f, indent=0)
    ms = [s["build_ms"] for s in all_stats if "build_ms" in s]
    print(f"cards {card_count}, names {len(names)}, wall {manifest['wall_seconds']}s, "
          f"mean build {sum(ms)/max(1,len(ms)):.1f} ms, max {max(ms) if ms else 0:.1f} ms")


if __name__ == "__main__":
    main()
