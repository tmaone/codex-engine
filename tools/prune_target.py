#!/usr/bin/env python3
"""Report — and optionally prune — the cargo target directory.

`target/` is pure build output (never source); cargo regenerates what it needs. It grows fast:
every rebuild of a unit gets a new hash directory under `target/debug/build/<crate>/<hash>/out`
and old ones are never removed, and `target/debug/incremental` keeps incremental caches.

    python3 tools/prune_target.py            # report: total + the biggest subdirectories
    python3 tools/prune_target.py --clean    # cargo clean (frees all of target/; next build from scratch)

Run it between orders (after the sign-off commit, before the next dispatch): the tree is clean,
no build is in flight, and the next order starts from a fresh target.
"""
from __future__ import annotations

import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
TARGET = ROOT / "target"


def size_gb(p: Path) -> float:
    try:
        out = subprocess.run(["du", "-sk", str(p)], capture_output=True, text=True, timeout=600).stdout
        return int(out.split()[0]) / 1024 / 1024
    except Exception:
        return 0.0


def report() -> None:
    if not TARGET.exists():
        print("target/: absent")
        return
    print(f"target/: {size_gb(TARGET):.1f} GiB")
    for top in sorted(TARGET.iterdir()):
        if top.is_dir():
            print(f"  {top.name}: {size_gb(top):.1f} GiB")
    debug = TARGET / "debug"
    if debug.is_dir():
        for name in ("build", "incremental", "examples"):
            p = debug / name
            if p.is_dir():
                print(f"  debug/{name}: {size_gb(p):.1f} GiB")
        build = debug / "build"
        if build.is_dir():
            kids = [(size_gb(p), p.name) for p in build.iterdir() if p.is_dir()]
            for gb, name in sorted(kids, reverse=True)[:6]:
                print(f"    debug/build/{name}: {gb:.1f} GiB")


def clean() -> int:
    print(f"cargo clean: freeing {size_gb(TARGET):.1f} GiB ...")
    r = subprocess.run(["cargo", "clean"], cwd=ROOT)
    print("cargo clean:", "ok" if r.returncode == 0 else f"failed ({r.returncode})")
    return r.returncode


def main() -> int:
    args = sys.argv[1:]
    if "--clean" in args:
        return clean()
    if "--stale" in args:
        # conservative: drop the incremental caches only (cargo rebuilds them on demand)
        inc = TARGET / "debug" / "incremental"
        if inc.is_dir():
            gb = size_gb(inc)
            shutil.rmtree(inc)
            print(f"removed debug/incremental ({gb:.1f} GiB)")
        return 0
    report()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
