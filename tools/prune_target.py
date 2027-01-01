#!/usr/bin/env python3
"""Report — and prune — the cargo target directory.

`target/` is pure build output (never source); cargo regenerates what it needs. It grows fast:
every rebuild of a unit gets a new fingerprint directory under `target/debug/build/<crate>/<hash>`
and old ones are never removed, and `target/debug/incremental` keeps incremental caches.

    python3 tools/prune_target.py                 # report: total + the biggest subdirectories
    python3 tools/prune_target.py --stale         # drop the incremental caches only
    python3 tools/prune_target.py --gc            # keep the newest N fingerprint dirs per crate (N=2)
    python3 tools/prune_target.py --auto          # --gc + --stale; `cargo clean` if target > 40 GiB
    python3 tools/prune_target.py --clean         # cargo clean (frees all of target/; rebuild from scratch)
    python3 tools/prune_target.py --json          # the report as JSON

`--auto` is the between-orders clean (`make clean`): cheap, keeps the hot build graph, and takes the
nuclear option only when the directory has grown past the cap. Run it between orders (after the
sign-off commit, before the next dispatch): the tree is clean, no build is in flight.
"""
from __future__ import annotations

import json
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
TARGET = ROOT / "target"
DEFAULT_KEEP = 2
DEFAULT_MAX_GB = 40.0


def size_gb(p: Path) -> float:
    try:
        out = subprocess.run(["du", "-sk", str(p)], capture_output=True, text=True, timeout=600).stdout
        return int(out.split()[0]) / 1024 / 1024
    except Exception:
        return 0.0


def build_dirs() -> list[Path]:
    """Every cargo build-script output directory: target/<profile>/build and target/<triple>/<profile>/build."""
    if not TARGET.exists():
        return []
    out = list(TARGET.glob("*/build")) + list(TARGET.glob("*/*/build"))
    return [p for p in out if p.is_dir()]


def incremental_dirs() -> list[Path]:
    if not TARGET.exists():
        return []
    return [p for p in list(TARGET.glob("*/incremental")) + list(TARGET.glob("*/*/incremental")) if p.is_dir()]


def report() -> dict:
    data: dict = {"target_gb": 0.0, "top": {}, "build_gb": 0.0, "incremental_gb": 0.0, "biggest": []}
    if not TARGET.exists():
        return data
    data["target_gb"] = round(size_gb(TARGET), 2)
    for top in sorted(TARGET.iterdir()):
        if top.is_dir():
            data["top"][top.name] = round(size_gb(top), 2)
    for b in build_dirs():
        data["build_gb"] = round(data["build_gb"] + size_gb(b), 2)
    for i in incremental_dirs():
        data["incremental_gb"] = round(data["incremental_gb"] + size_gb(i), 2)
    debug = TARGET / "debug"
    build = debug / "build"
    if build.is_dir():
        kids = [(size_gb(p), p.name) for p in build.iterdir() if p.is_dir()]
        data["biggest"] = [(round(gb, 2), name) for gb, name in sorted(kids, reverse=True)[:6]]
    return data


def print_report(d: dict) -> None:
    if not d.get("target_gb"):
        print("target/: absent")
        return
    print(f"target/: {d['target_gb']:.1f} GiB")
    for name, gb in d["top"].items():
        print(f"  {name}: {gb:.1f} GiB")
    print(f"  build outputs (all profiles): {d['build_gb']:.1f} GiB")
    print(f"  incremental caches: {d['incremental_gb']:.1f} GiB")
    for gb, name in d["biggest"]:
        print(f"    debug/build/{name}: {gb:.1f} GiB")


def stale() -> float:
    """Drop the incremental caches (cargo rebuilds them on demand). Returns GiB freed."""
    freed = 0.0
    for inc in incremental_dirs():
        gb = size_gb(inc)
        shutil.rmtree(inc, ignore_errors=True)
        freed += gb
        print(f"removed {inc.relative_to(TARGET)} ({gb:.1f} GiB)")
    return freed


def gc(keep: int) -> float:
    """Keep the newest `keep` fingerprint dirs per crate under every build/ dir; delete the rest."""
    freed = 0.0
    for build in build_dirs():
        for crate in build.iterdir():
            if not crate.is_dir():
                continue
            kids = [p for p in crate.iterdir() if p.is_dir()]
            if len(kids) <= keep:
                continue
            kids.sort(key=lambda p: p.stat().st_mtime, reverse=True)
            for old in kids[keep:]:
                gb = size_gb(old)
                shutil.rmtree(old, ignore_errors=True)
                freed += gb
    print(f"gc: kept the newest {keep} fingerprint dirs per crate; freed {freed:.1f} GiB")
    return freed


def clean() -> int:
    print(f"cargo clean: freeing {size_gb(TARGET):.1f} GiB ...")
    r = subprocess.run(["cargo", "clean"], cwd=ROOT)
    print("cargo clean:", "ok" if r.returncode == 0 else f"failed ({r.returncode})")
    return r.returncode


def auto(max_gb: float, keep: int) -> int:
    before = size_gb(TARGET)
    print(f"target/: {before:.1f} GiB (cap {max_gb:.0f} GiB)")
    if before > max_gb:
        rc = clean()
        return rc
    gc(keep)
    stale()
    print(f"target/: {size_gb(TARGET):.1f} GiB after clean")
    return 0


def main() -> int:
    args = sys.argv[1:]
    keep = DEFAULT_KEEP
    max_gb = DEFAULT_MAX_GB
    if "--keep" in args:
        keep = int(args[args.index("--keep") + 1])
    if "--max-gb" in args:
        max_gb = float(args[args.index("--max-gb") + 1])
    if "--json" in args:
        print(json.dumps(report(), indent=2))
        return 0
    if "--clean" in args:
        return clean()
    if "--auto" in args:
        return auto(max_gb, keep)
    if "--gc" in args:
        gc(keep)
        return 0
    if "--stale" in args:
        stale()
        return 0
    print_report(report())
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
