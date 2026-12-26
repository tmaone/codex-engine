#!/usr/bin/env python3
"""harvest/vm/vmframe.py — frame alignment of the VM package set with the default-release frame.

Owner rule (2-R52): a cloud image may omit packages/docs the default release ships.  After
provisioning, compare the VM's installed package set with the container snapshot's package DB
(the default-release frame, data/programs/<container-snapshot>/os/package-db/packages.tsv) and
bring the VM to parity by installing the missing frame packages (never GUI).  The image's own
package set is recorded first as the as-shipped cloud baseline; every delta added/removed is kept.

usage:
  vmframe.py align <family> <vm-packages.tsv> <workdir>
      -> <workdir>/align_packages.txt   (installable missing frame packages, one per line)
      -> stdout: JSON {target, counts, missing, missing_installable, missing_uninstallable,
                       extra_vm_only, extra_vm_only_count, verdict}

verdict: "aligned" (no missing) | "installable" (missing listed, install them) | "unmatched"
"""
from __future__ import annotations

import json
import os
import re
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(os.path.dirname(HERE))
PINS = os.path.join(HERE, "pins.json")


ARCH_RE = re.compile(r"^(noarch|aarch64|x86_64|arm64|i686|ppc64le|s390x|riscv64|all)$")


def installed(path, nix=False):
    """name -> version of the installed set.  Understands dpkg (4 cols, Status last),
    apt (2 cols), rpm (`rpm -qa --qf '%{NAME}\\t%{VERSION}-%{RELEASE}\\t%{ARCH}\\t%{VENDOR}'`),
    pacman (`pacman -Q`: `name version`, whitespace separated), apk (`apk info -v`:
    one `name-version-release` token per line — the alpine container frame) and nix
    (`nix-env -q`: `name-version`, no release suffix — the nixos container frame and VM)."""
    out = {}
    for line in open(path, encoding="utf-8", errors="replace"):
        line = line.rstrip("\n")
        if not line.strip():
            continue
        p = line.split("\t")
        if nix and len(p) == 1:
            # nix profiles (2-R59): `nix-env -q` lines are "name-version" (no release); the
            # container's nix-profile.txt has several sections (`## nix-env -q`,
            # `## nix-env -q --out-path` with per-output store paths, ...) — take the first
            # token of each line, skip the `##` headings and any non-package text
            tok = line.split()[0] if line.split() else ""
            if (not tok or tok.startswith("#") or ":" in tok
                    or not re.match(r"^[A-Za-z0-9]", tok)):
                continue
            m = re.match(r"^(.+?)-(\d[^\s]*)$", tok)
            out[m.group(1) if m else tok] = m.group(2) if m else ""
            continue
        if len(p) == 1:
            p = line.split()          # pacman -Q: "name version"
            if len(p) == 1:
                # apk `apk info -v`: "busybox-1.37.0-r31" (name-version-rN); gentoo vdb
                # `ls -d /var/db/pkg/*/*`: "category/name-version(-rN)" (2-R58)
                m = re.match(r"^(.+?)-([^-]+-r\d+)$", p[0]) or \
                    re.match(r"^([a-z0-9-]+/[A-Za-z0-9_.+-]+)-(\d[^-]*(?:-r\d+)?)$", p[0])
                if not m and nix:
                    # nix `nix-env -q` (2-R59): "coreutils-full-9.12", "getconf-glibc-2.44-79",
                    # "nixos-build-vms" (no version -> name only)
                    m = re.match(r"^(.+?)-(\d[^\s]*)$", p[0])
                    if not m:
                        if not p[0].startswith("#"):
                            out[p[0]] = ""
                        continue
                if m:
                    out[m.group(1)] = m.group(2)
                continue
        if len(p) < 2:
            continue
        if (("install ok installed" in line) or len(p) == 2 or p[-1].startswith("ii")
                or (len(p) == 4 and ARCH_RE.match(p[2]))):
            out[p[0]] = p[1]
    return out


def main():
    if len(sys.argv) < 5 or sys.argv[1] != "align":
        raise SystemExit(__doc__)
    fam, vm_tsv, workdir = sys.argv[2], sys.argv[3], sys.argv[4]
    pins = json.load(open(PINS))["pins"][fam]
    csnap = pins.get("container_snapshot")
    if not csnap:
        print(json.dumps({"target": None, "verdict": "no-container-snapshot"}))
        return
    cdirs = [os.path.join(REPO, "data", pins.get("container_snapshot_root") or "programs", csnap, "os", "package-db"),
             os.path.join(REPO, "data", "programs", csnap, "os", "package-db"),
             os.path.join(REPO, "data", "container-extension", csnap, "os", "package-db")]
    # nixos (2-R59): the container snapshot has no packages.tsv — its package DB is the nix
    # profile list (`nix-env -q`, os/package-db/nix-profile.txt, 95 packages)
    cfile = None
    for cd in cdirs:
        for cand in ("packages.tsv", "nix-profile.txt", "nix-profile-packages.txt"):
            p = os.path.join(cd, cand)
            if os.path.isfile(p):
                cfile = p
                break
        if cfile:
            break
    if not cfile:
        raise SystemExit("no container package DB for %s (looked in %s)" % (csnap, ", ".join(cdirs)))
    nix = pins.get("owner") == "nix"
    c = installed(cfile, nix=nix)
    v = installed(vm_tsv, nix=nix)
    # documented container-image-only packages (harvest/vm/frame_exclusions.json): the container
    # frame's own identity/split packages conflict with the VM's packages and cannot exist there
    excl = {}
    xp = os.path.join(HERE, "frame_exclusions.json")
    if os.path.isfile(xp):
        excl = (json.load(open(xp)).get("families", {}).get(fam) or {})
    missing_all = sorted(set(c) - set(v))
    excluded = [{"package": n, "reason": excl[n]} for n in missing_all if n in excl]
    missing = [n for n in missing_all if n not in excl]
    extra = sorted(set(v) - set(c))
    # the in-guest align step filters virtual / uninstallable names (dnf list there)
    installable = list(missing)
    uninstallable = []
    os.makedirs(workdir, exist_ok=True)
    with open(os.path.join(workdir, "align_packages.txt"), "w") as f:
        f.write("\n".join(installable) + ("\n" if installable else ""))
    # the frame metapackage(s) the container frame names (R-PROG-DATASET-<family>.md + pin)
    frame_meta = [p for p in pins.get("frame_packages") or [] if p in c]
    res = {
        "target_snapshot": csnap, "target_package_db": os.path.relpath(cfile, REPO),
        "target_installed": len(c), "vm_installed": len(v),
        "missing": missing, "missing_count": len(missing),
        "missing_all_container_only": missing_all,
        "excluded_container_only": excluded, "excluded_count": len(excluded),
        "missing_installable": installable, "missing_uninstallable": uninstallable,
        "extra_vm_only_count": len(extra), "extra_vm_only_sample": extra[:40],
        "frame_metapackages": frame_meta,
        "verdict": "aligned" if not missing else ("installable" if installable else "unmatched"),
    }
    print(json.dumps(res, indent=1))
    print("frame-align: target %s (%d installed) vs VM (%d installed): missing %d, extra %d -> %s"
          % (csnap, len(c), len(v), len(missing), len(extra), res["verdict"]), file=sys.stderr)


if __name__ == "__main__":
    main()
