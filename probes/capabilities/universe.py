#!/usr/bin/env python3
"""2-R51 — package universes per family (light name lookups) + Debian Contents command index.

Universe name sources (names only, as captured by 2-R50, data/packages/):
  ubuntu   apt-pkgnames.txt            83,514
  debian   apt-pkgnames.txt            68,294
  fedora   dnf-repoquery.txt           83,451  (name-epoch:version-release.arch)
  opensuse zypper-pa.txt               51,161  (S | Repo | Name | Version | Arch)
  arch     pacman-sl.txt               13,665  (repo name version)
  gentoo   -- (tree not archived; 33,683 ebuilds counted only)
  nixos    nix-nixpkgs-qa.txt         105,450  (attr path, name-version)
  alpine   apk-search.txt              28,576  (name-version - desc)
  macos    ~/Library/Caches/Homebrew/api/formula_names.txt  8,803 (API cache from 2-R46)

Debian Contents (arm64, cached): 1,832,260 path->package lines, used to map a command
name (usr/bin/<cmd>) to the Debian/Ubuntu package that ships it.
"""
from __future__ import annotations

import gzip
import os
import re

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
PKG = os.path.join(REPO, "data", "packages")
CONTENTS = os.path.expanduser("~/.hermes/cache/scratch/Contents-arm64.gz")
BREW_NAMES = os.path.expanduser("~/Library/Caches/Homebrew/api/formula_names.txt")

SNAPS = {
    "macos": "macos-27.3-arm64-2026-12-25",
    "ubuntu": "ubuntu-26.04-arm64-2026-12-25",
    "debian": "debian-13-arm64-2026-12-25",
    "fedora": "fedora-45-arm64-2026-12-25",
    "arch": "arch-arm64-2026-12-25",
    "opensuse": "opensuse-tumbleweed-arm64-2026-12-25",
    "gentoo": "gentoo-arm64-2026-12-25",
    "nixos": "nixos-system-26.11-arm64-2026-12-25",
    "alpine": "alpine-3.24-arm64-2026-12-25",
}


def _latest_pkg_snaps():
    """2-R60: follow the package-landscape store — latest snapshot per family (the 2-R50
    container captures today; a VM re-capture lands as a newer date and is picked up)."""
    import sys
    if os.path.join(REPO, "harvest") not in sys.path:
        sys.path.insert(0, os.path.join(REPO, "harvest"))
    import snapselect
    out = {}
    for fam, snap in SNAPS.items():
        out[fam] = snap if os.path.isdir(os.path.join(PKG, snap)) else (
            snapselect.store_snapshot(PKG, fam) or snap)
    return out


SNAPS = _latest_pkg_snaps()


def _repo(fam):
    return os.path.join(PKG, SNAPS[fam], "raw", "pkgs", "repo")


def load_universe(fam):
    """Return a dict name -> canonical package name (the family's own spelling)."""
    out = {}
    if fam == "macos":
        with open(BREW_NAMES) as f:
            for line in f:
                n = line.strip()
                if n:
                    out[n] = n
        return out
    if fam == "ubuntu" or fam == "debian":
        p = os.path.join(_repo(fam), "apt-pkgnames.txt")
        with open(p) as f:
            for line in f:
                n = line.strip()
                if n:
                    out[n] = n
        return out
    if fam == "fedora":
        p = os.path.join(_repo(fam), "dnf-repoquery.txt")
        rx = re.compile(r"^(.*?)-\d+:[^-]+-\d+")
        with open(p) as f:
            for line in f:
                line = line.strip()
                if not line:
                    continue
                m = rx.match(line)
                n = m.group(1) if m else line.rsplit("-", 2)[0]
                out[n] = n
        return out
    if fam == "opensuse":
        p = os.path.join(_repo(fam), "zypper-pa.txt")
        with open(p) as f:
            for i, line in enumerate(f):
                if i < 4 or "|" not in line:
                    continue
                parts = [x.strip() for x in line.split("|")]
                if len(parts) >= 3 and parts[2] and parts[2] != "Name":
                    out[parts[2]] = parts[2]
        return out
    if fam == "arch":
        p = os.path.join(_repo(fam), "pacman-sl.txt")
        with open(p) as f:
            for line in f:
                t = line.split()
                if len(t) >= 2:
                    out[t[1]] = t[1]
        return out
    if fam == "alpine":
        p = os.path.join(_repo(fam), "apk-search.txt")
        rx = re.compile(r"^(.*?)-\d[^-]*-r\d+$")
        with open(p) as f:
            for line in f:
                name = line.split(" - ")[0].strip().split(" ")[0]
                if not name:
                    continue
                m = rx.match(name)
                out[m.group(1) if m else name] = name
        return out
    if fam == "nixos":
        p = os.path.join(_repo(fam), "nix-nixpkgs-qa.txt")
        with open(p) as f:
            for line in f:
                t = line.split()
                if len(t) < 2 or t[0].count(".") != 1:
                    continue  # top-level attrs only (nixpkgs.<attr>); sub-package attrs
                    # (python3Packages.*, lua5_1.pkgs.*, chickenPackages_5.*) are not the
                    # package a user asks for and their basenames collide with command names
                attr = t[0].split(".")[1]
                key = attr.replace("_", "-").lower()
                out.setdefault(key, "nixpkgs." + attr)
        return out
    if fam == "gentoo":
        return {}  # tree not archived (count only)
    raise KeyError(fam)


class Contents:
    """Streaming Debian Contents lookup for a fixed set of basenames."""

    def __init__(self, wanted, path=CONTENTS):
        self.hits = {}
        want = set(wanted)
        if not os.path.isfile(path):
            return
        rx = re.compile(r"^usr/(?:s?bin|libexec)/([^/]+)$")
        with gzip.open(path, "rt", errors="replace") as f:
            for line in f:
                sp = line.rstrip("\n").rfind(" ")
                if sp < 0:
                    continue
                p, pk = line[:sp].strip(), line[sp + 1:].strip()
                m = rx.match(p)
                if not m:
                    continue
                b = m.group(1)
                if b in want:
                    self.hits.setdefault(b, set()).update(
                        x.split("/")[-1] for x in pk.split(",") if x)

    def packages_for(self, cmd):
        return sorted(self.hits.get(cmd, ()))
